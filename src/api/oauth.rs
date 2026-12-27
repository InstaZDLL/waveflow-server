//! Authorization Code + PKCE for native clients.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct AuthorizeRequest {
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: String,
    #[serde(default = "default_challenge_method")]
    pub code_challenge_method: String,
    pub state: Option<String>,
    /// Name recorded for the device this grant will create a session for.
    pub device_name: String,
}

pub(super) fn default_challenge_method() -> String {
    "S256".into()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthorizeResponse {
    /// Where the consent screen must send the user agent: the client's
    /// `redirect_uri` with `code`, `state` when one was given, and `iss`, the
    /// origin that issued the code (RFC 9207). `iss` is absent only when the
    /// server has no public URL to name and the caller sent no `Origin` that
    /// matches the address it reached.
    pub redirect_to: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TokenRequest {
    pub code: String,
    pub code_verifier: String,
    pub client_id: String,
    pub redirect_uri: String,
}

#[utoipa::path(post, path = "/api/v2/oauth/authorize", tag = "authentication", request_body = AuthorizeRequest, responses((status = 200, body = AuthorizeResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`provider_sign_in_required` in the provider-only mode (RFC-031 decision 7), to any caller but a session the provider opened"), (status = 422, body = ErrorResponse)))]
pub async fn oauth_authorize(
    State(state): State<AppState>,
    // The browser session is the proof of identity; the consent screen is a
    // route of the embedded client, so this is a JSON call rather than a form.
    //
    // A write, because pairing a device is a mutation on the account and
    // nothing more. What used to make this Unrestricted — that the session it
    // minted carried the account's whole authority whatever asked for it — is
    // gone: the caller's scopes are recorded on the grant just below and the
    // redeemed session is issued under them, so this cannot widen a credential.
    Caller { user, .. }: Caller<Writes>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
    Json(request): Json<AuthorizeRequest>,
) -> Result<Json<AuthorizeResponse>, ApiError> {
    // Pairing a device opens a new way in: in the provider-only mode, only a
    // session the provider opened consents to one.
    require_provider_session(&state, &user)?;
    let issuer = response_issuer(&state, &ingress, &headers);
    let redirect_to = state
        .services
        .authorize_native_client(
            user.id,
            crate::services::AuthorizationRequest {
                client_id: &request.client_id,
                redirect_uri: &request.redirect_uri,
                code_challenge: &request.code_challenge,
                code_challenge_method: &request.code_challenge_method,
                device_name: &request.device_name,
                state: request.state.as_deref(),
                issuer: issuer.as_deref(),
                scopes: &user.scopes,
                credential_expires_at: user.credential_expires_at,
                // A session hands on how it began; an API token's consent is
                // delegated, since no person signed in to give it.
                origin: user.credential.consent_origin(),
                authorizing_token_id: user.authorizing_token_id,
            },
        )
        .await
        .map_err(|error| match error {
            // The token the caller authenticated with was revoked while this
            // request waited for the writer gate: answered as that token now
            // is, rather than as a missing resource.
            crate::services::ServiceError::Forbidden => ApiError::Unauthorized,
            other => service_error(other),
        })?;
    Ok(Json(AuthorizeResponse { redirect_to }))
}

#[utoipa::path(post, path = "/api/v2/oauth/token", tag = "authentication", request_body = TokenRequest, responses((status = 200, body = crate::auth::authentication::AuthTokens), (status = 401, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn oauth_token(
    State(state): State<AppState>,
    Json(request): Json<TokenRequest>,
) -> Result<Json<crate::auth::authentication::AuthTokens>, ApiError> {
    // Mounted without authentication by design: the code plus the verifier are
    // the credential. Every rejection below is the same 401 so a caller cannot
    // learn whether a code existed, expired, or was already spent.
    let now = crate::auth::authentication::now_ms();
    let grant = state
        .db
        .redeem_authorization(&crate::auth::security::token_hash(&request.code), now)
        .await
        .map_err(db_error)?
        .ok_or(ApiError::Unauthorized)?;
    if grant.client_id != request.client_id.trim()
        || grant.redirect_uri != request.redirect_uri
        || crate::auth::oauth::verify_challenge(&grant.code_challenge, &request.code_verifier)
            .is_err()
    {
        return Err(ApiError::Unauthorized);
    }
    state
        .auth
        .issue_session_for_account(
            grant.user_id,
            &grant.device_name,
            &grant.scopes,
            grant.origin,
            grant.credential_expires_at,
            grant.authorizing_token_id,
        )
        .await
        .map(Json)
        .map_err(|error| match error {
            crate::auth::authentication::AuthError::Unavailable => ApiError::Unavailable,
            _ => ApiError::Unauthorized,
        })
}
