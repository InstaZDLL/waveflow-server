//! Signing out of the provider too (RFC-031 decision 13): the ID token kept,
//! sealed, beside a web session the provider opened, and the sign-out that
//! hands it back as the `id_token_hint` of the provider's sign-out address.

use crate::auth::security::{self, SecretBox};
use crate::storage::database::{Database, SessionOrigin};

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

/// Ends the web session `refresh_token` belongs to and, when the provider
/// opened it and `oidc` signs out of the provider, returns where to send the
/// browser for that. The local sign-out never waits on the provider: a token
/// that does not open, or a provider that cannot be reached, still ends the
/// session here and answers no address.
pub async fn sign_out(
    db: &Database,
    secret_box: &SecretBox,
    oidc: Option<&OidcService>,
    refresh_token: &str,
    now_ms: i64,
) -> Result<Option<String>, sqlx::Error> {
    let hash = security::token_hash(refresh_token);
    let Some(ended) = db.end_session_by_refresh_hash(&hash, now_ms).await? else {
        return Ok(None);
    };
    let Some(oidc) = oidc.filter(|oidc| oidc.settings().end_session) else {
        return Ok(None);
    };
    if ended.origin != SessionOrigin::Oidc {
        return Ok(None);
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
    Ok(oidc.end_session_address(hint.as_deref()).await)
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
