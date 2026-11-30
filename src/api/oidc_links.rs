//! Links between accounts and identities at the provider (RFC-031 decision 5):
//! the owner's view and unlink, and the administrator's invitation, typed
//! `sub` and unlink. Linking by the owner is a round trip through the
//! provider, in [`super::oidc`].

use super::*;

/// The asking account's link, under the configured provider.
#[derive(Debug, Serialize, ToSchema)]
pub struct OwnOidcLink {
    /// The provider's name, for *Link to …*.
    pub provider: String,
    pub link: Option<crate::services::OidcLink>,
    /// Whether the provider created this account: it has no password its
    /// owner knows, so only an administrator can unlink it.
    pub created_by_provider: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OidcUnlinkRequest {
    /// The account's web password, asked because unlinking is the one
    /// gesture that could leave its owner with no way in.
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OidcInvitationResponse {
    /// The address to hand to the account's owner, shown once. Its secret is
    /// in the fragment, which no request carries.
    pub address: String,
    pub expires_at: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OidcSubjectRequest {
    /// The `sub` this client receives from the provider for that person.
    pub subject: String,
}

#[utoipa::path(get, path = "/api/v2/account/oidc", tag = "account", responses((status = 200, body = OwnOidcLink), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "No identity provider is configured")))]
pub async fn own_oidc_link(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<OwnOidcLink>, ApiError> {
    let oidc = state.oidc.as_ref().ok_or(ApiError::NotFound)?;
    let user = authenticated(&state, &headers, Access::Read).await?;
    let link = state
        .services
        .own_oidc_link(user.id)
        .await
        .map_err(service_error)?;
    let created_by_provider = state
        .services
        .created_by_provider(user.id)
        .await
        .map_err(service_error)?;
    Ok(Json(OwnOidcLink {
        provider: oidc.settings().name.clone(),
        link,
        created_by_provider,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v2/account/oidc",
    tag = "account",
    request_body = OidcUnlinkRequest,
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "`password_incorrect`, or `interactive_session_required` on an API token, a delegated or a `legacy` session"),
        (status = 404, body = ErrorResponse, description = "No identity provider is configured, or no link"),
        (status = 429, body = ErrorResponse, description = "Too many wrong passwords from this address")
    )
)]
pub async fn unlink_own_oidc(
    State(state): State<AppState>,
    headers: HeaderMap,
    client: SignInAddress,
    Json(request): Json<OidcUnlinkRequest>,
) -> Result<StatusCode, ApiError> {
    state.oidc.as_ref().ok_or(ApiError::NotFound)?;
    let user = authenticated(&state, &headers, Access::Write).await?;
    if !user.credential.is_interactive() {
        return Err(ApiError::InteractiveSessionRequired);
    }
    state
        .auth
        .confirm_password(
            &user.username,
            &request.password,
            &client.on(crate::auth::sign_in::Surface::Web),
        )
        .await
        .map_err(|error| match error {
            // Not 401: the session is fine, the password is not, and a 401
            // would send the client to refresh it.
            AuthError::InvalidCredentials => ApiError::PasswordIncorrect,
            other => ApiError::from(other),
        })?;
    state
        .services
        .unlink_own_oidc(user.id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/api/v2/admin/users/{username}/oidc/invitation", tag = "administration", params(("username" = String, Path)), responses((status = 200, body = OidcInvitationResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or `provider_sign_in_required` in the provider-only mode (RFC-031 decision 7), to any caller but a session the provider opened"), (status = 404, body = ErrorResponse, description = "No such account, or no identity provider is configured")))]
pub async fn issue_oidc_invitation(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
) -> Result<Json<OidcInvitationResponse>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_provider_session(&state, &actor)?;
    let public_url = state.public_url.as_deref().ok_or(ApiError::NotFound)?;
    let invitation = state
        .services
        .issue_oidc_invitation(actor.id, &username)
        .await
        .map_err(service_error)?;
    Ok(Json(OidcInvitationResponse {
        address: invitation_address(public_url, &invitation.token),
        expires_at: invitation.expires_at,
    }))
}

/// Where an invitation is opened: a page of the web client, with the secret
/// in the fragment so that no request, log or `Referer` carries it.
pub(crate) fn invitation_address(public_url: &str, token: &str) -> String {
    format!(
        "{}/login/oidc/invitation#{token}",
        public_url.trim_end_matches('/')
    )
}

#[utoipa::path(put, path = "/api/v2/admin/users/{username}/oidc", tag = "administration", params(("username" = String, Path)), request_body = OidcSubjectRequest, responses((status = 204), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or `provider_sign_in_required` in the provider-only mode (RFC-031 decision 7), to any caller but a session the provider opened"), (status = 404, body = ErrorResponse, description = "No such account, or no identity provider is configured"), (status = 409, body = ErrorResponse, description = "`oidc_link_conflict`: the identity is another account's, or this account is already linked"), (status = 422, body = ErrorResponse)))]
pub async fn link_oidc_subject(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
    Json(request): Json<OidcSubjectRequest>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_provider_session(&state, &actor)?;
    state
        .services
        .link_oidc_subject(actor.id, &username, &request.subject)
        .await
        .map_err(|error| match error {
            // The code a link through the provider answers, so a client
            // reads one refusal whichever way the link was asked.
            crate::services::ServiceError::Conflict => {
                ApiError::Oidc(crate::auth::oidc::Refusal::LinkConflict)
            }
            other => service_error(other),
        })?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/api/v2/admin/users/{username}/oidc", tag = "administration", params(("username" = String, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "No such account, no link, or no identity provider is configured")))]
pub async fn unlink_oidc(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    state
        .services
        .unlink_oidc(actor.id, &username)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}
