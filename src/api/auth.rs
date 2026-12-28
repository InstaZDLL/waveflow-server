//! Login, refresh and logout, for native clients and for the browser.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub device_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[utoipa::path(
    post,
    path = "/api/v2/auth/login",
    tag = "authentication",
    request_body = LoginRequest,
    responses(
        (status = 200, body = crate::auth::authentication::AuthTokens),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "`password_sign_in_disabled`: the provider-only mode (RFC-031 decision 7)"),
        (status = 422, body = ErrorResponse),
        (status = 429, body = ErrorResponse, description = "Too many failed sign-ins from this address for this account (RFC-017)",
            headers(("Retry-After" = u32, description = "Seconds until the attempt may be made again"))),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    client: SignInAddress,
    Json(request): Json<LoginRequest>,
) -> Result<Json<crate::auth::authentication::AuthTokens>, ApiError> {
    // Before the limiter, the lookup and the hashing: in this mode there is
    // nothing to guess, so nothing to count.
    if provider_only(&state) {
        return Err(ApiError::PasswordSignInDisabled);
    }
    state
        .auth
        .login(
            &request.username,
            &request.password,
            &request.device_name,
            &client.on(crate::auth::sign_in::Surface::Native),
        )
        .await
        .map(Json)
        .map_err(ApiError::from)
}

#[utoipa::path(
    post,
    path = "/api/v2/auth/refresh",
    tag = "authentication",
    request_body = RefreshRequest,
    responses(
        (status = 200, body = crate::auth::authentication::AuthTokens),
        (status = 401, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn refresh(
    State(state): State<AppState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<crate::auth::authentication::AuthTokens>, ApiError> {
    state
        .auth
        .refresh(&request.refresh_token)
        .await
        .map(Json)
        .map_err(ApiError::from)
}

#[utoipa::path(
    post,
    path = "/api/v2/auth/logout",
    tag = "authentication",
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let access_token = bearer_token(&headers).ok_or(ApiError::Unauthorized)?;
    state
        .auth
        .logout(access_token)
        .await
        .map_err(ApiError::from)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Browser sessions keep only the short-lived access token in JavaScript. The
/// rotating refresh token is an HttpOnly, same-site cookie and is therefore
/// never exposed to the embedded SPA.
#[utoipa::path(
    post,
    path = "/api/v2/web/auth/login",
    tag = "authentication",
    request_body = LoginRequest,
    responses(
        (status = 200, body = WebAuthResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse, description = "Origin header missing or malformed (`forbidden`), or not the server's address (`origin_rejected`); or `password_sign_in_disabled` in the provider-only mode (RFC-031 decision 7)"),
        (status = 422, body = ErrorResponse),
        (status = 429, body = ErrorResponse, description = "Too many failed sign-ins from this address for this account (RFC-017)",
            headers(("Retry-After" = u32, description = "Seconds until the attempt may be made again"))),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn web_login(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
    client: SignInAddress,
    Json(request): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    validate_web_origin(&state, &ingress, &headers)?;
    if provider_only(&state) {
        return Err(ApiError::PasswordSignInDisabled);
    }
    let tokens = state
        .auth
        .login(
            &request.username,
            &request.password,
            &request.device_name,
            &client.on(crate::auth::sign_in::Surface::Web),
        )
        .await
        .map_err(ApiError::from)?;
    web_auth_response(
        &state,
        &CookieScope::of(&state, &ingress, &headers),
        tokens,
        None,
    )
}

#[utoipa::path(
    post,
    path = "/api/v2/web/auth/refresh",
    tag = "authentication",
    responses(
        (status = 200, body = WebAuthResponse),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn web_refresh(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    validate_web_request(&state, &ingress, &headers)?;
    let refresh_token = cookie_value(&headers, WEB_REFRESH_COOKIE).ok_or(ApiError::Unauthorized)?;
    let tokens = state
        .auth
        .refresh(refresh_token)
        .await
        .map_err(ApiError::from)?;
    web_auth_response(
        &state,
        &CookieScope::of(&state, &ingress, &headers),
        tokens,
        None,
    )
}

/// A web sign-out that goes on to the identity provider (RFC-031 decision 13).
#[derive(Debug, Serialize, ToSchema)]
pub struct WebSignedOut {
    /// The provider's sign-out address, for the browser to open next: the
    /// session here has ended, and this ends the provider's own.
    pub end_session_url: String,
}

#[utoipa::path(
    post,
    path = "/api/v2/web/auth/logout",
    tag = "authentication",
    params(
        ("X-WaveFlow-Account" = Option<String>, Header, description = "The id of the account whose session the page means to end. With it the server ends that account's session or nothing; without it, the session of whichever account the cookie belongs to")
    ),
    responses(
        (status = 204, description = "Signed out"),
        (status = 200, body = WebSignedOut, description = "Signed out here; with `WAVEFLOW_OIDC_END_SESSION` on, a session the provider opened goes on to the provider's sign-out address"),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 409, body = ErrorResponse, description = "`session_changed`: the request named an account in `X-WaveFlow-Account`, and the cookie it came with is not that account's live session. Nothing was ended and the cookies are kept"),
        (status = 422, body = ErrorResponse, description = "`X-WaveFlow-Account` is not an account id"),
        (status = 503, body = ErrorResponse, description = "The session could not be ended; it is still live and the cookies are kept")
    )
)]
pub async fn web_logout(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    validate_web_request(&state, &ingress, &headers)?;
    // Whose session the page means to end, when it says. A value that is not
    // an account id is refused rather than read as "anyone's".
    let expected = match headers.get(WEB_ACCOUNT_HEADER) {
        Some(value) => Some(
            value
                .to_str()
                .ok()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or(ApiError::Validation)?,
        ),
        None => None,
    };
    let result = match cookie_value(&headers, WEB_REFRESH_COOKIE) {
        Some(refresh_token) => crate::auth::oidc::end_session::sign_out(
            &state.db,
            &state.secret_box,
            state.oidc.as_deref(),
            refresh_token,
            expected,
            crate::auth::authentication::now_ms(),
        )
        .await
        .map_err(|_| ApiError::Unavailable),
        None => Err(ApiError::from(AuthError::InvalidRefreshToken)),
    };
    use crate::auth::oidc::end_session::SignedOut;
    let mut response = match result {
        Ok(SignedOut::Done(None)) => StatusCode::NO_CONTENT.into_response(),
        Ok(SignedOut::Done(Some(end_session_url))) => {
            Json(WebSignedOut { end_session_url }).into_response()
        }
        // Nothing was ended, and the cookies may be the ones of a session
        // that is live: another account's, or this one's after a renewal that
        // crossed the request. They are left as they are.
        Ok(SignedOut::NotThatSession) => return Err(ApiError::SessionChanged),
        // Nor on a failure to write: the session is still live, and a browser
        // without its cookies could neither renew it nor ask again to end it.
        Err(ApiError::Unavailable) => return Err(ApiError::Unavailable),
        Err(error) => error.into_response(),
    };
    let scope = CookieScope::of(&state, &ingress, &headers);
    append_cookie(
        &mut response,
        expired_cookie(WEB_REFRESH_COOKIE, true, &scope),
    )?;
    append_cookie(
        &mut response,
        expired_cookie(WEB_CSRF_COOKIE, false, &scope),
    )?;
    Ok(response)
}

/// The address bucket a sign-in is counted under (RFC-017 decision 2): the
/// peer from `ConnectInfo`, or the client a trusted proxy names.
pub struct SignInAddress(String);

impl SignInAddress {
    pub(super) fn on(
        self,
        surface: crate::auth::sign_in::Surface,
    ) -> crate::auth::authentication::SignInClient {
        crate::auth::authentication::SignInClient {
            surface,
            address: self.0,
        }
    }
}

impl axum::extract::FromRequestParts<AppState> for SignInAddress {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self(crate::auth::sign_in::request_bucket(
            &parts.extensions,
            &parts.headers,
            &state.trusted_proxies,
        )))
    }
}
