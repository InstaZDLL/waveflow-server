//! Completing the library from MusicBrainz (RFC-032): the client every caller
//! shares, the pass that compares each album with a release, and what a
//! library's owner and managers decide of it.
//!
//! **Nothing is filled in without being accepted**, unless the operator set
//! `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`. A match then gives an album the genres
//! and the dates its files leave empty, and can be taken back whole: the rule
//! of what shows, and of what is left alone, is in `storage::catalog::fills`.
//!
//! **Two switches, read where they matter.** The operator's
//! `WAVEFLOW_MUSICBRAINZ` allows the engine on the instance, and an owner or a
//! manager enrols each library (decision 2). The first is fixed for the life
//! of the process; the second is read before an album is asked about and again
//! under the writer gate before anything is recorded. The client being there
//! proves neither: external workers build it too.
//!
//! **The parts that decide are the core's** (decision 1). `album` reads a
//! local album as the matcher takes it, `pass` asks
//! `waveflow_core::enrichment::resolve`, `record` writes what comes of it,
//! `review` is what people decide, and no threshold is written here.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sqlx::{Sqlite, Transaction};
use tokio::sync::watch;

use super::credit_decisions::curated_library;
use super::*;
use crate::config::{MusicBrainzFields, MusicBrainzSettings};
use crate::remote::musicbrainz::MusicBrainz;

mod album;
mod artist_review;
mod artists;
mod cover;
mod credits;
mod pass;
mod plan;
mod reads;
mod record;
mod review;

pub use artist_review::{ArtistRead, EnrichmentArtist, EnrichmentArtistCounts, MusicBrainzArtist};
pub use artists::ArtistDecisionState;
pub use pass::EnrichmentPass;
pub use review::ReviewError;

/// Where an album stands with MusicBrainz (decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AlbumDecisionState {
    /// The release's fields are filled in.
    Applied,
    /// The evidence leaves no doubt: the titles and the artists agree and
    /// every track pairs, or the files name the release and every track pairs.
    Confident,
    /// Plausible, and for someone to decide.
    Pending,
    /// Someone said no.
    Rejected,
    /// MusicBrainz has nothing worth proposing. Asked again after thirty days.
    NoMatch,
}

impl AlbumDecisionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Confident => "confident",
            Self::Pending => "pending",
            Self::Rejected => "rejected",
            Self::NoMatch => "no_match",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Applied,
            Self::Confident,
            Self::Pending,
            Self::Rejected,
            Self::NoMatch,
        ]
        .into_iter()
        .find(|state| state.as_str() == value)
    }
}

/// One library's enrichment at a glance (decision 10).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EnrichmentStatus {
    /// Whether the operator allows the enrichment on this server
    /// (`WAVEFLOW_MUSICBRAINZ`).
    pub available: bool,
    /// Whether this library is enrolled: its album titles and artist names may
    /// be sent to MusicBrainz.
    pub enabled: bool,
    /// The fields the operator lets a match fill, of `genres`, `dates`,
    /// `covers` and `credits`.
    pub fields: Vec<&'static str>,
    /// Whether a match that leaves no doubt is applied without asking
    /// (`WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`).
    pub auto_apply: bool,
    /// Whether a pass is comparing albums. There is one for the whole server,
    /// so they may be another library's.
    pub running: bool,
    /// Whether a pass was asked for and has not begun, or was stopped by a scan
    /// with albums left: the server takes it up once no scan is running.
    pub queued: bool,
    /// When the running pass began; `null` unless one is running.
    pub pass_started_at: Option<i64>,
    /// Whether the last pass found MusicBrainz down: it failed five albums in a
    /// row, or every one it was asked about. What was not reached waits for the
    /// next pass. Albums that had failed before do not count, since some always
    /// do.
    pub unreachable: bool,
    pub albums: EnrichmentAlbumCounts,
    pub artists: EnrichmentArtistCounts,
}

/// How many of a library's albums are in each state. Only albums with a track
/// still there are counted, as everywhere albums are listed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct EnrichmentAlbumCounts {
    pub total: i64,
    /// Not compared yet.
    pub undecided: i64,
    pub applied: i64,
    pub confident: i64,
    /// The latest change among the `confident` ones, to be sent back when they
    /// are accepted together: one that changed since is not accepted unseen.
    /// `null` when there is none.
    pub confident_as_of: Option<i64>,
    /// Of the `confident` ones, those accepted together whose turn has not
    /// come yet.
    pub accepting: i64,
    pub pending: i64,
    pub rejected: i64,
    pub no_match: i64,
}

/// One album, and what the engine found for it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EnrichmentAlbum {
    pub album_id: Uuid,
    pub title: String,
    pub artist: Option<String>,
    pub year: Option<i64>,
    pub artwork_hash: Option<String>,
    /// The album's available tracks.
    pub track_count: i64,
    pub state: AlbumDecisionState,
    /// Why an album that could have been sure waits for someone:
    /// `no_longer_confident` when it was confident or applied and no longer
    /// is, `dated_earlier` when its files date it from before the record came
    /// out, which is often another record of the same title. `null` otherwise.
    pub pending_reason: Option<String>,
    /// How well the album and the release agree, from 0 to 1; `null` without a
    /// match.
    pub score: Option<f64>,
    /// How many of the album's tracks are paired with one of the release's.
    pub paired_tracks: i64,
    /// Whether the files carry this release's identifier, which makes it
    /// confident as soon as every track pairs.
    pub named_by_files: bool,
    /// `null` when nothing was found.
    pub release: Option<EnrichmentRelease>,
    /// Whether a match has filled something of the album, so that it can be
    /// taken back. It can be so in any state, of an earlier match than
    /// `release`.
    pub filled: bool,
    /// Whether a track of the album that is there carries a credit `release`
    /// gave it. What that release would give is `release.credited_tracks`;
    /// this is what it gave, which is later for an album applied before
    /// credits were kept. Credits an earlier release left on a track, which
    /// stay while `credits` is left out, are not this one's and do not count.
    pub credited: bool,
    /// Whether it was accepted with the library's other confident albums, and
    /// waits for its turn.
    pub accepting: bool,
    /// When someone accepted or refused it, or the server applied it; `null`
    /// while nobody has.
    pub decided_at: Option<i64>,
    /// When the album was last compared.
    pub compared_at: i64,
    /// Whether the album has changed since, in something the comparison reads.
    /// `state`, `pending_reason`, `score`, `named_by_files` and `release` are
    /// then about the album as it was, until a pass compares it again, which a
    /// `rejected` one waits for someone to ask.
    pub outdated: bool,
}

/// The release an album was matched with, as MusicBrainz described it then.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct EnrichmentRelease {
    pub id: String,
    pub release_group_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub track_count: Option<i64>,
    /// When this edition came out: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`.
    pub date: Option<String>,
    pub country: Option<String>,
    /// The date a match fills: when the record first came out, whatever the
    /// edition, or this edition's own when MusicBrainz does not say.
    pub original_release_date: Option<String>,
    /// The genres a match fills, at most three.
    pub genres: Vec<String>,
    /// On how many of the album's tracks this release credits somebody, as
    /// it was when the server last read it for them. `null` when it has not
    /// since it keeps credits: it then says nothing either way.
    pub credited_tracks: Option<i64>,
}

/// The engine's own state, shared by every clone of [`DomainServices`].
#[derive(Clone)]
pub(super) struct EnrichmentRuntime(Arc<EnrichmentInner>);

struct EnrichmentInner {
    /// `WAVEFLOW_MUSICBRAINZ`, and nothing else: the client is also built for
    /// external workers, and its being there allows no pass.
    available: bool,
    fields: MusicBrainzFields,
    /// `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`.
    auto_apply: bool,
    /// Moves when a pass is asked for. A count rather than a notification, so
    /// a pass already running can see that it was asked again, and a request
    /// it has honoured does not start another.
    asked: watch::Sender<u64>,
    /// How many of those requests a pass has read what is due since.
    planned: AtomicU64,
    pass: Mutex<PassState>,
    /// The albums whose last turn failed, and how: the
    /// next plan puts them last.
    failed: Mutex<HashMap<String, Failure>>,
    failures: AtomicU64,
    /// The artists whose last turn failed, and when among all failures: asked
    /// about after the others, the longest ago first, so that those
    /// MusicBrainz always fails for never stand in front of the rest.
    failed_artists: Mutex<HashMap<String, u64>>,
    /// The library that had the last turn, after when it was created. Kept from
    /// one pass to the next, so that one cut short does not start over with the
    /// same library.
    served: Mutex<Option<(i64, String)>>,
    /// How many times libraries were taken out, and at which of them each last
    /// was. An answer asked for before a library left is not recorded after it
    /// came back: the consent it was asked under was withdrawn.
    leavings: AtomicU64,
    left: Mutex<HashMap<String, u64>>,
}

/// An album's last turn, when it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Failure {
    /// Among all failures: the longest ago is asked about first.
    order: u64,
    /// Whether MusicBrainz failed it the last time it was asked about it. Only
    /// then does its failing again say nothing new of MusicBrainz.
    by_service: bool,
}

#[derive(Default, Clone, Copy)]
struct PassState {
    started_at: Option<i64>,
    unreachable: bool,
    /// Stopped by a scan before it was done, to go on after it.
    held: bool,
}

/// The engine as a status says it, read at one moment.
#[derive(Clone, Copy)]
struct EngineNow {
    queued: bool,
    pass: PassState,
}

impl EnrichmentRuntime {
    pub(super) fn new(settings: &MusicBrainzSettings) -> Self {
        Self(Arc::new(EnrichmentInner {
            available: settings.enabled,
            fields: settings.fields,
            auto_apply: settings.auto_apply,
            asked: watch::Sender::new(0),
            planned: AtomicU64::new(0),
            pass: Mutex::new(PassState::default()),
            failed: Mutex::default(),
            failures: AtomicU64::new(0),
            failed_artists: Mutex::default(),
            served: Mutex::default(),
            leavings: AtomicU64::new(0),
            left: Mutex::default(),
        }))
    }

    fn ask(&self) {
        self.0.asked.send_modify(|count| *count += 1);
    }

    /// A pass has read what is due, having been asked `count` times by then, or
    /// has given up on reading it: nothing waits for it either way.
    fn planned(&self, count: u64) {
        self.0.planned.store(count, Ordering::SeqCst);
        self.pass().held = false;
    }

    /// What the pass is doing. To be read before the counts it moves, and
    /// before the transaction that reads them has its snapshot: a pass that
    /// ends in between is then still said to be running, beside counts that may
    /// be its last, and whoever asked asks again. The other way round it would
    /// be over, beside counts from before it was.
    fn now(&self) -> EngineNow {
        // In this order: one that begins in between is queued, running or
        // both, and never neither.
        let queued = self.queued();
        EngineNow {
            queued,
            pass: *self.pass(),
        }
    }

    /// Whether a pass is to begin, or to go on, once no scan runs.
    fn queued(&self) -> bool {
        self.pass().held || *self.0.asked.borrow() > self.0.planned.load(Ordering::SeqCst)
    }

    fn failed(&self) -> std::sync::MutexGuard<'_, HashMap<String, Failure>> {
        self.0
            .failed
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// Records that an album's turn failed, and whether MusicBrainz failed it:
    /// `None` when it was not asked, which leaves what was known of it. Says
    /// whether MusicBrainz had already failed it the last time it was asked.
    fn note_failure(&self, album_id: &str, by_service: Option<bool>) -> bool {
        let order = self.0.failures.fetch_add(1, Ordering::Relaxed);
        let mut failed = self.failed();
        let before = failed
            .get(album_id)
            .is_some_and(|failure| failure.by_service);
        let by_service = by_service.unwrap_or(before);
        failed.insert(album_id.to_owned(), Failure { order, by_service });
        before
    }

    /// Records that an album is still owed its credits because its release
    /// was refused: it comes after the others next time, as one that failed
    /// does, and is no sign that MusicBrainz is down.
    fn owes(&self, album_id: &str) -> bool {
        self.note_failure(album_id, Some(false))
    }

    fn served(&self) -> std::sync::MutexGuard<'_, Option<(i64, String)>> {
        self.0
            .served
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn artist_failed(&self, artist_id: &str) {
        let order = self.0.failures.fetch_add(1, Ordering::Relaxed);
        self.failed_artists().insert(artist_id.to_owned(), order);
    }

    fn failed_artists(&self) -> std::sync::MutexGuard<'_, HashMap<String, u64>> {
        self.0
            .failed_artists
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn forget_failure(&self, album_id: &str) {
        self.failed().remove(album_id);
    }

    /// Forgets every failure but those of the albums in `due`. An album that is
    /// gone, or that its tags now name another, will have no turn to clear its
    /// own; one that is only away loses its place behind the others, and takes
    /// it back if it fails again.
    fn keep_failures(&self, due: &HashSet<&str>) {
        self.failed().retain(|id, _| due.contains(id.as_str()));
    }

    fn leavings(&self) -> u64 {
        self.0.leavings.load(Ordering::SeqCst)
    }

    /// Called under the writer gate, which whoever asks [`Self::left_since`]
    /// before writing holds too.
    fn library_left(&self, library_id: &str) {
        let count = self.0.leavings.fetch_add(1, Ordering::SeqCst) + 1;
        self.left().insert(library_id.to_owned(), count);
    }

    /// Whether the library was taken out after `leavings` was read.
    fn left_since(&self, library_id: &str, leavings: u64) -> bool {
        self.left()
            .get(library_id)
            .is_some_and(|count| *count > leavings)
    }

    fn left(&self) -> std::sync::MutexGuard<'_, HashMap<String, u64>> {
        self.0
            .left
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn pass(&self) -> std::sync::MutexGuard<'_, PassState> {
        self.0
            .pass
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

impl DomainServices {
    /// Places the client built from the operator's settings at boot. Until
    /// then the services hold a disabled one, so a test that never calls this
    /// sends nothing.
    pub fn use_musicbrainz(&self, client: MusicBrainz) {
        *self
            .musicbrainz
            .write()
            .unwrap_or_else(|poison| poison.into_inner()) = client;
    }

    /// The client in use: disabled unless the operator set
    /// `WAVEFLOW_MUSICBRAINZ` or let workers in. Every caller shares its one
    /// pacer.
    pub fn musicbrainz(&self) -> MusicBrainz {
        self.musicbrainz
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
}

#[cfg(test)]
mod tests;
