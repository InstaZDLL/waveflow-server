//! Signing in through an OpenID Connect provider (RFC-031 decision 3).
//!
//! Two routes and a page of the web client between them: `start` draws the
//! attempt, the provider sends the browser back to `/login/oidc`, and that page
//! calls `complete`, which issues the same web session a password does.

use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

use crate::auth::oidc::{Completion, LinkTarget, Purpose, Refusal};

/// How the sign-in page offers to sign in.
#[derive(Debug, Serialize, ToSchema)]
pub struct SignInMethods {
    /// How people sign in: `local`, `hybrid` or `oidc`.
    pub mode: crate::config::AuthMode,
    /// Whether the password form is offered.
    pub password: bool,
    /// The provider, when one is configured.
    pub oidc: Option<OidcMethod>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OidcMethod {
    /// The provider's name, for *Sign in with …*.
    pub name: String,
    /// `false` on Home Assistant's ingress, where the provider's redirect
    /// cannot come back (RFC-031 decision 12).
    pub available_here: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OidcStartRequest {
    /// `sign_in`, or `link` (RFC-031 decision 5): with `invitation`, the
    /// account an administrator invited; without, the account signed in,
    /// which must be a session a person opened.
    pub purpose: OidcPurpose,
    /// The secret of an administrator's invitation, for `link`.
    #[serde(default)]
    pub invitation: Option<String>,
    pub device_name: String,
    /// A path inside the client to return to, such as a desktop's
    /// `/authorize?…`. Checked on the server; anything that would leave the
    /// public origin becomes its root.
    pub return_to: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OidcPurpose {
    SignIn,
    Link,
}

/// What `complete` answers for a link asked by an account already signed in:
/// no new session, the one it has stays.
#[derive(Debug, Serialize, ToSchema)]
pub struct OidcLinked {
    pub linked: bool,
    /// Where to go next: an absolute URL on the public origin.
    pub return_to: String,
}

/// What `complete` answers, as the document describes it: a session, or for
/// an owner's link [`OidcLinked`]. The handler builds the response itself,
/// cookies included, so this type only names the two shapes.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub enum OidcCompleted {
    SignedIn(WebAuthResponse),
    Linked(OidcLinked),
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OidcStartResponse {
    /// The provider's authorization address, for the page to navigate to.
    pub redirect_to: String,
    /// The attempt's `state`, which the page keys its storage by.
    pub state: String,
    /// The sealed attempt, which the page keeps and hands back unread.
    pub flow: String,
    /// Kept by the page beside `flow`, and presented with it.
    pub binding: String,
    /// When the attempt stops being presentable, in epoch milliseconds.
    pub expires_at: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OidcCompleteRequest {
    pub flow: String,
    pub binding: String,
    pub state: String,
    /// The code the provider brought back.
    pub code: Option<String>,
    /// The provider's `error`, when it brought one instead.
    pub error: Option<String>,
}

#[utoipa::path(get, path = "/api/v2/web/auth/methods", tag = "authentication", responses((status = 200, body = SignInMethods)))]
pub async fn sign_in_methods(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
) -> Json<SignInMethods> {
    Json(SignInMethods {
        mode: state.auth_mode,
        password: true,
        oidc: state.oidc.as_ref().map(|oidc| OidcMethod {
            name: oidc.settings().name.clone(),
            available_here: ingress.0.is_none(),
        }),
    })
}

#[utoipa::path(
    post,
    path = "/api/v2/web/auth/oidc/start",
    tag = "authentication",
    request_body = OidcStartRequest,
    responses(
        (status = 200, body = OidcStartResponse),
        (status = 400, body = ErrorResponse, description = "`oidc_failed`: an invitation that is spent, replaced or expired"),
        (status = 401, body = ErrorResponse, description = "A link by the owner, without a valid session"),
        (status = 403, body = ErrorResponse, description = "Origin header missing or malformed (`forbidden`), or not the server's address (`origin_rejected`); or a link by the owner on an API token, a delegated or a `legacy` session (`interactive_session_required`)"),
        (status = 404, body = ErrorResponse, description = "No identity provider is configured"),
        (status = 409, body = ErrorResponse, description = "`oidc_unavailable_here`: on Home Assistant's ingress, where the provider's redirect cannot come back; or `oidc_link_conflict`: the account asking is already linked"),
        (status = 422, body = ErrorResponse),
        (status = 503, body = ErrorResponse, description = "`oidc_unavailable`: the provider's discovery document could not be read")
    )
)]
pub async fn oidc_start(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
    Json(request): Json<OidcStartRequest>,
) -> Result<Json<OidcStartResponse>, ApiError> {
    let oidc = state.oidc.as_ref().ok_or(ApiError::NotFound)?;
    if ingress.0.is_some() {
        return Err(ApiError::OidcUnavailableHere);
    }
    validate_web_origin(&state, &ingress, &headers)?;
    let device_name = request.device_name.trim();
    if device_name.is_empty() || device_name.len() > 120 {
        return Err(ApiError::Validation);
    }
    let purpose = match (request.purpose, request.invitation.as_deref()) {
        (OidcPurpose::SignIn, None) => Purpose::SignIn,
        (OidcPurpose::SignIn, Some(_)) => return Err(ApiError::Validation),
        // Whoever opens the invitation: no account is signed in, and the
        // invitation is the proof. Checked here so a dead one sends nobody to
        // the provider; spent only once the provider has answered.
        (OidcPurpose::Link, Some(invitation)) => {
            let token_hash = crate::auth::security::token_hash(invitation);
            let live = state
                .services
                .oidc_invitation_account(&token_hash)
                .await
                .map_err(service_error)?;
            if live.is_none() {
                tracing::debug!("an OIDC invitation that is not live was presented");
                return Err(ApiError::Oidc(Refusal::Failed));
            }
            Purpose::Link(LinkTarget::Invitation {
                token_hash: URL_SAFE_NO_PAD.encode(token_hash),
            })
        }
        // The owner, signed in. Binding an identity is a claim about a person,
        // so an API token, a delegated session and a `legacy` one are refused.
        (OidcPurpose::Link, None) => {
            let user = authenticated(&state, &headers, Access::Write).await?;
            let Some(session_id) = user.session_id.filter(|_| user.credential.is_interactive())
            else {
                return Err(ApiError::InteractiveSessionRequired);
            };
            if state
                .services
                .own_oidc_link(user.id)
                .await
                .map_err(service_error)?
                .is_some()
            {
                return Err(ApiError::Oidc(Refusal::LinkConflict));
            }
            Purpose::Link(LinkTarget::Session {
                session_id,
                user_id: user.id,
            })
        }
    };
    let started = oidc
        .start(
            purpose,
            device_name,
            request.return_to.as_deref(),
            crate::auth::authentication::now_ms(),
        )
        .await
        .map_err(ApiError::Oidc)?;
    Ok(Json(OidcStartResponse {
        redirect_to: started.redirect_to,
        state: started.state,
        flow: started.flow,
        binding: started.binding,
        expires_at: started.expires_at,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v2/web/auth/oidc/complete",
    tag = "authentication",
    request_body = OidcCompleteRequest,
    responses(
        (status = 200, body = OidcCompleted, description = "Signed in: the same session a password sign-in gives, with `return_to`. A link by the owner answers `OidcLinked` instead, and the session it has stays"),
        (status = 400, body = ErrorResponse, description = "`oidc_failed`: the attempt, its binding, the state, the ID token or userinfo did not check out, or the provider refused the code"),
        (status = 403, body = ErrorResponse, description = "`oidc_cancelled`, `oidc_not_allowed` or `oidc_account_unavailable`; or the Origin was refused (`forbidden`, `origin_rejected`)"),
        (status = 404, body = ErrorResponse, description = "No identity provider is configured"),
        (status = 409, body = ErrorResponse, description = "`oidc_unavailable_here`: on Home Assistant's ingress; or `oidc_link_conflict`: the identity or the account is already linked"),
        (status = 503, body = ErrorResponse, description = "`oidc_unavailable`: the provider could not be reached")
    )
)]
pub async fn oidc_complete(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
    client: SignInAddress,
    Json(request): Json<OidcCompleteRequest>,
) -> Result<Response, ApiError> {
    let oidc = state.oidc.as_ref().ok_or(ApiError::NotFound)?;
    if ingress.0.is_some() {
        return Err(ApiError::OidcUnavailableHere);
    }
    validate_web_origin(&state, &ingress, &headers)?;
    let address = client.on(crate::auth::sign_in::Surface::Web).address;
    let answered = oidc
        .complete(
            Completion {
                flow: &request.flow,
                binding: &request.binding,
                state: &request.state,
                code: request.code.as_deref(),
                error: request.error.as_deref(),
            },
            &address,
            crate::auth::authentication::now_ms(),
        )
        .await
        .map_err(ApiError::Oidc)?;
    // The provider has answered for an identity: an invitation is spent now,
    // before that identity is admitted and whatever the link's outcome, so
    // that no one it was not for can try it again.
    let invited = match answered.purpose() {
        Purpose::Link(LinkTarget::Invitation { token_hash }) => {
            Some(spend_invitation(&state, token_hash).await?)
        }
        _ => None,
    };
    let settings = oidc.settings();
    let completed = answered.admit().map_err(ApiError::Oidc)?;
    let subject = completed.identity.subject.as_str();
    if let Some(invited) = invited {
        // Linked, and that identity then signs in to the account it was for.
        state
            .services
            .link_identity(invited, invited, subject)
            .await
            .map_err(link_refusal)?;
    } else if let Purpose::Link(LinkTarget::Session {
        session_id,
        user_id,
    }) = &completed.purpose
    {
        // The owner, signed in: linked, and the session they have stays.
        state
            .services
            .link_identity_for_session(*session_id, *user_id, subject)
            .await
            .map_err(link_refusal)?;
        return Ok(Json(OidcLinked {
            linked: true,
            return_to: completed.return_to,
        })
        .into_response());
    }
    let account = state
        .services
        .account_for_identity(
            &completed.identity,
            crate::services::ProviderAccountPolicy {
                auto_create: settings.auto_create,
                admin_group: settings.admin_group.as_deref(),
                allow_bootstrap: state.auth_mode == crate::config::AuthMode::Oidc,
            },
        )
        .await
        .map_err(|error| match error {
            crate::services::ServiceError::Forbidden => {
                ApiError::Oidc(Refusal::AccountUnavailable)
            }
            other => service_error(other),
        })?;
    let tokens = state
        .auth
        .issue_session_for_account(
            account,
            &completed.device_name,
            &[],
            crate::storage::database::SessionOrigin::Oidc,
        )
        .await
        .map_err(|error| match error {
            crate::auth::authentication::AuthError::Unavailable => ApiError::Unavailable,
            // Disabled between the lookup and here: refused like any other
            // account that cannot be signed in to.
            _ => ApiError::Oidc(Refusal::AccountUnavailable),
        })?;
    web_auth_response(
        &state,
        &CookieScope::of(&state, &ingress, &headers),
        tokens,
        Some(completed.return_to),
    )
}

/// Spends the invitation an attempt carried, by the SHA-256 it sealed, and
/// gives the account it was for; one spent or expired meanwhile is
/// `oidc_failed`.
async fn spend_invitation(state: &AppState, token_hash: &str) -> Result<Uuid, ApiError> {
    let token_hash = URL_SAFE_NO_PAD
        .decode(token_hash)
        .map_err(|_| ApiError::Oidc(Refusal::Failed))?;
    state
        .services
        .spend_oidc_invitation(&token_hash)
        .await
        .map_err(service_error)?
        .ok_or_else(|| {
            tracing::warn!(
                reason = "the invitation was spent or expired meanwhile",
                "an OIDC link was refused"
            );
            ApiError::Oidc(Refusal::Failed)
        })
}

/// A link refused: the identity or the account already linked is
/// `oidc_link_conflict`; a session gone, an account gone, or anything else
/// that would name an account is `oidc_failed`.
fn link_refusal(error: crate::services::ServiceError) -> ApiError {
    use crate::services::ServiceError;
    match error {
        ServiceError::Conflict => ApiError::Oidc(Refusal::LinkConflict),
        ServiceError::Forbidden | ServiceError::NotFound => ApiError::Oidc(Refusal::Failed),
        other => service_error(other),
    }
}
