//! The worker's side of a job (RFC-033 decision 5): claim, heartbeat, report.
//!
//! Every call names its attempt and is checked again, in its own write
//! transaction, against what makes a capability in force: the worker enabled
//! under the token it presented, the kind declared in its `hello` under that
//! token, and the library's grant of it.
//!
//! A claim asks more of a kind that ends in files: the worker must also
//! declare and be granted `library:deliver`, in a library that accepts
//! uploads, or the job would be taken by a worker whose delivery is refused.

use super::*;
use crate::storage::database::worker_jobs::{fail_timed_out, lapsed, Lapse};
use crate::storage::database::WorkerIdentity;

/// How long an empty claim waits for a job at most.
pub const CLAIM_WAIT_MAX: std::time::Duration = std::time::Duration::from_secs(30);

/// How many jobs one claim may ask for.
pub const CLAIM_COUNT_MAX: i64 = 16;

/// A job handed to a worker.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WorkerJob {
    pub job_id: Uuid,
    /// Named by every heartbeat and the report. A new claim of the same job
    /// is a new attempt.
    pub attempt_id: Uuid,
    pub kind: String,
    pub library_id: Uuid,
    /// What to fetch, frozen at approval: for `acquire.release`, the edition
    /// and its tracklist under `release`.
    #[schema(value_type = Object)]
    pub payload: serde_json::Value,
    /// Which attempt this is, from one.
    pub attempt: i64,
    /// Until when the attempt holds the job without a heartbeat.
    pub lease_expires_at: i64,
    /// When the attempt ends `failed` with `timed_out`, heartbeats or not.
    pub attempt_deadline: i64,
    /// How often to heartbeat: half the lease.
    pub heartbeat_interval_ms: i64,
}

/// What a heartbeat says the worker is doing.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct JobProgress {
    /// `searching`, `downloading`, `converting` or `delivering`.
    pub phase: String,
    /// How far it is, in whatever unit `total` counts: bytes, or a fraction
    /// over a total of a thousand.
    #[serde(default)]
    pub done: Option<i64>,
    #[serde(default)]
    pub total: Option<i64>,
}

/// What the server answers a heartbeat.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HeartbeatAnswer {
    pub lease_expires_at: i64,
}

/// How an attempt ended, as the worker reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct JobReport {
    /// `succeeded`, `not_found` or `failed`.
    pub outcome: String,
    /// One of `unavailable`, `quality_unavailable`, `rejected_content`,
    /// `timed_out`, `internal`: required with `failed`, allowed with
    /// `not_found`.
    #[serde(default)]
    pub error_code: Option<String>,
    /// Free text for the people reviewing the job, up to a thousand
    /// characters. Shown escaped; nothing is decided on it.
    #[serde(default)]
    pub detail: Option<String>,
    /// With `succeeded`, and only then: the files delivered, each the track
    /// of the frozen edition it is. At least one, no track twice, each file
    /// once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<Vec<super::ManifestEntry>>,
}

/// What the server answers a report, the same for the same report repeated.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReportAnswer {
    pub job_id: Uuid,
    pub state: String,
}

/// The kinds a worker may run in force right now, each with the libraries
/// that grant it, read on the call's own connection.
async fn worker_standing(
    connection: &mut SqliteConnection,
    worker: &WorkerIdentity,
) -> Result<WorkerStanding, JobError> {
    let row = sqlx::query(
        "SELECT max_jobs, token_greeted, capabilities_json FROM worker \
         WHERE id = ? AND disabled = 0 AND token_hash = ?",
    )
    .bind(worker.id.to_string())
    .bind(&worker.token_hash[..])
    .fetch_optional(&mut *connection)
    .await?
    // Disabled, deleted or given a new token since the token was checked.
    .ok_or(ServiceError::CredentialGone)?;
    let greeted = row.try_get::<i64, _>("token_greeted")? != 0;
    Ok(WorkerStanding {
        max_jobs: row.try_get("max_jobs")?,
        // What a `hello` under an earlier token declared is not what this
        // token's holder declared.
        declared: if greeted {
            string_list(&row.try_get::<String, _>("capabilities_json")?)
        } else {
            Vec::new()
        },
        greeted,
    })
}

struct WorkerStanding {
    max_jobs: i64,
    declared: Vec<String>,
    greeted: bool,
}

impl WorkerStanding {
    fn declares(&self, kind: &str) -> bool {
        self.declared
            .iter()
            .any(|c| c.strip_prefix("job:") == Some(kind))
    }
}

/// Whether a library grants a worker one job kind.
async fn granted(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    worker_id: Uuid,
    kind: &str,
) -> Result<bool, sqlx::Error> {
    grants_capability(connection, library_id, worker_id, &format!("job:{kind}")).await
}

/// Whether a library grants a worker one capability, as its grant names it.
pub(super) async fn grants_capability(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    worker_id: Uuid,
    capability: &str,
) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM library_worker_grant g, json_each(g.capabilities_json) c \
         WHERE g.library_id = ? AND g.worker_id = ? AND c.value = ?",
    )
    .bind(library_id.to_string())
    .bind(worker_id.to_string())
    .bind(capability)
    .fetch_optional(connection)
    .await?;
    Ok(found.is_some())
}

/// The attempt a heartbeat or a report names, once it is known to be the
/// job's and in force.
pub(super) struct HeldAttempt {
    phase: Option<String>,
    /// Whether the worker's current `hello` declared `library:deliver`.
    pub(super) delivers: bool,
}

impl DomainServices {
    /// Hands a worker up to `count` queued jobs of the kinds named, oldest
    /// first, in the libraries that grant them and, for a kind that ends in
    /// files, would take its delivery. With none to hand, waits up to
    /// `wait` for one to be queued. A worker already holding its `max_jobs`
    /// is answered nothing at once.
    pub async fn claim_jobs(
        &self,
        worker: &WorkerIdentity,
        kinds: &[String],
        count: i64,
        wait: std::time::Duration,
    ) -> Result<Vec<WorkerJob>, JobError> {
        if kinds.is_empty() || kinds.len() > 16 || !(1..=CLAIM_COUNT_MAX).contains(&count) {
            return Err(ServiceError::Invalid.into());
        }
        let deadline = tokio::time::Instant::now() + wait.min(CLAIM_WAIT_MAX);
        loop {
            // Armed before looking, so a job queued between the look and the
            // wait still wakes this claim.
            let notified = self.job_queued.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let (jobs, room) = self.claim_once(worker, kinds, count).await?;
            if !jobs.is_empty() || !room {
                return Ok(jobs);
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return Ok(Vec::new());
            }
        }
    }

    /// One look at the queue. Returns what was claimed, and whether the worker
    /// had room for more.
    async fn claim_once(
        &self,
        worker: &WorkerIdentity,
        kinds: &[String],
        count: i64,
    ) -> Result<(Vec<WorkerJob>, bool), JobError> {
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        // Read once the writer is ours: a lease starts when it is handed over,
        // not when the call arrived.
        let now = now_ms();
        let standing = worker_standing(&mut tx, worker).await?;
        if !standing.greeted {
            return Err(JobError::HelloRequired);
        }
        let kinds: Vec<&str> = kinds
            .iter()
            .map(String::as_str)
            .filter(|kind| standing.declares(kind))
            .collect();
        let held: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM worker_job \
             WHERE worker_id = ? AND state IN ('claimed', 'delivering')",
        )
        .bind(worker.id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        let room = (standing.max_jobs - held).min(count);
        if room <= 0 {
            return Ok((Vec::new(), false));
        }
        if kinds.is_empty() {
            return Ok((Vec::new(), true));
        }
        let kinds_json = serde_json::to_string(&kinds).map_err(|_| ServiceError::Invalid)?;
        // What the delivery will require is required here (`held_delivery`):
        // a job that ends in files goes only to a worker that could hand them
        // over, so one granted the kind alone never takes it from one that
        // could finish it. The delivery checks again, since a grant can be
        // withdrawn while the attempt runs.
        let candidates = sqlx::query(concat!(
            "SELECT j.id, j.kind, j.library_id, j.payload_json, j.attempts FROM worker_job j \
             JOIN library l ON l.id = j.library_id \
             JOIN worker w ON w.id = ?2 \
             WHERE j.state = 'queued' \
               AND j.kind IN (SELECT value FROM json_each(?1)) AND ",
            covers_kind_sql!("w.capabilities_json", "j.kind"),
            " AND ",
            takes_kind_sql!("l.accepts_uploads", "j.kind"),
            " AND EXISTS ( \
                 SELECT 1 FROM library_worker_grant g \
                 WHERE g.library_id = j.library_id AND g.worker_id = ?2 AND ",
            covers_kind_sql!("g.capabilities_json", "j.kind"),
            ") ORDER BY j.queued_at, j.id LIMIT ?3",
        ))
        .bind(&kinds_json)
        .bind(worker.id.to_string())
        .bind(room)
        .fetch_all(&mut *tx)
        .await?;
        let lease = JOB_LEASE.as_millis() as i64;
        let limit = JOB_ATTEMPT_LIMIT.as_millis() as i64;
        let mut jobs = Vec::with_capacity(candidates.len());
        for row in candidates {
            let job_id = parse_id(&row.try_get::<String, _>("id")?)?;
            let attempt_id = Uuid::new_v4();
            let attempt = row.try_get::<i64, _>("attempts")? + 1;
            sqlx::query(
                "UPDATE worker_job SET state = 'claimed', worker_id = ?, attempt_id = ?, \
                   attempts = ?, attempt_started_at = ?, lease_expires_at = ?, \
                   first_claimed_at = COALESCE(first_claimed_at, ?), progress_phase = NULL, progress_bytes = NULL, progress_total = NULL, \
                   updated_at = MAX(updated_at + 1, ?) \
                 WHERE id = ? AND state = 'queued'",
            )
            .bind(worker.id.to_string())
            .bind(attempt_id.to_string())
            .bind(attempt)
            .bind(now)
            .bind(now + lease)
            .bind(now)
            .bind(now)
            .bind(job_id.to_string())
            .execute(&mut *tx)
            .await?;
            job_event(
                &mut tx,
                job_id,
                "claimed",
                JobActor::worker(worker.id, &attempt_id.to_string()),
                serde_json::json!({ "attempt": attempt }),
                now,
            )
            .await?;
            jobs.push(WorkerJob {
                job_id,
                attempt_id,
                kind: row.try_get("kind")?,
                library_id: parse_id(&row.try_get::<String, _>("library_id")?)?,
                payload: row
                    .try_get::<Option<String>, _>("payload_json")?
                    .and_then(|json| serde_json::from_str(&json).ok())
                    .unwrap_or_default(),
                attempt,
                lease_expires_at: now + lease,
                attempt_deadline: now + limit,
                heartbeat_interval_ms: lease / 2,
            });
        }
        tx.commit().await?;
        Ok((jobs, true))
    }

    /// Extends an attempt's lease and records what the worker is doing. Only
    /// a change of phase reaches the job's trail.
    pub async fn heartbeat_job(
        &self,
        worker: &WorkerIdentity,
        job_id: Uuid,
        attempt_id: Uuid,
        progress: &JobProgress,
    ) -> Result<HeartbeatAnswer, JobError> {
        if !JOB_PHASES.contains(&progress.phase.as_str())
            || progress.done.is_some_and(|done| done < 0)
            || progress.total.is_some_and(|total| total < 0)
        {
            return Err(ServiceError::Invalid.into());
        }
        self.require_leases_resumed()?;
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        // Read once the writer is ours, so a call that waited past its lease
        // is judged at the time it is applied.
        let now = now_ms();
        let held = match held_attempt(&mut tx, worker, job_id, attempt_id, now).await {
            Ok(held) => held,
            Err(error) => return Err(self.settle_refusal(tx, error).await),
        };
        let lease_expires_at = now + JOB_LEASE.as_millis() as i64;
        sqlx::query(
            "UPDATE worker_job SET lease_expires_at = ?, progress_phase = ?, progress_bytes = ?, \
               progress_total = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ?",
        )
        .bind(lease_expires_at)
        .bind(&progress.phase)
        .bind(progress.done)
        .bind(progress.total)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        if held.phase.as_deref() != Some(progress.phase.as_str()) {
            job_event(
                &mut tx,
                job_id,
                "phase",
                JobActor::worker(worker.id, &attempt_id.to_string()),
                serde_json::json!({ "phase": progress.phase }),
                now,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(HeartbeatAnswer { lease_expires_at })
    }

    /// Ends an attempt with the worker's report. The same report repeated —
    /// a worker that lost the answer — gets the same answer back; a different
    /// one is a conflict. `succeeded` does not end the job: its manifest,
    /// once accepted, moves it to `publishing`, and the server publishes.
    pub async fn report_job(
        &self,
        worker: &WorkerIdentity,
        job_id: Uuid,
        attempt_id: Uuid,
        report: &JobReport,
    ) -> Result<ReportAnswer, JobError> {
        let report = validated_report(report)?;
        self.require_leases_resumed()?;
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let now = now_ms();
        let previous = sqlx::query(
            "SELECT state, report_json, kind, library_id FROM worker_job \
             WHERE id = ? AND reported_attempt_id = ? AND worker_id = ?",
        )
        .bind(job_id.to_string())
        .bind(attempt_id.to_string())
        .bind(worker.id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(previous) = previous {
            // The answer to a report already recorded is still an answer
            // about the library's job: it takes the capability in force, as
            // any call does, though no attempt is in progress any more.
            let standing = worker_standing(&mut tx, worker).await?;
            let kind: String = previous.try_get("kind")?;
            let library_id = parse_id(&previous.try_get::<String, _>("library_id")?)?;
            if !standing.declares(&kind) || !granted(&mut tx, library_id, worker.id, &kind).await? {
                return Err(JobError::AttemptEnded);
            }
            let stored: Option<JobReport> = previous
                .try_get::<Option<String>, _>("report_json")?
                .and_then(|json| serde_json::from_str(&json).ok());
            return if stored.as_ref() == Some(&report) {
                // What the first answered: the state the report moved the
                // job to, whatever the publication made of it since.
                Ok(ReportAnswer {
                    job_id,
                    state: if report.outcome == "succeeded" {
                        "publishing".to_owned()
                    } else {
                        previous.try_get("state")?
                    },
                })
            } else {
                Err(ServiceError::Conflict.into())
            };
        }
        if report.outcome == "succeeded" {
            // The point of decision, which checks the attempt first.
            return self
                .enter_publishing(tx, worker, job_id, attempt_id, &report, now)
                .await;
        }
        // The attempt first: a stale or stopped one hears that, whatever it
        // reports.
        if let Err(error) = held_attempt(&mut tx, worker, job_id, attempt_id, now).await {
            return Err(self.settle_refusal(tx, error).await);
        }
        sqlx::query(
            "UPDATE worker_job SET state = ?, error_code = ?, error_detail = ?, \
               reported_attempt_id = ?, report_json = ?, lease_expires_at = NULL, \
               finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ?",
        )
        .bind(&report.outcome)
        .bind(&report.error_code)
        .bind(&report.detail)
        .bind(attempt_id.to_string())
        .bind(serde_json::to_string(&report).map_err(|_| ServiceError::Invalid)?)
        .bind(now)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "reported",
            JobActor::worker(worker.id, &attempt_id.to_string()),
            serde_json::json!({ "outcome": report.outcome, "error_code": report.error_code }),
            now,
        )
        .await?;
        tx.commit().await?;
        // What the attempt staged goes with it: nothing of it was published.
        self.spawn_delivery_cleanup();
        Ok(ReportAnswer {
            job_id,
            state: report.outcome,
        })
    }
}

/// Checks that an attempt is the job's and still in force, and ends it when
/// it is not: a lease run out counts against the job, a capability no longer
/// in force does not, and an attempt past its limit fails the job.
///
/// On an error the caller commits, so what the check ended stays ended.
pub(super) async fn held_attempt(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    worker: &WorkerIdentity,
    job_id: Uuid,
    attempt_id: Uuid,
    now: i64,
) -> Result<HeldAttempt, JobError> {
    let standing = worker_standing(tx, worker).await?;
    let row = sqlx::query(
        "SELECT kind, library_id, state, worker_id, attempt_id, attempt_started_at, \
                lease_expires_at, progress_phase, reported_attempt_id \
         FROM worker_job WHERE id = ?",
    )
    .bind(job_id.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(ServiceError::NotFound)?;
    let ours = row.try_get::<Option<String>, _>("worker_id")?.as_deref()
        == Some(worker.id.to_string().as_str())
        && row.try_get::<Option<String>, _>("attempt_id")?.as_deref()
            == Some(attempt_id.to_string().as_str());
    if !ours {
        return Err(JobError::AttemptEnded);
    }
    let state: String = row.try_get("state")?;
    if !matches!(state.as_str(), "claimed" | "delivering") {
        // The attempt's own report ended it: nothing was stopped, the attempt
        // is simply over.
        if row
            .try_get::<Option<String>, _>("reported_attempt_id")?
            .as_deref()
            == Some(attempt_id.to_string().as_str())
        {
            return Err(JobError::AttemptEnded);
        }
        // Still named on the row: the job was cancelled, or failed past its
        // limit, while the attempt ran.
        return Err(JobError::JobStopped);
    }
    let started: i64 = row
        .try_get::<Option<i64>, _>("attempt_started_at")?
        .unwrap_or(now);
    let lease: i64 = row
        .try_get::<Option<i64>, _>("lease_expires_at")?
        .unwrap_or(0);
    // Whichever deadline came first decides: a lease that lapsed before the
    // limit requeues the job, one still running at the limit fails it. Judged
    // before the capability, as `end_attempt` would judge it anyway.
    match lapsed(now, started, lease) {
        Some(Lapse::Lease) => {
            end_attempt(tx, job_id, "lease_expired", true, now).await?;
            return Err(JobError::AttemptEnded);
        }
        Some(Lapse::Limit) => {
            fail_timed_out(tx, job_id, now).await?;
            return Err(JobError::JobStopped);
        }
        None => {}
    }
    // Only an attempt within both deadlines is given back when its capability
    // is gone: one already lapsed was judged above, so a worker that lost its
    // grant hears 410 for a job its limit failed, not 409.
    let kind: String = row.try_get("kind")?;
    let library_id = parse_id(&row.try_get::<String, _>("library_id")?)?;
    if !standing.declares(&kind) || !granted(tx, library_id, worker.id, &kind).await? {
        end_attempt(tx, job_id, "capability_lost", false, now).await?;
        return Err(JobError::AttemptEnded);
    }
    Ok(HeldAttempt {
        phase: row.try_get("progress_phase")?,
        delivers: standing.declared.iter().any(|c| c == "library:deliver"),
    })
}

impl DomainServices {
    /// Refuses a heartbeat or a report, touching nothing, while the leases a
    /// restart left are not yet resumed: judged now, an attempt whose lease
    /// ran out while the server was down would be ended and counted. The
    /// worker hears 503 and calls again; the resume is retried at each sweep.
    pub(super) fn require_leases_resumed(&self) -> Result<(), ServiceError> {
        if self
            .leases_resumed
            .load(std::sync::atomic::Ordering::Acquire)
        {
            Ok(())
        } else {
            Err(ServiceError::Unavailable)
        }
    }

    /// Answers an attempt the check refused. What the check ended — an attempt
    /// requeued, a job failed past its limit — is committed, and the claims
    /// waiting are woken for the job it may have put back; a database error is
    /// not, so a transition never lands without its trail.
    pub(super) async fn settle_refusal(
        &self,
        tx: sqlx::Transaction<'_, sqlx::Sqlite>,
        error: JobError,
    ) -> JobError {
        if !matches!(error, JobError::AttemptEnded | JobError::JobStopped) {
            return error;
        }
        match tx.commit().await {
            Ok(()) => {
                self.attempts_ended();
                error
            }
            Err(commit) => commit.into(),
        }
    }
}

fn validated_report(report: &JobReport) -> Result<JobReport, ServiceError> {
    let code_known = report
        .error_code
        .as_deref()
        .is_none_or(|code| JOB_ERROR_CODES.contains(&code));
    let manifest = report.manifest.as_deref();
    let shape = match report.outcome.as_str() {
        "succeeded" => report.error_code.is_none() && super::publication::manifest_shape(manifest),
        "not_found" => manifest.is_none(),
        "failed" => report.error_code.is_some() && manifest.is_none(),
        _ => false,
    };
    if !code_known || !shape {
        return Err(ServiceError::Invalid);
    }
    let detail = match report.detail.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(detail)
            if detail.chars().count() <= DETAIL_MAX_CHARS
                && !detail
                    .chars()
                    .any(|c| c.is_control() && c != '\n' && c != '\t') =>
        {
            Some(detail.to_owned())
        }
        Some(_) => return Err(ServiceError::Invalid),
    };
    Ok(JobReport {
        outcome: report.outcome.clone(),
        error_code: report.error_code.clone(),
        detail,
        manifest: report.manifest.clone(),
    })
}
