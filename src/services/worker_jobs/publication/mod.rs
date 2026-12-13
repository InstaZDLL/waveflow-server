//! Publishing what a job delivered (RFC-033 decision 6, second half).
//!
//! A worker reports `succeeded` with a **manifest**: the files it staged and,
//! for a release, the track of the frozen edition each one is. Accepting it is
//! the point of decision. One transaction under the writer gate re-checks
//! everything a delivery call re-checks, records the manifest, which reserves
//! the final path of every file in it, and moves the job to `publishing`.
//! From then the files are the library's: the lease no longer applies, no
//! cleanup touches them, and the server publishes exactly that manifest,
//! through a restart if need be (`publish`). The acceptance is `accept`.
//!
//! A publication that cannot go on, because a final path holds other bytes or
//! the disk refuses, stays `publishing` and says why. It is tried again at
//! boot, and an owner or a manager can retry or abandon it (`actions`).

use super::*;

mod accept;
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
    /// The jobs a pass failed for and has not dealt with, each with how many
    /// passes in a row it failed for a cause that may pass. The next pass
    /// takes them again, a blocked one included. In memory: a restart counts
    /// again, and its pass takes every blocked one.
    failures: std::sync::Mutex<std::collections::HashMap<Uuid, u8>>,
    /// The jobs an abandonment is under way for.
    abandoning: std::sync::Mutex<std::collections::HashSet<Uuid>>,
}

impl Publications {
    /// Counts one more failed pass of `job_id`, and returns how many in a row.
    fn failed_again(&self, job_id: Uuid) -> u8 {
        let mut failures = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = failures.entry(job_id).or_insert(0);
        *count = count.saturating_add(1);
        *count
    }

    /// Keeps `job_id` for the next pass, its count as it stands: it failed,
    /// and that could not be written on it.
    fn undealt_with(&self, job_id: Uuid) {
        self.failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(job_id)
            .or_insert(0);
    }

    /// Whether a pass failed for `job_id` and has not dealt with it since.
    fn owed(&self, job_id: Uuid) -> bool {
        self.failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&job_id)
    }

    /// Forgets the failed passes of a job that ran, or was blocked.
    fn ran(&self, job_id: Uuid) {
        self.failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&job_id);
    }
}

/// An abandonment under way, for as long as this is held.
struct Abandoning {
    publications: Arc<Publications>,
    job_id: Uuid,
}

impl Abandoning {
    /// `None` when one is already under way for that job.
    fn begin(publications: &Arc<Publications>, job_id: Uuid) -> Option<Self> {
        publications
            .abandoning
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(job_id)
            .then(|| Self {
                publications: Arc::clone(publications),
                job_id,
            })
    }
}

impl Drop for Abandoning {
    fn drop(&mut self) {
        self.publications
            .abandoning
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.job_id);
    }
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
