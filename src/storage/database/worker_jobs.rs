//! What ends a job's attempt without a report (RFC-033 decision 5), shared by
//! the registry, which releases a worker's claims when it is disabled, given a
//! new token or deleted, and by the job services, which release them when a
//! lease runs out or a grant is withdrawn.
//!
//! Free functions over a transaction, so each caller ends the attempt in the
//! same transaction as the change that ends it: a worker disabled and its
//! claims still held is a state no reader can see.

use sqlx::Row;
use uuid::Uuid;

/// The states a job is alive in: one of them per kind, library and subject.
pub const LIVE_JOB_STATES: &[&str] = &["pending", "queued", "claimed", "delivering", "publishing"];

/// The states an attempt is in progress in.
pub const ATTEMPT_STATES: &[&str] = &["claimed", "delivering"];

/// How many attempts a job gets before it ends `expired` (RFC-033 decision 5).
pub const MAX_JOB_ATTEMPTS: i64 = 3;

/// Who caused a transition: an account, a worker's attempt, or the server
/// itself when `user` is `None` and the worker is only the one it concerned.
#[derive(Debug, Clone, Copy, Default)]
pub struct JobActor<'a> {
    pub user: Option<Uuid>,
    pub worker: Option<Uuid>,
    pub attempt: Option<&'a str>,
}

impl<'a> JobActor<'a> {
    /// A person, through an account.
    pub fn account(id: Uuid) -> Self {
        Self {
            user: Some(id),
            ..Self::default()
        }
    }

    /// A worker, in one attempt.
    pub fn worker(id: Uuid, attempt: &'a str) -> Self {
        Self {
            user: None,
            worker: Some(id),
            attempt: Some(attempt),
        }
    }
}

/// Writes one transition of a job to its trail.
pub async fn job_event(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: Uuid,
    kind: &str,
    actor: JobActor<'_>,
    details: serde_json::Value,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO worker_job_event \
           (job_id, occurred_at, kind, actor_user_id, worker_id, attempt_id, details_json) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(job_id.to_string())
    .bind(now_ms)
    .bind(kind)
    .bind(actor.user.map(|id| id.to_string()))
    .bind(actor.worker.map(|id| id.to_string()))
    .bind(actor.attempt)
    .bind(details.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Ends the attempt in progress on a job without a report.
///
/// The job goes back to the queue, in its old place — `queued_at` is kept,
/// so the queue stays oldest first — unless `counts` and it has had its three
/// attempts, in which case it ends `expired`. An attempt that does not count
/// is one the worker did not lose: its grant was withdrawn, or it was disabled,
/// given a new token or deleted. `reason` names the event in the job's trail.
///
/// Does nothing to a job whose attempt is not in progress, so a caller may
/// name a job that a report or another release has just ended.
pub async fn end_attempt(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: Uuid,
    reason: &str,
    counts: bool,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    let Some(row) = sqlx::query(
        "SELECT attempts, attempt_id, worker_id FROM worker_job \
         WHERE id = ? AND state IN ('claimed', 'delivering')",
    )
    .bind(job_id.to_string())
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(());
    };
    let attempts: i64 = row.try_get("attempts")?;
    let attempt_id: Option<String> = row.try_get("attempt_id")?;
    let worker_id: Option<String> = row.try_get("worker_id")?;
    let worker_id = worker_id.and_then(|id| id.parse::<Uuid>().ok());
    let expired = counts && attempts >= MAX_JOB_ATTEMPTS;
    let attempts = if counts {
        attempts
    } else {
        (attempts - 1).max(0)
    };
    sqlx::query(
        "UPDATE worker_job SET \
           state = CASE WHEN ? THEN 'expired' ELSE 'queued' END, \
           attempts = ?, worker_id = NULL, attempt_id = NULL, attempt_started_at = NULL, \
           lease_expires_at = NULL, progress_phase = NULL, progress_bytes = NULL, \
           progress_total = NULL, \
           finished_at = CASE WHEN ? THEN ? ELSE NULL END, \
           updated_at = ? \
         WHERE id = ?",
    )
    .bind(expired)
    .bind(attempts)
    .bind(expired)
    .bind(now_ms)
    .bind(now_ms)
    .bind(job_id.to_string())
    .execute(&mut **tx)
    .await?;
    job_event(
        tx,
        job_id,
        reason,
        JobActor {
            user: None,
            worker: worker_id,
            attempt: attempt_id.as_deref(),
        },
        serde_json::json!({ "expired": expired }),
        now_ms,
    )
    .await
}

/// Ends every attempt one worker holds, wherever: it was disabled, given a new
/// token or is being deleted (RFC-033 decision 2). None of them counts against
/// its job. Returns how many were released.
pub async fn release_worker_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    worker_id: Uuid,
    reason: &str,
    now_ms: i64,
) -> Result<usize, sqlx::Error> {
    let jobs: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM worker_job WHERE worker_id = ? AND state IN ('claimed', 'delivering')",
    )
    .bind(worker_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    for job in &jobs {
        if let Ok(job) = job.parse::<Uuid>() {
            end_attempt(tx, job, reason, false, now_ms).await?;
        }
    }
    Ok(jobs.len())
}

/// Ends the attempts one worker holds in one library on kinds its grant there
/// no longer covers. A grant narrowed or withdrawn stops the next call, and
/// this is what makes the next call find its attempt gone.
pub async fn release_ungranted_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: Uuid,
    worker_id: Uuid,
    now_ms: i64,
) -> Result<usize, sqlx::Error> {
    let jobs: Vec<String> = sqlx::query_scalar(
        "SELECT j.id FROM worker_job j \
         WHERE j.library_id = ? AND j.worker_id = ? AND j.state IN ('claimed', 'delivering') \
           AND NOT EXISTS ( \
             SELECT 1 FROM library_worker_grant g, json_each(g.capabilities_json) c \
             WHERE g.library_id = j.library_id AND g.worker_id = j.worker_id \
               AND c.value = 'job:' || j.kind)",
    )
    .bind(library_id.to_string())
    .bind(worker_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    for job in &jobs {
        if let Ok(job) = job.parse::<Uuid>() {
            end_attempt(tx, job, "grant_withdrawn", false, now_ms).await?;
        }
    }
    Ok(jobs.len())
}
