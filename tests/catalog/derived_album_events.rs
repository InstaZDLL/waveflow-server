//! The album events of the derivation passes (#522, RFC-007 decision 6): an
//! album whose derived sort name or MusicBrainz identifier moves says so.

use super::*;

/// What a rescan does to one two-track album whose files carry `retag`: the
/// tracks applied over the rows they already have, then the two derivation
/// passes, in the scanner's order. Answers the album events past `after` and
/// the feed's new end.
async fn album_events_of_a_rescan(
    state: &waveflow_server::AppState,
    owner: uuid::Uuid,
    library: uuid::Uuid,
    after: i64,
    retag: impl Fn(&mut waveflow_server::storage::catalog::CatalogTrackInput),
) -> (Vec<waveflow_server::services::LibraryEvent>, i64) {
    let scan = state
        .db
        .create_scan_job(library, Some(owner), "manual")
        .await
        .unwrap();
    state.db.start_scan_job(scan, 2, false).await.unwrap();
    for index in 0..2 {
        let mut input = catalog_input(index, "Nova Kern");
        input.album = Some("Derived".into());
        input.album_artist = Some("Nova Kern".into());
        input.is_compilation = false;
        retag(&mut input);
        let existing: Option<String> =
            sqlx::query_scalar("SELECT id FROM track WHERE library_id = ? AND relative_path = ?")
                .bind(library.to_string())
                .bind(&input.relative_path)
                .fetch_optional(state.db.pool())
                .await
                .unwrap();
        state
            .db
            .apply_catalog_track(
                library,
                scan,
                &input,
                existing.map(|id| id.parse().unwrap()),
                false,
            )
            .await
            .unwrap();
    }
    state.db.consolidate_sort_names(library).await.unwrap();
    state
        .db
        .consolidate_catalog_derivations(library)
        .await
        .unwrap();
    state.db.finish_scan_job(scan, 0).await.unwrap();
    let page = state
        .services
        .library_changes(owner, library, after, 500)
        .await
        .unwrap();
    assert!(!page.has_more, "one page holds what one rescan wrote");
    let end = page.events.last().map_or(after, |event| event.cursor);
    let albums = page
        .events
        .into_iter()
        .filter(|event| event.entity_type == "album")
        .collect();
    (albums, end)
}

/// An empty library of a new account's, for the two tests below.
async fn derived_library(
    state: &waveflow_server::AppState,
    config: &waveflow_server::Config,
    name: &str,
) -> (uuid::Uuid, uuid::Uuid) {
    let (owner, _token) = admin_with_api_token(state, name).await;
    let music = config.data_dir.join(name);
    std::fs::create_dir_all(&music).unwrap();
    let library = state
        .db
        .create_library(
            owner,
            name,
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    (owner, library)
}

/// An album whose sort title changes, and nothing else, says so on the feed
/// (#522): retag and rescan, one album event; rescan again, none; and the tag
/// taken away is a change like any other. The column is derived after the
/// upsert that announces an album, by a pass that recorded nothing. It is
/// read back each time, so that a pass which announced without writing, or
/// wrote without announcing, cannot pass for the other.
#[tokio::test]
async fn an_album_whose_derived_sort_name_moves_announces_itself_once() {
    let (_temp, config, state) = test_app().await;
    let (owner, library) = derived_library(&state, &config, "derived-sort").await;
    let stored = || {
        let pool = state.db.pool().clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>(
                "SELECT sort_name FROM album WHERE library_id = ?",
            )
            .bind(library.to_string())
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };

    // The first scan, with no such tag: the album arrives, and its one event
    // is the upsert's.
    let (albums, cursor) = album_events_of_a_rescan(&state, owner, library, 0, |_| {}).await;
    assert_eq!(albums.len(), 1, "the album arrives once: {albums:?}");
    let album = albums[0].entity_id;
    assert_eq!(stored().await, None);

    // Nothing changed, nothing said: a pass that announced every album it
    // looked at would make the feed a scan log.
    let (albums, cursor) = album_events_of_a_rescan(&state, owner, library, cursor, |_| {}).await;
    assert!(albums.is_empty(), "an unchanged album: {albums:?}");

    let mut cursor = cursor;
    for value in [Some("Derived, The"), Some("Derived (The)"), None] {
        // The tag alone moves. No column the album's own upsert writes does,
        // and no track comes or goes, so `song_count` is what it was.
        let retag = |input: &mut waveflow_server::storage::catalog::CatalogTrackInput| {
            input.sort_album = value.map(str::to_owned);
        };
        let (albums, after) = album_events_of_a_rescan(&state, owner, library, cursor, retag).await;
        assert_eq!(
            stored().await.as_deref(),
            value,
            "the column follows the tag"
        );
        assert_eq!(albums.len(), 1, "sort name -> {value:?}: {albums:?}");
        assert_eq!(albums[0].entity_id, album);
        assert_eq!(albums[0].action, "upsert");
        assert_eq!(albums[0].payload, serde_json::json!({}));
        assert_eq!(
            albums[0].origin_device_id, None,
            "a recompute over the library is no client's write"
        );

        // The same files again: the value is already there.
        let (albums, after) = album_events_of_a_rescan(&state, owner, library, after, retag).await;
        assert!(albums.is_empty(), "sort name = {value:?} again: {albums:?}");
        cursor = after;
    }
}

/// The release identifier is the other column of the album projection that
/// only the derivation pass writes (#522), and it moves differently: under the
/// default `WAVEFLOW_PID_ALBUM` it is the first thing an album's identity is
/// made of, so files retagged with another one are another album. What the
/// pass changes is that album's own row, after the upsert announced it with
/// the column still empty, and a client that read it in between has no other
/// way to learn the value. So the album is announced twice: once on arriving,
/// once on gaining its identifier.
#[tokio::test]
async fn an_album_that_gains_its_derived_musicbrainz_id_is_announced_again() {
    let (_temp, config, state) = test_app().await;
    let (owner, library) = derived_library(&state, &config, "derived-mbid").await;
    let stored = |album: uuid::Uuid| {
        let pool = state.db.pool().clone();
        async move {
            sqlx::query_scalar::<_, Option<String>>("SELECT musicbrainz_id FROM album WHERE id = ?")
                .bind(album.to_string())
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };

    let mut cursor = 0;
    let mut seen = Vec::new();
    for release in [
        "11111111-1111-4111-8111-111111111111",
        "22222222-2222-4222-8222-222222222222",
    ] {
        let retag = |input: &mut waveflow_server::storage::catalog::CatalogTrackInput| {
            input.musicbrainz_release_id = Some(release.to_owned());
        };
        let (albums, after) = album_events_of_a_rescan(&state, owner, library, cursor, retag).await;
        assert_eq!(
            albums.len(),
            2,
            "arriving, then gaining its identifier: {albums:?}"
        );
        let album = albums[0].entity_id;
        assert!(!seen.contains(&album), "another release is another album");
        seen.push(album);
        assert_eq!(albums[1].entity_id, album);
        assert_eq!(albums[1].action, "upsert");
        assert_eq!(albums[1].payload, serde_json::json!({}));
        assert_eq!(albums[1].origin_device_id, None);
        assert_eq!(stored(album).await.as_deref(), Some(release));

        // The same files again: the identifier is already there.
        let (albums, after) = album_events_of_a_rescan(&state, owner, library, after, retag).await;
        assert!(albums.is_empty(), "{release} again: {albums:?}");
        cursor = after;
    }

    // Every file goes. The album loses its identifier with them, which is
    // written; it is also an album that now answers 404, and an event is an
    // invitation to read it, so nothing is said of it. The tracks' own
    // deletions tell a client what happened.
    let album = *seen.last().unwrap();
    let scan = state
        .db
        .create_scan_job(library, Some(owner), "manual")
        .await
        .unwrap();
    state.db.start_scan_job(scan, 0, false).await.unwrap();
    assert_eq!(
        state
            .db
            .mark_unseen_unavailable(library, scan)
            .await
            .unwrap(),
        2
    );
    state.db.consolidate_sort_names(library).await.unwrap();
    state
        .db
        .consolidate_catalog_derivations(library)
        .await
        .unwrap();
    state.db.finish_scan_job(scan, 2).await.unwrap();
    assert_eq!(stored(album).await, None, "the catalogue follows the files");
    let gone = state
        .services
        .library_changes(owner, library, cursor, 500)
        .await
        .unwrap();
    assert!(
        gone.events.iter().all(|event| event.entity_type == "track"),
        "an album nobody can read is not announced: {:?}",
        gone.events
    );
    let cursor = gone.events.last().unwrap().cursor;

    // The files return: the same album, readable again, regains its
    // identifier, and the upsert has nothing to say since no column of its
    // own moved. The pass is the only one that can announce it.
    let (albums, _) = album_events_of_a_rescan(&state, owner, library, cursor, |input| {
        input.musicbrainz_release_id = Some("22222222-2222-4222-8222-222222222222".to_owned());
    })
    .await;
    assert_eq!(albums.len(), 1, "back with its files: {albums:?}");
    assert_eq!(albums[0].entity_id, album);
    assert_eq!(
        stored(album).await.as_deref(),
        Some("22222222-2222-4222-8222-222222222222")
    );
}
