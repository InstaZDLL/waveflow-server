//! Music folders, catalogue overviews and artwork.
//!
//! Split out of `services.rs`; see [`super`] for the shared projections.

use super::*;

impl DomainServices {
    /// The libraries one account can reach.
    ///
    /// `getMusicFolders` needs nothing else, and used to read the whole
    /// catalogue to answer with a handful of names.
    pub async fn music_folders(
        &self,
        user_id: Uuid,
        folder_ids: &[Uuid],
    ) -> Result<Vec<MusicFolderItem>, ServiceError> {
        let folder_filter = folder_filter(folder_ids);
        Ok(sqlx::query(
            "SELECT l.id, l.name FROM library l JOIN library_member m ON m.library_id=l.id \
             WHERE m.user_id=? AND (? IS NULL OR l.id IN (SELECT value FROM json_each(?))) \
             ORDER BY l.name COLLATE NOCASE",
        )
        .bind(user_id.to_string())
        .bind(folder_filter.as_deref())
        .bind(folder_filter.as_deref())
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(|row| {
            Ok(MusicFolderItem {
                id: parse_uuid(row.try_get("id")?)?,
                name: row.try_get("name")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?)
    }

    /// Folders, artists and albums, without the tracks.
    ///
    /// Most of what browses the catalogue never looks at a track: an index of
    /// artists, an artist's albums, a folder's contents. Those used to read
    /// every visible track anyway, because one snapshot served every browse
    /// method, and the track read is by far the largest of the three — and
    /// since the OpenSubsonic fields landed it carries two relation loads of
    /// its own.
    pub async fn catalog_overview(
        &self,
        user_id: Uuid,
        folder_ids: &[Uuid],
    ) -> Result<CatalogOverview, ServiceError> {
        let folder_filter = folder_filter(folder_ids);
        let folders = self.music_folders(user_id, folder_ids).await?;
        let artists = sqlx::query(concat!(
            artist_select!(album_count),
            // Only artists an album is credited to. A composer with no album
            // of their own is reachable by identifier and by search, but does
            // not belong in an index of the library's artists — which is what
            // the reference answers, and what `getArtists` means.
            " AND EXISTS (SELECT 1 FROM artist_role_stats ars \
                  WHERE ars.artist_id=ar.id AND ars.role='albumartist') \
                AND (? IS NULL OR ar.library_id IN (SELECT value FROM json_each(?))) \
              ORDER BY ar.name COLLATE NOCASE"
        ))
        .bind(user_id.to_string())
        .bind(folder_filter.as_deref())
        .bind(folder_filter.as_deref())
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(artist_summary_from_row)
        .collect::<Result<Vec<_>, _>>()?;
        let mut albums = sqlx::query(concat!(
            album_select!(),
            " AND (? IS NULL OR al.library_id IN (SELECT value FROM json_each(?))) \
              ORDER BY al.title COLLATE NOCASE"
        ))
        .bind(user_id.to_string())
        .bind(folder_filter.as_deref())
        .bind(folder_filter.as_deref())
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(album_from_row)
        .collect::<Result<Vec<_>, _>>()?;
        attach_album_relations(&mut *self.db.pool().acquire().await?, user_id, &mut albums).await?;
        Ok(CatalogOverview {
            folders,
            artists,
            albums,
        })
    }

    /// The overview plus every visible track.
    ///
    /// **No route calls this.** Every browse method that used to now asks for
    /// what it renders, and nothing should reach for this again: it is the
    /// shape that made one album page read a tenant's whole catalogue.
    ///
    /// It survives as a fixture. The integration suite builds ids from it —
    /// "give me an album of this account so I can ask for it" — which is a
    /// legitimate use of a full read in a test with three tracks in it, and
    /// not one in a request.
    pub async fn catalog_snapshot(
        &self,
        user_id: Uuid,
        folder_ids: &[Uuid],
    ) -> Result<CatalogSnapshot, ServiceError> {
        let overview = self.catalog_overview(user_id, folder_ids).await?;
        let songs = fetch_songs(
            &self.db,
            user_id,
            folder_filter(folder_ids).as_deref(),
            None,
        )
        .await?;
        Ok(CatalogSnapshot {
            folders: overview.folders,
            artists: overview.artists,
            albums: overview.albums,
            songs,
        })
    }

    /// Backs Subsonic `search3` with the FTS5 index instead of materialising the
    /// whole catalogue and filtering it in memory.
    ///
    /// `track_fts` indexes title, album, artists and genres per track, so
    /// selecting matching tracks and deriving their albums and artists covers
    /// the same ground the in-memory pass did — a matching album title reaches
    /// its own tracks through the `album` column.
    ///
    /// Its tokenizer folds case *and* diacritics, so "echo" now finds "Écho",
    /// which the previous lowercase substring test did not. What it gives up is
    /// matching inside a word: "cho" no longer finds "Echo". The trailing term
    /// is treated as a prefix so search-as-you-type still works.
    /// Paged in SQL, one page per kind.
    ///
    /// The three pages are independent because `search3` has always let a
    /// client page songs past the end of the artists. Slicing a full result in
    /// the renderer, which is what this used to leave it to do, read the whole
    /// matching catalogue to answer for twenty rows of it.
    pub async fn catalog_search(
        &self,
        user_id: Uuid,
        folder_ids: &[Uuid],
        query: &str,
        artist_page: BrowsePage,
        album_page: BrowsePage,
        song_page: BrowsePage,
    ) -> Result<CatalogSearch, ServiceError> {
        let Some(fts) = crate::storage::catalog::fts_prefix_query(query) else {
            return Ok(CatalogSearch {
                artists: Vec::new(),
                albums: Vec::new(),
                songs: Vec::new(),
            });
        };
        let folders = folder_filter(folder_ids);
        let folder_filter = folders.as_deref();

        let mut songs = sqlx::query(concat!(
            song_select!(),
            song_preferred_clause!(),
            " AND (? IS NULL OR t.library_id IN (SELECT value FROM json_each(?))) \
               AND t.id IN (SELECT track_id FROM track_fts WHERE track_fts MATCH ?) \
             ORDER BY t.title COLLATE NOCASE, t.id LIMIT ? OFFSET ?"
        ))
        .bind(user_id.to_string())
        .bind(folder_filter)
        .bind(folder_filter)
        .bind(&fts)
        .bind(song_page.limit)
        .bind(song_page.offset)
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(song_from_row)
        .collect::<Result<Vec<_>, _>>()?;
        attach_song_relations(&mut *self.db.pool().acquire().await?, user_id, &mut songs).await?;

        let mut albums = sqlx::query(concat!(
            album_select!(),
            " AND (? IS NULL OR al.library_id IN (SELECT value FROM json_each(?)))",
            album_search_clause!(),
            " ORDER BY al.title COLLATE NOCASE, al.id LIMIT ? OFFSET ?"
        ))
        .bind(user_id.to_string())
        .bind(folder_filter)
        .bind(folder_filter)
        .bind(&fts)
        .bind(album_page.limit)
        .bind(album_page.offset)
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(album_from_row)
        .collect::<Result<Vec<_>, _>>()?;
        attach_album_relations(&mut *self.db.pool().acquire().await?, user_id, &mut albums).await?;

        let artists = sqlx::query(concat!(
            artist_select!(),
            " AND (? IS NULL OR ar.library_id IN (SELECT value FROM json_each(?))) \
                AND ar.id IN (SELECT artist_id FROM artist_fts WHERE artist_fts MATCH ?) \
              ORDER BY ar.name COLLATE NOCASE, ar.id LIMIT ? OFFSET ?"
        ))
        .bind(user_id.to_string())
        .bind(folder_filter)
        .bind(folder_filter)
        .bind(&fts)
        .bind(artist_page.limit)
        .bind(artist_page.offset)
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(artist_from_row)
        .collect::<Result<Vec<_>, _>>()?;

        Ok(CatalogSearch {
            artists,
            albums,
            songs,
        })
    }

    /// A track's cover, or its album's when the track has none, as `user_id`
    /// may read it. The share page's cover (RFC-020): the one cover a share
    /// visitor's pass names, read through the owner's libraries.
    pub async fn track_cover_for_user(
        &self,
        user_id: Uuid,
        track_id: Uuid,
    ) -> Result<Option<(String, String)>, ServiceError> {
        let row = sqlx::query(
            "SELECT a.hash, a.format FROM track t \
             JOIN library_member m ON m.library_id=t.library_id \
             LEFT JOIN album al ON al.id=t.album_id \
             JOIN artwork a ON a.hash=COALESCE(t.artwork_hash, al.artwork_hash) \
             WHERE t.id=? AND m.user_id=? AND t.is_available=1",
        )
        .bind(track_id.to_string())
        .bind(user_id.to_string())
        .fetch_optional(self.db.pool())
        .await?;
        row.map(|row| Ok::<_, sqlx::Error>((row.try_get("hash")?, row.try_get("format")?)))
            .transpose()
            .map_err(Into::into)
    }

    pub async fn artwork_for_user(
        &self,
        user_id: Uuid,
        id: &str,
    ) -> Result<Option<(String, String)>, ServiceError> {
        let row = sqlx::query(
            "SELECT a.hash, a.format FROM artwork a WHERE a.hash=? AND EXISTS ( \
               SELECT 1 FROM track t JOIN library_member m ON m.library_id=t.library_id WHERE t.artwork_hash=a.hash AND m.user_id=? \
               UNION SELECT 1 FROM album al JOIN library_member m ON m.library_id=al.library_id WHERE al.artwork_hash=a.hash AND m.user_id=? \
               UNION SELECT 1 FROM artist ar JOIN library_member m ON m.library_id=ar.library_id WHERE ar.artwork_hash=a.hash AND m.user_id=? \
               UNION SELECT 1 FROM artist ar JOIN library_member m ON m.library_id=ar.library_id WHERE ar.fanart_hash=a.hash AND m.user_id=? \
               UNION SELECT 1 FROM artist_image_choice c JOIN artist ar ON ar.id=c.artist_id JOIN library_member m ON m.library_id=ar.library_id WHERE c.artwork_hash=a.hash AND m.user_id=? \
               UNION SELECT 1 FROM artist_image_candidate c JOIN artist_image_search s ON s.id=c.search_id JOIN artist ar ON ar.id=s.artist_id JOIN library_member m ON m.library_id=ar.library_id WHERE c.artwork_hash=a.hash AND m.user_id=? AND m.role IN ('owner', 'manager') \
               UNION SELECT 1 FROM podcast_channel pc WHERE pc.artwork_hash=a.hash \
               UNION SELECT 1 FROM radio_station rs WHERE rs.artwork_hash=a.hash AND rs.user_id=? \
             ) UNION ALL SELECT a.hash, a.format FROM track t JOIN library_member m ON m.library_id=t.library_id JOIN artwork a ON a.hash=COALESCE(t.artwork_hash, (SELECT mbf.artwork_hash FROM musicbrainz_album_fill mbf WHERE mbf.album_id=t.album_id AND mbf.artwork_in_catalog=1)) WHERE t.id=? AND m.user_id=? \
             UNION ALL SELECT a.hash, a.format FROM album al JOIN library_member m ON m.library_id=al.library_id JOIN artwork a ON a.hash=al.artwork_hash WHERE al.id=? AND m.user_id=? \
             UNION ALL SELECT a.hash, a.format FROM artist ar JOIN library_member m ON m.library_id=ar.library_id JOIN artwork a ON a.hash=COALESCE((SELECT c.artwork_hash FROM artist_image_choice c WHERE c.artist_id=ar.id AND c.kind='portrait'), ar.artwork_hash) WHERE ar.id=? AND m.user_id=? LIMIT 1",
        )
        // A track's id resolves to the cover a song is read with: its own,
        // else the one a match gave its album (RFC-032 decision 7).
        // A chosen image (RFC-013) is served to the members of the library
        // whose artist names it, and an artist's id resolves to its effective
        // portrait, the chosen one first. A Deezer preview is served to those
        // who may pick it: the owners and managers of the artist's library. An
        // automatic banner (RFC-014), to the members of a library whose artist
        // names it. A podcast cover (RFC-025, amended), to every account, as
        // the channels are one list per instance that every account reads; a
        // station's image, to the account the station belongs to.
        .bind(id).bind(user_id.to_string()).bind(user_id.to_string()).bind(user_id.to_string()).bind(user_id.to_string()).bind(user_id.to_string()).bind(user_id.to_string())
        .bind(user_id.to_string())
        .bind(id).bind(user_id.to_string()).bind(id).bind(user_id.to_string()).bind(id).bind(user_id.to_string())
        .fetch_optional(self.db.pool()).await?;
        row.map(|row| Ok::<_, sqlx::Error>((row.try_get("hash")?, row.try_get("format")?)))
            .transpose()
            .map_err(Into::into)
    }

    /// Tracks, albums and artists by id, for a client that holds ids — the
    /// sync journal's favourites, ratings and history — and needs what to
    /// show for them; see [`CatalogLookupResult`].
    ///
    /// One read transaction for every projection and its relations, so the
    /// three lists come from one snapshot: on a bare connection each
    /// statement read its own, and an album could come back without the
    /// artist asked beside it, deleted in between. Each list is capped at
    /// [`MAX_BROWSE_LIMIT`], a browse page: past it the request is
    /// [`ServiceError::Invalid`].
    pub async fn lookup_catalog(
        &self,
        user_id: Uuid,
        tracks: &[Uuid],
        albums: &[Uuid],
        artists: &[Uuid],
    ) -> Result<CatalogLookupResult, ServiceError> {
        let cap = usize::try_from(MAX_BROWSE_LIMIT).unwrap_or(usize::MAX);
        if [tracks, albums, artists].iter().any(|ids| ids.len() > cap) {
            return Err(ServiceError::Invalid);
        }
        let (tracks, albums, artists) = (distinct(tracks), distinct(albums), distinct(artists));
        let mut read = self.db.pool().begin().await?;
        let tracks = self
            .songs_by_ids_lenient_on(&mut read, user_id, &tracks)
            .await?;
        let mut album_items = if albums.is_empty() {
            Vec::new()
        } else {
            sqlx::query(concat!(
                album_select!(),
                " AND al.id IN (SELECT value FROM json_each(?))"
            ))
            .bind(user_id.to_string())
            .bind(identifier_list(&albums)?)
            .fetch_all(&mut *read)
            .await?
            .into_iter()
            .map(album_from_row)
            .collect::<Result<Vec<_>, _>>()?
        };
        attach_album_relations(&mut read, user_id, &mut album_items).await?;
        let artist_items = if artists.is_empty() {
            Vec::new()
        } else {
            sqlx::query(concat!(
                artist_select!(album_count),
                " AND ar.id IN (SELECT value FROM json_each(?))"
            ))
            .bind(user_id.to_string())
            .bind(identifier_list(&artists)?)
            .fetch_all(&mut *read)
            .await?
            .into_iter()
            .map(artist_summary_from_row)
            .collect::<Result<Vec<_>, _>>()?
        };
        read.commit().await?;
        Ok(CatalogLookupResult {
            tracks,
            albums: in_asked_order(&albums, album_items, |album| album.id),
            artists: in_asked_order(&artists, artist_items, |artist| artist.artist.id),
        })
    }
}

/// The ids in the order first asked, each once.
fn distinct(ids: &[Uuid]) -> Vec<Uuid> {
    let mut seen = std::collections::HashSet::with_capacity(ids.len());
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

fn identifier_list(ids: &[Uuid]) -> Result<String, ServiceError> {
    serde_json::to_string(ids).map_err(|_| ServiceError::Invalid)
}

/// `found` reordered to follow `asked`, an id answered once even when a row
/// came back for it twice.
fn in_asked_order<T>(asked: &[Uuid], found: Vec<T>, id: impl Fn(&T) -> Uuid) -> Vec<T> {
    let mut by_id = HashMap::with_capacity(found.len());
    for item in found {
        by_id.entry(id(&item)).or_insert(item);
    }
    asked
        .iter()
        .filter_map(|asked| by_id.remove(asked))
        .collect()
}
