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

/// How long one attempt may run, heartbeats or not, in milliseconds.
pub const JOB_ATTEMPT_LIMIT_MS: i64 = 6 * 3600 * 1000;

/// Which deadline of an attempt has passed by `now`, the earlier one if both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lapse {
    /// The lease ran out first: the worker stopped calling.
    Lease,
    /// The attempt reached its limit while its lease still held.
    Limit,
}

/// Whichever deadline came first decides: a lease that lapsed before the
/// limit requeues the job, one still held at the limit fails it.
pub fn lapsed(now: i64, started: i64, lease: i64) -> Option<Lapse> {
    let limit = started.saturating_add(JOB_ATTEMPT_LIMIT_MS);
    if lease <= limit {
        (now >= lease).then_some(Lapse::Lease)
    } else {
        (now >= limit).then_some(Lapse::Limit)
    }
}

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
/// An attempt released without counting is first held to its deadlines: one
/// whose lease had already run out counts as a lease run out, and one past its
/// limit fails the job, as the sweep would have had it come first. Releasing
/// a worker is not a way to refund the attempts it had already lost.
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
        "SELECT attempts, attempt_id, worker_id, attempt_started_at, lease_expires_at \
         FROM worker_job \
         WHERE id = ? AND state IN ('claimed', 'delivering')",
    )
    .bind(job_id.to_string())
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(());
    };
    let mut reason = reason;
    let mut counts = counts;
    if !counts {
        let started: Option<i64> = row.try_get("attempt_started_at")?;
        let lease: Option<i64> = row.try_get("lease_expires_at")?;
        if let (Some(started), Some(lease)) = (started, lease) {
            match lapsed(now_ms, started, lease) {
                Some(Lapse::Lease) => {
                    reason = "lease_expired";
                    counts = true;
                }
                Some(Lapse::Limit) => return fail_timed_out(tx, job_id, now_ms).await,
                None => {}
            }
        }
    }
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
           updated_at = MAX(updated_at + 1, ?) \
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
/// its job, unless it had already lapsed (see [`end_attempt`]). Returns how
/// many were released.
///
/// Reads the clock itself, inside the caller's write transaction: a release
/// that waited for the writer judges the leases at the time it is applied.
pub async fn release_worker_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    worker_id: Uuid,
    reason: &str,
) -> Result<usize, sqlx::Error> {
    let now_ms = crate::auth::authentication::now_ms();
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
/// this is what makes the next call find its attempt gone. Reads the clock
/// inside the caller's write transaction, as [`release_worker_attempts`] does.
pub async fn release_ungranted_attempts(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: Uuid,
    worker_id: Uuid,
) -> Result<usize, sqlx::Error> {
    let now_ms = crate::auth::authentication::now_ms();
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

/// Fails a job whose attempt ran past its limit. The attempt stays named on
/// the row, so its worker hears that the job was stopped.
pub async fn fail_timed_out(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: Uuid,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    let changed = sqlx::query(
        "UPDATE worker_job SET state = 'failed', error_code = 'timed_out', \
           lease_expires_at = NULL, finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
         WHERE id = ? AND state IN ('claimed', 'delivering')",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(job_id.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if changed == 1 {
        job_event(
            tx,
            job_id,
            "timed_out",
            JobActor::default(),
            serde_json::json!({}),
            now_ms,
        )
        .await?;
    }
    Ok(())
}

/// Cancels a job left without a standing request before any worker first
/// claimed it, and says whether it did. A job claimed once runs on for the
/// library, as does one with a request still standing.
/// The job is dated past the date it had, whatever the clock the caller read:
/// the request that left changed who asked without moving that date, and the
/// cancelled job must not look older than the one that was waiting.
pub async fn abandon_if_unrequested(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    job_id: Uuid,
    actor: JobActor<'_>,
    details: serde_json::Value,
    now_ms: i64,
) -> Result<bool, sqlx::Error> {
    let abandoned = sqlx::query(
        "UPDATE worker_job SET state = 'cancelled', finished_at = ?, \
           updated_at = MAX(updated_at + 1, ?) \
         WHERE id = ? AND state IN ('pending', 'queued') AND first_claimed_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM worker_request \
                           WHERE job_id = worker_job.id AND withdrawn_at IS NULL)",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(job_id.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected()
        == 1;
    if abandoned {
        job_event(tx, job_id, "abandoned", actor, details, now_ms).await?;
    }
    Ok(abandoned)
}

/// The live jobs an account has a standing request on, read before the
/// account is deleted: its requests go with it, and each of these jobs may be
/// left with none.
pub async fn jobs_requested_by(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    user_id: &str,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let jobs: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT job_id FROM worker_request WHERE user_id = ? AND withdrawn_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(jobs.iter().filter_map(|job| job.parse().ok()).collect())
}
