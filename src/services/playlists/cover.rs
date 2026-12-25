//! What a playlist's cover is composed from, for the account reading it.
//!
//! The covers are those of the entries **the reader is shown**: a track in a
//! library it is not a member of, or one whose file is gone, lends nothing —
//! the rule `song_select!` resolves a playlist's songs by, written again here
//! because a listing counts its playlists without resolving them. A reader
//! shown no entry is shown no cover, so another account's public playlist
//! cannot disclose a sleeve the reader's own libraries do not hold.

use super::*;

/// A track's cover as a song is read with it: its own, else the one a
/// MusicBrainz match gave its album (RFC-032 decision 7). `song_select!`'s own
/// expression, which this must stay equal to: a listing's `cover_version` is
/// taken through this one and an opened playlist's from its songs, and
/// `a_listing_and_an_opened_playlist_name_the_same_cover` holds the two
/// together.
macro_rules! entry_artwork {
    () => {
        "COALESCE(t.artwork_hash, (SELECT mbf.artwork_hash FROM musicbrainz_album_fill mbf \
           WHERE mbf.album_id=t.album_id AND mbf.artwork_in_catalog=1))"
    };
}

impl DomainServices {
    /// The covers one playlist's own is composed from, for this reader: the
    /// first [`PLAYLIST_COVER_TILES`] distinct ones in the playlist's order,
    /// each with the format its file is stored under, or `None` for a hash no
    /// `artwork` row answers.
    ///
    /// Empty for a playlist the reader may not see as for one with no cover
    /// to show: the route answers both 404, and must not tell them apart.
    pub async fn playlist_cover_sources(
        &self,
        user_id: Uuid,
        playlist_id: Uuid,
    ) -> Result<Vec<(String, Option<String>)>, ServiceError> {
        let rows = sqlx::query(concat!(
            "SELECT ",
            entry_artwork!(),
            " AS cover_hash, MAX(a.format) AS format, MIN(pt.position) AS first_position \
             FROM playlist p \
             JOIN account o ON o.id=p.owner_user_id \
             JOIN playlist_track pt ON pt.playlist_id=p.id \
             JOIN track t ON t.id=pt.track_id AND t.is_available=1 \
             JOIN library_member m ON m.library_id=t.library_id AND m.user_id=? \
             LEFT JOIN artwork a ON a.hash=",
            entry_artwork!(),
            " WHERE p.id=? AND (p.owner_user_id=? OR (p.public=1 AND o.disabled=0)) \
               AND ",
            entry_artwork!(),
            " IS NOT NULL \
             GROUP BY cover_hash ORDER BY first_position LIMIT ?"
        ))
        .bind(user_id.to_string())
        .bind(playlist_id.to_string())
        .bind(user_id.to_string())
        .bind(PLAYLIST_COVER_TILES as i64)
        .fetch_all(self.db.pool())
        .await?;
        rows.into_iter()
            .map(|row| Ok((row.try_get("cover_hash")?, row.try_get("format")?)))
            .collect::<Result<Vec<_>, sqlx::Error>>()
            .map_err(Into::into)
    }
}

/// The `cover_version` of each listed playlist that has one, for `reader_id`.
///
/// One read for every playlist listed: each one's distinct covers, in the
/// order its entries first show them. `ids_json` is the listing's own rows,
/// already the reach, read in the same transaction as this (see
/// [`summaries_from_rows_on`]).
pub(super) async fn cover_versions_on(
    connection: &mut SqliteConnection,
    reader_id: Uuid,
    ids_json: &str,
) -> Result<HashMap<Uuid, String>, ServiceError> {
    // Ranked and cut in SQL: a playlist of a thousand albums has a thousand
    // distinct covers, of which the first four are read here.
    let rows = sqlx::query(concat!(
        "SELECT playlist_id, cover_hash FROM ( \
           SELECT playlist_id, cover_hash, first_position, \
                  ROW_NUMBER() OVER (PARTITION BY playlist_id ORDER BY first_position) AS place \
           FROM ( \
             SELECT pt.playlist_id AS playlist_id, ",
        entry_artwork!(),
        " AS cover_hash, MIN(pt.position) AS first_position \
             FROM playlist_track pt \
             JOIN track t ON t.id=pt.track_id AND t.is_available=1 \
             JOIN library_member m ON m.library_id=t.library_id AND m.user_id=? \
             WHERE pt.playlist_id IN (SELECT value FROM json_each(?)) \
               AND ",
        entry_artwork!(),
        " IS NOT NULL \
             GROUP BY pt.playlist_id, cover_hash)) \
         WHERE place <= ? ORDER BY playlist_id, first_position"
    ))
    .bind(reader_id.to_string())
    .bind(ids_json)
    .bind(PLAYLIST_COVER_TILES as i64)
    .fetch_all(&mut *connection)
    .await?;
    let mut covers: HashMap<Uuid, Vec<String>> = HashMap::new();
    for row in rows {
        let tiles = covers
            .entry(parse_uuid(row.try_get("playlist_id")?)?)
            .or_default();
        if tiles.len() < PLAYLIST_COVER_TILES {
            tiles.push(row.try_get("cover_hash")?);
        }
    }
    Ok(covers
        .into_iter()
        .filter_map(|(id, tiles)| {
            playlist_cover_version(tiles.iter().map(String::as_str)).map(|version| (id, version))
        })
        .collect())
}
