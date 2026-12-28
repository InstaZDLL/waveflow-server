//! Signing in through an OpenID Connect provider (RFC-031 decision 3).
//!
//! Two routes and a page of the web client between them: `start` draws the
//! attempt, the provider sends the browser back to `/login/oidc`, and that page
//! calls `complete`, which issues the same web session a password does.

use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

use crate::auth::oidc::{Completion, LinkTarget, Purpose, Refusal};
use crate::auth::setup_token::Admission;

/// How the sign-in page offers to sign in.
#[derive(Debug, Serialize, ToSchema)]
pub struct SignInMethods {
    /// Whether the password form is offered.
    pub password: bool,
    /// Whether people sign in through the provider at once, without being
    /// offered a button. `WAVEFLOW_OIDC_AUTOSTART`, off by default, and
    /// `false` whenever `password` is `true`.
    pub autostart: bool,
    /// The provider, when one is configured.
    pub oidc: Option<OidcMethod>,
    /// Whether the response of `/authorize` names its issuer in `iss`, under
    /// the name RFC 9207 gives it. Always `true`; a server that predates the
    /// parameter does not answer this field.
    pub authorization_response_iss_parameter_supported: bool,
    /// The one origin the browser sign-in is accepted at, when
    /// `WAVEFLOW_PUBLIC_URL` names one: `scheme://host`, then `:port` when it
    /// is not the scheme's default, as `iss` is written. A native client that
    /// reached the server at another address reads here that the `/authorize`
    /// page it would open there signs nobody in, and which address does.
    /// Absent without a public URL, where the page works at whatever address
    /// reaches it, and on Home Assistant's ingress, where the check is against
    /// Home Assistant's address instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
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
    /// `sign_in`; `link` (RFC-031 decision 5): with `invitation`, the
    /// account an administrator invited; without, the account signed in,
    /// which must be a session a person opened; or `setup` (decision 7),
    /// with `setup_token`: the identity that comes back becomes the first
    /// administrator.
    pub purpose: OidcPurpose,
    /// The secret of an administrator's invitation, for `link`.
    #[serde(default)]
    pub invitation: Option<String>,
    /// The setup token (RFC-019), for `setup`.
    #[serde(default)]
    pub setup_token: Option<String>,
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
    Setup,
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
    let only = provider_only(&state);
    Json(SignInMethods {
        password: !only,
        // Only with passwords off: beside a password form there is nothing to
        // start on its own, and the answer says so rather than leave it to
        // the client to combine the two.
        autostart: only
            && state
                .oidc
                .as_ref()
                .is_some_and(|oidc| oidc.settings().autostart),
        oidc: state.oidc.as_ref().map(|oidc| OidcMethod {
            name: oidc.settings().name.clone(),
            available_here: ingress.0.is_none(),
        }),
        authorization_response_iss_parameter_supported: true,
        // The same reading as the origin check's, so that the two cannot
        // disagree on when the public URL applies.
        public_url: state
            .public_url
            .as_deref()
            .filter(|_| ingress.0.is_none())
            .and_then(|public_url| url::Url::parse(public_url).ok())
            .map(|public_url| public_url.origin().ascii_serialization()),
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
        (status = 403, body = ErrorResponse, description = "Origin header missing or malformed (`forbidden`), or not the server's address (`origin_rejected`); a link by the owner on an API token, a delegated or a `legacy` session (`interactive_session_required`); or a setup whose token is missing or wrong (`setup_token_rejected`)"),
        (status = 404, body = ErrorResponse, description = "No identity provider is configured"),
        (status = 409, body = ErrorResponse, description = "`oidc_unavailable_here`: on Home Assistant's ingress, where the provider's redirect cannot come back; `oidc_link_conflict`: the account asking is already linked; or `oidc_setup_closed`: a setup on an instance already set up"),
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
    if request.setup_token.is_some() && !matches!(request.purpose, OidcPurpose::Setup) {
        return Err(ApiError::Validation);
    }
    let purpose = match (request.purpose, request.invitation.as_deref()) {
        (OidcPurpose::SignIn, None) => Purpose::SignIn,
        (OidcPurpose::SignIn | OidcPurpose::Setup, Some(_)) => return Err(ApiError::Validation),
        // The setup token, checked here as the password setup checks it, so
        // a wrong one sends nobody to the provider. The gate is asked again
        // at `complete`.
        (OidcPurpose::Setup, None) => match state.setup.admit(request.setup_token.as_deref()) {
            Admission::Admitted => Purpose::Setup,
            Admission::Rejected => return Err(ApiError::SetupTokenRejected),
            Admission::Closed => return Err(ApiError::Oidc(Refusal::SetupClosed)),
        },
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
        (status = 409, body = ErrorResponse, description = "`oidc_unavailable_here`: on Home Assistant's ingress; `oidc_link_conflict`: the identity or the account is already linked; or `oidc_setup_closed`: another setup won, and this one created nothing"),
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
    let completed = answered.admit().map_err(ApiError::Oidc)?;
    let settings = oidc.settings();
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
    let account = if completed.purpose == Purpose::Setup {
        setup_account(&state, &completed.identity).await?
    } else {
        state
            .services
            .account_for_identity(
                &completed.identity,
                crate::services::ProviderAccountPolicy {
                    auto_create: settings.auto_create,
                    admin_group: settings.admin_group.as_deref(),
                },
            )
            .await
            .map_err(|error| match error {
                crate::services::ServiceError::Forbidden => {
                    ApiError::Oidc(Refusal::AccountUnavailable)
                }
                other => service_error(other),
            })?
    };
    let tokens = state
        .auth
        .issue_session_for_account(
            account,
            &completed.device_name,
            &[],
            crate::storage::database::SessionOrigin::Oidc,
            None,
            None,
        )
        .await
        .map_err(|error| match error {
            crate::auth::authentication::AuthError::Unavailable => ApiError::Unavailable,
            // Disabled between the lookup and here: refused like any other
            // account that cannot be signed in to.
            _ => ApiError::Oidc(Refusal::AccountUnavailable),
        })?;
    // Kept only to sign out of the provider later, and only when asked to
    // (RFC-031 decision 13).
    if settings.end_session {
        crate::auth::oidc::end_session::keep_id_token(
            &state.db,
            &state.secret_box,
            &tokens.refresh_token,
            &completed.id_token,
            crate::auth::authentication::now_ms(),
        )
        .await;
    }
    web_auth_response(
        &state,
        &CookieScope::of(&state, &ingress, &headers),
        tokens,
        Some(completed.return_to),
    )
}

/// The first administrator, made of the identity that came back (RFC-031
/// decision 7), and the first library after it, as the password setup makes
/// them. The gate is asked again: the token was checked at `start`, and the
/// instance may have been set up since. Another setup that won meanwhile is
/// `oidc_setup_closed`, and this one created nothing.
async fn setup_account(
    state: &AppState,
    identity: &crate::auth::oidc::Identity,
) -> Result<Uuid, ApiError> {
    use crate::services::ServiceError;
    if !state.setup.is_open() {
        return Err(ApiError::Oidc(Refusal::SetupClosed));
    }
    let outcome = state.services.bootstrap_admin_from_identity(identity).await;
    // Closed on success, and on the conflict that says an account was made
    // meanwhile; a username claim the provider did not send leaves it open.
    if matches!(outcome, Ok(_) | Err(ServiceError::Conflict)) {
        state.setup.close();
    }
    let user_id = outcome.map_err(|error| match error {
        ServiceError::Conflict => ApiError::Oidc(Refusal::SetupClosed),
        ServiceError::Forbidden => ApiError::Oidc(Refusal::AccountUnavailable),
        other => service_error(other),
    })?;
    // A task of its own, as the password setup's: nothing waits for it.
    tokio::spawn(super::setup::first_library(state.clone(), user_id));
    Ok(user_id)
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
