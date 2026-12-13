//! What a library's owner or manager decides about its jobs (RFC-033 decision
//! 4): approve, refuse, cancel — and, for a release, which edition.

use super::edition::{chosen_release, pending_release};
use super::publication::delivery_of;
use super::requests::{live_job, optional_id};
use super::*;

/// The worker holding a job's attempt.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobWorker {
    pub id: Uuid,
    pub name: String,
}

/// A request on a job, as the review shows it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobRequest {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: Option<String>,
    pub release_mbid: Option<Uuid>,
    pub title: String,
    pub artist: String,
    pub note: String,
    pub created_at: i64,
    pub withdrawn_at: Option<i64>,
}

/// A job as its library's owner or manager reviews it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobSummary {
    pub id: Uuid,
    pub kind: String,
    pub library_id: Uuid,
    pub state: String,
    pub release_group_mbid: Option<Uuid>,
    pub release_mbid: Option<Uuid>,
    /// What the worker reads, frozen at approval; `null` before.
    #[schema(value_type = Option<Object>)]
    pub payload: Option<serde_json::Value>,
    pub attempts: i64,
    pub worker: Option<JobWorker>,
    pub phase: Option<String>,
    pub progress_bytes: Option<i64>,
    pub progress_total: Option<i64>,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    /// The requests standing on the job, the oldest first. Withdrawn ones are
    /// counted, not listed: the job's trail keeps their history.
    pub requests: Vec<JobRequest>,
    pub withdrawn_requests: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub queued_at: Option<i64>,
    pub decided_at: Option<i64>,
    pub finished_at: Option<i64>,
    /// For a job that ended `merged`, the job its requests moved to.
    pub merged_into: Option<Uuid>,
    /// Once a manifest was accepted: what it delivered of the edition.
    pub delivery: Option<JobDelivery>,
    /// Why a publication stopped, while the job stays `publishing`:
    /// `final_path_taken`, `file_missing`, `unreadable`, `file_changed`,
    /// `disk_error` or `server_error`.
    /// `null` while it runs or once it is done.
    pub publication_blocked: Option<String>,
    pub publication_blocked_at: Option<i64>,
}

/// A page of a library's jobs.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobPage {
    pub jobs: Vec<JobSummary>,
    /// Pass it back as `cursor` for the next page; `null` on the last.
    pub next_cursor: Option<String>,
}

/// One transition in a job's trail.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobEvent {
    pub occurred_at: i64,
    pub kind: String,
    /// The account that caused it; `null` for a worker or the server.
    pub actor_user_id: Option<Uuid>,
    pub worker_id: Option<Uuid>,
    pub attempt_id: Option<String>,
    #[schema(value_type = Object)]
    pub details: serde_json::Value,
}

/// A job with its trail.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobDetail {
    #[serde(flatten)]
    pub job: JobSummary,
    pub events: Vec<JobEvent>,
}

macro_rules! job_select {
    () => {
        "SELECT j.id, j.kind, j.library_id, j.state, j.release_group_mbid, j.release_mbid, \
                j.payload_json, j.attempts, j.worker_id, w.name AS worker_name, \
                j.progress_phase, j.progress_bytes, j.progress_total, j.error_code, \
                j.error_detail, j.created_at, j.updated_at, j.queued_at, j.decided_at, \
                j.finished_at, j.merged_into, j.publication_blocked, j.publication_blocked_at \
         FROM worker_job j LEFT JOIN worker w ON w.id = j.worker_id "
    };
}

impl DomainServices {
    /// A library's jobs, the newest first, a page at a time; `state` keeps
    /// one state only. Read in one transaction, so each job and its requests
    /// are seen as of the same moment.
    pub async fn library_jobs(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        state: Option<&str>,
        page: Page,
    ) -> Result<JobPage, ServiceError> {
        let mut tx = self.db.pool().begin().await?;
        require_steward(&mut tx, actor_id, library_id).await?;
        let (after_at, after_id) = page.after_bounds();
        let rows = sqlx::query(concat!(
            job_select!(),
            "WHERE j.library_id = ? AND (? IS NULL OR j.state = ?) \
               AND (? IS NULL OR j.created_at < ? OR (j.created_at = ? AND j.id > ?)) \
             ORDER BY j.created_at DESC, j.id LIMIT ?"
        ))
        .bind(library_id.to_string())
        .bind(state)
        .bind(state)
        .bind(after_at)
        .bind(after_at)
        .bind(after_at)
        .bind(after_id)
        .bind(page.limit + 1)
        .fetch_all(&mut *tx)
        .await?;
        let mut jobs = Vec::with_capacity(rows.len());
        for row in rows {
            jobs.push(summary_from_row(&mut tx, row).await?);
        }
        let next_cursor = page.next(&mut jobs, |job| (job.created_at, job.id));
        Ok(JobPage { jobs, next_cursor })
    }

    /// One job of a library, with its trail.
    pub async fn library_job(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobDetail, ServiceError> {
        // One transaction: the job, its requests and its trail as of one
        // moment, never a state from before a decision beside its event.
        let mut connection = self.db.pool().begin().await?;
        require_steward(&mut connection, actor_id, library_id).await?;
        let job = read_job(&mut connection, library_id, job_id).await?;
        let rows = sqlx::query(
            "SELECT occurred_at, kind, actor_user_id, worker_id, attempt_id, details_json \
             FROM worker_job_event WHERE job_id = ? ORDER BY id",
        )
        .bind(job_id.to_string())
        .fetch_all(&mut *connection)
        .await?;
        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            events.push(JobEvent {
                occurred_at: row.try_get("occurred_at")?,
                kind: row.try_get("kind")?,
                actor_user_id: optional_id(row.try_get("actor_user_id")?)?,
                worker_id: optional_id(row.try_get("worker_id")?)?,
                attempt_id: row.try_get("attempt_id")?,
                details: serde_json::from_str(&row.try_get::<String, _>("details_json")?)
                    .unwrap_or_default(),
            });
        }
        Ok(JobDetail { job, events })
    }

    /// Approves a pending job, which queues it. A release job is approved
    /// with its edition, named by its MusicBrainz identifier, or the edition
    /// the member asked for when the approval names none. The server reads
    /// that release from MusicBrainz, refuses it unless it belongs to the
    /// release group the request named, and freezes its tracklist into the
    /// job: the worker fetches that one and no other.
    ///
    /// Two live jobs never fetch one edition: approving with an edition that
    /// another live job already names is a conflict.
    pub async fn approve_job(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
        release_mbid: Option<Uuid>,
    ) -> Result<JobSummary, JobError> {
        // What to ask MusicBrainz, decided before the gate: the network is not
        // waited on while every writer of the process waits behind it. All of
        // it is read again under the gate before anything is written.
        let (release_mbid, group) = {
            let mut connection = self.db.pool().acquire().await?;
            let (_, asked, group) =
                pending_release(&mut connection, actor_id, library_id, job_id).await?;
            (
                chosen_release(asked, release_mbid)?,
                group.ok_or(ServiceError::Invalid)?,
            )
        };
        let edition = self.edition_from_musicbrainz(release_mbid, group).await?;
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let (kind, asked, group_now) =
            pending_release(&mut tx, actor_id, library_id, job_id).await?;
        // Read again: what was checked against MusicBrainz is what is frozen.
        chosen_release(asked, Some(release_mbid))?;
        if group_now != Some(group) {
            return Err(ServiceError::Conflict.into());
        }
        // A job that named no edition, approved with one another live job
        // already fetches: one acquisition serves both, so its requests join
        // that job rather than the approval failing on the edition taken.
        if asked.is_none() {
            let subject = format!("release:{}", edition.release_mbid);
            if let Some(into) = live_job(&mut tx, &kind, library_id, &subject).await? {
                let job = merge_job(
                    &mut tx,
                    actor_id,
                    library_id,
                    job_id,
                    into,
                    Some(group),
                    &edition,
                    now,
                )
                .await?;
                tx.commit().await?;
                self.wake_claims();
                return Ok(job);
            }
        }
        let payload = serde_json::json!({
            "release_group_mbid": group,
            "release": edition,
        });
        let updated = sqlx::query(
            "UPDATE worker_job SET state = 'queued', subject = ?, release_mbid = ?, \
               payload_json = ?, decided_by = ?, decided_at = ?, queued_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ? AND state = 'pending'",
        )
        .bind(format!("release:{}", edition.release_mbid))
        .bind(edition.release_mbid.to_string())
        .bind(payload.to_string())
        .bind(actor_id.to_string())
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await;
        match updated {
            Ok(_) => {}
            // Another live job already fetches this edition.
            Err(sqlx::Error::Database(ref db)) if db.is_unique_violation() => {
                return Err(ServiceError::Conflict.into());
            }
            Err(error) => return Err(error.into()),
        }
        job_event(
            &mut tx,
            job_id,
            "approved",
            JobActor::account(actor_id),
            serde_json::json!({ "release_mbid": edition.release_mbid }),
            now,
        )
        .await?;
        audit(
            &mut tx,
            actor_id,
            "worker_job.approved",
            job_id,
            serde_json::json!({ "library_id": library_id }),
            now,
        )
        .await?;
        let job = read_job(&mut tx, library_id, job_id).await?;
        tx.commit().await?;
        self.wake_claims();
        Ok(job)
    }

    /// Refuses a job that no worker holds yet.
    pub async fn refuse_job(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        self.stop_job(
            actor_id,
            library_id,
            job_id,
            "refused",
            &["pending", "queued"],
        )
        .await
    }

    /// Cancels a job, even one a worker holds: its next heartbeat answers that
    /// the job was stopped. A job publishing its files is past that point.
    pub async fn cancel_job(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        self.stop_job(
            actor_id,
            library_id,
            job_id,
            "cancelled",
            &["pending", "queued", "claimed", "delivering"],
        )
        .await
    }

    async fn stop_job(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
        outcome: &str,
        from: &[&str],
    ) -> Result<JobSummary, ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        require_steward(&mut tx, actor_id, library_id).await?;
        let state: String =
            sqlx::query_scalar("SELECT state FROM worker_job WHERE id = ? AND library_id = ?")
                .bind(job_id.to_string())
                .bind(library_id.to_string())
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(ServiceError::NotFound)?;
        if !from.contains(&state.as_str()) {
            return Err(ServiceError::Conflict);
        }
        // The attempt's identifier and worker stay on the row, so the worker
        // that held it hears that the job was stopped rather than that its
        // attempt is unknown.
        sqlx::query(
            "UPDATE worker_job SET state = ?, lease_expires_at = NULL, decided_by = ?, \
               decided_at = ?, finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ?",
        )
        .bind(outcome)
        .bind(actor_id.to_string())
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            outcome,
            JobActor::account(actor_id),
            serde_json::json!({ "from": state }),
            now,
        )
        .await?;
        audit(
            &mut tx,
            actor_id,
            &format!("worker_job.{outcome}"),
            job_id,
            serde_json::json!({ "library_id": library_id }),
            now,
        )
        .await?;
        let job = read_job(&mut tx, library_id, job_id).await?;
        tx.commit().await?;
        // A job stopped while a worker held it: what the attempt staged goes.
        self.spawn_delivery_cleanup();
        Ok(job)
    }
}

pub(super) async fn read_job(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    job_id: Uuid,
) -> Result<JobSummary, ServiceError> {
    let row = sqlx::query(concat!(
        job_select!(),
        "WHERE j.id = ? AND j.library_id = ?"
    ))
    .bind(job_id.to_string())
    .bind(library_id.to_string())
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    summary_from_row(connection, row).await
}

/// Ends a pending job that named no edition by moving its standing requests
/// to `into`, the live job that already fetches the edition it was approved
/// with, and returns that job.
///
/// Both are in the same library and of the same kind and edition, since
/// `into` was found by its subject there; their release groups must agree
/// too. `into` keeps its state, attempts and lease, and is only approved
/// with this edition if it was still pending itself. A member who already
/// stands on `into` keeps that request, and the one on this job is withdrawn
/// rather than moved, so nobody stands twice on one job. Requests keep their
/// identifiers, authors and dates; the job's trail says where they went.
#[allow(clippy::too_many_arguments)]
async fn merge_job(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    actor_id: Uuid,
    library_id: Uuid,
    from: Uuid,
    into: Uuid,
    group: Option<Uuid>,
    edition: &ReleaseEdition,
    now: i64,
) -> Result<JobSummary, ServiceError> {
    let target = sqlx::query("SELECT state, release_group_mbid FROM worker_job WHERE id = ?")
        .bind(into.to_string())
        .fetch_one(&mut **tx)
        .await?;
    let target_group = optional_id(target.try_get("release_group_mbid")?)?;
    if target_group != group {
        // The same edition under two groups: one of the two requests named
        // the wrong one, and the server cannot yet tell which.
        return Err(ServiceError::Conflict);
    }
    if target.try_get::<String, _>("state")? == "pending" {
        let payload = serde_json::json!({
            "release_group_mbid": target_group,
            "release": edition,
        });
        sqlx::query(
            "UPDATE worker_job SET state = 'queued', payload_json = ?, decided_by = ?, \
               decided_at = ?, queued_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ? AND state = 'pending'",
        )
        .bind(payload.to_string())
        .bind(actor_id.to_string())
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(into.to_string())
        .execute(&mut **tx)
        .await?;
        job_event(
            tx,
            into,
            "approved",
            JobActor::account(actor_id),
            serde_json::json!({ "release_mbid": edition.release_mbid }),
            now,
        )
        .await?;
        audit(
            tx,
            actor_id,
            "worker_job.approved",
            into,
            serde_json::json!({ "library_id": library_id }),
            now,
        )
        .await?;
    }
    let moved = sqlx::query(
        "UPDATE worker_request SET job_id = ? \
         WHERE job_id = ? AND withdrawn_at IS NULL \
           AND user_id NOT IN (SELECT user_id FROM worker_request \
                               WHERE job_id = ? AND withdrawn_at IS NULL)",
    )
    .bind(into.to_string())
    .bind(from.to_string())
    .bind(into.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    let already_there = sqlx::query(
        "UPDATE worker_request SET withdrawn_at = ? WHERE job_id = ? AND withdrawn_at IS NULL",
    )
    .bind(now)
    .bind(from.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    sqlx::query(
        "UPDATE worker_job SET state = 'merged', merged_into = ?, decided_by = ?, \
           decided_at = ?, finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
         WHERE id = ? AND state = 'pending'",
    )
    .bind(into.to_string())
    .bind(actor_id.to_string())
    .bind(now)
    .bind(now)
    .bind(now)
    .bind(from.to_string())
    .execute(&mut **tx)
    .await?;
    job_event(
        tx,
        from,
        "merged",
        JobActor::account(actor_id),
        serde_json::json!({ "into": into, "moved": moved, "already_there": already_there }),
        now,
    )
    .await?;
    job_event(
        tx,
        into,
        "requests_merged",
        JobActor::account(actor_id),
        serde_json::json!({ "from": from, "moved": moved }),
        now,
    )
    .await?;
    audit(
        tx,
        actor_id,
        "worker_job.merged",
        from,
        serde_json::json!({ "library_id": library_id, "into": into }),
        now,
    )
    .await?;
    read_job(tx, library_id, into).await
}

async fn summary_from_row(
    connection: &mut SqliteConnection,
    row: sqlx::sqlite::SqliteRow,
) -> Result<JobSummary, ServiceError> {
    let id = parse_id(&row.try_get::<String, _>("id")?)?;
    let requests = sqlx::query(
        "SELECT r.id, r.user_id, a.username, r.release_mbid, r.title, r.artist, r.note, \
                r.created_at, r.withdrawn_at \
         FROM worker_request r LEFT JOIN account a ON a.id = r.user_id \
         WHERE r.job_id = ? AND r.withdrawn_at IS NULL ORDER BY r.created_at, r.id",
    )
    .bind(id.to_string())
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|request| {
        Ok(JobRequest {
            id: parse_id(&request.try_get::<String, _>("id")?)?,
            user_id: parse_id(&request.try_get::<String, _>("user_id")?)?,
            username: request.try_get("username")?,
            release_mbid: optional_id(request.try_get("release_mbid")?)?,
            title: request.try_get("title")?,
            artist: request.try_get("artist")?,
            note: request.try_get("note")?,
            created_at: request.try_get("created_at")?,
            withdrawn_at: request.try_get("withdrawn_at")?,
        })
    })
    .collect::<Result<Vec<_>, ServiceError>>()?;
    let withdrawn_requests: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM worker_request WHERE job_id = ? AND withdrawn_at IS NOT NULL",
    )
    .bind(id.to_string())
    .fetch_one(&mut *connection)
    .await?;
    let delivery = delivery_of(&mut *connection, id).await?;
    let worker = match optional_id(row.try_get("worker_id")?)? {
        Some(worker_id) => Some(JobWorker {
            id: worker_id,
            name: row
                .try_get::<Option<String>, _>("worker_name")?
                .unwrap_or_default(),
        }),
        None => None,
    };
    Ok(JobSummary {
        id,
        kind: row.try_get("kind")?,
        library_id: parse_id(&row.try_get::<String, _>("library_id")?)?,
        state: row.try_get("state")?,
        release_group_mbid: optional_id(row.try_get("release_group_mbid")?)?,
        release_mbid: optional_id(row.try_get("release_mbid")?)?,
        payload: row
            .try_get::<Option<String>, _>("payload_json")?
            .and_then(|json| serde_json::from_str(&json).ok()),
        attempts: row.try_get("attempts")?,
        worker,
        phase: row.try_get("progress_phase")?,
        progress_bytes: row.try_get("progress_bytes")?,
        progress_total: row.try_get("progress_total")?,
        error_code: row.try_get("error_code")?,
        error_detail: row.try_get("error_detail")?,
        requests,
        withdrawn_requests,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        queued_at: row.try_get("queued_at")?,
        decided_at: row.try_get("decided_at")?,
        finished_at: row.try_get("finished_at")?,
        merged_into: optional_id(row.try_get("merged_into")?)?,
        delivery,
        publication_blocked: row.try_get("publication_blocked")?,
        publication_blocked_at: row.try_get("publication_blocked_at")?,
    })
}
