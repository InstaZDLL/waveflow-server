//! The work external workers do (RFC-033 decisions 3 to 5).
//!
//! - **Grants** (`grants`): what a library's owner or manager lets each worker
//!   do there, and what that library lets happen to a new job of each kind.
//! - **Requests** (`requests`): what a member asks for; several requests share
//!   one job.
//! - **Decisions** (`decisions`): an owner or a manager approves, refuses or
//!   cancels a job, and approving a release freezes its edition, which the
//!   server reads from MusicBrainz itself (`edition`).
//! - **The worker's side** (`claim`): claim, heartbeat, report. Every call
//!   names its attempt, and checks again that the capability is declared,
//!   granted and still held.
//! - **Delivery** (`delivery`): the receiving sessions an attempt opens, the
//!   files it stages, and what clears them once the attempt is over.
//! - **Publication** (`publication`): the manifest a `succeeded` report
//!   carries, the point of decision that accepts it, and the publication of
//!   the job's files together.
//! - **The sweep** (`sweep`): a lease that ran out, an attempt past its limit,
//!   the files of an attempt that ended, the publications waiting and the
//!   jobs a library approves on its own.
//!
//! **A job's date only grows.** Every statement that writes a job dates it
//! `MAX(updated_at + 1, now)`, never plainly `now`: a writer reads the clock
//! before it waits for the writer's turn, and two writes can fall in one
//! millisecond. A client holds several readings of a job taken a moment apart
//! and tells the later one by this date, so it must be one no write moves
//! back or leaves where it was. A new statement does the same, and a test
//! reads the sources to hold it to that. What a job shows of other rows is
//! not dated by it: who asked, which the two counts of requests tell, and
//! the worker's name, which nothing does.

use super::*;
use crate::storage::database::worker_jobs::{
    abandon_if_unrequested, end_attempt, job_event, JobActor,
};

/// The kinds that end in files, as SQL reads them: the list a `NOT IN` takes.
/// Held to [`DELIVERING_JOB_KINDS`] by a test, since sqlx takes literals only.
macro_rules! delivering_kinds_sql {
    () => {
        "('acquire.release')"
    };
}

/// Whether a list of capabilities — a library's grant, or what a worker
/// declared — covers a job of a kind to its end: `job:<kind>`, and
/// `library:deliver` beside it when the kind ends in files. `$capabilities`
/// is the JSON column holding the list, `$kind` the column holding the kind.
///
/// The one rule the claim and `GET /api/v2/capabilities` both read: a job is
/// handed to a worker, and a kind offered to a member, only where the
/// delivery that ends it would be taken.
macro_rules! covers_kind_sql {
    ($capabilities:literal, $kind:literal) => {
        concat!(
            "(EXISTS (SELECT 1 FROM json_each(",
            $capabilities,
            ") c WHERE c.value = 'job:' || ",
            $kind,
            ") AND (",
            $kind,
            " NOT IN ",
            delivering_kinds_sql!(),
            " OR EXISTS (SELECT 1 FROM json_each(",
            $capabilities,
            ") c WHERE c.value = 'library:deliver')))"
        )
    };
}

/// The library's half of the same rule: a kind that ends in files needs a
/// library that accepts uploads. `$accepts` is its `accepts_uploads` column.
macro_rules! takes_kind_sql {
    ($accepts:literal, $kind:literal) => {
        concat!(
            "(",
            $kind,
            " NOT IN ",
            delivering_kinds_sql!(),
            " OR ",
            $accepts,
            " = 1)"
        )
    };
}

mod automatic;
mod catalogue;
pub(in crate::services) use automatic::Unanswered;
mod claim;
mod decisions;
mod delivery;
mod edition;
mod grants;
mod offered;
mod publication;
mod requests;
mod sweep;

pub use catalogue::{
    CatalogueEdition, CatalogueQuery, CatalogueRelease, CatalogueReleaseGroup, CatalogueReleases,
    CATALOGUE_SEARCH_BUDGET, CATALOGUE_SEARCH_MAX,
};
pub(in crate::services) use catalogue::{CatalogueQuestion, CatalogueSearches};
pub use claim::{HeartbeatAnswer, JobProgress, JobReport, ReportAnswer, WorkerJob, CLAIM_WAIT_MAX};
pub use decisions::{JobDetail, JobEvent, JobPage, JobRequest, JobSummary, JobWorker};
pub(in crate::services) use delivery::{reserved_uploads, DeliveryCleanup};
pub use delivery::{
    DeliveryDecision, DeliveryOffers, DeliverySession, DeliveryVerdict, StagedFile,
    DELIVERY_CEILING_RELEASE,
};
pub use edition::APPROVAL_LOOKUP_BUDGET;
pub use grants::{JobPolicy, LibraryWorker};
pub(in crate::services) use offered::WorkersHeard;
pub use offered::{LibraryRequestKinds, RequestCapabilities, RequestableKind};
pub(in crate::services) use publication::Publications;
pub use publication::{DeliveredFile, JobDelivery, ManifestEntry};
pub use requests::{NewRequest, RequestJob, RequestPage, WorkerRequestView};
pub use sweep::JobSweep;

/// The kind that fetches one edition of a record (RFC-033 decision 4).
pub const KIND_ACQUIRE_RELEASE: &str = "acquire.release";

/// The job kinds a library may turn on and a member may ask for in this
/// release. The others the protocol names wait for the steps that bring them.
pub const OFFERED_JOB_KINDS: &[&str] = &[KIND_ACQUIRE_RELEASE];

/// The job kinds that end in a delivery (RFC-033 decision 6): the worker
/// hands files over, so a job of one is given only to a worker that declares
/// and is granted `library:deliver`, in a library that accepts uploads. A
/// kind that delivers nothing, when one comes, is left out of this list and
/// asks for its own capability alone.
pub const DELIVERING_JOB_KINDS: &[&str] = &[KIND_ACQUIRE_RELEASE];

/// How long an attempt holds its job between two heartbeats (RFC-033 decision
/// 5). A worker heartbeats every half of it.
pub const JOB_LEASE: std::time::Duration = std::time::Duration::from_secs(120);

/// How long one attempt may run, heartbeats or not, before it ends `failed`
/// with `timed_out` (RFC-033 decision 5).
pub const JOB_ATTEMPT_LIMIT: std::time::Duration = std::time::Duration::from_millis(
    crate::storage::database::worker_jobs::JOB_ATTEMPT_LIMIT_MS as u64,
);

/// How many live requests one member may have in one library at once.
pub const MAX_LIVE_REQUESTS: i64 = 20;

/// The phases a heartbeat may report (RFC-033 decision 5).
pub const JOB_PHASES: &[&str] = &["searching", "downloading", "converting", "delivering"];

/// The error codes a report may carry (RFC-033 decision 5).
pub const JOB_ERROR_CODES: &[&str] = &[
    "unavailable",
    "quality_unavailable",
    "rejected_content",
    "timed_out",
    "internal",
];

const TEXT_MAX_CHARS: usize = 200;
const NOTE_MAX_CHARS: usize = 500;
const TRACK_TITLE_MAX_CHARS: usize = 300;
const TRACKS_MAX: usize = 500;
const DETAIL_MAX_CHARS: usize = 1000;

/// Why a job operation was refused, beyond what every service can answer.
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error(transparent)]
    Service(#[from] ServiceError),
    /// The attempt named is not the job's any more: its lease ran out, it was
    /// released, or another attempt holds the job. The worker drops the job.
    #[error("the attempt is no longer the job's")]
    AttemptEnded,
    /// The job was cancelled or refused while the attempt ran. The worker
    /// stops.
    #[error("the job was stopped")]
    JobStopped,
    /// The worker has not said `hello` under the token it presents, so it
    /// has declared nothing it could claim.
    #[error("the worker has not said hello")]
    HelloRequired,
    /// The library does not let this kind be asked for.
    #[error("this kind of job is off in this library")]
    KindOff,
    /// The member already has as many live requests in the library as one
    /// may.
    #[error("too many live requests")]
    RequestLimit,
    /// The edition an approval names belongs to another release group than
    /// the one the request named.
    #[error("the edition is not of the release group asked for")]
    EditionNotInGroup,
    /// MusicBrainz could not be asked, or answered nothing usable: the
    /// approval waits until it can be.
    #[error("MusicBrainz cannot be reached")]
    CatalogueUnavailable,
    /// The library does not grant this worker `library:deliver`.
    #[error("the library does not take deliveries from this worker")]
    DeliveryNotGranted,
    /// The library has stopped accepting uploads.
    #[error("the library does not accept uploads")]
    LibraryClosed,
}

impl From<sqlx::Error> for JobError {
    fn from(error: sqlx::Error) -> Self {
        Self::Service(ServiceError::Database(error))
    }
}

/// One track of a frozen edition, as MusicBrainz lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ReleaseTrack {
    /// The MusicBrainz track: this place on this edition, unique within it.
    /// A delivery names the track it brings by this identifier.
    pub track_mbid: Uuid,
    /// The MusicBrainz recording, which one edition may list more than once.
    pub recording_mbid: Uuid,
    /// The medium, from one; one when absent.
    #[serde(default = "first_disc")]
    pub disc: i64,
    /// Its place on the medium, from one.
    pub position: i64,
    pub title: String,
    #[serde(default)]
    pub length_ms: Option<i64>,
}

fn first_disc() -> i64 {
    1
}

/// The edition an approval freezes into a release job (RFC-033 decision 4),
/// as the server read it from MusicBrainz: the worker fetches this one and no
/// other, and a delivery is checked against this tracklist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ReleaseEdition {
    /// The MusicBrainz release.
    pub release_mbid: Uuid,
    pub title: String,
    pub artist: String,
    pub tracks: Vec<ReleaseTrack>,
}

/// A page of a list ordered newest first: at most `limit` rows after the
/// cursor a previous page handed back.
#[derive(Debug, Clone, Copy)]
pub struct Page {
    limit: i64,
    after: Option<(i64, Uuid)>,
}

/// How many rows a page holds when the caller names no figure, and at most.
pub const PAGE_DEFAULT: i64 = 100;
pub const PAGE_MAX: i64 = 200;

impl Page {
    /// Reads a page from what a caller sent: a limit from one to two hundred,
    /// a hundred when absent, and the cursor of the page before, if any.
    pub fn parse(limit: Option<i64>, cursor: Option<&str>) -> Result<Self, ServiceError> {
        let limit = limit.unwrap_or(PAGE_DEFAULT);
        if !(1..=PAGE_MAX).contains(&limit) {
            return Err(ServiceError::Invalid);
        }
        let after = match cursor {
            None => None,
            Some(cursor) => {
                let (at, id) = cursor.split_once('~').ok_or(ServiceError::Invalid)?;
                Some((
                    at.parse().map_err(|_| ServiceError::Invalid)?,
                    id.parse().map_err(|_| ServiceError::Invalid)?,
                ))
            }
        };
        Ok(Self { limit, after })
    }

    /// The bounds the cursor sets, both `None` on the first page.
    fn after_bounds(&self) -> (Option<i64>, Option<String>) {
        match self.after {
            Some((at, id)) => (Some(at), Some(id.to_string())),
            None => (None, None),
        }
    }

    /// Drops the row fetched past the limit, and names the cursor of the next
    /// page when there was one.
    fn next<T>(&self, rows: &mut Vec<T>, key: impl Fn(&T) -> (i64, Uuid)) -> Option<String> {
        if rows.len() as i64 <= self.limit {
            return None;
        }
        rows.truncate(self.limit as usize);
        rows.last().map(|row| {
            let (at, id) = key(row);
            format!("{at}~{id}")
        })
    }
}

/// Trims a display text and holds it to one line of bounded length.
fn display_text(value: &str, max: usize) -> Result<String, ServiceError> {
    let value = value.trim();
    if (1..=max).contains(&value.chars().count()) && !value.chars().any(char::is_control) {
        Ok(value.to_owned())
    } else {
        Err(ServiceError::Invalid)
    }
}

/// A free note: bounded, line breaks allowed, no other control character.
fn note_text(value: &str) -> Result<String, ServiceError> {
    let value = value.trim();
    if value.chars().count() <= NOTE_MAX_CHARS
        && !value.chars().any(|c| c.is_control() && c != '\n')
    {
        Ok(value.to_owned())
    } else {
        Err(ServiceError::Invalid)
    }
}

/// Checks an edition's shape and returns it trimmed: bounded however many
/// tracks MusicBrainz lists, every place on it once. The worker reads it, never
/// writes it.
fn validated_edition(edition: &ReleaseEdition) -> Result<ReleaseEdition, ServiceError> {
    if edition.tracks.is_empty() || edition.tracks.len() > TRACKS_MAX {
        return Err(ServiceError::Invalid);
    }
    // Grown as the tracks are read rather than sized from the request: the
    // count is bounded above, but nothing is reserved on a caller's word.
    let mut places = std::collections::HashSet::new();
    let mut tracks = Vec::new();
    for track in &edition.tracks {
        if !(1..=99).contains(&track.disc)
            || !(1..=999).contains(&track.position)
            || !places.insert((track.disc, track.position))
            || track
                .length_ms
                .is_some_and(|length| !(0..=24 * 3_600_000).contains(&length))
        {
            return Err(ServiceError::Invalid);
        }
        tracks.push(ReleaseTrack {
            title: display_text(&track.title, TRACK_TITLE_MAX_CHARS)?,
            ..track.clone()
        });
    }
    Ok(ReleaseEdition {
        release_mbid: edition.release_mbid,
        title: display_text(&edition.title, TEXT_MAX_CHARS)?,
        artist: display_text(&edition.artist, TEXT_MAX_CHARS)?,
        tracks,
    })
}

/// The caller's standing on a library for what only its owner or manager may
/// do: grant a worker, set a policy, decide a job. Anything less — a listener,
/// a stranger, a library that does not exist — is `Forbidden`, which the
/// surface blurs onto 404 with the rest. Read on the write's own connection,
/// so a role withdrawn while the call waited counts.
async fn require_steward(
    connection: &mut SqliteConnection,
    actor_id: Uuid,
    library_id: Uuid,
) -> Result<(), ServiceError> {
    let role: Option<String> = sqlx::query_scalar(
        "SELECT m.role FROM library_member m JOIN account a ON a.id = m.user_id \
         WHERE m.library_id = ? AND m.user_id = ? AND a.disabled = 0",
    )
    .bind(library_id.to_string())
    .bind(actor_id.to_string())
    .fetch_optional(connection)
    .await?;
    match role.as_deref() {
        Some("owner" | "manager") => Ok(()),
        _ => Err(ServiceError::Forbidden),
    }
}

/// An audit row about a library's dealings with workers, in the transaction of
/// the change (RFC-033 decision 10).
async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    actor_id: Uuid,
    kind: &str,
    subject_id: Uuid,
    details: serde_json::Value,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at, details_json) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(actor_id.to_string())
    .bind(kind)
    .bind(subject_id.to_string())
    .bind(now)
    .bind(details.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Reads a JSON list of strings stored in a column, empty when malformed.
fn string_list(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn parse_id(value: &str) -> Result<Uuid, ServiceError> {
    value.parse().map_err(|_| ServiceError::Invalid)
}

impl DomainServices {
    /// Wakes the workers waiting on an empty claim: a job was queued, or an
    /// attempt ended and put its job back.
    pub(super) fn wake_claims(&self) {
        self.job_queued.notify_waiters();
    }

    /// After a write that may have ended attempts: the claims waiting look
    /// again for a job it put back, and the files the attempts were handed
    /// are cleared now rather than at the next tick of the sweep.
    pub(in crate::services) fn attempts_ended(&self) {
        self.wake_claims();
        self.spawn_delivery_cleanup();
    }
}

#[cfg(test)]
mod tests;
