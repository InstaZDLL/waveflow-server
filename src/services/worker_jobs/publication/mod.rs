//! Publishing what a job delivered (RFC-033 decision 6, second half).
//!
//! A worker reports `succeeded` with a **manifest**: the files it staged and,
//! for a release, the track of the frozen edition each one is. Accepting it is
//! the point of decision. One transaction under the writer gate re-checks
//! everything a delivery call re-checks, records the manifest, which reserves
//! the final path of every file in it, and moves the job to `publishing`.
//! From then the files are the library's: the lease no longer applies, no
//! cleanup touches them, and the server publishes exactly that manifest,
//! through a restart if need be (`publish`).
//!
//! A publication that cannot go on, because a final path holds other bytes or
//! the disk refuses, stays `publishing` and says why. It is tried again at
//! boot, and an owner or a manager can retry or abandon it (`actions`).

use super::delivery::{delivery_relative, held_delivery};
use super::*;
use crate::services::uploads::relative_final;
use crate::storage::database::WorkerIdentity;

mod actions;
mod publish;

/// One file of a `succeeded` report's manifest: a file this attempt staged,
/// by its session, or one the library already held, by its track. Exactly
/// one of the two.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ManifestEntry {
    /// The MusicBrainz track of the frozen edition this file is.
    pub track_mbid: Uuid,
    /// The session that staged the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<Uuid>,
    /// The library's track holding these bytes, as an offer answered
    /// `present`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_id: Option<Uuid>,
}

/// One file a job delivered, and the library's track it is once there is one.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeliveredFile {
    pub track_mbid: Uuid,
    /// The library's track: the one it already held, or the one the
    /// publication made. `null` until the publication is done.
    pub track_id: Option<Uuid>,
}

/// What a job's manifest delivered of its edition. A manifest naming fewer
/// tracks than the edition lists is a success that says so: "4 of 12".
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct JobDelivery {
    /// How many tracks of the edition the manifest delivered.
    pub delivered: i64,
    /// How many tracks the edition lists.
    pub total: i64,
    /// The tracks of the edition the manifest did not deliver, in the
    /// edition's order.
    pub missing: Vec<ReleaseTrack>,
    /// The files delivered, in the manifest's order.
    pub files: Vec<DeliveredFile>,
}

/// The publications' state: one runs at a time, and an owner's or a
/// manager's retry or abandonment waits for the one in progress.
#[derive(Default)]
pub(in crate::services) struct Publications {
    running: Arc<tokio::sync::Mutex<()>>,
    /// A pass over the blocked publications is owed: set at boot, cleared by
    /// the first pass that completes, so a boot pass that failed is taken up
    /// again at the sweep's next tick.
    blocked_owed: std::sync::atomic::AtomicBool,
}

/// What a job's manifest delivered, or `None` for a job no manifest was
/// accepted for.
pub(super) async fn delivery_of(
    connection: &mut SqliteConnection,
    job_id: Uuid,
) -> Result<Option<JobDelivery>, ServiceError> {
    let rows = sqlx::query(
        "SELECT track_mbid, track_id FROM worker_publication_file \
         WHERE job_id = ? ORDER BY position",
    )
    .bind(job_id.to_string())
    .fetch_all(&mut *connection)
    .await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let files = rows
        .into_iter()
        .map(|row| {
            Ok(DeliveredFile {
                track_mbid: parse_id(&row.try_get::<String, _>("track_mbid")?)?,
                track_id: super::requests::optional_id(row.try_get("track_id")?)?,
            })
        })
        .collect::<Result<Vec<_>, ServiceError>>()?;
    let tracks = frozen_tracks(&mut *connection, job_id).await?;
    let delivered: std::collections::HashSet<Uuid> =
        files.iter().map(|file| file.track_mbid).collect();
    Ok(Some(JobDelivery {
        delivered: files.len() as i64,
        total: tracks.len() as i64,
        missing: tracks
            .into_iter()
            .filter(|track| !delivered.contains(&track.track_mbid))
            .collect(),
        files,
    }))
}

/// The tracklist frozen into a job at approval; empty for a job without one.
async fn frozen_tracks(
    connection: &mut SqliteConnection,
    job_id: Uuid,
) -> Result<Vec<ReleaseTrack>, ServiceError> {
    let payload: Option<String> =
        sqlx::query_scalar("SELECT payload_json FROM worker_job WHERE id = ?")
            .bind(job_id.to_string())
            .fetch_optional(&mut *connection)
            .await?
            .flatten();
    Ok(payload
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|payload| {
            serde_json::from_value::<ReleaseEdition>(payload["release"].clone()).ok()
        })
        .map(|edition| edition.tracks)
        .unwrap_or_default())
}

/// Checks a manifest's shape before anything is read: at least one file, no
/// more than an edition may list, and each file named one way.
pub(super) fn manifest_shape(manifest: Option<&[ManifestEntry]>) -> bool {
    manifest.is_some_and(|entries| {
        !entries.is_empty()
            && entries.len() <= TRACKS_MAX
            && entries
                .iter()
                .all(|entry| entry.session_id.is_some() != entry.track_id.is_some())
    })
}

impl DomainServices {
    /// Accepts a `succeeded` report's manifest and moves the job to
    /// `publishing`, in the report's transaction: the point of decision of
    /// RFC-033 decision 6. A revocation is ordered against it by the writer
    /// gate, and each order has one outcome: before it, the check below
    /// refuses and the attempt's files go; after it, the manifest publishes.
    pub(super) async fn enter_publishing(
        &self,
        mut tx: sqlx::Transaction<'_, sqlx::Sqlite>,
        worker: &WorkerIdentity,
        job_id: Uuid,
        attempt_id: Uuid,
        report: &JobReport,
        now: i64,
    ) -> Result<ReportAnswer, JobError> {
        if let Err(error) = held_delivery(&mut tx, worker, job_id, attempt_id, now).await {
            return Err(self.settle_refusal(tx, error).await);
        }
        let manifest = report.manifest.as_deref().unwrap_or_default();
        let tracks: std::collections::HashSet<Uuid> = frozen_tracks(&mut tx, job_id)
            .await?
            .into_iter()
            .map(|track| track.track_mbid)
            .collect();
        let library_id: String =
            sqlx::query_scalar("SELECT library_id FROM worker_job WHERE id = ?")
                .bind(job_id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        let mut named = std::collections::HashSet::new();
        let mut sessions = std::collections::HashSet::new();
        let mut held = std::collections::HashSet::new();
        // The bytes each entry names: a staged file and a track the library
        // holds can be the same file, which is delivered once.
        let mut files = std::collections::HashSet::new();
        for (position, entry) in manifest.iter().enumerate() {
            // A track of the frozen tracklist, and no track twice.
            if !tracks.contains(&entry.track_mbid) || !named.insert(entry.track_mbid) {
                return Err(ServiceError::Invalid.into());
            }
            let insert = sqlx::query(
                "INSERT INTO worker_publication_file \
                   (job_id, track_mbid, position, session_id, staged_path, relative_path, \
                    full_hash, track_id) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(job_id.to_string())
            .bind(entry.track_mbid.to_string())
            .bind(position as i64);
            match (entry.session_id, entry.track_id) {
                (Some(session_id), None) => {
                    // Staged by this attempt, still open, and listed once.
                    let row = sqlx::query(
                        "SELECT declared_hash, extension FROM worker_upload_session \
                         WHERE id = ? AND job_id = ? AND attempt_id = ? AND worker_id = ? \
                           AND closed_at IS NULL AND staged_at IS NOT NULL",
                    )
                    .bind(session_id.to_string())
                    .bind(job_id.to_string())
                    .bind(attempt_id.to_string())
                    .bind(worker.id.to_string())
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(row) = row.filter(|_| sessions.insert(session_id)) else {
                        return Err(ServiceError::Invalid.into());
                    };
                    let hash: String = row.try_get("declared_hash")?;
                    let extension: String = row.try_get("extension")?;
                    if !files.insert(hash.clone()) {
                        return Err(ServiceError::Invalid.into());
                    }
                    insert
                        .bind(session_id.to_string())
                        .bind(delivery_relative(session_id, &extension))
                        .bind(relative_final(&hash, &extension))
                        .bind(&hash)
                        .bind(None::<String>)
                        .execute(&mut *tx)
                        .await?;
                }
                (None, Some(track_id)) => {
                    // A track this library holds, available, and listed once.
                    let present: Option<String> = sqlx::query_scalar(
                        "SELECT full_hash FROM track \
                         WHERE id = ? AND library_id = ? AND is_available = 1",
                    )
                    .bind(track_id.to_string())
                    .bind(&library_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(hash) = present.filter(|_| held.insert(track_id)) else {
                        return Err(ServiceError::Invalid.into());
                    };
                    if !files.insert(hash) {
                        return Err(ServiceError::Invalid.into());
                    }
                    insert
                        .bind(None::<String>)
                        .bind(None::<String>)
                        .bind(None::<String>)
                        .bind(None::<String>)
                        .bind(track_id.to_string())
                        .execute(&mut *tx)
                        .await?;
                }
                _ => return Err(ServiceError::Invalid.into()),
            }
        }
        sqlx::query(
            "UPDATE worker_job SET state = 'publishing', reported_attempt_id = ?, report_json = ?, \
               lease_expires_at = NULL, error_code = NULL, error_detail = ?, updated_at = ? \
             WHERE id = ? AND state IN ('claimed', 'delivering')",
        )
        .bind(attempt_id.to_string())
        .bind(serde_json::to_string(report).map_err(|_| ServiceError::Invalid)?)
        .bind(&report.detail)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "publishing",
            JobActor::worker(worker.id, &attempt_id.to_string()),
            serde_json::json!({ "delivered": manifest.len(), "total": tracks.len() }),
            now,
        )
        .await?;
        tx.commit().await?;
        // What the attempt staged and left out of the manifest goes; what it
        // listed is published.
        self.spawn_delivery_cleanup();
        self.spawn_publications(false);
        Ok(ReportAnswer {
            job_id,
            state: "publishing".to_owned(),
        })
    }
}
