//! Filing a library's unfiled tracks by the folders they sit in on disk
//! (#496): `POST /api/v2/libraries/{library_id}/folders/from-disk`.

use super::*;
use uuid::Uuid;

/// Indexes one catalogue row per path in `library`, as a scan would, and
/// answers their ids in the order given. No file is written: what is filed is
/// read from `track.relative_path` alone.
async fn index_paths(
    state: &waveflow_server::AppState,
    owner: Uuid,
    library: Uuid,
    first_index: usize,
    paths: &[&str],
) -> Vec<Uuid> {
    let scan = state
        .db
        .create_scan_job(library, Some(owner), "manual")
        .await
        .unwrap();
    state
        .db
        .start_scan_job(scan, paths.len() as i64, false)
        .await
        .unwrap();
    for (offset, path) in paths.iter().enumerate() {
        let mut input = browse_input(
            first_index + offset,
            path,
            "Mirrored album",
            "Mirrored artist",
            Some(offset as i64 + 1),
            Some(1),
        );
        input.relative_path = (*path).to_owned();
        state
            .db
            .apply_catalog_track(library, scan, &input, None, false)
            .await
            .unwrap();
    }
    state
        .db
        .consolidate_catalog_derivations(library)
        .await
        .unwrap();
    state.db.finish_scan_job(scan, 0).await.unwrap();
    let mut ids = Vec::with_capacity(paths.len());
    for path in paths {
        let id: String =
            sqlx::query_scalar("SELECT id FROM track WHERE library_id=? AND relative_path=?")
                .bind(library.to_string())
                .bind(*path)
                .fetch_one(state.db.pool())
                .await
                .unwrap();
        ids.push(id.parse().unwrap());
    }
    ids
}

async fn library_of(
    state: &waveflow_server::AppState,
    config: &waveflow_server::Config,
    owner: Uuid,
    name: &str,
) -> Uuid {
    let root = config.data_dir.join(name);
    std::fs::create_dir_all(&root).unwrap();
    state
        .db
        .create_library(
            owner,
            name,
            &std::fs::canonicalize(&root).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap()
}

/// Every folder of the library, as `(parent name, name)`, sorted; the root's
/// parent is named `/`.
async fn tree(router: &axum::Router, token: &str, library: Uuid) -> Vec<(String, String)> {
    let response = send_json(
        router,
        "GET",
        &format!("/api/v2/libraries/{library}/folders"),
        token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let folders = body["folders"].as_array().unwrap();
    let name_of = |id: &serde_json::Value| {
        folders
            .iter()
            .find(|folder| &folder["id"] == id)
            .map_or("/".to_owned(), |folder| {
                folder["name"].as_str().unwrap().to_owned()
            })
    };
    let mut pairs: Vec<(String, String)> = folders
        .iter()
        .map(|folder| {
            (
                name_of(&folder["parent_id"]),
                folder["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    pairs.sort();
    pairs
}

async fn folder_of(state: &waveflow_server::AppState, track: Uuid) -> Option<String> {
    sqlx::query_scalar(
        "SELECT f.name FROM track_placement p JOIN library_folder f ON f.id=p.folder_id \
         WHERE p.track_id=?",
    )
    .bind(track.to_string())
    .fetch_optional(state.db.pool())
    .await
    .unwrap()
}

async fn file_by_disk(
    router: &axum::Router,
    token: &str,
    library: Uuid,
) -> (StatusCode, serde_json::Value) {
    let response = send_json(
        router,
        "POST",
        &format!("/api/v2/libraries/{library}/folders/from-disk"),
        token,
        None,
    )
    .await;
    let status = response.status();
    let body = if status == StatusCode::OK {
        json_body(response).await
    } else {
        serde_json::Value::Null
    };
    (status, body)
}

/// The tree on disk, mirrored once: folders made parents first, names that
/// collide among siblings told apart by a suffix rather than merged — a
/// folder made by hand included — a track filed by hand left where it is,
/// and what has no folder to mirror left unfiled with its reason. Run again,
/// it makes nothing: the folders it made are found by the disk folder each
/// mirrors, even renamed, and a new track goes where its folder went.
#[tokio::test]
async fn filing_by_disk_folders_mirrors_the_tree_once() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "mirror-owner").await;
    let library = library_of(&state, &config, owner, "mirror").await;
    let deep = (1..=18)
        .map(|level| format!("D{level}"))
        .collect::<Vec<_>>()
        .join("/")
        + "/deep.flac";
    let paths = [
        "Rock/Album A/01.flac",
        "Rock/Album A/02.flac",
        "Rock/Album A/03.flac",
        "Rock/Album B/01.flac",
        "Jazz/01.flac",
        "loose.flac",
        "Rock/Clips/live.flac",
        ".waveflow-managed/received.flac",
        "twice/c.flac",
        "Twice/b.flac",
        "TWICE/a.flac",
        deep.as_str(),
    ];
    let tracks = index_paths(&state, owner, library, 0, &paths).await;
    let router = waveflow_server::app(&config, state.clone());

    // A folder made by hand, with the name of a disk folder, and a track
    // filed in it by hand.
    let mine = send_json(
        &router,
        "POST",
        &format!("/api/v2/libraries/{library}/folders"),
        &token,
        Some(serde_json::json!({ "name": "Jazz" })),
    )
    .await;
    assert_eq!(mine.status(), StatusCode::CREATED);
    let mine = json_body(mine).await["id"].as_str().unwrap().to_owned();
    let placed = send_json(
        &router,
        "PUT",
        &format!("/api/v2/libraries/{library}/placements"),
        &token,
        Some(serde_json::json!({ "track_ids": [tracks[2]], "folder_id": mine })),
    )
    .await;
    assert_eq!(placed.status(), StatusCode::OK);

    let (status, outcome) = file_by_disk(&router, &token, library).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        outcome,
        serde_json::json!({
            // Rock, its two albums, Jazz (2), the three Twice, sixteen levels.
            "folders_created": 23,
            "tracks_filed": 8,
            "left_at_root": 1,
            "left_excluded": 2,
            "left_by_limit": 0,
        })
    );
    let after_first = tree(&router, &token, library).await;
    let names: Vec<&str> = after_first
        .iter()
        .filter(|(parent, _)| parent == "/")
        .map(|(_, name)| name.as_str())
        .collect();
    // Sorted as strings; in byte order `TWICE` came first, so it kept its name.
    assert_eq!(
        names,
        [
            "D1",
            "Jazz",
            "Jazz (2)",
            "Rock",
            "TWICE",
            "Twice (2)",
            "twice (3)"
        ]
    );
    assert!(after_first.contains(&("Rock".into(), "Album A".into())));
    assert!(after_first.contains(&("D15".into(), "D16".into())));
    assert!(!after_first.iter().any(|(_, name)| name == "D17"));
    assert_eq!(
        folder_of(&state, tracks[0]).await.as_deref(),
        Some("Album A")
    );
    assert_eq!(
        folder_of(&state, tracks[4]).await.as_deref(),
        Some("Jazz (2)")
    );
    assert_eq!(folder_of(&state, tracks[2]).await.as_deref(), Some("Jazz"));
    assert_eq!(
        folder_of(&state, tracks[10]).await.as_deref(),
        Some("TWICE")
    );
    assert_eq!(
        folder_of(&state, tracks[9]).await.as_deref(),
        Some("Twice (2)")
    );
    assert_eq!(folder_of(&state, tracks[11]).await.as_deref(), Some("D16"));
    for left in [5, 6, 7] {
        assert_eq!(
            folder_of(&state, tracks[left]).await,
            None,
            "{}",
            paths[left]
        );
    }

    // Run again: nothing to make, nothing to file.
    let (_, again) = file_by_disk(&router, &token, library).await;
    assert_eq!(again["folders_created"], 0);
    assert_eq!(again["tracks_filed"], 0);
    assert_eq!(tree(&router, &token, library).await, after_first);

    // Its owner renames `Twice (2)`; a new file arrives in `Twice` on disk.
    let twice: String =
        sqlx::query_scalar("SELECT id FROM library_folder WHERE library_id=? AND name='Twice (2)'")
            .bind(library.to_string())
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let renamed = send_json(
        &router,
        "PATCH",
        &format!("/api/v2/folders/{twice}"),
        &token,
        Some(serde_json::json!({ "name": "Twice, the band" })),
    )
    .await;
    assert_eq!(renamed.status(), StatusCode::OK);
    let late = index_paths(&state, owner, library, 100, &["Twice/d.flac"]).await;
    let (_, third) = file_by_disk(&router, &token, library).await;
    assert_eq!(third["folders_created"], 0);
    assert_eq!(third["tracks_filed"], 1);
    assert_eq!(
        folder_of(&state, late[0]).await.as_deref(),
        Some("Twice, the band")
    );
}

/// A listener of the library cannot file it, and a stranger cannot learn it
/// exists: both answer `404`, as every filing route does.
#[tokio::test]
async fn only_an_owner_or_a_manager_files_by_disk_folders() {
    let (_temp, config, state) = test_app().await;
    let (owner, _owner_token) = admin_with_api_token(&state, "mirror-gate-owner").await;
    let (listener, listener_token) = admin_with_api_token(&state, "mirror-gate-listener").await;
    let (_stranger, stranger_token) = admin_with_api_token(&state, "mirror-gate-stranger").await;
    let library = library_of(&state, &config, owner, "mirror-gate").await;
    state
        .db
        .add_library_member(
            owner,
            library,
            listener,
            waveflow_server::storage::database::LibraryRole::Listener,
            now_ms(),
        )
        .await
        .unwrap();
    index_paths(&state, owner, library, 0, &["Rock/01.flac"]).await;
    let router = waveflow_server::app(&config, state.clone());
    for token in [&listener_token, &stranger_token] {
        let (status, _) = file_by_disk(&router, token, library).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let made: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_folder WHERE library_id=?")
        .bind(library.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(made, 0);
}

/// At the library's folder cap, the folders kept are the first by path, not
/// whichever the tracks happened to be read in: here `A` is made and `B`,
/// one past the cap, is not, its track left unfiled and counted.
#[tokio::test]
async fn at_the_folder_cap_the_first_folders_by_path_are_kept() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "mirror-cap-owner").await;
    let library = library_of(&state, &config, owner, "mirror-cap").await;
    // Indexed in reverse, so read order and path order disagree.
    let tracks = index_paths(&state, owner, library, 0, &["B/b.flac", "A/a.flac"]).await;
    // One short of the cap, made directly.
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?) \
         INSERT INTO library_folder \
           (id, library_id, parent_id, name, name_key, created_by, created_at, updated_at) \
         SELECT lower(hex(randomblob(16))), ?, NULL, 'filler ' || i, 'filler ' || i, ?, 0, 0 \
         FROM n",
    )
    .bind(waveflow_server::services::MAX_FOLDERS_PER_LIBRARY - 1)
    .bind(library.to_string())
    .bind(owner.to_string())
    .execute(state.db.pool())
    .await
    .unwrap();
    let router = waveflow_server::app(&config, state.clone());

    let (status, outcome) = file_by_disk(&router, &token, library).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(outcome["folders_created"], 1);
    assert_eq!(outcome["tracks_filed"], 1);
    assert_eq!(outcome["left_by_limit"], 1);
    assert_eq!(folder_of(&state, tracks[1]).await.as_deref(), Some("A"));
    assert_eq!(folder_of(&state, tracks[0]).await, None);
}

/// Two runs at once make each folder once: the second waits on the writer
/// gate, then finds the folders the first made and nothing left to file.
#[tokio::test]
async fn two_runs_at_once_make_each_folder_once() {
    let (_temp, config, state) = test_app().await;
    let (owner, _token) = admin_with_api_token(&state, "mirror-race-owner").await;
    let library = library_of(&state, &config, owner, "mirror-race").await;
    index_paths(
        &state,
        owner,
        library,
        0,
        &["Rock/A/1.flac", "Rock/B/2.flac", "Jazz/3.flac"],
    )
    .await;
    let (first, second) = tokio::join!(
        state.services.file_by_disk_folders(owner, library),
        state.services.file_by_disk_folders(owner, library),
    );
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(first.folders_created + second.folders_created, 4);
    assert_eq!(first.tracks_filed + second.tracks_filed, 3);
    let made: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_folder WHERE library_id=?")
        .bind(library.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(made, 4);
}
