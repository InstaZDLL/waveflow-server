//! Signing out of the provider too (RFC-031 decision 13): the ID token kept,
//! sealed, beside a web session the provider opened, and the sign-out that
//! hands it back as the `id_token_hint` of the provider's sign-out address.

use crate::auth::security::{self, SecretBox};
use crate::storage::database::{Database, SessionOrigin, SignOut};

use super::{OidcService, RawIdToken};

/// Seals `id_token` under the instance key and keeps it beside the session
/// `refresh_token` belongs to. A failure is logged and swallowed: the person
/// is signed in either way, and only the hint of a later sign-out is lost.
pub async fn keep_id_token(
    db: &Database,
    secret_box: &SecretBox,
    refresh_token: &str,
    id_token: &RawIdToken,
    now_ms: i64,
) {
    let sealed = match secret_box.encrypt(id_token.as_str().as_bytes()) {
        Ok(sealed) => sealed,
        Err(error) => {
            tracing::warn!(%error, "could not seal the ID token of an OIDC session");
            return;
        }
    };
    let hash = security::token_hash(refresh_token);
    if let Err(error) = db
        .store_session_id_token(&hash, &sealed.nonce, &sealed.ciphertext, now_ms)
        .await
    {
        tracing::warn!(%error, "could not keep the ID token of an OIDC session");
    }
}

/// What the web sign-out did.
#[derive(Debug, PartialEq, Eq)]
pub enum SignedOut {
    /// The session is ended here, or there was none and nobody said whose it
    /// should have been. With an address when the provider's own sign-out is
    /// to follow.
    Done(Option<String>),
    /// The sign-out named an account, and the session behind the cookie is
    /// not that account's live one: another account's, or none any more.
    /// Nothing was ended, and the caller keeps the browser's cookies.
    NotThatSession,
}

/// Ends the web session `refresh_token` belongs to and, when the provider
/// opened it and `oidc` signs out of the provider, returns where to send the
/// browser for that. The local sign-out never waits on the provider: a token
/// that does not open, or a provider that cannot be reached, still ends the
/// session here and answers no address.
///
/// `expected` is the account the page means to sign out. With it the answer
/// is exact: the session ended was that account's, or nothing was ended.
/// A page that names nobody is answered as it always was, done whether a
/// session was found or not.
pub async fn sign_out(
    db: &Database,
    secret_box: &SecretBox,
    oidc: Option<&OidcService>,
    refresh_token: &str,
    expected: Option<uuid::Uuid>,
    now_ms: i64,
) -> Result<SignedOut, sqlx::Error> {
    let hash = security::token_hash(refresh_token);
    let ended = match db
        .end_session_by_refresh_hash(&hash, expected, now_ms)
        .await?
    {
        SignOut::Ended(ended) => ended,
        SignOut::NoSession if expected.is_none() => return Ok(SignedOut::Done(None)),
        SignOut::NoSession | SignOut::AnotherAccount => return Ok(SignedOut::NotThatSession),
    };
    let Some(oidc) = oidc.filter(|oidc| oidc.settings().end_session) else {
        return Ok(SignedOut::Done(None));
    };
    if ended.origin != SessionOrigin::Oidc {
        return Ok(SignedOut::Done(None));
    }
    let hint = ended.id_token.and_then(|(nonce, ciphertext)| {
        secret_box
            .decrypt(&nonce, &ciphertext)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .or_else(|| {
                tracing::warn!(
                    "the ID token kept for a session does not open; signing out of the provider without it"
                );
                None
            })
    });
    Ok(SignedOut::Done(
        oidc.end_session_address(hint.as_deref()).await,
    ))
}

/// How often the kept ID tokens of expired sessions are swept away.
const SWEEP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Sweeps, every hour, the ID tokens of sessions that expired without a
/// sign-out: a server that runs for months does not keep them until its next
/// boot (which sweeps too). Revoked sessions lose theirs by trigger at once.
pub fn spawn_id_token_sweep(db: Database) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(SWEEP_INTERVAL);
        // The first tick is immediate, and the boot has just swept.
        ticker.tick().await;
        loop {
            ticker.tick().await;
            match db
                .sweep_session_id_tokens(crate::auth::authentication::now_ms())
                .await
            {
                Ok(0) => {}
                Ok(swept) => tracing::info!(swept, "deleted the ID tokens of expired sessions"),
                Err(error) => {
                    tracing::warn!(%error, "could not sweep the ID tokens of expired sessions")
                }
            }
        }
    });
}
