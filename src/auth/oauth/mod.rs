//! Authorization Code + PKCE for native clients.
//!
//! WaveFlow Desktop is a public client: it ships no secret a user could not
//! extract, so PKCE is what binds an authorization code to the application
//! instance that requested it (RFC 7636). The consent screen is a route of the
//! embedded web client, which is why granting is a JSON call authenticated by
//! the browser session rather than a server-rendered form.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use url::Url;

/// Grants are redeemed immediately by a waiting client, so the window is the
/// ten-minute maximum RFC 6749 allows rather than a comfort margin.
pub const AUTHORIZATION_CODE_TTL_MS: i64 = 10 * 60 * 1_000;

/// The parameters an authorization response is made of (RFC 6749 §4.1.2, and
/// `iss` from RFC 9207). A redirect target may carry a query of its own, but
/// none of these: the response would then hold the parameter twice, and which
/// one a client reads depends on its URL library.
const RESPONSE_PARAMETERS: [&str; 5] = ["code", "state", "error", "error_description", "iss"];

#[derive(Debug, PartialEq, Eq)]
pub enum GrantError {
    UnsupportedRedirect,
    UnsupportedChallenge,
    InvalidVerifier,
}

/// Accepts only what a native application can prove it controls.
///
/// Loopback redirects (RFC 8252 §7.3) are the supported desktop shape: the app
/// listens on an ephemeral port, so the port cannot be fixed in advance and is
/// deliberately not compared. A private-use scheme (`waveflow://…`) is accepted
/// too. Anything else — including `http://` to a non-loopback host, which would
/// let a code leak to another machine in clear text — is rejected.
///
/// So is a target whose query already names a parameter of the response
/// (`code`, `state`, `error`, `error_description`, `iss`), read decoded:
/// `%69ss` is `iss`.
pub fn validate_redirect_uri(redirect_uri: &str) -> Result<(), GrantError> {
    let url = Url::parse(redirect_uri).map_err(|_| GrantError::UnsupportedRedirect)?;
    if url.fragment().is_some() {
        return Err(GrantError::UnsupportedRedirect);
    }
    if url
        .query_pairs()
        .any(|(name, _)| RESPONSE_PARAMETERS.contains(&name.as_ref()))
    {
        return Err(GrantError::UnsupportedRedirect);
    }
    match url.scheme() {
        "http" => match url.host_str() {
            Some("127.0.0.1") | Some("[::1]") | Some("localhost") => Ok(()),
            _ => Err(GrantError::UnsupportedRedirect),
        },
        "https" => Ok(()),
        // A private-use scheme must be a reverse-domain name, never a bare word
        // that another application could plausibly claim.
        scheme if scheme.contains('.') => Ok(()),
        _ => Err(GrantError::UnsupportedRedirect),
    }
}

/// Only S256 is accepted: `plain` offers no protection when the challenge is
/// observable, which is exactly the threat PKCE exists to close.
pub fn validate_challenge(method: &str, challenge: &str) -> Result<(), GrantError> {
    if !method.eq_ignore_ascii_case("S256") {
        return Err(GrantError::UnsupportedChallenge);
    }
    // base64url of a 32-byte digest is always exactly 43 characters, so any
    // other length is not an S256 challenge whatever else it might be.
    if challenge.len() != 43 {
        return Err(GrantError::UnsupportedChallenge);
    }
    // Decoding also settles canonicality. 43 characters carry 258 bits, so the
    // last one has two spare bits that a real digest leaves zero; a value that
    // sets them is a different string that no verifier can ever reproduce,
    // since verification compares the encoded form. Rejecting it here fails the
    // request instead of issuing a grant whose exchange is doomed — and that
    // exchange would spend the code on its way to failing.
    match URL_SAFE_NO_PAD.decode(challenge) {
        Ok(digest) if digest.len() == 32 => Ok(()),
        _ => Err(GrantError::UnsupportedChallenge),
    }
}

/// The S256 challenge for a verifier: `base64url(sha256(verifier))`.
pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Recomputes the challenge from the verifier the client kept private.
pub fn verify_challenge(challenge: &str, verifier: &str) -> Result<(), GrantError> {
    if verifier.len() < 43 || verifier.len() > 128 {
        return Err(GrantError::InvalidVerifier);
    }
    let expected = challenge_for(verifier);
    // The challenge is public, but constant-time keeps the comparison uniform
    // with the rest of the credential handling in this codebase.
    if crate::auth::security::constant_time_bytes_eq(expected.as_bytes(), challenge.as_bytes()) {
        Ok(())
    } else {
        Err(GrantError::InvalidVerifier)
    }
}

/// Appends `code`, `state` and `iss` (RFC 9207) to the client's redirect
/// target. `issuer` is absent when the server could not verify the address the
/// caller is on, and the response then names none.
pub fn redirect_with_code(
    redirect_uri: &str,
    code: &str,
    state: Option<&str>,
    issuer: Option<&str>,
) -> String {
    match Url::parse(redirect_uri) {
        Ok(mut url) => {
            url.query_pairs_mut().append_pair("code", code);
            if let Some(state) = state {
                url.query_pairs_mut().append_pair("state", state);
            }
            if let Some(issuer) = issuer {
                url.query_pairs_mut().append_pair("iss", issuer);
            }
            url.to_string()
        }
        // validate_redirect_uri already rejected unparseable targets.
        Err(_) => redirect_uri.to_owned(),
    }
}

#[cfg(test)]
mod tests;
