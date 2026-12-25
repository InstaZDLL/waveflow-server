//! Playlists and their track lists.
//!
//! Split out of `services.rs`; see [`super`] for the shared projections.

use super::*;

/// The columns a playlist read answers, with its owner's name joined in.
///
/// Every read names the owner because a reader may be shown playlists that are
/// not its own (RFC-020 decision 2), and `owner` is what a Subsonic client
/// reads to decide whether it may edit one.
macro_rules! playlist_columns {
    () => {
        "SELECT p.id, p.owner_user_id, a.username AS owner_username, p.name, p.comment, \
                p.public, p.created_at, p.updated_at \
         FROM playlist p JOIN account a ON a.id=p.owner_user_id "
    };
}

/// Which playlists a read reaches.
///
/// **Visible** is the reader's own and every other account's public one, the
/// owner's account still enabled — a disabled account publishes nothing. Every
/// write reaches **owned** only, so a public playlist stays read-only to
/// anyone but its owner, and the refusal is the same not-found a missing one
/// answers. The predicate is written once per reach, in SQL, rather than
/// checked after the read: tenancy lives in the queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    Owned,
    Visible,
}

mod cover;
mod edit;
mod files;
mod reads;

/// A playlist read through `playlist_columns!`, with the songs already
/// resolved for whoever is reading it.
pub(super) fn playlist_from_row(
    row: &sqlx::sqlite::SqliteRow,
    id: Uuid,
    songs: Vec<SongItem>,
) -> Result<PlaylistItem, ServiceError> {
    Ok(PlaylistItem {
        id,
        owner_id: parse_uuid(row.try_get("owner_user_id")?)?,
        owner_username: row.try_get("owner_username")?,
        name: row.try_get("name")?,
        comment: row.try_get("comment")?,
        public: row.try_get::<i64, _>("public")? != 0,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        // From the songs the reader was resolved, so it names the covers the
        // rows under it show.
        cover_version: playlist_cover_version(
            songs.iter().filter_map(|song| song.artwork_hash.as_deref()),
        ),
        songs,
    })
}

/// Playlists read through `playlist_columns!`, counted for `reader_id`.
///
/// One aggregate over every listed playlist at once, rather than resolving
/// their songs: an entry counts when its track is available and sits in a
/// library the reader is a member of — the rule `song_select!` applies, so a
/// summary agrees with the playlist it opens onto. A track listed twice counts
/// twice, as it plays twice. The rows are the reach already, so the ids need
/// no second visibility check: they name nothing a caller chose. That holds
/// only when the rows were read in the same transaction as this aggregate, so
/// every caller opens one around both.
pub(super) async fn summaries_from_rows_on(
    connection: &mut SqliteConnection,
    reader_id: Uuid,
    rows: Vec<sqlx::sqlite::SqliteRow>,
    covers: ListedCovers,
) -> Result<Vec<PlaylistSummary>, ServiceError> {
    let ids = rows
        .iter()
        .map(|row| parse_uuid(row.try_get("id")?))
        .collect::<Result<Vec<_>, _>>()?;
    let mut counts: HashMap<Uuid, (i64, i64, i64)> = HashMap::new();
    let mut versions: HashMap<Uuid, String> = HashMap::new();
    if !ids.is_empty() {
        let ids_json = serde_json::to_string(&ids).map_err(|_| ServiceError::Invalid)?;
        if covers == ListedCovers::Named {
            versions = cover::cover_versions_on(connection, reader_id, &ids_json).await?;
        }
        for row in sqlx::query(
            "SELECT pt.playlist_id, COUNT(*) AS song_count, \
                    COALESCE(SUM(t.duration_ms), 0) AS duration_ms, \
                    COALESCE(SUM(t.duration_ms / 1000), 0) AS duration_seconds \
             FROM playlist_track pt \
             JOIN track t ON t.id=pt.track_id AND t.is_available=1 \
             JOIN library_member m ON m.library_id=t.library_id AND m.user_id=? \
             WHERE pt.playlist_id IN (SELECT value FROM json_each(?)) \
             GROUP BY pt.playlist_id",
        )
        .bind(reader_id.to_string())
        .bind(ids_json)
        .fetch_all(&mut *connection)
        .await?
        {
            counts.insert(
                parse_uuid(row.try_get("playlist_id")?)?,
                (
                    row.try_get("song_count")?,
                    row.try_get("duration_ms")?,
                    row.try_get("duration_seconds")?,
                ),
            );
        }
    }
    rows.iter()
        .zip(ids)
        .map(|(row, id)| {
            let (song_count, duration_ms, duration_seconds) =
                counts.get(&id).copied().unwrap_or_default();
            Ok(PlaylistSummary {
                id,
                owner_id: parse_uuid(row.try_get("owner_user_id")?)?,
                owner_username: row.try_get("owner_username")?,
                name: row.try_get("name")?,
                comment: row.try_get("comment")?,
                public: row.try_get::<i64, _>("public")? != 0,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
                cover_version: versions.remove(&id),
                song_count,
                duration_ms,
                duration_seconds,
            })
        })
        .collect()
}

/// Every track a playlist holds, hidden ones included, in its order.
///
/// Behind the same reach as a read, the wider of the two: a writer has already
/// proved ownership by the time it asks, and asking here again costs a join.
pub(super) async fn playlist_track_ids_on(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    playlist_id: Uuid,
) -> Result<Vec<Uuid>, ServiceError> {
    sqlx::query_scalar::<_, String>(
        "SELECT pt.track_id FROM playlist_track pt \
         JOIN playlist p ON p.id=pt.playlist_id \
         JOIN account a ON a.id=p.owner_user_id \
         WHERE (p.owner_user_id=? OR (p.public=1 AND a.disabled=0)) AND p.id=? \
         ORDER BY pt.position",
    )
    .bind(user_id.to_string())
    .bind(playlist_id.to_string())
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(parse_uuid)
    .collect::<Result<Vec<_>, _>>()
    .map_err(Into::into)
}
