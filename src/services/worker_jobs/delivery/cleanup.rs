//! Clearing the files of attempts that ended (RFC-033 decision 6).
//!
//! A session is over the moment it is closed, its attempt is no longer the
//! job's, the job has left the states an attempt runs in, or the library no
//! longer grants the worker `library:deliver`: no call acts on it from then,
//! since each checks all four first. A job `publishing` keeps the sessions
//! its manifest lists, whatever the grant says, until the publication is done
//! with them; the others go. What is left is its file, which this deletes — the
//! file first and the row after, so a file that will not go keeps the row
//! that remembers it, and the next pass tries again.
//!
//! It runs in the background, one pass at a time: at every tick of the job
//! sweep, and at once after anything that ends an attempt or narrows a grant
//! — a report, a cancellation, a refusal the check settled, a grant changed, a
//! worker disabled, deleted or given a new token.

use super::*;
use std::sync::atomic::Ordering;

/// How many sessions one query reads, so a pass never holds a long list.
const PASS: i64 = 200;

/// The background cleanup's state: one pass at a time, and a request that
/// arrives during a pass makes it run once more rather than start a second.
#[derive(Default)]
pub(in crate::services) struct DeliveryCleanup {
    running: Arc<tokio::sync::Mutex<()>>,
    wanted: std::sync::atomic::AtomicBool,
}

impl DomainServices {
    /// Clears what ended attempts left, in the background. Never waits: a
    /// pass already running takes this request on.
    pub(in crate::services) fn spawn_delivery_cleanup(&self) {
        let runs = self.delivery_cleanup.clone();
        runs.wanted.store(true, Ordering::Release);
        let Ok(running) = runs.running.clone().try_lock_owned() else {
            return;
        };
        let services = self.clone();
        tokio::spawn(async move {
            let mut running = running;
            loop {
                while runs.wanted.swap(false, Ordering::AcqRel) {
                    if let Err(error) = services.sweep_deliveries().await {
                        tracing::warn!(%error, "could not clear the files of ended attempts");
                    }
                }
                drop(running);
                // A request made while this pass ended found it running and
                // left it to this task: take it, unless another task did.
                if !runs.wanted.load(Ordering::Acquire) {
                    return;
                }
                match runs.running.clone().try_lock_owned() {
                    Ok(again) => running = again,
                    Err(_) => return,
                }
            }
        });
    }

    /// Deletes the file of a session the library's deletion took with it,
    /// under the session's lock so a fragment being written finishes first.
    /// Best effort: the rows that named it are gone.
    pub(in crate::services) async fn forget_delivery(
        &self,
        root: &std::path::Path,
        session_id: Uuid,
        extension: &str,
    ) {
        let lock = self.session_lock(session_id);
        let held = lock.lock().await;
        match tokio::fs::remove_file(root.join(delivery_relative(session_id, extension))).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!(%error, session = %session_id, "a deleted library left a worker's file behind");
            }
            _ => {}
        }
        drop(held);
        self.upload_locks.remove(&session_id);
    }

    /// Deletes the files of every session whose attempt is over, and then
    /// their rows. Returns how many sessions it closed. Public so a test can
    /// clear at a time of its choosing.
    pub async fn sweep_deliveries(&self) -> Result<usize, ServiceError> {
        let mut closed = 0;
        // Read past each row whatever became of it, so files that will not
        // go are left for the next pass instead of hiding the ones after them.
        let mut after: (i64, String) = (i64::MIN, String::new());
        loop {
            let rows = sqlx::query(
                "SELECT s.id, s.extension, s.created_at, l.root_path \
                 FROM worker_upload_session s \
                 JOIN worker_job j ON j.id = s.job_id \
                 JOIN library l ON l.id = j.library_id \
                 WHERE (s.closed_at IS NOT NULL \
                    OR j.attempt_id IS NOT s.attempt_id \
                    OR j.state NOT IN ('claimed', 'delivering', 'publishing') \
                    OR (j.state = 'publishing' \
                        AND NOT EXISTS (SELECT 1 FROM worker_publication_file f \
                                        WHERE f.job_id = s.job_id AND f.session_id = s.id)) \
                    OR (j.state IN ('claimed', 'delivering') \
                        AND NOT EXISTS (SELECT 1 FROM library_worker_grant g, \
                                          json_each(g.capabilities_json) c \
                                        WHERE g.library_id = j.library_id \
                                          AND g.worker_id = s.worker_id \
                                          AND c.value = 'library:deliver'))) \
                   AND (s.created_at > ?1 OR (s.created_at = ?1 AND s.id > ?2)) \
                 ORDER BY s.created_at, s.id LIMIT ?3",
            )
            .bind(after.0)
            .bind(&after.1)
            .bind(PASS)
            .fetch_all(self.db.pool())
            .await?;
            let found = rows.len();
            for row in rows {
                after = (row.try_get("created_at")?, row.try_get("id")?);
                let session_id = parse_id(&after.1)?;
                let extension: String = row.try_get("extension")?;
                let root = std::path::PathBuf::from(row.try_get::<String, _>("root_path")?);
                // Taken as a fragment or a commit takes it: one of them
                // writing now finishes first, and its file is then deleted
                // here rather than left behind.
                let lock = self.session_lock(session_id);
                let _held = lock.lock().await;
                let path = root.join(delivery_relative(session_id, &extension));
                let dropped = self.drop_delivery(session_id, &path).await;
                drop(_held);
                if dropped {
                    self.upload_locks.remove(&session_id);
                    closed += 1;
                }
            }
            if found < PASS as usize {
                return Ok(closed);
            }
        }
    }
}
