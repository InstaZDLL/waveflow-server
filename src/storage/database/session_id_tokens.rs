//! The ID token kept beside a web session the provider opened, for signing out
//! of the provider too (RFC-031 decision 13). Stored encrypted, by the caller;
//! this module only moves the sealed bytes.

use sqlx::Row;

use super::{Database, SessionOrigin};

/// A web session a sign-out has just ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedSession {
    /// How the session began: only one the provider opened is signed out of
    /// the provider.
    pub origin: SessionOrigin,
    /// The sealed ID token kept for it, as `(nonce, ciphertext)`, when one was.
    pub id_token: Option<(Vec<u8>, Vec<u8>)>,
}

impl Database {
    /// Keeps a sealed ID token beside the live session `refresh_hash` names.
    /// Returns whether one was written: a session revoked or gone meanwhile
    /// keeps nothing.
    pub async fn store_session_id_token(
        &self,
        refresh_hash: &[u8],
        nonce: &[u8],
        ciphertext: &[u8],
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query(
            "INSERT INTO session_id_token (session_id, nonce, ciphertext, created_at) \
             SELECT id, ?, ?, ? FROM session \
             WHERE refresh_token_hash = ? AND revoked_at IS NULL AND origin = 'oidc' \
             ON CONFLICT (session_id) DO UPDATE SET \
               nonce = excluded.nonce, ciphertext = excluded.ciphertext, \
               created_at = excluded.created_at",
        )
        .bind(nonce)
        .bind(ciphertext)
        .bind(now_ms)
        .bind(refresh_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    /// Ends the live session `refresh_hash` names, as a sign-out does, and
    /// returns how it began with the ID token kept for it. Read and revoked in
    /// one transaction: the revocation's trigger deletes the token, so it is
    /// handed over exactly once. `None` when no live session matches.
    pub async fn end_session_by_refresh_hash(
        &self,
        refresh_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<EndedSession>, sqlx::Error> {
        let writer = self.writer_guard().await;
        let mut tx = self.begin_write(&writer).await?;
        let Some(row) = sqlx::query(
            "SELECT s.id, s.origin, t.nonce, t.ciphertext FROM session s \
             LEFT JOIN session_id_token t ON t.session_id = s.id \
             WHERE s.refresh_token_hash = ? AND s.revoked_at IS NULL",
        )
        .bind(refresh_hash)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(None);
        };
        let session_id: String = row.try_get("id")?;
        let origin = SessionOrigin::parse(&row.try_get::<String, _>("origin")?)?;
        let nonce: Option<Vec<u8>> = row.try_get("nonce")?;
        let ciphertext: Option<Vec<u8>> = row.try_get("ciphertext")?;
        sqlx::query("UPDATE session SET revoked_at = ? WHERE id = ? AND revoked_at IS NULL")
            .bind(now_ms)
            .bind(&session_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Some(EndedSession {
            origin,
            id_token: nonce.zip(ciphertext),
        }))
    }

    /// Deletes the ID tokens of sessions past their refresh expiry, which no
    /// sign-out will ever ask for. Revoked sessions lose theirs by trigger.
    pub async fn sweep_session_id_tokens(&self, now_ms: i64) -> Result<u64, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query(
            "DELETE FROM session_id_token WHERE session_id IN \
             (SELECT id FROM session WHERE refresh_expires_at <= ? OR revoked_at IS NOT NULL)",
        )
        .bind(now_ms)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    /// How many ID tokens are kept, for the tests and the instance-key change.
    pub async fn session_id_token_count(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("SELECT COUNT(*) FROM session_id_token")
            .fetch_one(&self.pool)
            .await
    }
}
