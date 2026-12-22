//! Writing what was decided of an album (RFC-032 decisions 4 to 6): the
//! decision, the recordings paired with its tracks, and what a match fills.
//!
//! Everything here runs inside the caller's transaction, under the writer
//! gate, once the caller has seen that the album is still the one it asked
//! about.

use sqlx::SqliteConnection;
use waveflow_core::enrichment::{extract::year_of, resolve::Resolution};
use waveflow_core::metadata::musicbrainz::{is_mbid, Release};

use super::album::Album;
use super::credits::{self, CreditRow};
use super::pass::Recorded;
use super::*;
use crate::storage::catalog::{
    record_library_event, settle_album_fill, settle_track_fill, stored_album_fallback,
    stored_track_fallback, AlbumFallback, LibraryChange, TrackFallback,
};

/// Why an album once sure waits for someone again.
const NO_LONGER_CONFIDENT: &str = "no_longer_confident";
/// Why an album that agrees with a release is not sure of it: the files date it
/// from before the record came out, which is another record of the same title.
pub(super) const DATED_EARLIER: &str = "dated_earlier";

/// What MusicBrainz answered about an album, before anything is made of it.
pub(super) struct Finding {
    /// `Confident`, `Pending` or `NoMatch`, as the core has it.
    pub state: AlbumDecisionState,
    pub found: Option<(Resolution, Release)>,
    /// Whether what was asked for is the release the decision names. It can
    /// answer to another identifier, once MusicBrainz has merged the two.
    pub own: bool,
}

impl Finding {
    pub(super) fn no_match() -> Self {
        Self {
            state: AlbumDecisionState::NoMatch,
            found: None,
            own: false,
        }
    }
}

/// Who decided, and when.
#[derive(Debug, Clone, Default)]
pub(super) struct Decided {
    pub by: Option<String>,
    pub at: Option<i64>,
}

/// What is to be recorded of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The release the decision names stays: nothing better was found.
    Keep(AlbumDecisionState, Option<&'static str>),
    Record(AlbumDecisionState, Option<&'static str>),
}

/// What is known of an album beside the finding itself.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Known {
    /// What was decided of it before.
    pub before: Option<AlbumDecisionState>,
    /// The release found is the one that decision names.
    pub own: bool,
    /// It carries what an earlier match filled.
    pub filled: bool,
    /// Its files date it from before the record found came out.
    pub earlier: bool,
    /// A sure match is applied without asking.
    pub apply: bool,
}

/// What a finding makes of an album.
pub(super) fn outcome(found: AlbumDecisionState, known: Known) -> Outcome {
    use AlbumDecisionState::{Applied, Confident, NoMatch, Pending};
    let before = known.before;
    match found {
        // What was filled stays until someone takes it back, and so does the
        // release that says where it came from.
        NoMatch if known.filled || before == Some(Applied) => {
            Outcome::Keep(Pending, Some(NO_LONGER_CONFIDENT))
        }
        // Applied already, so the tracks now there are filled as the others
        // were, whoever decided it and whatever the dates said then.
        Confident if before == Some(Applied) && known.own => Outcome::Record(Applied, None),
        Confident if known.earlier => Outcome::Record(Pending, Some(DATED_EARLIER)),
        Confident if known.apply => Outcome::Record(Applied, None),
        Pending if matches!(before, Some(Applied | Confident)) => {
            Outcome::Record(Pending, Some(NO_LONGER_CONFIDENT))
        }
        state => Outcome::Record(state, None),
    }
}

/// Whether the files date the album from before its record came out. A release
/// the files name is not doubted over it: a tagger knew which one it was.
fn dated_earlier(album: &Album, resolution: &Resolution) -> bool {
    !resolution.from_tags
        && album
            .file_year
            .zip(resolution.facts.original_year)
            .is_some_and(|(file, first)| file < first)
}

/// Whether a match has filled anything of the album.
pub(super) async fn is_filled(
    connection: &mut SqliteConnection,
    album_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM musicbrainz_album_fill WHERE album_id = ?1) \
           OR EXISTS (SELECT 1 FROM track t JOIN musicbrainz_track_fill f ON f.track_id = t.id \
                      WHERE t.album_id = ?1) \
           OR EXISTS (SELECT 1 FROM track t JOIN musicbrainz_track_credit c \
                      ON c.track_id = t.id WHERE t.album_id = ?1)",
    )
    .bind(album_id)
    .fetch_one(connection)
    .await
}

/// Records what a pass found of an album, and fills it when that applies it.
pub(super) async fn settle(
    tx: &mut Transaction<'_, Sqlite>,
    album: &Album,
    before: Option<&Recorded>,
    finding: &Finding,
    fields: MusicBrainzFields,
    auto_apply: bool,
) -> Result<AlbumDecisionState, sqlx::Error> {
    let found = finding.found.as_ref();
    let asked_by = before.and_then(|before| before.accept_asked_by.clone());
    let own = finding.own
        || found.is_some_and(|(resolution, _)| {
            before.and_then(|before| before.release_id.as_deref())
                == Some(resolution.facts.release_mbid.as_str())
        });
    let known = Known {
        before: before.map(|before| before.state),
        own,
        filled: is_filled(tx, &album.id).await?,
        earlier: found.is_some_and(|(resolution, _)| dated_earlier(album, resolution)),
        // What was accepted is the release shown then, and no other.
        apply: auto_apply || (own && asked_by.is_some()),
    };
    let (state, reason) = match outcome(finding.state, known) {
        Outcome::Keep(state, reason) => {
            keep(tx, album, state, reason).await?;
            return Ok(state);
        }
        Outcome::Record(state, reason) => (state, reason),
    };
    let decided = match before {
        _ if state != AlbumDecisionState::Applied => Decided::default(),
        // Extended to the tracks now there: the decision is the one it was.
        Some(before) if own && before.state == AlbumDecisionState::Applied => {
            before.decided.clone()
        }
        _ => Decided {
            by: asked_by.filter(|_| own),
            at: Some(now_ms()),
        },
    };
    record(tx, album, finding, state, reason, &decided).await?;
    if let (AlbumDecisionState::Applied, Some((resolution, _))) = (state, found) {
        fill(tx, album, resolution, fields).await?;
    }
    Ok(state)
}

/// The decision as it stands, about the album as it now reads.
async fn keep(
    tx: &mut Transaction<'_, Sqlite>,
    album: &Album,
    state: AlbumDecisionState,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    let now = now_ms();
    sqlx::query(
        "UPDATE musicbrainz_album_decision SET state = ?, pending_reason = ?, signature = ?, \
           compared_at = ?, updated_at = ?, accept_asked_by = NULL, accept_asked_at = NULL \
         WHERE album_id = ?",
    )
    .bind(state.as_str())
    .bind(reason)
    .bind(&album.signature)
    .bind(now)
    .bind(now)
    .bind(&album.id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The artist a release credits, when it credits one alone and under the name
/// the album's artist has here: the evidence an artist's proposal is drawn
/// from (decision 5). Two artists credited together name neither, and a
/// release crediting another spelling says nothing of this one.
///
/// `album_artist` is the name of the artist the album's row points at, which
/// is who the evidence is counted for, and not the album's own credit as its
/// files write it: `AC / DC` is filed under `AC`, and a release by `AC/DC`
/// says nothing of an artist called `AC`. A name with no letter or digit in it
/// compares equal to any other such name, and vouches for nobody.
pub(super) fn credited_alone<'a>(
    album_artist: Option<&str>,
    release: &'a Release,
) -> Option<&'a str> {
    let [credit] = release.artist_credit.as_slice() else {
        return None;
    };
    let local = album_artist?;
    let credited = waveflow_core::scanner::canonical_name(&credit.name);
    let same = !credited.is_empty() && credited == waveflow_core::scanner::canonical_name(local);
    (same && is_mbid(&credit.artist.id)).then_some(credit.artist.id.as_str())
}

/// An empty answer is an absent one.
fn text(value: &str) -> Option<&str> {
    Some(value).filter(|value| !value.is_empty())
}

/// The decision and the pairs, together: the album's earlier pairs go, and a
/// track another album's decision had paired, which has moved here since, is
/// this one's now.
pub(super) async fn record(
    tx: &mut Transaction<'_, Sqlite>,
    album: &Album,
    finding: &Finding,
    state: AlbumDecisionState,
    pending_reason: Option<&str>,
    decided: &Decided,
) -> Result<(), sqlx::Error> {
    let now = now_ms();
    let found = finding.found.as_ref();
    let facts = found.map(|(resolution, _)| &resolution.facts);
    // MusicBrainz merges releases, and answers for the one that went with the
    // one that stayed. Asked for the decision's own release, what answers is
    // that release under another name, and the credits read from the first
    // are the second's: a track that is away, which is not compared, keeps
    // them. A pass and a person's acceptance both come through here.
    if let (true, Some(facts)) = (finding.own, facts) {
        let asked: Option<String> = sqlx::query_scalar(
            "SELECT release_id FROM musicbrainz_album_decision WHERE album_id = ?",
        )
        .bind(&album.id)
        .fetch_optional(&mut **tx)
        .await?
        .flatten();
        if let Some(asked) = asked {
            credits::rename_release(tx, &album.id, &asked, &facts.release_mbid).await?;
        }
    }
    let album_artist: Option<(String, String)> = sqlx::query_as(
        "SELECT ar.id, ar.name FROM album al JOIN artist ar ON ar.id = al.album_artist_id \
         WHERE al.id = ?",
    )
    .bind(&album.id)
    .fetch_optional(&mut **tx)
    .await?;
    // Who the release credits, and the artist here it was held against: the
    // album can be filed under another one later without being compared again.
    let credited = found.and_then(|(_, release)| {
        let (id, name) = album_artist.as_ref()?;
        Some((credited_alone(Some(name), release)?, id.as_str()))
    });
    sqlx::query(
        "INSERT INTO musicbrainz_album_decision \
           (album_id, library_id, state, signature, release_id, release_group_id, score, \
            release_title, release_credit, release_track_count, release_date, release_country, \
            original_release_date, release_genres_json, named_by_files, pending_reason, \
            compared_at, updated_at, decided_by, decided_at, release_credited_tracks, \
            release_artist_id, release_artist_for) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT (album_id) DO UPDATE SET state = excluded.state, \
           signature = excluded.signature, release_id = excluded.release_id, \
           release_group_id = excluded.release_group_id, score = excluded.score, \
           release_title = excluded.release_title, release_credit = excluded.release_credit, \
           release_track_count = excluded.release_track_count, \
           release_date = excluded.release_date, release_country = excluded.release_country, \
           original_release_date = excluded.original_release_date, \
           release_genres_json = excluded.release_genres_json, \
           named_by_files = excluded.named_by_files, \
           pending_reason = excluded.pending_reason, cover_state = NULL, \
           credits_settled = 0, \
           release_credited_tracks = excluded.release_credited_tracks, \
           release_artist_id = excluded.release_artist_id, \
           release_artist_for = excluded.release_artist_for, \
           compared_at = excluded.compared_at, decided_by = excluded.decided_by, \
           decided_at = excluded.decided_at, accept_asked_by = NULL, accept_asked_at = NULL, \
           updated_at = excluded.updated_at",
    )
    .bind(&album.id)
    .bind(&album.library_id)
    .bind(state.as_str())
    .bind(&album.signature)
    .bind(facts.map(|facts| &facts.release_mbid))
    .bind(
        facts
            .and_then(|facts| facts.release_group_mbid.as_deref())
            .filter(|id| is_mbid(id)),
    )
    .bind(found.map(|(resolution, _)| resolution.score.total.clamp(0.0, 1.0)))
    .bind(facts.and_then(|facts| text(&facts.release_title)))
    .bind(facts.and_then(|facts| text(&facts.release_artist)))
    .bind(facts.map(|facts| facts.release_track_count))
    .bind(found.and_then(|(_, release)| release.date.as_deref().and_then(text)))
    .bind(facts.and_then(|facts| facts.release_country.as_deref().and_then(text)))
    .bind(facts.and_then(|facts| facts.original_date.as_deref().and_then(text)))
    .bind(facts.map(|facts| serde_json::json!(facts.genres).to_string()))
    .bind(found.is_some_and(|(resolution, _)| resolution.from_tags))
    .bind(pending_reason)
    .bind(now)
    .bind(now)
    .bind(&decided.by)
    .bind(decided.at)
    .bind(found.map(|(resolution, _)| {
        resolution
            .tracks
            .iter()
            .filter(|pair| album.track_id(pair.track_id).is_some())
            .filter(|pair| !credits::rows(&pair.credits).is_empty())
            .count() as i64
    }))
    .bind(credited.map(|(mbid, _)| mbid))
    .bind(credited.map(|(_, artist)| artist))
    .execute(&mut **tx)
    .await?;
    sqlx::query("DELETE FROM musicbrainz_track_match WHERE album_id = ?")
        .bind(&album.id)
        .execute(&mut **tx)
        .await?;
    for pair in found.iter().flat_map(|(resolution, _)| &resolution.tracks) {
        let Some(track_id) = album.track_id(pair.track_id) else {
            continue;
        };
        sqlx::query(
            "INSERT INTO musicbrainz_track_match \
               (track_id, library_id, album_id, recording_id, score) VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT (track_id) DO UPDATE SET album_id = excluded.album_id, \
               recording_id = excluded.recording_id, score = excluded.score",
        )
        .bind(track_id)
        .bind(&album.library_id)
        .bind(&album.id)
        .bind(&pair.recording_mbid)
        .bind(pair.score.clamp(0.0, 1.0))
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// A date the catalogue can hold: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, of a year
/// a record can be from. MusicBrainz is typed by hand, and may hold anything.
pub(super) fn whole_date(date: &str) -> Option<&str> {
    let parts: Vec<&str> = date.split('-').collect();
    let digits = |part: &str, length: usize| {
        part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    let shaped = match parts.as_slice() {
        [year, rest @ ..] if rest.len() <= 2 => {
            digits(year, 4) && rest.iter().all(|part| digits(part, 2))
        }
        _ => false,
    };
    (shaped && year_of(date).is_some()).then_some(date)
}

/// Fills what the album's files leave empty from the release it was matched
/// with: its first date on the album, its year and its genres on the tracks
/// that pair, and their credits beside them. A track there that no longer
/// pairs loses what it was given.
pub(super) async fn fill(
    tx: &mut Transaction<'_, Sqlite>,
    album: &Album,
    resolution: &Resolution,
    fields: MusicBrainzFields,
) -> Result<(), sqlx::Error> {
    let facts = &resolution.facts;
    let date = facts
        .original_date
        .as_deref()
        .filter(|_| fields.dates)
        .and_then(whole_date);
    let year = date.and(facts.original_year);
    let on_album = AlbumFallback {
        year,
        original_release_date: date.map(str::to_owned),
    };
    let on_tracks = TrackFallback {
        year,
        genres: Some(facts.genres.clone()).filter(|genres| fields.genres && !genres.is_empty()),
    };
    let paired: HashSet<&str> = resolution
        .tracks
        .iter()
        .filter_map(|pair| album.track_id(pair.track_id))
        .collect();
    // The credits of the tracks that were compared: those of the recording a
    // track pairs with, and none for one that pairs with nothing. A track
    // whose file is away was not compared and keeps what it has. With the
    // field left out nothing is written, and nothing taken back either.
    let mut credited: HashMap<String, Vec<CreditRow>> = HashMap::new();
    if fields.credits {
        for id in &album.track_ids {
            credited.insert(id.clone(), Vec::new());
        }
        for pair in &resolution.tracks {
            if let Some(id) = album.track_id(pair.track_id) {
                credited.insert(id.to_owned(), credits::rows(&pair.credits));
            }
        }
    }
    // A field the operator no longer lets a match fill is not filled; nor is
    // what it was given before taken away, of a track that pairs or of one that
    // does not: that is for someone to undo.
    let mut on_album = on_album;
    if !fields.dates {
        on_album = stored_album_fallback(tx, &album.id)
            .await?
            .unwrap_or_default();
    }
    let mut given = Vec::with_capacity(album.track_ids.len());
    for id in &album.track_ids {
        let mut fallback = if paired.contains(id.as_str()) {
            on_tracks.clone()
        } else {
            TrackFallback::default()
        };
        if !(fields.dates && fields.genres) {
            let before = stored_track_fallback(tx, id).await?.unwrap_or_default();
            if !fields.dates {
                fallback.year = before.year;
            }
            if !fields.genres {
                fallback.genres = before.genres;
            }
        }
        given.push((id.as_str(), Some(fallback)));
    }
    // A track whose file is away was not compared. What it was given stays only
    // where this release says the same: it would come back with the values of
    // one that the album has left.
    let away: Vec<String> = sqlx::query_scalar(
        "SELECT f.track_id FROM musicbrainz_track_fill f JOIN track t ON t.id = f.track_id \
         WHERE t.album_id = ? AND t.is_available = 0",
    )
    .bind(&album.id)
    .fetch_all(&mut **tx)
    .await?;
    for id in &away {
        let mut kept = stored_track_fallback(tx, id).await?.unwrap_or_default();
        if fields.dates && kept.year != on_tracks.year {
            kept.year = None;
        }
        if fields.genres && kept.genres != on_tracks.genres {
            kept.genres = None;
        }
        given.push((id.as_str(), Some(kept)));
    }
    write_fills(
        tx,
        &album.library_id,
        &album.id,
        Some(&on_album),
        &given,
        Some(&facts.release_mbid),
        &credited,
    )
    .await?;
    if fields.credits {
        credits::drop_those_of_other_releases(tx, &album.id, &facts.release_mbid).await?;
        credits::settled(tx, &album.id).await?;
    }
    Ok(())
}

/// Gives the tracks of an applied album the credits `release` has for the
/// recordings they were paired with, and says so on the decision, which is
/// otherwise left as it is. A track that was paired with nothing has none.
///
/// A release that is gone says nothing, so what the tracks carry of it
/// stays, as what a match filled does: it is for someone to take back. What
/// they carry of another release goes, and those tracks are announced.
///
/// MusicBrainz merges recordings, and the release then lists another
/// identifier than the one the pair was recorded with. Such a track is
/// credited with what it pairs with now, compared as the album was, and its
/// pair is moved to that recording: the credits are then those of the
/// recording the pair names. One that pairs with nothing now is credited
/// with nothing, and its pair is left as the decision recorded it.
pub(super) async fn credit(
    tx: &mut Transaction<'_, Sqlite>,
    album: &Album,
    release_id: &str,
    release: Option<&Release>,
) -> Result<(), sqlx::Error> {
    let pairs: Vec<(String, String)> = sqlx::query_as(
        "SELECT track_id, recording_id FROM musicbrainz_track_match WHERE album_id = ?",
    )
    .bind(&album.id)
    .fetch_all(&mut **tx)
    .await?;
    let Some(release) = release else {
        // Those of this release stay. Those of another, kept while the field
        // was left out, are nobody's word on the album as it is matched now.
        let library = row_uuid(&album.library_id)?;
        let now = now_ms();
        for id in credits::drop_all_of_other_releases(tx, &album.id, release_id).await? {
            credits::announce(tx, library, row_uuid(&id)?, now).await?;
        }
        return credits::settled(tx, &album.id).await;
    };
    let given = credits::by_recording(release);
    // Compared again only if a recording is missing, which is rare.
    let mut afresh = None;
    let mut credited = 0_i64;
    let now = now_ms();
    let library = row_uuid(&album.library_id)?;
    for id in &album.track_ids {
        let rows = match pairs.iter().find(|(track, _)| track == id) {
            None => Vec::new(),
            Some((_, recording)) => match given.get(recording.as_str()) {
                Some(rows) => rows.clone(),
                None => {
                    let afresh = afresh.get_or_insert_with(|| {
                        waveflow_core::enrichment::resolve::resolution(&album.local, release, false)
                    });
                    let now_pairs = afresh
                        .tracks
                        .iter()
                        .find(|pair| album.track_id(pair.track_id) == Some(id.as_str()))
                        .filter(|pair| is_mbid(&pair.recording_mbid));
                    // The pair follows, so that it names the recording these
                    // credits are of and not one the release has lost.
                    if let Some(pair) = now_pairs {
                        sqlx::query(
                            "UPDATE musicbrainz_track_match SET recording_id = ?, score = ? \
                             WHERE track_id = ?",
                        )
                        .bind(&pair.recording_mbid)
                        .bind(pair.score.clamp(0.0, 1.0))
                        .bind(id)
                        .execute(&mut **tx)
                        .await?;
                    }
                    now_pairs
                        .map(|pair| credits::rows(&pair.credits))
                        .unwrap_or_default()
                }
            },
        };
        credited += i64::from(!rows.is_empty());
        if credits::write(tx, &album.library_id, id, Some(release_id), &rows).await? {
            credits::announce(tx, library, row_uuid(id)?, now).await?;
        }
    }
    // What the review says the release gives, now that it has been read.
    sqlx::query(
        "UPDATE musicbrainz_album_decision SET release_credited_tracks = ? WHERE album_id = ?",
    )
    .bind(credited)
    .bind(&album.id)
    .execute(&mut **tx)
    .await?;
    // A track that is away was given nothing here. What it holds of another
    // release, from before the album was matched with this one, goes.
    credits::drop_those_of_other_releases(tx, &album.id, release_id).await?;
    credits::settled(tx, &album.id).await
}

/// Empties the columns that still show what a match filled of the album, and
/// forgets the rest of it, the tracks whose files are away included.
pub(super) async fn take_back(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: &str,
    album_id: &str,
) -> Result<(), sqlx::Error> {
    let filled: Vec<String> = sqlx::query_scalar(
        "SELECT f.track_id FROM musicbrainz_track_fill f JOIN track t ON t.id = f.track_id \
         WHERE t.album_id = ?",
    )
    .bind(album_id)
    .fetch_all(&mut **tx)
    .await?;
    // A track may carry credits and no fill: its files said everything else.
    let credited = credits::credited_tracks(tx, album_id).await?;
    let given: Vec<_> = filled
        .iter()
        .chain(credited.iter().filter(|id| !filled.contains(id)))
        .map(|id| (id.as_str(), None))
        .collect();
    let none: HashMap<String, Vec<CreditRow>> =
        credited.iter().map(|id| (id.clone(), Vec::new())).collect();
    // The cover a match gave shows on the songs with none of their own.
    let covered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM musicbrainz_album_fill \
           WHERE album_id = ? AND artwork_in_catalog = 1)",
    )
    .bind(album_id)
    .fetch_one(&mut **tx)
    .await?;
    write_fills(tx, library_id, album_id, None, &given, None, &none).await?;
    if covered {
        cover::announce_uncovered_tracks(tx, row_uuid(library_id)?, album_id, now_ms()).await?;
    }
    Ok(())
}

async fn write_fills(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: &str,
    album_id: &str,
    on_album: Option<&AlbumFallback>,
    on_tracks: &[(&str, Option<TrackFallback>)],
    release: Option<&str>,
    credited: &HashMap<String, Vec<CreditRow>>,
) -> Result<(), sqlx::Error> {
    let now = now_ms();
    let library = row_uuid(library_id)?;
    let mut moved = settle_album_fill(tx, library, album_id, on_album, now).await?;
    for (track_id, fallback) in on_tracks {
        let track = row_uuid(track_id)?;
        let filled = settle_track_fill(tx, library, track, fallback.as_ref(), now).await?;
        moved |= filled;
        // A track named in `credited` has exactly those credits from here on.
        // One whose year or genres moved is announced already.
        if let Some(rows) = credited.get(*track_id) {
            if credits::write(tx, library_id, track_id, release, rows).await? && !filled {
                credits::announce(tx, library, track, now).await?;
            }
        }
    }
    // The album too when only its tracks moved: its genres are theirs, and a
    // client that mirrors albums reads one again only when it is named.
    let readable = moved
        && sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM track WHERE album_id = ? AND is_available = 1)",
        )
        .bind(album_id)
        .fetch_one(&mut **tx)
        .await?;
    if readable {
        record_library_event(
            tx,
            LibraryChange {
                library_id: library,
                entity_type: "album",
                entity_id: row_uuid(album_id)?,
                action: "upsert",
                payload: serde_json::json!({}),
                changed_at: now,
                origin_device_id: None,
            },
        )
        .await?;
    }
    Ok(())
}

fn row_uuid(value: &str) -> Result<Uuid, sqlx::Error> {
    value
        .parse()
        .map_err(|error: uuid::Error| sqlx::Error::Decode(Box::new(error)))
}
