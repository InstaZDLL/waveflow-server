//! The credits a matched release gives a track (RFC-032 decision 6): who
//! wrote, played and recorded it, as MusicBrainz has it.
//!
//! They are names kept beside the catalogue, in `musicbrainz_track_credit`,
//! and nothing else: no artist is made of one, and `track_credit`, which the
//! scan rewrites from the file, is not touched. Everything here runs inside
//! the caller's transaction, under the writer gate.

use waveflow_core::enrichment::{extract, Credit};
use waveflow_core::metadata::musicbrainz::{is_mbid, MusicBrainzClient, Release};

use super::album::Album;
use super::pass::{read_enrolled, Recorded, Turn, TurnError};
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;
use crate::storage::catalog::{record_library_event, LibraryChange};

/// How many credits a track keeps: the core's bound, held here too since the
/// table is this server's.
const MAX_CREDITS: usize = 40;
/// How long a role, a name or a detail may be. MusicBrainz is typed by hand,
/// and a row is shown whole.
const MAX_TEXT: usize = 200;

/// One credit as the table holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CreditRow {
    pub role: String,
    pub name: String,
    pub detail: String,
    pub artist_mbid: Option<String>,
}

fn bounded(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

/// What is kept of the credits a release gives one track, in its order. One
/// with no role or no name says nothing and is left out, as a repeat is.
pub(super) fn rows(credits: &[Credit]) -> Vec<CreditRow> {
    let mut rows: Vec<CreditRow> = Vec::new();
    for credit in credits {
        let row = CreditRow {
            role: bounded(&credit.role),
            name: bounded(&credit.name),
            detail: bounded(&credit.detail),
            artist_mbid: credit
                .artist_mbid
                .as_deref()
                .filter(|id| is_mbid(id))
                .map(str::to_owned),
        };
        let repeat = rows.iter().any(|kept| {
            kept.role == row.role && kept.name == row.name && kept.detail == row.detail
        });
        if row.role.is_empty() || row.name.is_empty() || repeat {
            continue;
        }
        rows.push(row);
        if rows.len() == MAX_CREDITS {
            break;
        }
    }
    rows
}

/// The credits of every recording of a release, by its identifier. A
/// recording the release lists twice is credited as it is the first time.
pub(super) fn by_recording(release: &Release) -> HashMap<&str, Vec<CreditRow>> {
    let mut credits = HashMap::new();
    for track in release.media.iter().flat_map(|medium| &medium.tracks) {
        if let Some(recording) = &track.recording {
            credits
                .entry(recording.id.as_str())
                .or_insert_with(|| rows(&extract::track_credits(track)));
        }
    }
    credits
}

async fn stored(
    tx: &mut Transaction<'_, Sqlite>,
    track_id: &str,
) -> Result<Vec<CreditRow>, sqlx::Error> {
    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT role, name, detail, artist_mbid FROM musicbrainz_track_credit \
         WHERE track_id = ? ORDER BY position",
    )
    .bind(track_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(role, name, detail, artist_mbid)| CreditRow {
            role,
            name,
            detail,
            artist_mbid,
        })
        .collect())
}

/// Makes a track's credits exactly `credits`, read from `release`, an empty
/// list taking them away. Says whether what a member reads of them changed:
/// the same credits said again by another release are theirs from then on,
/// and read as they did.
///
/// `position` counts across the roles, so the order MusicBrainz lists them in
/// is the order they are read back in.
pub(super) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: &str,
    track_id: &str,
    release: Option<&str>,
    credits: &[CreditRow],
) -> Result<bool, sqlx::Error> {
    if stored(tx, track_id).await? == credits {
        sqlx::query(
            "UPDATE musicbrainz_track_credit SET release_id = ?1 \
             WHERE track_id = ?2 AND release_id IS NOT ?1",
        )
        .bind(release)
        .bind(track_id)
        .execute(&mut **tx)
        .await?;
        return Ok(false);
    }
    sqlx::query("DELETE FROM musicbrainz_track_credit WHERE track_id = ?")
        .bind(track_id)
        .execute(&mut **tx)
        .await?;
    for (position, credit) in credits.iter().enumerate() {
        sqlx::query(
            "INSERT INTO musicbrainz_track_credit \
               (track_id, library_id, role, position, name, detail, artist_mbid, release_id) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(track_id)
        .bind(library_id)
        .bind(&credit.role)
        .bind(position as i64)
        .bind(&credit.name)
        .bind(&credit.detail)
        .bind(&credit.artist_mbid)
        .bind(release)
        .execute(&mut **tx)
        .await?;
    }
    Ok(true)
}

/// Tells whoever mirrors the library that a track reads differently: its
/// credits are part of what Properties shows. A track whose file is away is
/// not announced, as nothing of it is.
pub(super) async fn announce(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    track_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    let readable: Option<String> =
        sqlx::query_scalar("SELECT full_hash FROM track WHERE id = ? AND is_available = 1")
            .bind(track_id.to_string())
            .fetch_optional(&mut **tx)
            .await?;
    let Some(full_hash) = readable else {
        return Ok(());
    };
    record_library_event(
        tx,
        LibraryChange {
            library_id,
            entity_type: "track",
            entity_id: track_id,
            action: "upsert",
            payload: serde_json::json!({ "full_hash": full_hash }),
            changed_at: now,
            // What the server derived is nobody's own echo.
            origin_device_id: None,
        },
    )
    .await
}

/// The tracks of an album that carry a credit, whether or not their files are
/// there.
pub(super) async fn credited_tracks(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT t.id FROM track t WHERE t.album_id = ? AND EXISTS \
           (SELECT 1 FROM musicbrainz_track_credit c WHERE c.track_id = t.id)",
    )
    .bind(album_id)
    .fetch_all(&mut **tx)
    .await
}

/// Drops the credits the album's away tracks hold from another release than
/// `release`. A track whose file is away is not compared, so it keeps what it
/// has, which is right only while it is this release's: come back, it would
/// read as credited by a match that never looked at it. Nothing is announced
/// of a track that is not there.
pub(super) async fn drop_those_of_other_releases(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
    release: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM musicbrainz_track_credit WHERE release_id IS NOT ?1 AND track_id IN \
           (SELECT id FROM track WHERE album_id = ?2 AND is_available = 0)",
    )
    .bind(release)
    .bind(album_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Takes from every track of the album the credits another release than
/// `release` gave it, and answers the tracks that held some.
///
/// For the album whose release is gone: nothing can be written in their
/// place, and what stays would be read as the word of the release the album
/// is matched with, which never gave it.
pub(super) async fn drop_all_of_other_releases(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
    release: &str,
) -> Result<Vec<String>, sqlx::Error> {
    let held: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT c.track_id FROM musicbrainz_track_credit c \
         JOIN track t ON t.id = c.track_id \
         WHERE t.album_id = ?2 AND c.release_id IS NOT ?1",
    )
    .bind(release)
    .bind(album_id)
    .fetch_all(&mut **tx)
    .await?;
    sqlx::query(
        "DELETE FROM musicbrainz_track_credit WHERE release_id IS NOT ?1 AND track_id IN \
           (SELECT id FROM track WHERE album_id = ?2)",
    )
    .bind(release)
    .bind(album_id)
    .execute(&mut **tx)
    .await?;
    Ok(held)
}

/// Says the credits the album's tracks hold from release `old` are those of
/// `new`, which MusicBrainz answers for it now.
pub(super) async fn rename_release(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
    old: &str,
    new: &str,
) -> Result<(), sqlx::Error> {
    if old == new {
        return Ok(());
    }
    sqlx::query(
        "UPDATE musicbrainz_track_credit SET release_id = ?1 WHERE release_id = ?2 \
           AND track_id IN (SELECT id FROM track WHERE album_id = ?3)",
    )
    .bind(new)
    .bind(old)
    .bind(album_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Says the album's credits are as its release gives them, so no pass reads
/// the release again for them.
pub(super) async fn settled(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE musicbrainz_album_decision SET credits_settled = 1 WHERE album_id = ?")
        .bind(album_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The release an applied album is owed its credits from, when it has not been
/// given them: it was applied before they were kept, or while the operator
/// left `credits` out of the fields. `None` while the field is left out.
pub(super) fn credits_owed(recorded: Option<&Recorded>, credits: bool) -> Option<String> {
    recorded
        .filter(|recorded| {
            credits && recorded.state == AlbumDecisionState::Applied && !recorded.credits_settled
        })
        .and_then(|recorded| recorded.release_id.clone())
}

impl DomainServices {
    /// Gives an applied album the credits of its release, and nothing else.
    ///
    /// The decision is not weighed again: an album a manager accepted while
    /// it was doubtful would read as doubtful still, and lose a standing it
    /// was given on purpose. The pairs recorded when it was applied say which
    /// recording each track is, and the release says who is credited on it.
    /// A release MusicBrainz no longer has gives nothing, takes away nothing
    /// it gave and only what another release did, and is not asked for again. One it could not be read from is
    /// asked for at a later pass, as an album that failed is.
    pub(super) async fn credit_album(
        &self,
        client: &MusicBrainzClient,
        album: &Album,
        recorded: Option<Recorded>,
        release_id: &str,
        left: u64,
    ) -> Result<Turn, TurnError> {
        // A release MusicBrainz says it does not have is gone. Any failure,
        // a refusal included, says nothing of it: an answer too large to read
        // is not an absence, and the album stays owed.
        let release = match client.get_release(release_id).await.map_err(Into::into) {
            Ok(release) => release,
            // The release's own, and no sign that MusicBrainz is down.
            Err(MusicBrainzError::Refused) => return Ok(Turn::Owed),
            Err(error) => return Err(error.into()),
        };
        let writer = self.db.writer_guard().await;
        let mut tx = self
            .db
            .begin_write(&writer)
            .await
            .map_err(TurnError::Unwritten)?;
        let unmoved = !self.enrichment_engine.left_since(&album.library_id, left)
            && read_enrolled(&mut tx, &album.id)
                .await
                .map_err(TurnError::Unwritten)?
                .is_some_and(|(now, then)| now.signature == album.signature && then == recorded);
        if !unmoved {
            return Ok(Turn::Dropped);
        }
        record::credit(&mut tx, album, release_id, release.as_ref())
            .await
            .map_err(TurnError::Unwritten)?;
        tx.commit().await.map_err(TurnError::Unwritten)?;
        Ok(Turn::Credited)
    }
}
