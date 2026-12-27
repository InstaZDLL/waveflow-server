//! The browser session: cookies, CSRF and origin checks.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;
use crate::http::ingress::Ingress;

#[derive(Debug, Serialize, ToSchema)]
pub struct WebAuthResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: u64,
    pub user: crate::auth::authentication::AuthUser,
    pub device_id: Uuid,
    /// Where a sign-in through the identity provider returns (RFC-031
    /// decision 3): an absolute URL on the public origin. Absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_to: Option<String>,
}

/// Where the browser session's cookies live, and whether they are `Secure`.
///
/// On the main listener: at the root, `Secure` when `WAVEFLOW_PUBLIC_URL` is
/// https, as always. On Home Assistant's ingress (RFC-030 decision 5): under
/// the prefix, so the refresh cookie is sent back at all and neither is sent
/// with every request to Home Assistant itself; and `Secure` as the browser
/// reached Home Assistant, which Core names in `X-Forwarded-Proto`. The public
/// URL says nothing about that address, and a `Secure` cookie on a Home
/// Assistant served over plain http would never be stored.
pub(crate) struct CookieScope {
    root: String,
    secure: bool,
}

impl CookieScope {
    pub(crate) fn of(state: &AppState, ingress: &Ingress, headers: &HeaderMap) -> Self {
        let secure = if ingress.0.is_some() {
            first_forwarded(headers, "x-forwarded-proto")
                .is_some_and(|proto| proto.eq_ignore_ascii_case("https"))
        } else {
            secure_cookies(state)
        };
        Self {
            root: ingress.root().to_owned(),
            secure,
        }
    }

    fn refresh_path(&self) -> String {
        format!("{}/api/v2/web/auth", self.root)
    }

    fn csrf_path(&self) -> String {
        format!("{}/", self.root)
    }

    fn secure(&self) -> &'static str {
        if self.secure {
            "; Secure"
        } else {
            ""
        }
    }
}

pub(super) fn web_auth_response(
    state: &AppState,
    scope: &CookieScope,
    tokens: crate::auth::authentication::AuthTokens,
    return_to: Option<String>,
) -> Result<Response, ApiError> {
    let csrf_token = crate::auth::security::generate_token("wfcsrf_");
    let refresh_cookie = format!(
        "{WEB_REFRESH_COOKIE}={}; Path={}; HttpOnly; SameSite=Strict; Max-Age={}{}",
        tokens.refresh_token,
        scope.refresh_path(),
        state.refresh_token_ttl.as_secs(),
        scope.secure()
    );
    let csrf_cookie = format!(
        "{WEB_CSRF_COOKIE}={csrf_token}; Path={}; SameSite=Strict; Max-Age={}{}",
        scope.csrf_path(),
        state.refresh_token_ttl.as_secs(),
        scope.secure()
    );
    let body = WebAuthResponse {
        access_token: tokens.access_token,
        token_type: tokens.token_type,
        expires_in: tokens.expires_in,
        user: tokens.user,
        device_id: tokens.device_id,
        return_to,
    };
    let mut response = Json(body).into_response();
    append_cookie(&mut response, refresh_cookie)?;
    append_cookie(&mut response, csrf_cookie)?;
    Ok(response)
}

pub(super) fn append_cookie(response: &mut Response, value: String) -> Result<(), ApiError> {
    let value = HeaderValue::from_str(&value).map_err(|_| ApiError::Unavailable)?;
    response.headers_mut().append(header::SET_COOKIE, value);
    Ok(())
}

pub(super) fn expired_cookie(name: &str, http_only: bool, scope: &CookieScope) -> String {
    format!(
        "{name}=; Path={}; SameSite=Strict; Max-Age=0{}{}",
        if http_only {
            scope.refresh_path()
        } else {
            scope.csrf_path()
        },
        if http_only { "; HttpOnly" } else { "" },
        scope.secure()
    )
}

pub(super) fn secure_cookies(state: &AppState) -> bool {
    public_url_is_https(state.public_url.as_deref())
}

pub fn public_url_is_https(public_url: Option<&str>) -> bool {
    public_url
        .and_then(|url| url::Url::parse(url).ok())
        .is_some_and(|url| url.scheme() == "https")
}

pub(super) fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(key, value)| (key == name && !value.is_empty()).then_some(value))
}

pub(super) fn validate_web_request(
    state: &AppState,
    ingress: &Ingress,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    validate_web_origin(state, ingress, headers)?;
    let cookie = cookie_value(headers, WEB_CSRF_COOKIE).ok_or(ApiError::Forbidden)?;
    let supplied = headers
        .get(WEB_CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or(ApiError::Forbidden)?;
    if !crate::auth::security::constant_time_bytes_eq(cookie.as_bytes(), supplied.as_bytes()) {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

/// Whether a browser request comes from the server's own page.
///
/// On Home Assistant's ingress (RFC-030 decision 6), `WAVEFLOW_PUBLIC_URL` is
/// not the address the browser is on, so it is not asked: `Origin` is compared
/// with `Host`, which Home Assistant passes through from the browser, as on a
/// server with no public URL — or with `X-Forwarded-Host`, for a Home
/// Assistant behind a proxy that rewrites `Host`.
pub(super) fn validate_web_origin(
    state: &AppState,
    ingress: &Ingress,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    verified_web_origin(state, ingress, headers).map(|_| ())
}

/// The issuer an authorization response names (RFC 9207): the origin the
/// browser is on, as the page itself reads it in `window.location.origin`.
///
/// `WAVEFLOW_PUBLIC_URL` when it is set, whatever the request says, except on
/// Home Assistant's ingress, where the browser is on Home Assistant's address.
/// Otherwise the request's `Origin`, once [`validate_web_origin`]'s check has
/// accepted it. `None` when it has not: a caller that is not the server's own
/// page, such as a program holding an API token, is answered without an issuer
/// rather than with one nobody verified.
pub(super) fn response_issuer(
    state: &AppState,
    ingress: &Ingress,
    headers: &HeaderMap,
) -> Option<String> {
    let origin = match state.public_url.as_deref().filter(|_| ingress.0.is_none()) {
        Some(public_url) => url::Url::parse(public_url).ok()?.origin(),
        None => verified_web_origin(state, ingress, headers).ok()?,
    };
    Some(origin.ascii_serialization())
}

/// The check behind [`validate_web_origin`], giving the origin it accepted.
fn verified_web_origin(
    state: &AppState,
    ingress: &Ingress,
    headers: &HeaderMap,
) -> Result<url::Origin, ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .ok_or(ApiError::Forbidden)?;
    let parsed = url::Url::parse(origin).map_err(|_| ApiError::Forbidden)?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ApiError::Forbidden);
    }
    if let Some(public_url) = state.public_url.as_deref().filter(|_| ingress.0.is_none()) {
        let expected = url::Url::parse(public_url).map_err(|_| ApiError::Unavailable)?;
        return if parsed.origin() == expected.origin() {
            Ok(parsed.origin())
        } else {
            Err(ApiError::OriginRejected)
        };
    }
    let authority = &parsed[url::Position::BeforeHost..url::Position::AfterPort];
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    // Under ingress, a reverse proxy in front of Home Assistant may have
    // rewritten `Host` to Home Assistant's internal address and named the one
    // the browser used in `X-Forwarded-Host`, which Core passes on. A page of
    // another site cannot set that header on a request to Home Assistant
    // without a preflight Home Assistant does not grant, so it can only name
    // the address the browser is really on.
    let forwarded_host = ingress
        .0
        .as_ref()
        .and_then(|_| first_forwarded(headers, "x-forwarded-host"));
    if host.is_none() && forwarded_host.is_none() {
        return Err(ApiError::Forbidden);
    }
    if [host, forwarded_host]
        .into_iter()
        .flatten()
        .any(|address| authority.eq_ignore_ascii_case(address))
    {
        Ok(parsed.origin())
    } else {
        Err(ApiError::OriginRejected)
    }
}

/// The first entry of a forwarding header, as the browser-facing proxy wrote
/// it: `X-Forwarded-Proto: https,http` is what Home Assistant passes on behind
/// two proxies, and its first entry is the scheme the browser used.
fn first_forwarded<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let value = headers.get(name)?.to_str().ok()?;
    let first = value.split(',').next()?.trim();
    (!first.is_empty()).then_some(first)
}

#[cfg(test)]
mod tests;
