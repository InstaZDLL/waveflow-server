//! The album pass (RFC-032 decisions 4 and 5): one album after another, asked
//! about with nothing held, then recorded in one short transaction if it is
//! still the album that was asked about.
//!
//! **It applies only what it was told to**: every sure match when the operator
//! set `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`, and those a manager accepted
//! together. The rest is recorded and waits. `record` does the writing.

use std::collections::{HashMap, VecDeque};

use sqlx::SqliteConnection;
use waveflow_core::enrichment::{extract::year_of, matching::Verdict, resolve};
use waveflow_core::metadata::musicbrainz::{is_mbid, MusicBrainzClient};
use waveflow_core::metadata::LookupError;

use super::album::{load_albums, Album};
use super::credits::credits_owed;
use super::record::{self, Decided, Finding};
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;
use crate::services::quality::scan_finished;

/// A `no_match` is asked about again after this long: the catalogue grows.
pub(super) const NO_MATCH_RETRY_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// Failures in a row after which a pass ends: the service is down, and asking
/// about a thousand more albums changes nothing.
const MAX_CONSECUTIVE_FAILURES: usize = 5;

/// How many albums are read at a time to see whether their signature moved.
const PAGE: usize = 200;

/// How long a pass waits before reading again what is due, after the database
/// refused to say.
const PLAN_RETRY: std::time::Duration = std::time::Duration::from_secs(1);

/// What one pass did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EnrichmentPass {
    /// Filled in, or extended to the tracks an applied album has gained.
    pub applied: usize,
    /// Applied before credits were kept, and given them now: nothing else of
    /// such an album is looked at again.
    pub credited: usize,
    pub confident: usize,
    pub pending: usize,
    pub no_match: usize,
    /// Answers thrown away: the album, its library or its decision changed
    /// while MusicBrainz was being asked.
    pub dropped: usize,
    pub failed: usize,
    /// MusicBrainz is taken to be down, as the status says it.
    pub unreachable: bool,
}

/// A stored decision, as far as a pass needs it. Read before asking and again
/// before writing: any difference drops the answer.
#[derive(Debug, Clone)]
pub(super) struct Recorded {
    pub state: AlbumDecisionState,
    pub signature: String,
    pub release_id: Option<String>,
    pub compared_at: i64,
    pub updated_at: i64,
    /// The release was compared as the one the files name.
    pub named_by_files: bool,
    /// The year the release's record first came out.
    pub first_year: Option<i64>,
    /// It waits because its files date it from before that.
    pub dated_earlier: bool,
    pub decided: Decided,
    /// Who accepted it with every other confident album of the library, while
    /// it waits for its turn.
    pub accept_asked_by: Option<String>,
    /// Its credits are as its release gives them.
    pub credits_settled: bool,
}

impl Recorded {
    /// Whether files of that year are older than the record. A release they
    /// name is not doubted over it: a tagger knew which one it was.
    fn newer_than(&self, file_year: Option<i64>) -> bool {
        !self.named_by_files
            && file_year
                .zip(self.first_year)
                .is_some_and(|(file, first)| file < first)
    }

    /// Whether `album` still names the release this decision is about. One
    /// MusicBrainz has merged into another answers to both, and only the
    /// decision says the files' is the same.
    pub(super) fn is_named_by(&self, album: &Album) -> bool {
        album.tagged_release.is_some()
            && (album.tagged_release == self.release_id
                || (self.named_by_files && self.signature == album.signature))
    }
}

impl PartialEq for Recorded {
    /// The rest is not compared: it moves with `updated_at`.
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
            && self.signature == other.signature
            && self.release_id == other.release_id
            && self.compared_at == other.compared_at
            && self.updated_at == other.updated_at
            && self.accept_asked_by == other.accept_asked_by
            && self.credits_settled == other.credits_settled
    }
}

/// What a due album is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ask {
    /// The release its files name, else a search.
    Anew,
    /// Whether it still fits the release it was matched with.
    StillFits(String),
    /// What that release credits its tracks with, and nothing else: the
    /// decision is not weighed again.
    Credits(String),
}

/// Whether an album is due, and for what (decision 4). `auto_apply` is the
/// operator's: a confident album is then due to be applied, as one a manager
/// accepted is. So is one its files' year has come to contradict, or no longer
/// does: whatever was decided of the others stands whatever their year.
pub(super) fn due(
    signature: &str,
    tagged_release: Option<&str>,
    file_year: Option<i64>,
    recorded: Option<&Recorded>,
    auto_apply: bool,
    now: i64,
) -> Option<Ask> {
    let Some(recorded) = recorded else {
        return Some(Ask::Anew);
    };
    // Someone said no to this album. A pass that went on asking would propose,
    // or apply, what they refused as soon as a track moved.
    if recorded.state == AlbumDecisionState::Rejected {
        return None;
    }
    if recorded.signature != signature {
        return match (recorded.state, &recorded.release_id) {
            // Files that now name another release have answered the question.
            (AlbumDecisionState::Applied | AlbumDecisionState::Confident, Some(own))
                if tagged_release.is_none_or(|tagged| tagged == own) =>
            {
                Some(Ask::StillFits(own.clone()))
            }
            _ => Some(Ask::Anew),
        };
    }
    let earlier = recorded.newer_than(file_year);
    let again = match recorded.state {
        AlbumDecisionState::Confident => {
            auto_apply || recorded.accept_asked_by.is_some() || earlier
        }
        AlbumDecisionState::Pending => recorded.dated_earlier && !earlier,
        _ => false,
    };
    if again {
        return recorded.release_id.clone().map(Ask::StillFits);
    }
    (recorded.state == AlbumDecisionState::NoMatch
        && recorded.compared_at <= now - NO_MATCH_RETRY_MS)
        .then_some(Ask::Anew)
}

/// What became of one album's turn.
#[derive(Debug)]
pub(super) enum Turn {
    Recorded(AlbumDecisionState),
    /// Asked for its credits alone, and given them.
    Credited,
    /// Asked for them, and its release could not be read: it is still owed.
    Owed,
    /// Nothing was asked: it is gone, its library left, or it is settled.
    Settled,
    /// Asked, and not written: something moved meanwhile.
    Dropped,
    /// Nothing was asked: a scan had started. It is still due.
    Held,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum TurnError {
    #[error(transparent)]
    Service(#[from] MusicBrainzError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// MusicBrainz answered, and the database did not take it.
    #[error("the answer was not written: {0}")]
    Unwritten(sqlx::Error),
}

/// Whether MusicBrainz is down, as far as its failures tell.
///
/// It is once it fails albums it had not failed before, five in a row or with
/// nothing answered at all. An album that had already failed proves nothing
/// by failing again, since some always do: it leaves the last word standing.
/// Any answer takes it back.
#[derive(Debug, Default)]
pub(super) struct Outage {
    down: bool,
    answered: bool,
    /// New failures since the last answer.
    in_a_row: usize,
}

impl Outage {
    /// `down` is what the last pass made of it.
    pub(super) fn since(down: bool) -> Self {
        Self {
            down,
            ..Self::default()
        }
    }

    pub(super) fn answered(&mut self) {
        *self = Self {
            answered: true,
            ..Self::default()
        };
    }

    pub(super) fn failed(&mut self, had_failed_before: bool) {
        if had_failed_before {
            return;
        }
        self.in_a_row += 1;
        if !self.answered || self.in_a_row >= MAX_CONSECUTIVE_FAILURES {
            self.down = true;
        }
    }

    pub(super) fn is_down(&self) -> bool {
        self.down
    }
}

/// One library's albums waiting their turn.
struct Queue {
    /// The library, after when it was created: its place in the order.
    library: (i64, String),
    albums: VecDeque<String>,
}

/// Marks a pass as running for as long as it lives.
struct Passing(EnrichmentRuntime);

impl Passing {
    fn begin(runtime: &EnrichmentRuntime) -> Self {
        runtime.pass().started_at = Some(now_ms());
        Self(runtime.clone())
    }
}

impl Drop for Passing {
    fn drop(&mut self) {
        self.0.pass().started_at = None;
    }
}

impl DomainServices {
    /// Starts the background pass, unless the operator left the enrichment
    /// off. It runs at boot, when a scan finishes, and when it is asked for,
    /// until `shutdown`: from then on nothing more is sent, and the album in
    /// hand is left as it was, for the next start to take.
    pub fn spawn_album_enrichment(
        &self,
        shutdown: impl std::future::Future<Output = ()> + Send + 'static,
    ) {
        if !self.enrichment_engine.0.available {
            return;
        }
        let services = self.clone();
        tokio::spawn(async move {
            tokio::select! {
                biased;
                () = shutdown => {}
                () = services.keep_enriching() => {}
            }
        });
    }

    async fn keep_enriching(&self) {
        let mut asked = self.enrichment_engine.0.asked.subscribe();
        let mut scans = self.scanner.scans_in_flight();
        loop {
            match self.album_pass(&mut asked, &mut scans).await {
                Ok(pass) if pass == EnrichmentPass::default() => {}
                Ok(pass) => tracing::info!(
                    applied = pass.applied,
                    credited = pass.credited,
                    confident = pass.confident,
                    pending = pass.pending,
                    no_match = pass.no_match,
                    failed = pass.failed,
                    unreachable = pass.unreachable,
                    "compared albums with MusicBrainz"
                ),
                Err(error) => {
                    tracing::warn!(%error, "the MusicBrainz pass stopped early");
                }
            }
            tokio::select! {
                changed = asked.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                () = scan_finished(&mut scans) => {}
            }
        }
    }

    /// One pass over every album due. The background task is this in a loop; a
    /// test calls it directly.
    pub async fn enrich_due_albums(&self) -> Result<EnrichmentPass, ServiceError> {
        let mut asked = self.enrichment_engine.0.asked.subscribe();
        let mut scans = self.scanner.scans_in_flight();
        self.album_pass(&mut asked, &mut scans).await
    }

    async fn album_pass(
        &self,
        asked: &mut watch::Receiver<u64>,
        scans: &mut watch::Receiver<usize>,
    ) -> Result<EnrichmentPass, ServiceError> {
        let mut pass = EnrichmentPass::default();
        let musicbrainz = self.musicbrainz();
        // The operator's switch, not the client: workers build one too.
        let (true, Ok(client)) = (self.enrichment_engine.0.available, musicbrainz.client()) else {
            return Ok(pass);
        };
        // Once there is something to ask: a pass waiting for a scan, or with
        // nothing due, is not running for whoever reads the status.
        let mut passing = None;
        let mut in_a_row = 0;
        let mut outage = Outage::since(self.enrichment_engine.pass().unreachable);
        let mut asked_any = false;
        'plan: loop {
            while *scans.borrow_and_update() > 0 {
                // Cut short with albums left: to whoever reads the status it is
                // waiting for the scan, as one just asked for is.
                if passing.is_some() {
                    self.enrichment_engine.pass().held = true;
                    passing = None;
                }
                if scans.changed().await.is_err() {
                    break 'plan;
                }
            }
            let taken = *asked.borrow_and_update();
            let (mut queues, failing) = match self.due_albums().await {
                Ok(due) => due,
                // As an album's own failure: one busy moment must not end a
                // pass that has been running since yesterday.
                Err(error) => {
                    in_a_row += 1;
                    if in_a_row >= MAX_CONSECUTIVE_FAILURES {
                        self.enrichment_engine.planned(taken);
                        return Err(error.into());
                    }
                    tracing::warn!(%error, "the albums due were not read");
                    tokio::time::sleep(PLAN_RETRY).await;
                    continue;
                }
            };
            if !queues.is_empty() || !failing.is_empty() {
                passing.get_or_insert_with(|| Passing::begin(&self.enrichment_engine));
            }
            // After the line above, so that whoever asked sees it go from queued
            // to running with nothing in between.
            self.enrichment_engine.planned(taken);
            // A plan goes on after the library served last, in this pass or the
            // one before, or scans arriving one after another would leave
            // every turn to the first. That one may have nothing left due.
            let served = self.enrichment_engine.served().clone();
            if let Some(next) = served
                .as_ref()
                .and_then(|last| queues.iter().position(|queue| queue.library > *last))
            {
                queues.rotate_left(next);
            }
            for mut queues in [queues, failing] {
                while let Some(mut queue) = queues.pop_front() {
                    let Some(album_id) = queue.albums.pop_front() else {
                        continue;
                    };
                    let turn = self.compare_album(client, &album_id).await;
                    if matches!(turn, Ok(Turn::Held)) {
                        continue 'plan;
                    }
                    *self.enrichment_engine.served() = Some(queue.library.clone());
                    // Read as the turn ends, not from the plan: an album asked
                    // about twice in it may have been answered in between.
                    let had_failed = match &turn {
                        Ok(Turn::Owed) => self.enrichment_engine.owes(&album_id),
                        Ok(_) => {
                            self.enrichment_engine.forget_failure(&album_id);
                            false
                        }
                        Err(error) => self.enrichment_engine.note_failure(
                            &album_id,
                            match error {
                                TurnError::Service(_) => Some(true),
                                TurnError::Unwritten(_) => Some(false),
                                TurnError::Database(_) => None,
                            },
                        ),
                    };
                    match turn {
                        Ok(Turn::Settled | Turn::Held) => {}
                        Ok(turn) => {
                            in_a_row = 0;
                            asked_any = true;
                            outage.answered();
                            match turn {
                                Turn::Recorded(state) => match state {
                                    AlbumDecisionState::Applied => pass.applied += 1,
                                    AlbumDecisionState::Confident => pass.confident += 1,
                                    AlbumDecisionState::Pending => pass.pending += 1,
                                    AlbumDecisionState::NoMatch => pass.no_match += 1,
                                    // Found again, and refused already.
                                    AlbumDecisionState::Rejected => {}
                                },
                                Turn::Credited => pass.credited += 1,
                                Turn::Owed => pass.failed += 1,
                                // Behind the others; its turn reads it afresh, and
                                // asks nothing if it is no longer due.
                                Turn::Dropped => {
                                    pass.dropped += 1;
                                    queue.albums.push_back(album_id);
                                }
                                Turn::Settled | Turn::Held => {}
                            }
                        }
                        Err(error) => {
                            pass.failed += 1;
                            in_a_row += 1;
                            asked_any = true;
                            match &error {
                                TurnError::Service(_) => outage.failed(had_failed),
                                TurnError::Unwritten(_) => outage.answered(),
                                TurnError::Database(_) => {}
                            }
                            tracing::warn!(album_id, %error, "an album was not compared");
                            if in_a_row >= MAX_CONSECUTIVE_FAILURES {
                                break 'plan;
                            }
                        }
                    }
                    queues.push_back(queue);
                    // After an album rather than before it, so a server scanning
                    // without a pause still moves forward one album at a time.
                    if scans.has_changed().unwrap_or(false) || asked.has_changed().unwrap_or(false)
                    {
                        continue 'plan;
                    }
                }
            }
            break;
        }
        // With nothing due there is nothing to say of it.
        pass.unreachable = asked_any && outage.is_down();
        self.enrichment_engine.pass().unreachable = pass.unreachable;
        Ok(pass)
    }

    /// The albums due in every enrolled library: those a manager accepted, who
    /// is waiting, then those never compared, then those whose signature moved
    /// or that are now applied on their own, then the old `no_match` ones.
    ///
    /// Apart, and for after all of them, come those whose last turn failed,
    /// the longest ago first. Five that always fail end a pass: anywhere else
    /// they would keep every pass from the same albums, of their library or of
    /// another.
    async fn due_albums(&self) -> Result<(VecDeque<Queue>, VecDeque<Queue>), sqlx::Error> {
        let libraries: Vec<(i64, String)> = sqlx::query_as(
            "SELECT created_at, id FROM library WHERE enrich = 1 ORDER BY created_at, id",
        )
        .fetch_all(self.db.pool())
        .await?;
        let now = now_ms();
        let auto_apply = self.enrichment_engine.0.auto_apply;
        let credits = self.enrichment_engine.0.fields.credits;
        let failed = self.enrichment_engine.failed().clone();
        let mut queues = VecDeque::with_capacity(libraries.len());
        let mut failing: Vec<(Failure, Queue)> = Vec::new();
        for library in libraries {
            let rows: Vec<(String, Option<String>, Option<i64>, bool)> = sqlx::query_as(
                "SELECT al.id, d.state, d.compared_at, d.accept_asked_by IS NOT NULL \
                 FROM album al \
                 LEFT JOIN musicbrainz_album_decision d ON d.album_id = al.id \
                 WHERE al.library_id = ? AND EXISTS (SELECT 1 FROM track t \
                   WHERE t.album_id = al.id AND t.is_available = 1) \
                 ORDER BY al.created_at, al.id",
            )
            .bind(&library.1)
            .fetch_all(self.db.pool())
            .await?;
            let (mut accepted, mut never) = (Vec::new(), Vec::new());
            let (mut moved, mut old) = (Vec::new(), Vec::new());
            // Last: an album whose credits are owed reads as it should in
            // every other respect, and one that does not comes first.
            let mut owed = Vec::new();
            let mut compared = Vec::new();
            for (id, state, compared_at, asked) in rows {
                match (state.as_deref(), compared_at) {
                    _ if asked => accepted.push(id),
                    (None, _) => never.push(id),
                    (Some("no_match"), Some(at)) if at <= now - NO_MATCH_RETRY_MS => old.push(id),
                    _ => compared.push(id),
                }
            }
            for page in compared.chunks(PAGE) {
                let mut connection = self.db.pool().acquire().await?;
                let recorded = recorded_decisions(&mut connection, page).await?;
                for album in load_albums(&mut connection, page).await? {
                    let tagged = album.tagged_release.as_deref();
                    let recorded = recorded.get(&album.id);
                    let year = album.file_year;
                    if due(&album.signature, tagged, year, recorded, auto_apply, now).is_some() {
                        moved.push(album.id);
                    } else if credits_owed(recorded, credits).is_some() {
                        owed.push(album.id);
                    }
                }
            }
            let mut albums = VecDeque::new();
            for id in accepted
                .into_iter()
                .chain(never)
                .chain(moved)
                .chain(old)
                .chain(owed)
            {
                match failed.get(&id) {
                    None => albums.push_back(id),
                    Some(failure) => failing.push((
                        *failure,
                        Queue {
                            library: library.clone(),
                            albums: VecDeque::from([id]),
                        },
                    )),
                }
            }
            if !albums.is_empty() {
                queues.push_back(Queue { library, albums });
            }
        }
        failing.sort_by_key(|(failure, _)| failure.order);
        self.enrichment_engine.keep_failures(
            &failing
                .iter()
                .flat_map(|(_, queue)| queue.albums.iter().map(String::as_str))
                .collect(),
        );
        Ok((
            queues,
            failing.into_iter().map(|(_, queue)| queue).collect(),
        ))
    }

    /// One album's turn: read it, ask, and record the answer if nothing moved.
    pub(super) async fn compare_album(
        &self,
        client: &MusicBrainzClient,
        album_id: &str,
    ) -> Result<Turn, TurnError> {
        // Before the library is read: one that leaves after this is seen to
        // have left, even if it is back by the time the answer is.
        let left = self.enrichment_engine.leavings();
        let subject = {
            let mut tx = self.db.pool().begin().await?;
            read_enrolled(&mut tx, album_id).await?
        };
        let Some((album, recorded)) = subject else {
            return Ok(Turn::Settled);
        };
        let tagged = album.tagged_release.as_deref();
        let auto_apply = self.enrichment_engine.0.auto_apply;
        let then = recorded.as_ref();
        let Some(ask) = due(
            &album.signature,
            tagged,
            album.file_year,
            then,
            auto_apply,
            now_ms(),
        )
        .or_else(|| credits_owed(then, self.enrichment_engine.0.fields.credits).map(Ask::Credits)) else {
            return Ok(Turn::Settled);
        };
        // After the read, which a scan may have begun during.
        if *self.scanner.scans_in_flight().borrow() > 0 {
            return Ok(Turn::Held);
        }
        let ask = match ask {
            Ask::Credits(release) => {
                return self
                    .credit_album(client, &album, recorded, &release, left)
                    .await;
            }
            ask => ask,
        };
        let named = recorded
            .as_ref()
            .is_some_and(|recorded| recorded.is_named_by(&album));
        let finding = ask_about(client, &album, ask, named).await?;
        self.record_if_unmoved(&album, recorded, &finding, left)
            .await
            .map_err(TurnError::Unwritten)
    }

    /// Records what was found of an album, if it is still the one compared:
    /// `recorded` is the decision it had then, and `left` the leavings counted.
    async fn record_if_unmoved(
        &self,
        album: &Album,
        recorded: Option<Recorded>,
        finding: &Finding,
        left: u64,
    ) -> Result<Turn, sqlx::Error> {
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        let unmoved = !self.enrichment_engine.left_since(&album.library_id, left)
            && read_enrolled(&mut tx, &album.id)
                .await?
                .is_some_and(|(now, then)| {
                    now.signature == album.signature
                        && now.file_year == album.file_year
                        && then == recorded
                });
        if !unmoved {
            return Ok(Turn::Dropped);
        }
        let engine = &self.enrichment_engine.0;
        let state = record::settle(
            &mut tx,
            album,
            recorded.as_ref(),
            finding,
            engine.fields,
            engine.auto_apply,
        )
        .await?;
        tx.commit().await?;
        Ok(Turn::Recorded(state))
    }
}

/// Asks MusicBrainz about one album, and says what to record. A refusal that
/// belongs to the album is an answer, "no match"; any other failure is an
/// error, and nothing is recorded.
async fn ask_about(
    client: &MusicBrainzClient,
    album: &Album,
    ask: Ask,
    named: bool,
) -> Result<Finding, MusicBrainzError> {
    match find(client, album, ask, named).await.map_err(Into::into) {
        Ok(finding) => checked(finding),
        Err(MusicBrainzError::Refused) => Ok(Finding::no_match()),
        Err(error) => Err(error),
    }
}

/// A finding whose every identifier is one. One that is not is an answer out
/// of shape, which is the service's fault and never the album's. A recording's
/// too, or a recording left out, which the core drops from the pairs but not
/// from the score: a verdict that counts on a pair is not kept without it.
pub(super) fn checked(finding: Finding) -> Result<Finding, MusicBrainzError> {
    match &finding.found {
        Some((resolution, _))
            if !is_mbid(&resolution.facts.release_mbid)
                || resolution.tracks.len() != resolution.score.paired
                || resolution
                    .tracks
                    .iter()
                    .any(|pair| !is_mbid(&pair.recording_mbid)) =>
        {
            Err(MusicBrainzError::Unreached)
        }
        _ => Ok(finding),
    }
}

/// `named` says the files name the release the album was matched with.
async fn find(
    client: &MusicBrainzClient,
    album: &Album,
    ask: Ask,
    named: bool,
) -> Result<Finding, LookupError> {
    let mut tagged = album.tagged_release.as_deref();
    if let Ask::StillFits(own) = &ask {
        if let Some(release) = client.get_release(own).await? {
            let resolution = resolve::resolution(&album.local, &release, named);
            return Ok(Finding {
                state: if resolution.verdict == Verdict::Confident {
                    AlbumDecisionState::Confident
                } else {
                    AlbumDecisionState::Pending
                },
                found: Some((resolution, release)),
                own: true,
            });
        }
        // Gone from the catalogue, it is no release to compare with: the album
        // is searched for as if new, and what the files name, which is that
        // release or nothing, is not asked for a second time.
        tagged = None;
    }
    let Some((resolution, release)) =
        resolve::resolve_album_release(client, &album.local, tagged).await?
    else {
        return Ok(Finding::no_match());
    };
    let state = match resolution.verdict {
        Verdict::Confident => AlbumDecisionState::Confident,
        Verdict::Doubtful => AlbumDecisionState::Pending,
        Verdict::NoMatch => return Ok(Finding::no_match()),
    };
    Ok(Finding {
        state,
        found: Some((resolution, release)),
        own: false,
    })
}

/// The album and its decision, while its library is enrolled.
pub(super) async fn read_enrolled(
    connection: &mut SqliteConnection,
    album_id: &str,
) -> Result<Option<(Album, Option<Recorded>)>, sqlx::Error> {
    let enrolled: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM album al JOIN library l ON l.id = al.library_id \
         WHERE al.id = ? AND l.enrich = 1",
    )
    .bind(album_id)
    .fetch_optional(&mut *connection)
    .await?;
    if enrolled.is_none() {
        return Ok(None);
    }
    let ids = [album_id.to_owned()];
    let Some(album) = load_albums(&mut *connection, &ids).await?.pop() else {
        return Ok(None);
    };
    let recorded = recorded_decisions(connection, &ids).await?.remove(album_id);
    Ok(Some((album, recorded)))
}

pub(super) async fn recorded_decisions(
    connection: &mut SqliteConnection,
    ids: &[String],
) -> Result<HashMap<String, Recorded>, sqlx::Error> {
    sqlx::query(
        "SELECT album_id, state, signature, release_id, compared_at, updated_at, decided_by, \
           decided_at, accept_asked_by, named_by_files, original_release_date, pending_reason, \
           credits_settled \
         FROM musicbrainz_album_decision WHERE album_id IN (SELECT value FROM json_each(?))",
    )
    .bind(serde_json::json!(ids).to_string())
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(|row| {
        Ok((
            row.try_get("album_id")?,
            Recorded {
                state: reads::decision_state(&row)?,
                signature: row.try_get("signature")?,
                release_id: row.try_get("release_id")?,
                compared_at: row.try_get("compared_at")?,
                updated_at: row.try_get("updated_at")?,
                named_by_files: row.try_get("named_by_files")?,
                first_year: row
                    .try_get::<Option<String>, _>("original_release_date")?
                    .as_deref()
                    .and_then(year_of),
                dated_earlier: row
                    .try_get::<Option<String>, _>("pending_reason")?
                    .is_some_and(|reason| reason == record::DATED_EARLIER),
                decided: Decided {
                    by: row.try_get("decided_by")?,
                    at: row.try_get("decided_at")?,
                },
                accept_asked_by: row.try_get("accept_asked_by")?,
                credits_settled: row.try_get("credits_settled")?,
            },
        ))
    })
    .collect()
}
