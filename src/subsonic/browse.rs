//! Browsing, listing and searching the catalogue.
//!
//! Split out of `subsonic.rs`; the wire contract is frozen, so this moved nothing.

use super::*;

/// Folders, artists and albums for the requested libraries.
///
/// Preferred over [`crate::services::DomainServices::catalog_snapshot`]
/// wherever the answer does not contain tracks: the track read is the
/// expensive third of a snapshot, and since the OpenSubsonic fields landed it
/// carries two relation loads of its own.
pub(super) async fn overview(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<crate::services::CatalogOverview, ProtocolError> {
    let folders = params.uuids("musicFolderId")?;
    state
        .services
        .catalog_overview(principal.id, &folders)
        .await
        .map_err(internal)
}

/// The tracks of these libraries that belong to no album, up to the folder
/// ceiling — the root files of a folder, in the browsing-by-folders model.
///
/// An empty `library_ids` is every library the account belongs to, as it is
/// for `musicFolderId`. Neither caller can page, so a listing that reaches the
/// ceiling says so in the log rather than truncating in silence.
async fn album_less_songs(
    state: &AppState,
    principal: &Principal,
    library_ids: &[Uuid],
) -> Result<Vec<SongItem>, ProtocolError> {
    let songs = state
        .services
        .songs_without_album(principal.id, library_ids, MAX_DIRECTORY_SONGS)
        .await
        .map_err(service_protocol)?;
    if songs.len() as i64 == MAX_DIRECTORY_SONGS {
        tracing::warn!(
            libraries = ?library_ids,
            limit = MAX_DIRECTORY_SONGS,
            "album-less tracks reached the folder ceiling; the listing may be short"
        );
    }
    Ok(songs)
}

/// `getIndexes` and `getArtists`.
///
/// `getIndexes` is the root of browsing by folders, and its `child` elements
/// are the files that sit at that root: here, the tracks that belong to no
/// album. A client that browses by folders — DSub with "Browse By Tags" off —
/// enters here and never asks `getMusicDirectory` for the folder itself, so
/// without them such a track was reachable by search alone. `getArtists` is
/// the ID3 model, whose schema has no `child`, and stays artists only.
pub(super) async fn indexes(
    state: &AppState,
    principal: &Principal,
    params: &Params,
    id3: bool,
) -> Result<Node, ProtocolError> {
    let overview = overview(state, principal, params).await?;
    let orphans = if id3 {
        Vec::new()
    } else {
        album_less_songs(state, principal, &params.uuids("musicFolderId")?).await?
    };
    let mut groups: BTreeMap<char, Vec<ArtistSummary>> = BTreeMap::new();
    for artist in overview.artists {
        let initial = artist
            .artist
            .name
            .chars()
            .next()
            .filter(char::is_ascii_alphabetic)
            .map(|value| value.to_ascii_uppercase())
            .unwrap_or('#');
        groups.entry(initial).or_default().push(artist);
    }
    let root_name = if id3 { "artists" } else { "indexes" };
    Ok(Node::new(root_name)
        .attr("ignoredArticles", "The El La Les Le L'")
        .attr("lastModified", chrono::Utc::now().timestamp_millis())
        .children(groups.into_iter().map(|(letter, artists)| {
            Node::new("index")
                .attr("name", letter.to_string())
                .children(artists.into_iter().map(|artist| {
                    // The count comes from the projection now. Filtering every
                    // album for every artist was a loop the facade had no
                    // business running, and it could only ever see the album's
                    // first credit.
                    artist_node(&artist.artist, artist.album_count as usize)
                }))
        }))
        // After the indexes, as the schema orders them: shortcuts, indexes,
        // then the children of the root.
        .children(orphans.iter().map(|song| song_node(song).renamed("child"))))
}

pub(super) async fn get_artist(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let detail = state
        .services
        .artist(principal.id, params.uuid("id")?)
        .await
        .map_err(service_protocol)?;
    // `album_count` comes from the projection rather than from the length of
    // the list below. They agree today only because `albums` is unpaginated,
    // which is an unwritten guarantee the response should not rest on.
    Ok(artist_node(&detail.artist, detail.album_count as usize)
        .children(detail.albums.iter().map(album_node)))
}

/// `getArtistInfo` and `getArtistInfo2`.
///
/// Answered from the enrichment cache (RFC-011), never by waiting on a
/// provider: the first visit to an artist schedules a lookup and answers the
/// empty container, as this method always did; a later one carries what came
/// back. With no provider configured — the default — it stays the empty
/// container for good.
///
/// `biography` is the provider's summary, or its full text when it gave no
/// summary. `similarArtist` lists only artists the caller can see, at most
/// `count` (default 20), and nothing that is not in a library they belong to:
/// `includeNotPresent` asks for exactly that, and is not honoured — an entry
/// whose id a client cannot follow would hand out one it must not have. The
/// three image URLs stay absent (RFC-011 decision 10, revised).
///
/// The lookup runs first and for its refusal, so an artist the caller cannot
/// reach answers as one that does not exist.
pub(super) async fn artist_info(
    state: &AppState,
    principal: &Principal,
    params: &Params,
    container: &'static str,
) -> Result<Node, ProtocolError> {
    let count = params.usize_or("count", 20, 100)?;
    let enrichment = state
        .services
        .artist_enrichment(principal.id, params.uuid("id")?, count)
        .await
        .map_err(service_protocol)?;
    let biography = enrichment
        .bio
        .and_then(|bio| bio.summary.or(bio.full))
        .map(|text| Node::new("biography").text(text));
    let similar = enrichment
        .similar
        .into_iter()
        .flat_map(|similar| similar.artists)
        .map(|artist| {
            artist_node(&artist.artist, artist.album_count as usize).renamed("similarArtist")
        });
    Ok(Node::new(container).children(biography).children(similar))
}

/// `getAlbumInfo` and `getAlbumInfo2`.
///
/// Album notes are not enriched — RFC-011 leaves `metadata_album` to an open
/// question — so notes and images stay absent. The release identifier is the
/// one part of the answer the catalogue actually holds, and it is emitted when
/// the album has one: the one its files name, else the release of an applied
/// MusicBrainz decision (RFC-032 decision 10). The files come first, as they
/// do everywhere a match fills a gap. Only here: on `album` and `AlbumID3`
/// the attribute stays what the files say. `AlbumInfo` predates the
/// OpenSubsonic presence rule, so an album without a release id omits the
/// element rather than sending it empty.
///
/// The lookup runs first and for its refusal: it is what turns an album the
/// caller cannot reach into the same answer as one that does not exist.
pub(super) async fn album_info(
    state: &AppState,
    principal: &Principal,
    params: &Params,
    container: &'static str,
) -> Result<Node, ProtocolError> {
    let album = state
        .services
        .album(principal.id, params.uuid("id")?)
        .await
        .map_err(service_protocol)?;
    let release = match album.album.musicbrainz_id {
        Some(named) => Some(named),
        None => state
            .services
            .album_applied_release(principal.id, album.album.id)
            .await
            .map_err(service_protocol)?,
    };
    Ok(Node::new(container).children(release.map(|id| Node::new("musicBrainzId").text(id))))
}

pub(super) async fn get_album(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let detail = state
        .services
        .album(principal.id, params.uuid("id")?)
        .await
        .map_err(service_protocol)?;
    Ok(album_node(&detail.album).children(detail.songs.iter().map(song_node)))
}

pub(super) async fn get_song(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let id = params.uuid("id")?;
    let song = state
        .services
        .songs_by_ids(principal.id, &[id])
        .await
        .map_err(service_protocol)?
        .into_iter()
        .next()
        .ok_or_else(not_found)?;
    Ok(song_node(&song))
}

/// Parameter adapter over [`crate::services::DomainServices::list_genres`].
pub(super) async fn genres(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let genres = state
        .services
        .list_genres(principal.id, &params.uuids("musicFolderId")?)
        .await
        .map_err(internal)?;
    Ok(
        Node::new("genres").children(genres.into_iter().map(|genre| {
            Node::new("genre")
                .attr("songCount", genre.song_count)
                .attr("albumCount", genre.album_count)
                .text(genre.name)
        })),
    )
}

/// Renders an artist or album as a browsing entry of `getMusicDirectory`.
///
/// `musicBrainzId` is dropped on the way. On a `Child` the specification
/// defines it as the *recording* identifier, and a folder standing for an
/// artist or a release has no recording: carrying the release or artist id
/// under that name would be a different identifier wearing the same label.
/// The `album` and `artist` responses keep it, where it means what it says.
pub(super) fn directory_child(node: Node) -> Node {
    node.renamed("child")
        .attr("isDir", true)
        .without("musicBrainzId")
}

pub(super) async fn music_directory(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let id = params.uuid("id")?;
    let overview = overview(state, principal, params).await?;
    let mut directory = Node::new("directory").attr("id", id.to_string());
    if let Some(folder) = overview.folders.iter().find(|item| item.id == id) {
        // The artists of the library, then the tracks that belong to no album.
        // Those name this folder as their `parent` for want of an album id, so
        // this is the level that has to answer for them — otherwise a track
        // advertises a parent that does not contain it.
        let orphans = album_less_songs(state, principal, &[id]).await?;
        directory = directory
            .attr("name", folder.name.clone())
            .children(
                overview
                    .artists
                    .iter()
                    .filter(|artist| artist.artist.library_id == id)
                    .map(|artist| {
                        directory_child(artist_node(&artist.artist, artist.album_count as usize))
                    }),
            )
            .children(orphans.iter().map(|song| song_node(song).renamed("child")));
    } else if let Some(credited) = match state.services.artist(principal.id, id).await {
        Ok(credited) => Some(credited),
        // Only an absence justifies trying the next branch. A database
        // failure has to say so rather than turn into a not-found, which is
        // the answer this method gives an identifier that does not exist.
        Err(ServiceError::NotFound) => None,
        Err(error) => return Err(service_protocol(error)),
    } {
        // The albums this artist is credited to, by the same rule `getArtist`
        // uses — and resolved the same way, rather than from the overview.
        // The overview lists only artists an album is credited to, so looking
        // the identifier up there would answer 404 for a composer that
        // `getArtist` answers for. Tenancy is unchanged: the service blurs a
        // foreign identifier into the same not-found this arm falls through to.
        directory = directory
            .attr("name", credited.artist.name.clone())
            .children(
                credited
                    .albums
                    .iter()
                    .map(|album| directory_child(album_node(album))),
            );
    } else if overview.albums.iter().any(|item| item.id == id) {
        // Only this level needs tracks, and only this album's.
        let detail = state
            .services
            .album(principal.id, id)
            .await
            .map_err(service_protocol)?;
        directory = directory.attr("name", detail.album.title.clone()).children(
            detail
                .songs
                .iter()
                .map(|song| song_node(song).renamed("child")),
        );
    } else {
        return Err(not_found());
    }
    Ok(directory)
}

/// Parameter adapter over [`crate::services::DomainServices::list_albums`].
///
/// The ten ordering modes used to live here, sorted in Rust over a full
/// `catalog_snapshot`. They now resolve in SQL, so this maps Subsonic spelling
/// onto the shared query and does nothing else — which is what M4 asks of a
/// facade, and it stops one album page from reading the tenant's whole
/// catalogue.
pub(super) async fn album_list(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let order = params
        .first("type")
        .unwrap_or("alphabeticalByName")
        .parse::<AlbumOrder>()
        .map_err(|_| invalid("Invalid album list type"))?;
    let offset = params.usize_or("offset", 0, 100_000)?;
    let size = params.usize_or("size", 10, 500)?;
    // A page of nothing is a valid Subsonic request and used to answer with an
    // empty container. `BrowsePage` rejects a zero limit, so the short-circuit
    // keeps that shape rather than turning it into error code 10.
    if size == 0 {
        return Ok(Node::new("albumList2"));
    }
    let query = AlbumListQuery {
        library_ids: params.uuids("musicFolderId")?,
        order,
        genre: params.first("genre").map(str::to_owned),
        from_year: params.i64_optional("fromYear")?,
        to_year: params.i64_optional("toYear")?,
        page: BrowsePage::new(Some(offset as i64), Some(size as i64)).map_err(service_protocol)?,
    };
    let albums = state
        .services
        .list_albums(principal.id, &query)
        .await
        .map_err(service_protocol)?;
    Ok(Node::new("albumList2").children(albums.iter().map(album_node)))
}

pub(super) async fn random_songs(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let size = params.usize_or("size", 10, 500)?;
    // A page of nothing is a valid request, as it is for getAlbumList.
    if size == 0 {
        return Ok(Node::new("randomSongs"));
    }
    let songs = state
        .services
        .random_songs(
            principal.id,
            &params.uuids("musicFolderId")?,
            params.first("genre"),
            params.i64_optional("fromYear")?,
            params.i64_optional("toYear")?,
            size as i64,
        )
        .await
        .map_err(service_protocol)?;
    Ok(Node::new("randomSongs").children(songs.iter().map(song_node)))
}

pub(super) async fn songs_by_genre(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let genre = params.first("genre").ok_or_else(missing)?;
    let offset = params.usize_or("offset", 0, 100_000)?;
    let count = params.usize_or("count", 10, 500)?;
    if count == 0 {
        return Ok(Node::new("songsByGenre"));
    }
    let songs = state
        .services
        .songs_by_genre(
            principal.id,
            &params.uuids("musicFolderId")?,
            genre,
            BrowsePage::new(Some(offset as i64), Some(count as i64)).map_err(service_protocol)?,
        )
        .await
        .map_err(service_protocol)?;
    Ok(Node::new("songsByGenre").children(songs.iter().map(song_node)))
}

/// `getTopSongs`: the artist's most played tracks, from this account's own
/// history.
///
/// The one recommendation surface the catalogue can answer without a remote
/// source, and the reason it stopped answering with an empty container. The
/// reference server asks Last.fm what an artist's popular songs are; WaveFlow
/// asks `play_event` what this account actually played, which is a different
/// question with the same shape and the only one the data supports.
///
/// `artist` is a name, so an unknown one is an empty container rather than
/// error 70: the caller sent a string, and nothing about the catalogue is
/// revealed by an empty list. A missing `artist` is error 10, like every other
/// required parameter.
pub(super) async fn top_songs(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let artist = params.first("artist").ok_or_else(missing)?;
    // The specification's own default, and its own meaning for zero: a page of
    // nothing is a valid request, as it is for getAlbumList.
    let count = params.usize_or("count", 50, 500)?;
    if count == 0 {
        return Ok(Node::new("topSongs"));
    }
    let songs = state
        .services
        .artist_top_songs_by_name(principal.id, artist, count as i64)
        .await
        .map_err(service_protocol)?;
    Ok(Node::new("topSongs").children(songs.iter().map(song_node)))
}

/// `getSimilarSongs` and `getSimilarSongs2`: one implementation, two entry
/// points — OpenSubsonic says the two answer alike for an artist id.
///
/// `getSimilarSongs` documents "the artist, album or song ID" and
/// `getSimilarSongs2` an artist id; both accept all three, since refusing an
/// album id the service can resolve would only make the second method worse.
/// The id is resolved first and for its refusal, so one the caller cannot
/// reach is error 70, like one naming nothing.
///
/// A random draw, balanced across artists, from the artist's own tracks and
/// their visible neighbours', at most `count` (default 50, as specified). With
/// enrichment disabled, the empty container these methods always answered.
pub(super) async fn similar_songs(
    state: &AppState,
    principal: &Principal,
    params: &Params,
    container: &'static str,
) -> Result<Node, ProtocolError> {
    let count = params.usize_or("count", 50, 500)?;
    let songs = state
        .services
        .similar_songs(principal.id, params.uuid("id")?, count as i64)
        .await
        .map_err(service_protocol)?;
    Ok(Node::new(container).children(songs.iter().map(song_node)))
}

pub(super) async fn search(
    state: &AppState,
    principal: &Principal,
    params: &Params,
) -> Result<Node, ProtocolError> {
    let raw_query = params.first("query").ok_or_else(missing)?;
    let artist_count = params.usize_or("artistCount", 20, 500)?;
    let artist_offset = params.usize_or("artistOffset", 0, 100_000)?;
    let album_count = params.usize_or("albumCount", 20, 500)?;
    let album_offset = params.usize_or("albumOffset", 0, 100_000)?;
    let song_count = params.usize_or("songCount", 20, 500)?;
    let song_offset = params.usize_or("songOffset", 0, 100_000)?;

    let folders = params.uuids("musicFolderId")?;

    // Subsonic clients send the literal pair of quotes as the documented
    // match-all query while paging through a complete catalogue. There is
    // nothing to match and FTS5 has no expression meaning "everything", so
    // this is three ordinary listings wearing the search response — paged in
    // SQL rather than sliced out of a full catalogue read, which is what made
    // a client's initial synchronization quadratic in the library.
    if raw_query == "\"\"" {
        let page = |offset: usize, count: usize| {
            BrowsePage::new(Some(offset as i64), Some(count as i64)).map_err(service_protocol)
        };
        let found = state
            .services
            .browse_all(
                principal.id,
                &folders,
                page(artist_offset, artist_count.max(1))?,
                page(album_offset, album_count.max(1))?,
                page(song_offset, song_count.max(1))?,
            )
            .await
            .map_err(service_protocol)?;
        // The service already applied the offsets, so the renderer must not.
        return Ok(search_result(
            found.artists.iter().take(artist_count),
            found.albums.iter().take(album_count),
            found.songs.iter().take(song_count),
            (0, artist_count),
            (0, album_count),
            (0, song_count),
        ));
    }

    let page = |offset: usize, count: usize| {
        BrowsePage::new(Some(offset as i64), Some(count as i64)).map_err(service_protocol)
    };
    let found = state
        .services
        .catalog_search(
            principal.id,
            &folders,
            raw_query,
            page(artist_offset, artist_count.max(1))?,
            page(album_offset, album_count.max(1))?,
            page(song_offset, song_count.max(1))?,
        )
        .await
        .map_err(service_protocol)?;
    // The service applied the offsets, so the renderer must not — the same
    // division the match-all branch above already makes.
    Ok(search_result(
        found.artists.iter(),
        found.albums.iter(),
        found.songs.iter(),
        (0, artist_count),
        (0, album_count),
        (0, song_count),
    ))
}

/// Renders a `searchResult3` from already-selected entities.
#[allow(clippy::too_many_arguments)]
pub(super) fn search_result<'a>(
    artists: impl Iterator<Item = &'a ArtistItem>,
    albums: impl Iterator<Item = &'a AlbumItem>,
    songs: impl Iterator<Item = &'a SongItem>,
    (artist_offset, artist_count): (usize, usize),
    (album_offset, album_count): (usize, usize),
    (song_offset, song_count): (usize, usize),
) -> Node {
    Node::new("searchResult3")
        .children(
            artists
                .skip(artist_offset)
                .take(artist_count)
                .map(|artist| artist_node(artist, 0)),
        )
        .children(albums.skip(album_offset).take(album_count).map(album_node))
        .children(songs.skip(song_offset).take(song_count).map(song_node))
}
