//! A local album as the matcher reads it, and the signature that says whether
//! it still reads the same (RFC-032 decision 4).

use std::collections::{BTreeSet, HashMap};

use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use waveflow_core::enrichment::{LocalAlbum, LocalTrack};
use waveflow_core::metadata::{album_match::TrackSignals, musicbrainz::is_mbid};

use super::*;

/// One album, read with its available tracks and their corrections.
#[derive(Debug, Clone)]
pub(super) struct Album {
    pub id: String,
    pub library_id: String,
    /// What the core's matcher takes. Its ids are positions in `track_ids`:
    /// the core numbers rows, and this schema names them.
    pub local: LocalAlbum,
    pub track_ids: Vec<String>,
    /// The one release the files name. Files naming two name none (decision
    /// 5), and so does a tag that is not an identifier.
    pub tagged_release: Option<String>,
    /// The latest year its tracks are dated, corrections included and what a
    /// match filled left out. Not part of the signature, since the matcher does
    /// not read it: `due` weighs it apart. Read from the tracks and not from the
    /// album's own column, which is the last file's to be written: the latest,
    /// so that an old song on a later record casts no doubt on it.
    pub file_year: Option<i64>,
    /// A hash of everything else above, which is what the matcher weighs.
    pub signature: String,
}

/// One track's row, in the order the matcher is given them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TrackRow {
    pub disc: i64,
    pub number: i64,
    pub title: String,
    pub id: String,
    pub duration_ms: i64,
    pub track_number: Option<i64>,
    pub disc_number: Option<i64>,
    pub release: Option<String>,
}

impl Album {
    pub(super) fn new(
        id: String,
        library_id: String,
        title: String,
        artist: Option<String>,
        file_year: Option<i64>,
        mut tracks: Vec<TrackRow>,
    ) -> Self {
        // By what the matcher reads, and the id last: two reads of one album
        // give it the same order, so the same pairing and the same signature.
        tracks.sort();
        let named: BTreeSet<String> = tracks
            .iter()
            .filter_map(|track| track.release.as_deref())
            .map(|release| release.trim().to_lowercase())
            .filter(|release| is_mbid(release))
            .collect();
        let tagged_release = match named.len() {
            1 => named.into_iter().next(),
            _ => None,
        };
        let signature = signature(&title, artist.as_deref(), &tracks);
        let track_ids = tracks.iter().map(|track| track.id.clone()).collect();
        let local = LocalAlbum {
            album_id: 0,
            title,
            artist,
            tracks: tracks
                .into_iter()
                .enumerate()
                .map(|(index, track)| LocalTrack {
                    track_id: index as i64,
                    signals: TrackSignals {
                        title: track.title,
                        // A zero length is "not measured", not a track lasting
                        // no time.
                        duration_ms: (track.duration_ms > 0).then_some(track.duration_ms),
                        track_number: track.track_number,
                        disc_number: track.disc_number,
                    },
                    // The matcher never reads it.
                    file_path: String::new(),
                })
                .collect(),
        };
        Self {
            id,
            library_id,
            local,
            track_ids,
            tagged_release,
            file_year,
            signature,
        }
    }

    /// The track a pair of the core's is about, by the position it was given.
    pub(super) fn track_id(&self, position: i64) -> Option<&str> {
        let index = usize::try_from(position).ok()?;
        self.track_ids.get(index).map(String::as_str)
    }
}

/// Exactly what the matcher reads, hashed: the album's title and artist, and
/// for each track its id, title, length, numbers and tagged release. Written
/// as JSON first, so that no value can run into the next.
///
/// A rating, a play, a lyric or a year moves none of it.
fn signature(title: &str, artist: Option<&str>, tracks: &[TrackRow]) -> String {
    let tracks: Vec<_> = tracks
        .iter()
        .map(|track| {
            serde_json::json!([
                track.id,
                track.title,
                track.duration_ms,
                track.track_number,
                track.disc_number,
                track.release,
            ])
        })
        .collect();
    hex::encode(Sha256::digest(
        serde_json::json!([title, artist, tracks]).to_string(),
    ))
}

/// The albums of `ids` that still have an available track, with corrections
/// applied as every read of a song applies them.
pub(super) async fn load_albums(
    connection: &mut SqliteConnection,
    ids: &[String],
) -> Result<Vec<Album>, sqlx::Error> {
    let ids = serde_json::json!(ids).to_string();
    let mut tracks: HashMap<String, (Option<i64>, Vec<TrackRow>)> = HashMap::new();
    for row in sqlx::query(
        "SELECT t.album_id, t.id, COALESCE(ovr.title, t.title) AS title, t.duration_ms, \
           COALESCE(ovr.track_number, t.track_number) AS track_number, \
           COALESCE(ovr.disc_number, t.disc_number) AS disc_number, t.musicbrainz_release_id, \
           COALESCE(ovr.year, CASE WHEN f.year_in_catalog = 1 THEN NULL ELSE t.year END) AS year \
         FROM track t LEFT JOIN track_override ovr ON ovr.track_id = t.id \
         LEFT JOIN musicbrainz_track_fill f ON f.track_id = t.id \
         WHERE t.album_id IN (SELECT value FROM json_each(?)) AND t.is_available = 1",
    )
    .bind(&ids)
    .fetch_all(&mut *connection)
    .await?
    {
        let track_number: Option<i64> = row.try_get("track_number")?;
        let disc_number: Option<i64> = row.try_get("disc_number")?;
        let (year, rows) = tracks.entry(row.try_get("album_id")?).or_default();
        *year = (*year).max(row.try_get("year")?);
        rows.push(TrackRow {
            disc: disc_number.unwrap_or(1),
            number: track_number.unwrap_or(i64::MAX),
            title: row.try_get("title")?,
            id: row.try_get("id")?,
            duration_ms: row.try_get("duration_ms")?,
            track_number,
            disc_number,
            release: row.try_get("musicbrainz_release_id")?,
        });
    }
    let albums: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT al.id, al.library_id, al.title, COALESCE(al.album_artist_name, ar.name) \
         FROM album al LEFT JOIN artist ar ON ar.id = al.album_artist_id \
         WHERE al.id IN (SELECT value FROM json_each(?)) ORDER BY al.created_at, al.id",
    )
    .bind(&ids)
    .fetch_all(&mut *connection)
    .await?;
    Ok(albums
        .into_iter()
        .filter_map(|(id, library_id, title, artist)| {
            let (file_year, tracks) = tracks.remove(&id)?;
            Some(Album::new(id, library_id, title, artist, file_year, tracks))
        })
        .collect())
}
