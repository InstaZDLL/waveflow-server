//! Clearing the files of attempts that ended (RFC-033 decision 6).
//!
//! A session is over the moment its attempt is no longer the job's or the job
//! has left the states an attempt runs in: no call acts on it from then, since
//! each checks the attempt first. What is left is its file, which this deletes
//! — the file first and the row after, so a file that will not go keeps the
//! row that remembers it, and the next pass tries again.
//!
//! It runs at every tick of the job sweep, and at once after anything that
//! ends an attempt: a report, a cancellation, a refusal the check settled, a
//! grant changed, a worker disabled, deleted or given a new token.

use super::*;

/// How many sessions one pass clears, so a pass never holds a long list.
const PASS: i64 = 200;

impl DomainServices {
    /// Clears what ended attempts left, in the background.
    pub(in crate::services) fn spawn_delivery_cleanup(&self) {
        let services = self.clone();
        tokio::spawn(async move {
            if let Err(error) = services.sweep_deliveries().await {
                tracing::warn!(%error, "could not clear the files of ended attempts");
            }
        });
    }

    /// Deletes the files of every session whose attempt is over, and then
    /// their rows. Returns how many sessions it closed. Public so a test can
    /// clear at a time of its choosing.
    pub async fn sweep_deliveries(&self) -> Result<usize, ServiceError> {
        let mut closed = 0;
        loop {
            let rows = sqlx::query(
                "SELECT s.id, s.extension, l.root_path \
                 FROM worker_upload_session s \
                 JOIN worker_job j ON j.id = s.job_id \
                 JOIN library l ON l.id = j.library_id \
                 WHERE j.attempt_id IS NOT s.attempt_id \
                    OR j.state NOT IN ('claimed', 'delivering') \
                 ORDER BY s.created_at LIMIT ?",
            )
            .bind(PASS)
            .fetch_all(self.db.pool())
            .await?;
            let found = rows.len();
            let mut stuck = 0;
            for row in rows {
                let session_id = parse_id(&row.try_get::<String, _>("id")?)?;
                let extension: String = row.try_get("extension")?;
                let root = std::path::PathBuf::from(row.try_get::<String, _>("root_path")?);
                // Taken as a fragment or a commit takes it: one of them
                // writing now finishes first, and its file is then deleted
                // here rather than left behind.
                let lock = self.session_lock(session_id);
                let _held = lock.lock().await;
                let path = root.join(delivery_relative(session_id, &extension));
                self.drop_delivery(session_id, &path).await;
                drop(_held);
                self.upload_locks.remove(&session_id);
                let gone: Option<i64> =
                    sqlx::query_scalar("SELECT 1 FROM worker_upload_session WHERE id = ?")
                        .bind(session_id.to_string())
                        .fetch_optional(self.db.pool())
                        .await?;
                if gone.is_none() {
                    closed += 1;
                } else {
                    stuck += 1;
                }
            }
            // A full pass with every file stuck would find the same rows
            // again: leave them for the next tick.
            if found < PASS as usize || stuck == found {
                return Ok(closed);
            }
        }
    }
}
