//! The artists of an enrolled library, compared with MusicBrainz (RFC-032
//! decision 5), once its albums and their covers are done.
//!
//! **An artist is never applied on its own**: two bands are called Nirvana,
//! and nothing in a name says which one a library holds. What is found waits
//! as `pending`, with what tells it from its namesakes, until an owner or a
//! manager accepts it. [`super::artist_review`] is what they do with it.
//!
//! A candidate is drawn from the best evidence there is, in this order: the
//! identifier the files carry, the artist a matched album credits alone under
//! this very name, and only then a search by name. The first two are read
//! from the artist's own record, which gives every fact the review shows; a
//! search answers with fewer, and accepting such a candidate reads the record
//! then.

use sqlx::SqliteConnection;
use waveflow_core::enrichment::resolve;
use waveflow_core::metadata::musicbrainz::{is_mbid, ArtistSummary, MusicBrainzClient};

use super::pass::{EnrichmentPass, Outage, Passing, NO_MATCH_RETRY_MS};
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;

/// Failures in a row after which the artists are left for a later pass.
const MAX_CONSECUTIVE_FAILURES: usize = 5;

/// How long a name, a place or a note may be. MusicBrainz is typed by hand,
/// and a row is shown whole.
const MAX_TEXT: usize = 200;

/// What stands of one artist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArtistDecisionState {
    /// A candidate waits for someone.
    Pending,
    Accepted,
    Rejected,
    /// Searched for, and nothing found: asked about again after thirty days.
    NoMatch,
}

impl ArtistDecisionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::NoMatch => "no_match",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Pending, Self::Accepted, Self::Rejected, Self::NoMatch]
            .into_iter()
            .find(|state| state.as_str() == value)
    }
}

/// The albums that vouch for an artist's candidate: those matched with a
/// release that credits that MusicBrainz artist alone, under the name the
/// artist has here. Counted where it is read, so that an album matched after
/// the artist was compared counts at once. An album none of whose tracks is
/// there any more vouches for nobody either: the artist may be kept by another
/// album, and files the library no longer has are no evidence of who that
/// one is. An album filed under this artist
/// since it was compared, as a credit split does, vouches for nobody: what
/// its release said was said of the artist it had then. `ar` is the artist
/// and `ad` its decision.
macro_rules! album_evidence {
    () => {
        "(SELECT COUNT(*) FROM album al \
           JOIN musicbrainz_album_decision d ON d.album_id = al.id \
          WHERE al.library_id = ar.library_id AND al.album_artist_id = ar.id \
            AND d.state IN ('applied', 'confident') \
            AND d.release_artist_for = ar.id AND d.release_artist_id = ad.artist_mbid \
            AND EXISTS (SELECT 1 FROM track t \
                         WHERE t.album_id = al.id AND t.is_available = 1))"
    };
}
pub(super) use album_evidence;

/// An artist the library still has: one a track that is there names, or the
/// artist of an album with such a track.
macro_rules! still_there {
    () => {
        "(EXISTS (SELECT 1 FROM track_participant tp \
                  JOIN track t ON t.id = tp.track_id AND t.is_available = 1 \
                 WHERE tp.artist_id = ar.id) \
          OR EXISTS (SELECT 1 FROM album al \
                     JOIN track t ON t.album_id = al.id AND t.is_available = 1 \
                    WHERE al.library_id = ar.library_id AND al.album_artist_id = ar.id))"
    };
}
pub(super) use still_there;

/// One artist a pass has to ask about.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Due {
    id: String,
    library_id: String,
    name: String,
    /// The identifier its files carry.
    tagged: Option<String>,
    /// The artist its matched albums credit, the one most of them do.
    credited: Option<String>,
    /// When it was last compared, `None` for one never compared.
    compared_at: Option<i64>,
}

/// What MusicBrainz has for an artist, as the table holds it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Candidate {
    pub mbid: String,
    pub name: String,
    pub disambiguation: Option<String>,
    pub kind: Option<String>,
    pub country: Option<String>,
    pub area: Option<String>,
    pub begin_date: Option<String>,
    pub end_date: Option<String>,
    /// A JSON array of names.
    pub genres_json: Option<String>,
    pub score: f64,
    /// Whether these are the facts of the artist's own record.
    pub looked_up: bool,
}

fn bounded(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().chars().take(MAX_TEXT).collect::<String>())
        .filter(|text| !text.is_empty())
}

impl Candidate {
    /// From the artist's own record: every fact the review and the artist's
    /// page show.
    pub(super) fn of_record(artist: &ArtistSummary, score: f64) -> Option<Self> {
        let facts = resolve::artist_facts(artist);
        Some(Self {
            mbid: Some(artist.id.clone()).filter(|id| is_mbid(id))?,
            name: bounded(facts.name)?,
            disambiguation: bounded(facts.disambiguation),
            kind: bounded(facts.kind),
            country: bounded(facts.country),
            area: bounded(facts.area),
            begin_date: bounded(facts.begin_date),
            end_date: bounded(facts.end_date),
            genres_json: facts
                .genres
                .filter(|genres| serde_json::from_str::<Vec<String>>(genres).is_ok()),
            score: score.clamp(0.0, 1.0),
            looked_up: true,
        })
    }
}

/// An artist's id, library and name, the identifier its files carry, the
/// artist its albums credit, and when it was last compared.
type DueRow = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
);

/// The artists due in every enrolled library, in the order the libraries and
/// their artists came: those never compared, and those nothing was found for
/// thirty days ago.
async fn due(connection: &mut SqliteConnection, now: i64) -> Result<Vec<Due>, sqlx::Error> {
    let rows: Vec<DueRow> = sqlx::query_as(concat!(
        "SELECT ar.id, ar.library_id, ar.name, ar.musicbrainz_id, \
               (SELECT d.release_artist_id FROM album al \
                  JOIN musicbrainz_album_decision d ON d.album_id = al.id \
                 WHERE al.library_id = ar.library_id AND al.album_artist_id = ar.id \
                   AND d.state IN ('applied', 'confident') \
                   AND d.release_artist_for = ar.id AND d.release_artist_id IS NOT NULL \
                   AND EXISTS (SELECT 1 FROM track t \
                                WHERE t.album_id = al.id AND t.is_available = 1) \
                 GROUP BY d.release_artist_id \
                 ORDER BY COUNT(*) DESC, d.release_artist_id LIMIT 1), \
               ad.compared_at \
             FROM artist ar \
             JOIN library l ON l.id = ar.library_id AND l.enrich = 1 \
             LEFT JOIN musicbrainz_artist_decision ad ON ad.artist_id = ar.id \
             WHERE (ad.artist_id IS NULL OR (ad.state = 'no_match' AND ad.compared_at <= ?)) AND ",
        still_there!(),
        " ORDER BY l.created_at, l.id, ar.created_at, ar.id"
    ))
    .bind(now - NO_MATCH_RETRY_MS)
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, library_id, name, tagged, credited, compared_at)| Due {
                id,
                library_id,
                name,
                tagged: self::tagged(tagged),
                credited,
                compared_at,
            },
        )
        .collect())
}

/// What MusicBrainz says of an artist: a candidate, and whether the files
/// named it, or none.
type Found = Option<(Candidate, bool)>;

/// What MusicBrainz says of one artist, or `None` when the library's consent
/// went between two requests: the next was not sent, and what the first
/// answered is nobody's to keep. An identifier MusicBrainz does not
/// know, or refuses, is no evidence, and the next kind is tried: up to three
/// requests, and the library's consent is asked for again before each one
/// after the first, which the caller has just asked for. A consent withdrawn
/// while an identifier was read sends no name after it. `listed` is when the
/// artists were listed, as the pass counts leavings.
async fn ask(
    services: &DomainServices,
    client: &MusicBrainzClient,
    artist: &Due,
    listed: u64,
) -> Result<Option<Found>, MusicBrainzError> {
    let mut sent = false;
    for (known, named_by_files) in [(&artist.tagged, true), (&artist.credited, false)] {
        let Some(mbid) = known else {
            continue;
        };
        if sent && !services.may_send(artist, listed).await {
            return Ok(None);
        }
        sent = true;
        let record = match client
            .get_artist(mbid)
            .await
            .map_err(MusicBrainzError::from)
        {
            Ok(record) => record,
            // The identifier's own, as an unknown one is.
            Err(MusicBrainzError::Refused) => None,
            Err(error) => return Err(error),
        };
        if let Some(candidate) = record.and_then(|record| Candidate::of_record(&record, 1.0)) {
            return Ok(Some(Some((candidate, named_by_files))));
        }
    }
    if sent && !services.may_send(artist, listed).await {
        return Ok(None);
    }
    let Some(found) = resolve::resolve_artist(client, &artist.name).await? else {
        return Ok(Some(None));
    };
    let candidate = Candidate {
        mbid: found.mbid,
        name: bounded(Some(found.name)).unwrap_or_else(|| artist.name.clone()),
        disambiguation: bounded(found.disambiguation),
        kind: bounded(found.kind),
        country: bounded(found.country),
        area: None,
        begin_date: None,
        end_date: None,
        genres_json: None,
        score: found.score.clamp(0.0, 1.0),
        looked_up: false,
    };
    Ok(Some(is_mbid(&candidate.mbid).then_some((candidate, false))))
}

/// Writes what was found of an artist: a candidate that waits, or nothing.
/// `files` is the identifier the artist's row carried when it was asked about.
pub(super) async fn propose(
    tx: &mut Transaction<'_, Sqlite>,
    artist_id: &str,
    library_id: &str,
    files: Option<&str>,
    found: Option<&(Candidate, bool)>,
    now: i64,
) -> Result<(), sqlx::Error> {
    let candidate = found.map(|(candidate, _)| candidate);
    sqlx::query(
        "INSERT INTO musicbrainz_artist_decision \
           (artist_id, library_id, state, artist_mbid, name, disambiguation, kind, country, \
            area, begin_date, end_date, genres_json, score, named_by_files, looked_up, \
            files_id, compared_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT (artist_id) DO UPDATE SET state = excluded.state, \
           artist_mbid = excluded.artist_mbid, name = excluded.name, \
           disambiguation = excluded.disambiguation, kind = excluded.kind, \
           country = excluded.country, area = excluded.area, \
           begin_date = excluded.begin_date, end_date = excluded.end_date, \
           genres_json = excluded.genres_json, score = excluded.score, \
           named_by_files = excluded.named_by_files, looked_up = excluded.looked_up, \
           files_id = excluded.files_id, \
           compared_at = excluded.compared_at, decided_by = NULL, decided_at = NULL, \
           updated_at = excluded.updated_at",
    )
    .bind(artist_id)
    .bind(library_id)
    .bind(match candidate {
        Some(_) => ArtistDecisionState::Pending.as_str(),
        None => ArtistDecisionState::NoMatch.as_str(),
    })
    .bind(candidate.map(|candidate| &candidate.mbid))
    .bind(candidate.map(|candidate| &candidate.name))
    .bind(candidate.and_then(|candidate| candidate.disambiguation.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.kind.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.country.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.area.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.begin_date.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.end_date.as_ref()))
    .bind(candidate.and_then(|candidate| candidate.genres_json.as_ref()))
    .bind(candidate.map(|candidate| candidate.score))
    .bind(found.is_some_and(|(_, named_by_files)| *named_by_files))
    .bind(candidate.is_some_and(|candidate| candidate.looked_up))
    .bind(files)
    .bind(now)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The identifier an artist's files carry, as it is compared and sent.
pub(super) fn tagged(id: Option<String>) -> Option<String> {
    id.map(|id| id.trim().to_lowercase())
        .filter(|id| is_mbid(id))
}

/// Whether the artist is still the one that was asked about: there, in an
/// enrolled library, under the same name and the same identifier of its
/// files, and compared no later than it had been. A scan that gave it another
/// identifier while MusicBrainz answered has made the answer another
/// artist's.
///
/// Answers the identifier the artist's row carries now, as the row has it,
/// which is what the proposal is written with: it is compared again, to the
/// letter, when the proposal is accepted.
async fn unmoved(
    tx: &mut Transaction<'_, Sqlite>,
    artist: &Due,
) -> Result<Option<Option<String>>, sqlx::Error> {
    type Now = (String, Option<String>, Option<String>, Option<i64>);
    let now: Option<Now> = sqlx::query_as(
        "SELECT ar.name, ar.musicbrainz_id, ad.state, ad.compared_at FROM artist ar \
         JOIN library l ON l.id = ar.library_id AND l.enrich = 1 \
         LEFT JOIN musicbrainz_artist_decision ad ON ad.artist_id = ar.id \
         WHERE ar.id = ?",
    )
    .bind(&artist.id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(now.and_then(|(name, files, state, compared_at)| {
        (name == artist.name
            && tagged(files.clone()) == artist.tagged
            && compared_at == artist.compared_at
            && state.is_none_or(|state| state == ArtistDecisionState::NoMatch.as_str()))
        .then_some(files)
    }))
}

impl DomainServices {
    /// The artists due, one after another, once the albums are done: asked
    /// about with nothing held, then written in one short transaction if the
    /// artist is still the one asked about. It stops as soon as a scan starts
    /// or a pass is asked for, since albums come first, and is taken up again
    /// by the pass that follows.
    ///
    /// Says whether any artist was asked about. What MusicBrainz answered or
    /// failed goes to `outage`, as an album's does: five failures in a row
    /// stop the artists here, which is a budget, and says nothing by itself
    /// of whether MusicBrainz is down.
    pub(super) async fn artist_pass(
        &self,
        client: &MusicBrainzClient,
        pass: &mut EnrichmentPass,
        asked: &watch::Receiver<u64>,
        scans: &watch::Receiver<usize>,
        mut passing: Option<Passing>,
        outage: &mut Outage,
    ) -> bool {
        // Before the libraries are read: one that leaves after this is seen
        // to have left, and none of its artists' names is sent from then on.
        let listed = self.enrichment_engine.leavings();
        let artists = {
            let Ok(mut connection) = self.db.pool().acquire().await else {
                return false;
            };
            match due(&mut connection, now_ms()).await {
                Ok(artists) => artists,
                Err(error) => {
                    tracing::warn!(%error, "the artists due were not read");
                    return false;
                }
            }
        };
        // Those whose last turn failed go last, as an album's does, and the
        // one that failed longest ago first among them: five that always fail
        // would otherwise stop every pass before a sixth had its turn.
        // One no longer due has nothing to wait for: decided of by hand, or
        // gone with its library.
        let failed = {
            let mut failed = self.enrichment_engine.failed_artists();
            failed.retain(|id, _| artists.iter().any(|artist| &artist.id == id));
            failed.clone()
        };
        let (artists, mut failing): (Vec<Due>, Vec<Due>) = artists
            .into_iter()
            .partition(|artist| !failed.contains_key(&artist.id));
        failing.sort_by_key(|artist| failed.get(&artist.id).copied());
        let mut failures = 0;
        let mut asked_any = false;
        for artist in artists.into_iter().chain(failing) {
            if *scans.borrow() > 0 {
                // To whoever reads the status it is waiting for the scan.
                self.enrichment_engine.pass().held = true;
                return asked_any;
            }
            // A scan that came and went while an artist was asked about leaves
            // the count where it was: its albums are compared before the rest
            // of this list, which a fresh pass does.
            if scans.has_changed().unwrap_or(false) || asked.has_changed().unwrap_or(true) {
                return asked_any;
            }
            // The list was read once, and a consent can be withdrawn while it
            // is gone through: the library's switch is the owner's word on
            // what may be sent, and it is asked again before each name is.
            // `left` is read before that look, so that a library that leaves
            // after it, and comes back before the answer does, is still seen
            // to have left and has nothing of this answer written.
            let left = self.enrichment_engine.leavings();
            if !self.may_send(&artist, listed).await {
                continue;
            }
            passing.get_or_insert_with(|| Passing::begin(&self.enrichment_engine));
            asked_any = true;
            let found = match ask(self, client, &artist, listed).await {
                Ok(Some(found)) => found,
                // Nothing more was sent, and nothing is kept of what came:
                // but MusicBrainz did answer the request before it.
                Ok(None) => {
                    outage.answered();
                    pass.dropped += 1;
                    continue;
                }
                // The name's own: a query MusicBrainz calls malformed finds
                // nothing, as an album's does.
                Err(MusicBrainzError::Refused) => None,
                Err(error) => {
                    pass.failed += 1;
                    failures += 1;
                    // One that failed before says nothing new of MusicBrainz.
                    outage.failed(failed.contains_key(&artist.id));
                    self.enrichment_engine.artist_failed(&artist.id);
                    tracing::warn!(artist_id = artist.id, %error, "an artist was not compared");
                    if failures >= MAX_CONSECUTIVE_FAILURES {
                        return asked_any;
                    }
                    continue;
                }
            };
            outage.answered();
            self.enrichment_engine.failed_artists().remove(&artist.id);
            match self.record_artist(&artist, found.as_ref(), left).await {
                Ok(written) => {
                    failures = 0;
                    match (written, found.is_some()) {
                        (true, true) => pass.artists_proposed += 1,
                        (true, false) => pass.artists_unmatched += 1,
                        (false, _) => pass.dropped += 1,
                    }
                }
                // A database that takes nothing is no reason to go on asking.
                Err(error) => {
                    pass.failed += 1;
                    failures += 1;
                    tracing::warn!(artist_id = artist.id, %error, "an artist was not recorded");
                    if failures >= MAX_CONSECUTIVE_FAILURES {
                        return asked_any;
                    }
                }
            }
        }
        asked_any
    }

    /// Whether anything of the artist may be sent: its library is enrolled
    /// now, and has not left since the artists were listed. The leavings are
    /// read after the enrolment and not before: a library taken out and put
    /// back while that read waited is enrolled, and is still seen to have
    /// left.
    async fn may_send(&self, artist: &Due, listed: u64) -> bool {
        self.still_enrolled(artist).await
            && !self
                .enrichment_engine
                .left_since(&artist.library_id, listed)
    }

    /// Whether the artist is still there under that name, in a library that is
    /// still enrolled, read at the moment its name is about to be sent. A
    /// library deleted since the list was read has left no other trace, and a
    /// read that fails says no.
    async fn still_enrolled(&self, artist: &Due) -> bool {
        sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM artist ar JOIN library l ON l.id = ar.library_id AND l.enrich = 1 \
             WHERE ar.id = ? AND ar.name = ?",
        )
        .bind(&artist.id)
        .bind(&artist.name)
        .fetch_optional(self.db.pool())
        .await
        .is_ok_and(|found| found.is_some())
    }

    async fn record_artist(
        &self,
        artist: &Due,
        found: Option<&(Candidate, bool)>,
        left: u64,
    ) -> Result<bool, sqlx::Error> {
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        if self.enrichment_engine.left_since(&artist.library_id, left) {
            return Ok(false);
        }
        let Some(files) = unmoved(&mut tx, artist).await? else {
            return Ok(false);
        };
        propose(
            &mut tx,
            &artist.id,
            &artist.library_id,
            files.as_deref(),
            found,
            now_ms(),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}
