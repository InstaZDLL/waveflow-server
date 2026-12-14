//! Handing files over (RFC-033 decision 6, first half): the receiving
//! sessions an attempt opens, the files it stages, and what clears them.
//!
//! A worker's file travels as a member's does through RFC-008 — the hash
//! before the bytes, fragments of an advertised size, the quota, the
//! extension set — with three differences. A session belongs to an attempt,
//! and every call on it checks again that the attempt holds its job, that the
//! library grants the worker `library:deliver` and the job's kind, and that
//! it still accepts uploads. A job's sessions share one ceiling. And a
//! completed file is not published: it stays **staged**, read and checked but
//! visible nowhere, until the manifest that publishes the job's files together
//! (`publication`).
//!
//! A session lives as long as its attempt and no longer. Whatever ends the
//! attempt — a report, a lease run out, a cancellation, a grant withdrawn, a
//! worker disabled or given a new token — ends every call on its sessions at
//! once, and `cleanup` deletes their files.

use super::claim::{grants_capability, held_attempt};
use super::*;
use crate::services::uploads::{clean_extension, clean_hash, DELIVERY_DIR, MANAGED_DIR};
use crate::storage::database::WorkerIdentity;

mod cleanup;
mod transfer;

pub(in crate::services) use cleanup::DeliveryCleanup;

/// How many bytes one release job may deliver, across all its files
/// (RFC-033 decision 5): ten gibibytes.
pub const DELIVERY_CEILING_RELEASE: i64 = 10 * 1024 * 1024 * 1024;

/// The ceiling a job of `kind` delivers under, or `None` for a kind that
/// delivers nothing: every kind of `DELIVERING_JOB_KINDS` has one.
pub(super) fn delivery_ceiling(kind: &str) -> Option<i64> {
    (kind == KIND_ACQUIRE_RELEASE).then_some(DELIVERY_CEILING_RELEASE)
}

/// Where a session's file is written, relative to its library's root. It
/// keeps its extension, so the file is read at commit as a scan would read it.
pub(super) fn delivery_relative(session_id: Uuid, extension: &str) -> String {
    format!("{MANAGED_DIR}/{DELIVERY_DIR}/{session_id}.{extension}")
}

/// What an attempt offers to deliver: the files it has, each by its hash,
/// size and extension.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DeliveryOffers {
    pub attempt_id: Uuid,
    pub offers: Vec<crate::services::UploadOffer>,
}

/// What the server decided about one offered file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryDecision {
    /// A session is open and the bytes are wanted.
    Accepted,
    /// This attempt already staged these bytes: nothing more to send.
    Staged,
    /// The library already holds these bytes, as the track named.
    Present,
    /// The extension is not one the scanner can index.
    UnsupportedFormat,
    /// Above RFC-008's ceiling for one file.
    TooLarge,
    /// The attempt already has a session for every track of the edition.
    TooManySessions,
    /// The job's files would pass its ceiling, counting what the attempt has
    /// staged and the sessions it has open.
    CeilingExceeded,
    /// The library has no room, counting every session's reservation.
    QuotaExceeded,
}

/// A receiving session, as the worker needs to see it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeliverySession {
    pub session_id: Uuid,
    /// The fragment the server wants next.
    pub next_chunk: i64,
    pub received_bytes: i64,
    /// The size to send each fragment at.
    pub chunk_bytes: i64,
    /// Whether the file is complete, checked and staged.
    pub staged: bool,
    /// When the attempt reaches its limit, and the session with it. Anything
    /// else that ends the attempt ends the session sooner.
    pub expires_at: i64,
}

/// The decision about one offered file, with its session when one is open.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeliveryVerdict {
    pub full_hash: String,
    pub decision: DeliveryDecision,
    /// With `present`: the library's track holding these bytes.
    pub track_id: Option<Uuid>,
    /// With `accepted` or `staged`.
    pub session: Option<DeliverySession>,
}

/// A file staged by its session's commit.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StagedFile {
    pub session_id: Uuid,
    pub full_hash: String,
    pub size_bytes: i64,
}

/// The job an attempt delivers for, once every check of decision 6 passed.
pub(super) struct DeliveryJob {
    kind: String,
    library_id: Uuid,
    root: std::path::PathBuf,
    /// How many tracks the frozen edition lists: an attempt opens at most
    /// one session per track.
    tracks: i64,
    /// When the attempt reaches its limit.
    expires_at: i64,
}

/// Checks, under the writer gate, everything a delivery call re-checks
/// (RFC-033 decision 6): the worker enabled and its token current, the
/// attempt holding the job's lease and the job neither cancelled nor refused,
/// the worker declaring and the library granting `library:deliver` and the
/// job's kind, and the library still accepting uploads.
///
/// An attempt the check ends is left for the caller to commit, through
/// `settle_refusal`, as a heartbeat's or a report's would be.
pub(super) async fn held_delivery(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    worker: &WorkerIdentity,
    job_id: Uuid,
    attempt_id: Uuid,
    now: i64,
) -> Result<DeliveryJob, JobError> {
    let held = held_attempt(tx, worker, job_id, attempt_id, now).await?;
    let row = sqlx::query(
        "SELECT j.kind, j.library_id, j.payload_json, j.attempt_started_at, \
                l.root_path, l.accepts_uploads \
         FROM worker_job j JOIN library l ON l.id = j.library_id WHERE j.id = ?",
    )
    .bind(job_id.to_string())
    .fetch_one(&mut **tx)
    .await?;
    let library_id = parse_id(&row.try_get::<String, _>("library_id")?)?;
    if !held.delivers || !grants_capability(tx, library_id, worker.id, "library:deliver").await? {
        return Err(JobError::DeliveryNotGranted);
    }
    if row.try_get::<i64, _>("accepts_uploads")? == 0 {
        return Err(JobError::LibraryClosed);
    }
    let tracks = row
        .try_get::<Option<String>, _>("payload_json")?
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|payload| payload["release"]["tracks"].as_array().map(Vec::len))
        .unwrap_or(0);
    let started: i64 = row
        .try_get::<Option<i64>, _>("attempt_started_at")?
        .unwrap_or(now);
    Ok(DeliveryJob {
        kind: row.try_get("kind")?,
        library_id,
        root: std::path::PathBuf::from(row.try_get::<String, _>("root_path")?),
        tracks: tracks as i64,
        expires_at: started.saturating_add(JOB_ATTEMPT_LIMIT.as_millis() as i64),
    })
}

/// What every session of the library reserves on its disk, a member's or a
/// worker's: RFC-008's quota counts both, so neither surface can fill what
/// the other was promised.
pub(in crate::services) async fn reserved_uploads(
    connection: &mut SqliteConnection,
    library_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT (SELECT COALESCE(SUM(declared_size), 0) FROM upload_session \
                 WHERE library_id = ?1) \
              + (SELECT COALESCE(SUM(s.declared_size), 0) FROM worker_upload_session s \
                 JOIN worker_job j ON j.id = s.job_id WHERE j.library_id = ?1)",
    )
    .bind(library_id.to_string())
    .fetch_one(connection)
    .await
}

impl DomainServices {
    /// Answers an attempt's offers, opening a session for each file the
    /// server wants. The whole batch is decided under the writer gate, so two
    /// batches of one job share its ceiling rather than each passing it.
    pub async fn offer_delivery(
        &self,
        worker: &WorkerIdentity,
        job_id: Uuid,
        offers: &DeliveryOffers,
    ) -> Result<Vec<DeliveryVerdict>, JobError> {
        // Shape first, before the gate, as RFC-008's negotiation does.
        if offers.offers.is_empty() || offers.offers.len() > self.uploads.batch_limit {
            return Err(ServiceError::Invalid.into());
        }
        let mut cleaned = Vec::new();
        let mut distinct = std::collections::HashSet::new();
        for offer in &offers.offers {
            let hash = clean_hash(&offer.full_hash).ok_or(ServiceError::Invalid)?;
            if offer.size_bytes <= 0 || !distinct.insert(hash.clone()) {
                return Err(ServiceError::Invalid.into());
            }
            cleaned.push((hash, offer.size_bytes, clean_extension(&offer.extension)));
        }
        self.require_leases_resumed()?;
        // Members' sessions past their time reserve nothing: cleared first,
        // before the gate, as a member's negotiation clears them. One that
        // will not go keeps its reservation.
        self.sweep_expired_sessions(now_ms()).await?;
        let _writer = self.db.writer_guard().await;
        // Read once the gate is held, as a heartbeat reads it.
        let now = now_ms();
        let mut tx = self.db.begin_write(&_writer).await?;
        let job = match held_delivery(&mut tx, worker, job_id, offers.attempt_id, now).await {
            Ok(job) => job,
            Err(error) => return Err(self.settle_refusal(tx, error).await),
        };
        let ceiling = delivery_ceiling(&job.kind).ok_or(ServiceError::Invalid)?;

        // The attempt's own sessions, read once: a handful at most, and the
        // loop below runs under the gate.
        let mut open = std::collections::HashMap::new();
        let mut delivering: i64 = 0;
        for row in sqlx::query(
            "SELECT id, declared_hash, declared_size, next_chunk, received_bytes, staged_at \
             FROM worker_upload_session \
             WHERE job_id = ? AND attempt_id = ? AND closed_at IS NULL",
        )
        .bind(job_id.to_string())
        .bind(offers.attempt_id.to_string())
        .fetch_all(&mut *tx)
        .await?
        {
            delivering = delivering.saturating_add(row.try_get("declared_size")?);
            let session = DeliverySession {
                session_id: parse_id(&row.try_get::<String, _>("id")?)?,
                next_chunk: row.try_get("next_chunk")?,
                received_bytes: row.try_get("received_bytes")?,
                chunk_bytes: self.uploads.chunk_bytes,
                staged: row.try_get::<Option<i64>, _>("staged_at")?.is_some(),
                expires_at: job.expires_at,
            };
            open.insert(row.try_get::<String, _>("declared_hash")?, session);
        }
        let mut sessions = open.len() as i64;
        let used: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(file_size), 0) FROM track \
             WHERE library_id = ? AND is_available = 1",
        )
        .bind(job.library_id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        let mut committed = used.saturating_add(reserved_uploads(&mut tx, job.library_id).await?);

        let mut verdicts = Vec::with_capacity(cleaned.len());
        for (hash, size, extension) in cleaned {
            let verdict = |decision, track_id, session| DeliveryVerdict {
                full_hash: hash.clone(),
                decision,
                track_id,
                session,
            };
            if let Some(session) = open.get(&hash) {
                let decision = if session.staged {
                    DeliveryDecision::Staged
                } else {
                    DeliveryDecision::Accepted
                };
                verdicts.push(verdict(decision, None, Some(session.clone())));
                continue;
            }
            let present: Option<String> = sqlx::query_scalar(
                "SELECT id FROM track WHERE library_id = ? AND full_hash = ? AND is_available = 1 \
                 ORDER BY id LIMIT 1",
            )
            .bind(job.library_id.to_string())
            .bind(&hash)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(track) = present {
                verdicts.push(verdict(
                    DeliveryDecision::Present,
                    Some(parse_id(&track)?),
                    None,
                ));
                continue;
            }
            let Some(extension) = extension else {
                verdicts.push(verdict(DeliveryDecision::UnsupportedFormat, None, None));
                continue;
            };
            let refusal = if size > self.uploads.max_file_bytes {
                Some(DeliveryDecision::TooLarge)
            } else if sessions >= job.tracks {
                Some(DeliveryDecision::TooManySessions)
            } else if delivering
                .checked_add(size)
                .is_none_or(|after| after > ceiling)
            {
                Some(DeliveryDecision::CeilingExceeded)
            } else if committed
                .checked_add(size)
                .is_none_or(|after| after > self.uploads.library_quota_bytes)
            {
                Some(DeliveryDecision::QuotaExceeded)
            } else {
                None
            };
            if let Some(refusal) = refusal {
                verdicts.push(verdict(refusal, None, None));
                continue;
            }
            let session_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO worker_upload_session \
                   (id, job_id, attempt_id, worker_id, declared_hash, declared_size, extension, \
                    created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(session_id.to_string())
            .bind(job_id.to_string())
            .bind(offers.attempt_id.to_string())
            .bind(worker.id.to_string())
            .bind(&hash)
            .bind(size)
            .bind(&extension)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            delivering += size;
            committed += size;
            sessions += 1;
            verdicts.push(verdict(
                DeliveryDecision::Accepted,
                None,
                Some(DeliverySession {
                    session_id,
                    next_chunk: 0,
                    received_bytes: 0,
                    chunk_bytes: self.uploads.chunk_bytes,
                    staged: false,
                    expires_at: job.expires_at,
                }),
            ));
        }
        // The attempt's first session moves the job on: `importing`, in #503's
        // words. One a previous attempt left for the cleanup does not.
        let moved = sqlx::query(
            "UPDATE worker_job SET state = 'delivering', updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ? AND state = 'claimed' \
               AND EXISTS (SELECT 1 FROM worker_upload_session \
                           WHERE job_id = ? AND attempt_id = ? AND closed_at IS NULL)",
        )
        .bind(now)
        .bind(job_id.to_string())
        .bind(job_id.to_string())
        .bind(offers.attempt_id.to_string())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if moved == 1 {
            job_event(
                &mut tx,
                job_id,
                "delivering",
                JobActor::worker(worker.id, &offers.attempt_id.to_string()),
                serde_json::json!({}),
                now,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(verdicts)
    }
}
