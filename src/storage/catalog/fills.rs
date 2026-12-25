//! What a MusicBrainz match filled in where the files have nothing (RFC-032
//! decision 6), and the one rule for what shows: the correction, else the
//! file's tag, else the fill.
//!
//! The fill is kept whatever shows, beside a mark saying whether it is the
//! value in the catalogue column. The mark is what tells the two apart
//! afterwards: a scan and a correction read it, and taking a fill back empties
//! a column only where it is set.
//!
//! **A fill goes with the track's album.** A file retagged into another album
//! leaves behind what was said of the one it was in, and that one is then to be
//! compared again, so that a file that comes back is filled again.

use sqlx::{Row, Sqlite, Transaction};
use uuid::Uuid;

use super::{record_library_event, LibraryChange};

/// What a match says of an album, for the columns its files leave empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AlbumFallback {
    pub year: Option<i64>,
    pub original_release_date: Option<String>,
}

/// What a match says of a track. `None` for a field it fills nothing of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TrackFallback {
    pub year: Option<i64>,
    pub genres: Option<Vec<String>>,
}

fn encode(names: &[String]) -> String {
    serde_json::json!(names).to_string()
}

fn decode(raw: Option<String>) -> Result<Option<Vec<String>>, sqlx::Error> {
    raw.map(|raw| serde_json::from_str(&raw))
        .transpose()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

/// The fallback of a track a scan is about to write into `album`, or `None`.
/// One filled for another album is dropped, and its credits with it: they
/// were said of that album's release.
pub(super) async fn scanned_track_fallback(
    tx: &mut Transaction<'_, Sqlite>,
    track_id: Uuid,
    album: Option<Uuid>,
) -> Result<Option<TrackFallback>, sqlx::Error> {
    let Some(row) = sqlx::query(
        "SELECT t.album_id, f.track_id IS NOT NULL AS filled, f.year, f.genres_json \
         FROM track t LEFT JOIN musicbrainz_track_fill f ON f.track_id = t.id \
         WHERE t.id = ?1 AND (f.track_id IS NOT NULL OR EXISTS \
           (SELECT 1 FROM musicbrainz_track_credit c WHERE c.track_id = t.id))",
    )
    .bind(track_id.to_string())
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };
    let filled_for: Option<String> = row.try_get("album_id")?;
    if filled_for != album.map(|id| id.to_string()) {
        sqlx::query("DELETE FROM musicbrainz_track_fill WHERE track_id = ?")
            .bind(track_id.to_string())
            .execute(&mut **tx)
            .await?;
        sqlx::query("DELETE FROM musicbrainz_track_credit WHERE track_id = ?")
            .bind(track_id.to_string())
            .execute(&mut **tx)
            .await?;
        // A signature no album has. Retagged back before a pass looked, the
        // album would read as it did when it was filled, and never be due.
        sqlx::query(
            "UPDATE musicbrainz_album_decision SET signature = printf('%064d', 0) \
             WHERE album_id = ?",
        )
        .bind(&filled_for)
        .execute(&mut **tx)
        .await?;
        return Ok(None);
    }
    // Credits and no fill: the file says everything a fill would.
    if !row.try_get::<bool, _>("filled")? {
        return Ok(None);
    }
    Ok(Some(TrackFallback {
        year: row.try_get("year")?,
        genres: decode(row.try_get("genres_json")?)?,
    }))
}

/// What a match gave an album before, `None` when nothing.
pub(crate) async fn stored_album_fallback(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
) -> Result<Option<AlbumFallback>, sqlx::Error> {
    sqlx::query("SELECT year, original_release_date FROM musicbrainz_album_fill WHERE album_id = ?")
        .bind(album_id)
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| {
            Ok(AlbumFallback {
                year: row.try_get("year")?,
                original_release_date: row.try_get("original_release_date")?,
            })
        })
        .transpose()
}

/// What a match gave a track before, `None` when nothing.
pub(crate) async fn stored_track_fallback(
    tx: &mut Transaction<'_, Sqlite>,
    track_id: &str,
) -> Result<Option<TrackFallback>, sqlx::Error> {
    sqlx::query("SELECT year, genres_json FROM musicbrainz_track_fill WHERE track_id = ?")
        .bind(track_id)
        .fetch_optional(&mut **tx)
        .await?
        .map(|row| {
            Ok(TrackFallback {
                year: row.try_get("year")?,
                genres: decode(row.try_get("genres_json")?)?,
            })
        })
        .transpose()
}

/// Says which of a track's fallbacks are in the catalogue, once it is written.
pub(super) async fn mark_track_fill(
    tx: &mut Transaction<'_, Sqlite>,
    track_id: Uuid,
    year: bool,
    genres: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE musicbrainz_track_fill SET year_in_catalog = ?, genres_in_catalog = ? \
         WHERE track_id = ?",
    )
    .bind(year)
    .bind(genres)
    .bind(track_id.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The genre list in the catalogue is a correction from here on, or the file's:
/// taking the fill back must leave it.
pub(super) async fn unmark_track_genres(
    tx: &mut Transaction<'_, Sqlite>,
    track_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE musicbrainz_track_fill SET genres_in_catalog = 0 \
         WHERE track_id = ? AND genres_in_catalog = 1",
    )
    .bind(track_id.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A file that names an album's year, original date or cover takes the column,
/// and the fill is no longer what shows, even when the two are equal. Says
/// whether the cover a match gave stopped being the album's: its songs with
/// no cover of their own showed it, and no longer do.
pub(super) async fn unmark_album_fill(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: Uuid,
    year: bool,
    original_release_date: bool,
    artwork: bool,
) -> Result<bool, sqlx::Error> {
    if !(year || original_release_date || artwork) {
        return Ok(false);
    }
    let uncovered = artwork
        && sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM musicbrainz_album_fill \
               WHERE album_id = ? AND artwork_in_catalog = 1)",
        )
        .bind(album_id.to_string())
        .fetch_one(&mut **tx)
        .await?;
    sqlx::query(
        "UPDATE musicbrainz_album_fill SET \
           year_in_catalog = year_in_catalog AND NOT ?2, \
           original_release_date_in_catalog = original_release_date_in_catalog AND NOT ?3, \
           artwork_in_catalog = artwork_in_catalog AND NOT ?4 \
         WHERE album_id = ?1",
    )
    .bind(album_id.to_string())
    .bind(year)
    .bind(original_release_date)
    .bind(artwork)
    .execute(&mut **tx)
    .await?;
    Ok(uncovered)
}

/// Tells whoever mirrors the library that the album's songs with no cover of
/// their own read differently: they showed the cover a match gave the album
/// (`song_select!`), which a file's has just replaced.
pub(super) async fn announce_uncovered_tracks(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    let tracks: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, full_hash FROM track \
         WHERE album_id = ? AND artwork_hash IS NULL AND is_available = 1",
    )
    .bind(album_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    for (id, full_hash) in tracks {
        super::record_library_event(
            tx,
            super::LibraryChange {
                library_id,
                entity_type: "track",
                entity_id: Uuid::parse_str(&id)
                    .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                action: "upsert",
                payload: serde_json::json!({ "full_hash": full_hash }),
                changed_at: now,
                // What the server derived is nobody's own echo.
                origin_device_id: None,
            },
        )
        .await?;
    }
    Ok(())
}

/// A genre by name, as the library already writes it. A fill names a genre the
/// files may have too, and does not rename theirs: "hip hop" in a file stays
/// "hip hop" when MusicBrainz says "Hip Hop".
pub(super) async fn genre_as_written(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    name: &str,
    now: i64,
) -> Result<(String, String), sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO genre (id, library_id, name, canonical_name, created_at) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT (library_id, canonical_name) DO UPDATE SET name = genre.name \
         RETURNING id, name",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(library_id.to_string())
    .bind(name.trim())
    .bind(crate::library::canonical_key::canonical_key(name))
    .bind(now)
    .fetch_one(&mut **tx)
    .await
}

/// Gives an album its fallback, or takes it away with `None`, and brings the
/// columns to what the rule says. Says whether a column moved.
///
/// The cover is given apart, by [`settle_album_cover`], since it is fetched
/// apart; a fallback with nothing in it leaves the cover where it is. `None`
/// takes everything a match gave the album, the cover with the rest.
pub(crate) async fn settle_album_fill(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: &str,
    fallback: Option<&AlbumFallback>,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query(
        "SELECT al.year, al.original_release_date, \
           COALESCE(f.year_in_catalog, 0) AS filled_year, \
           COALESCE(f.original_release_date_in_catalog, 0) AS filled_date, \
           f.artwork_hash IS NOT NULL AS covered \
         FROM album al LEFT JOIN musicbrainz_album_fill f ON f.album_id = al.id WHERE al.id = ?",
    )
    .bind(album_id)
    .fetch_one(&mut **tx)
    .await?;
    let shown: (Option<i64>, Option<String>) =
        (row.try_get("year")?, row.try_get("original_release_date")?);
    let filled_year: bool = row.try_get("filled_year")?;
    let filled_date: bool = row.try_get("filled_date")?;
    let tagged = (
        shown.0.filter(|_| !filled_year),
        shown.1.clone().filter(|_| !filled_date),
    );
    let none = AlbumFallback::default();
    let mut moved = false;
    // A cover outlives a fallback with nothing else in it, and goes with one
    // that is taken away.
    let keeps_cover = fallback.is_some() && row.try_get::<bool, _>("covered")?;
    if fallback.is_none() {
        moved = settle_album_cover(tx, library_id, album_id, None, now).await?;
    }
    let fallback = fallback.unwrap_or(&none);
    let becomes = (
        tagged.0.or(fallback.year),
        tagged
            .1
            .clone()
            .or_else(|| fallback.original_release_date.clone()),
    );
    if becomes != shown {
        moved = true;
        sqlx::query(
            "UPDATE album SET year = ?, original_release_date = ?, updated_at = ? WHERE id = ?",
        )
        .bind(becomes.0)
        .bind(&becomes.1)
        .bind(now)
        .bind(album_id)
        .execute(&mut **tx)
        .await?;
    }
    if *fallback == none && !keeps_cover {
        sqlx::query("DELETE FROM musicbrainz_album_fill WHERE album_id = ?")
            .bind(album_id)
            .execute(&mut **tx)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO musicbrainz_album_fill (album_id, library_id, year, year_in_catalog, \
               original_release_date, original_release_date_in_catalog, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (album_id) DO UPDATE SET year = excluded.year, \
               year_in_catalog = excluded.year_in_catalog, \
               original_release_date = excluded.original_release_date, \
               original_release_date_in_catalog = excluded.original_release_date_in_catalog, \
               updated_at = excluded.updated_at",
        )
        .bind(album_id)
        .bind(library_id.to_string())
        .bind(fallback.year)
        .bind(tagged.0.is_none() && fallback.year.is_some())
        .bind(&fallback.original_release_date)
        .bind(tagged.1.is_none() && fallback.original_release_date.is_some())
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(moved)
}

/// Gives an album the cover a match found for it, or takes it away with
/// `None`, under the rule the rest of a fill follows: the cover the files or a
/// person gave shows, else this one. Says whether the album's cover moved.
///
/// `hash` names a row of `artwork` the caller has written. A cover that stops
/// being the fallback is not removed from the store here: the artwork sweep
/// collects an image once nothing names it.
pub(crate) async fn settle_album_cover(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: &str,
    hash: Option<&str>,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query(
        "SELECT al.artwork_hash, COALESCE(f.artwork_in_catalog, 0) AS filled, \
           f.album_id IS NOT NULL AS kept, \
           f.year IS NULL AND f.original_release_date IS NULL AS only_cover \
         FROM album al LEFT JOIN musicbrainz_album_fill f ON f.album_id = al.id WHERE al.id = ?",
    )
    .bind(album_id)
    .fetch_one(&mut **tx)
    .await?;
    let shown: Option<String> = row.try_get("artwork_hash")?;
    let filled: bool = row.try_get("filled")?;
    let given = shown.clone().filter(|_| !filled);
    let becomes = given.clone().or_else(|| hash.map(str::to_owned));
    let moved = becomes != shown;
    if moved {
        sqlx::query("UPDATE album SET artwork_hash = ?, updated_at = ? WHERE id = ?")
            .bind(&becomes)
            .bind(now)
            .bind(album_id)
            .execute(&mut **tx)
            .await?;
    }
    match hash {
        Some(hash) => {
            sqlx::query(
                "INSERT INTO musicbrainz_album_fill \
                   (album_id, library_id, artwork_hash, artwork_in_catalog, updated_at) \
                 VALUES (?, ?, ?, ?, ?) \
                 ON CONFLICT (album_id) DO UPDATE SET artwork_hash = excluded.artwork_hash, \
                   artwork_in_catalog = excluded.artwork_in_catalog, \
                   updated_at = excluded.updated_at",
            )
            .bind(album_id)
            .bind(library_id.to_string())
            .bind(hash)
            .bind(given.is_none())
            .bind(now)
            .execute(&mut **tx)
            .await?;
        }
        None if row.try_get("kept")? => {
            // The mark first: the table refuses one without its value.
            let statement = if row.try_get("only_cover")? {
                "DELETE FROM musicbrainz_album_fill WHERE album_id = ?"
            } else {
                "UPDATE musicbrainz_album_fill SET artwork_in_catalog = 0, artwork_hash = NULL \
                 WHERE album_id = ?"
            };
            sqlx::query(statement)
                .bind(album_id)
                .execute(&mut **tx)
                .await?;
        }
        None => {}
    }
    Ok(moved)
}

/// The same for a track: its year, and its genres in the rows, the display
/// string and the full-text index. Announced on the library's feed when
/// something moved on a track that can be read. Says whether something did.
pub(crate) async fn settle_track_fill(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    track_id: Uuid,
    fallback: Option<&TrackFallback>,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let id = track_id.to_string();
    let row = sqlx::query(
        "SELECT t.year, t.genre_display, t.full_hash, t.is_available, \
           ovr.genres IS NOT NULL AS corrected, \
           EXISTS (SELECT 1 FROM track_genre tg WHERE tg.track_id = t.id) AS has_genres, \
           COALESCE(f.year_in_catalog, 0) AS filled_year, \
           COALESCE(f.genres_in_catalog, 0) AS filled_genres \
         FROM track t LEFT JOIN track_override ovr ON ovr.track_id = t.id \
         LEFT JOIN musicbrainz_track_fill f ON f.track_id = t.id WHERE t.id = ?",
    )
    .bind(&id)
    .fetch_one(&mut **tx)
    .await?;
    let none = TrackFallback::default();
    let fallback = fallback.unwrap_or(&none);
    let genres = fallback.genres.as_deref().filter(|names| !names.is_empty());

    let shown_year: Option<i64> = row.try_get("year")?;
    let filled_year: bool = row.try_get("filled_year")?;
    let tagged_year = shown_year.filter(|_| !filled_year);
    let year = tagged_year.or(fallback.year);

    let filled_genres: bool = row.try_get("filled_genres")?;
    // A correction is in the column, or what the file says is. Neither moves.
    let genres_kept = row.try_get::<bool, _>("corrected")?
        || (row.try_get::<bool, _>("has_genres")? && !filled_genres);
    let shown_genres: Option<String> = row.try_get("genre_display")?;
    let mut display = shown_genres.clone();
    let mut genres_moved = false;
    if !genres_kept && (genres.is_some() || filled_genres) {
        let mut rows = Vec::new();
        for name in genres.into_iter().flatten() {
            rows.push(genre_as_written(tx, library_id, name, now).await?);
        }
        display = joined(&rows);
        genres_moved = display != shown_genres;
        if genres_moved {
            write_genres(tx, library_id, track_id, &rows).await?;
            sqlx::query("UPDATE track_fts SET genres = ? WHERE track_id = ?")
                .bind(&display)
                .bind(&id)
                .execute(&mut **tx)
                .await?;
        }
    }

    let moved = year != shown_year || genres_moved;
    if moved {
        sqlx::query("UPDATE track SET year = ?, genre_display = ?, updated_at = ? WHERE id = ?")
            .bind(year)
            .bind(&display)
            .bind(now)
            .bind(&id)
            .execute(&mut **tx)
            .await?;
        if row.try_get::<bool, _>("is_available")? {
            record_library_event(
                tx,
                LibraryChange {
                    library_id,
                    entity_type: "track",
                    entity_id: track_id,
                    action: "upsert",
                    payload: serde_json::json!({
                        "full_hash": row.try_get::<String, _>("full_hash")?,
                    }),
                    changed_at: now,
                    // What the server derived is nobody's own echo.
                    origin_device_id: None,
                },
            )
            .await?;
        }
    }

    if fallback.year.is_none() && genres.is_none() {
        sqlx::query("DELETE FROM musicbrainz_track_fill WHERE track_id = ?")
            .bind(&id)
            .execute(&mut **tx)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO musicbrainz_track_fill (track_id, library_id, year, year_in_catalog, \
               genres_json, genres_in_catalog, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (track_id) DO UPDATE SET year = excluded.year, \
               year_in_catalog = excluded.year_in_catalog, genres_json = excluded.genres_json, \
               genres_in_catalog = excluded.genres_in_catalog, updated_at = excluded.updated_at",
        )
        .bind(&id)
        .bind(library_id.to_string())
        .bind(fallback.year)
        .bind(tagged_year.is_none() && fallback.year.is_some())
        .bind(genres.map(encode))
        .bind(!genres_kept && genres.is_some())
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(moved)
}

/// The display string of a list of genre rows, `None` for an empty one.
pub(super) fn joined(rows: &[(String, String)]) -> Option<String> {
    let names: Vec<&str> = rows.iter().map(|(_, name)| name.as_str()).collect();
    (!names.is_empty()).then(|| names.join("; "))
}

async fn write_genres(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    track_id: Uuid,
    rows: &[(String, String)],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM track_genre WHERE track_id = ?")
        .bind(track_id.to_string())
        .execute(&mut **tx)
        .await?;
    for (genre_id, _) in rows {
        sqlx::query(
            "INSERT INTO track_genre (track_id, genre_id, library_id) VALUES (?, ?, ?) \
             ON CONFLICT (track_id, genre_id) DO NOTHING",
        )
        .bind(track_id.to_string())
        .bind(genre_id)
        .bind(library_id.to_string())
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
