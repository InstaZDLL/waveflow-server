//! A library that approves its jobs on its own (RFC-033 decision 4): under
//! the `auto` policy, a job that names its edition moves to `queued` as soon
//! as the server has read that edition from MusicBrainz and frozen its
//! tracklist, exactly as an approval would. A job that names only a release
//! group waits for an owner or a manager to choose the edition, as under
//! `manual`.
//!
//! It runs in the background: after a request in such a library, after a
//! policy turned to `auto`, and at every tick of the job sweep, which is what
//! catches up on a MusicBrainz that could not be reached. An edition
//! MusicBrainz does not know, or files under another release group, can never
//! be fetched for this job: the server refuses it and says why.

use super::grants::policy_of;
use super::*;

/// How many waiting jobs one pass looks at, so a pass stays short; the next
/// tick takes the rest.
const PASS: i64 = 50;

/// How many editions in a row MusicBrainz may leave unanswered before a pass
/// takes it for the service being out of reach rather than for those
/// editions.
const UNANSWERED_MAX: usize = 3;

impl DomainServices {
    /// Approves, in the background, the jobs waiting in libraries that approve
    /// on their own. A pass already running is left to finish, and the next
    /// tick of the sweep takes what it missed.
    pub(in crate::services) fn spawn_automatic_approvals(&self) {
        let Ok(running) = self.automatic_approvals.clone().try_lock_owned() else {
            return;
        };
        let services = self.clone();
        tokio::spawn(async move {
            if let Err(error) = services.approve_waiting().await {
                tracing::warn!(%error, "could not approve the jobs of libraries that approve on their own");
            }
            drop(running);
        });
    }

    /// One pass over the jobs waiting under `auto`, after the pass in progress
    /// if there is one. Returns how many it queued. Public so a test can run
    /// it at a time of its choosing.
    pub async fn approve_automatically(&self) -> Result<usize, ServiceError> {
        let _running = self.automatic_approvals.clone().lock_owned().await;
        self.approve_waiting().await
    }

    async fn approve_waiting(&self) -> Result<usize, ServiceError> {
        let waiting = sqlx::query(
            "SELECT j.id, j.release_mbid, j.release_group_mbid FROM worker_job j \
             JOIN library_job_policy p ON p.library_id = j.library_id AND p.kind = j.kind \
             WHERE j.state = 'pending' AND p.policy = 'auto' \
               AND j.release_mbid IS NOT NULL AND j.release_group_mbid IS NOT NULL \
             ORDER BY j.created_at, j.id LIMIT ?",
        )
        .bind(PASS)
        .fetch_all(self.db.pool())
        .await?;
        let mut queued = 0;
        // An answer the server cannot act on is about that edition; several
        // in a row, about MusicBrainz, and the next tick tries again.
        let mut unanswered = 0;
        for row in waiting {
            let job_id = parse_id(&row.try_get::<String, _>("id")?)?;
            let release = parse_id(&row.try_get::<String, _>("release_mbid")?)?;
            let group = parse_id(&row.try_get::<String, _>("release_group_mbid")?)?;
            // Read before the gate, as an approval reads it.
            let decision = match self.edition_from_musicbrainz(release, group).await {
                Ok(edition) => Ok(edition),
                Err(JobError::EditionNotInGroup) => Err("edition_not_in_group"),
                Err(JobError::Service(ServiceError::Invalid)) => Err("edition_unknown"),
                Err(JobError::CatalogueUnavailable) => {
                    unanswered += 1;
                    if unanswered == UNANSWERED_MAX {
                        break;
                    }
                    continue;
                }
                Err(JobError::Service(error)) => return Err(error),
                Err(_) => break,
            };
            unanswered = 0;
            if self
                .decide_automatically(job_id, release, group, decision)
                .await?
            {
                // At once: a claim waiting now takes it, whatever the rest
                // of the pass meets.
                self.wake_claims();
                queued += 1;
            }
        }
        Ok(queued)
    }

    /// Queues the job with its edition frozen, or refuses it with the reason
    /// MusicBrainz gave, once the job is still waiting, still names that
    /// edition and its library still approves on its own. Whether it queued.
    async fn decide_automatically(
        &self,
        job_id: Uuid,
        release: Uuid,
        group: Uuid,
        decision: Result<ReleaseEdition, &'static str>,
    ) -> Result<bool, ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let Some(row) = sqlx::query(
            "SELECT kind, library_id FROM worker_job \
             WHERE id = ? AND state = 'pending' AND release_mbid = ? AND release_group_mbid = ?",
        )
        .bind(job_id.to_string())
        .bind(release.to_string())
        .bind(group.to_string())
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(false);
        };
        let kind: String = row.try_get("kind")?;
        let library_id = parse_id(&row.try_get::<String, _>("library_id")?)?;
        if policy_of(&mut tx, library_id, &kind).await? != "auto" {
            return Ok(false);
        }
        let queued = match decision {
            Ok(edition) => {
                let payload = serde_json::json!({
                    "release_group_mbid": group,
                    "release": edition,
                });
                sqlx::query(
                    "UPDATE worker_job SET state = 'queued', payload_json = ?, decided_at = ?, \
                       queued_at = ?, updated_at = ? \
                     WHERE id = ? AND state = 'pending'",
                )
                .bind(payload.to_string())
                .bind(now)
                .bind(now)
                .bind(now)
                .bind(job_id.to_string())
                .execute(&mut *tx)
                .await?;
                job_event(
                    &mut tx,
                    job_id,
                    "approved",
                    JobActor::default(),
                    serde_json::json!({ "release_mbid": release, "policy": "auto" }),
                    now,
                )
                .await?;
                true
            }
            Err(reason) => {
                sqlx::query(
                    "UPDATE worker_job SET state = 'refused', error_code = ?, decided_at = ?, \
                       finished_at = ?, updated_at = ? \
                     WHERE id = ? AND state = 'pending'",
                )
                .bind(reason)
                .bind(now)
                .bind(now)
                .bind(now)
                .bind(job_id.to_string())
                .execute(&mut *tx)
                .await?;
                job_event(
                    &mut tx,
                    job_id,
                    "refused",
                    JobActor::default(),
                    serde_json::json!({ "reason": reason, "policy": "auto" }),
                    now,
                )
                .await?;
                false
            }
        };
        tx.commit().await?;
        Ok(queued)
    }
}
