//! What a completed scan files (RFC-036 decisions 2 and 3): the unfiled
//! tracks into folders that mirror the disk, then the received ones by their
//! tags.

use super::*;

/// Each available track's path and the filed folder it is in, as
/// `parent/name`; empty for a track in To sort.
async fn filing(state: &waveflow_server::AppState) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT t.relative_path, \
                COALESCE(CASE WHEN g.name IS NULL THEN f.name \
                              ELSE g.name || '/' || f.name END, '') \
         FROM track t LEFT JOIN track_placement p ON p.track_id = t.id \
         LEFT JOIN library_folder f ON f.id = p.folder_id \
         LEFT JOIN library_folder g ON g.id = f.parent_id \
         WHERE t.is_available = 1 ORDER BY t.relative_path",
    )
    .fetch_all(state.db.pool())
    .await
    .unwrap()
}

fn filed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(path, folder)| ((*path).to_owned(), (*folder).to_owned()))
        .collect()
}

async fn set_filing(
    state: &waveflow_server::AppState,
    owner: uuid::Uuid,
    library: uuid::Uuid,
    on: bool,
) {
    state
        .services
        .update_library(
            waveflow_server::services::LibraryActor::operator(owner),
            library,
            waveflow_server::services::LibraryUpdate {
                file_from_disk: Some(on),
                ..Default::default()
            },
        )
        .await
        .unwrap();
}

/// Decision 2: a scan that completes files what it found, a second one makes
/// no second folder, a track somebody filed stays where it was put, and one
/// taken out of its folder is filed again.
#[tokio::test]
async fn a_scan_files_what_it_found_and_nothing_twice() {
    let (_temp, state, owner, library, _root) = library_with_albums("filed").await;
    let mirrored = filed(&[
        ("First/0.flac", "First"),
        ("First/1.flac", "First"),
        ("Second/2.flac", "Second"),
    ]);
    assert_eq!(filing(&state).await, mirrored);

    scan_once(&state, owner, library.clone()).await;
    assert_eq!(filing(&state).await, mirrored);
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        2
    );

    // Filed by hand into another folder, and one taken out of its own.
    sqlx::query(
        "UPDATE track_placement SET folder_id = (SELECT id FROM library_folder WHERE name = 'First') \
         WHERE track_id = (SELECT id FROM track WHERE relative_path = 'Second/2.flac')",
    )
    .execute(state.db.pool())
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM track_placement \
         WHERE track_id = (SELECT id FROM track WHERE relative_path = 'First/0.flac')",
    )
    .execute(state.db.pool())
    .await
    .unwrap();
    scan_once(&state, owner, library).await;
    assert_eq!(
        filing(&state).await,
        filed(&[
            ("First/0.flac", "First"),
            ("First/1.flac", "First"),
            ("Second/2.flac", "First"),
        ])
    );
}

/// Decision 2: a library with the setting off is left as it is, and files at
/// the first scan after it is turned back on.
#[tokio::test]
async fn a_library_with_the_setting_off_is_not_filed() {
    let (_temp, state, owner, library, _root) = incremental_library("unfiled", |music| {
        std::fs::create_dir_all(music.join("Album")).unwrap();
        write_tagged_flac(&music.join("Album/1.flac"), "One", "Album", 300);
    })
    .await;
    set_filing(&state, owner, library.id, false).await;

    scan_once(&state, owner, library.clone()).await;
    assert_eq!(filing(&state).await, filed(&[("Album/1.flac", "")]));
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        0
    );

    set_filing(&state, owner, library.id, true).await;
    scan_once(&state, owner, library).await;
    assert_eq!(filing(&state).await, filed(&[("Album/1.flac", "Album")]));
}

/// Decision 3, first rule: a received track joins the folder its album's
/// files were mirrored into by the same scan.
#[tokio::test]
async fn a_received_track_joins_the_folder_its_album_is_in() {
    let (_temp, state, owner, library, _root) = incremental_library("joins", |music| {
        std::fs::create_dir_all(music.join("On disk")).unwrap();
        std::fs::create_dir_all(music.join(".waveflow-managed")).unwrap();
        write_tagged_flac(&music.join("On disk/1.flac"), "One", "Shared", 300);
        write_tagged_flac(
            &music.join(".waveflow-managed/aa.flac"),
            "Two",
            "Shared",
            410,
        );
    })
    .await;

    scan_once(&state, owner, library).await;

    assert_eq!(
        filing(&state).await,
        filed(&[
            (".waveflow-managed/aa.flac", "On disk"),
            ("On disk/1.flac", "On disk"),
        ])
    );
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        1
    );
}

/// Decision 3, the other two rules: an album filed nowhere, or in two
/// places, gets `<album artist>/<album>`, found again by the next track and
/// the next scan; a file with no album stays in To sort.
#[tokio::test]
async fn a_received_album_filed_nowhere_gets_a_folder_under_its_artist() {
    let (_temp, state, owner, library, _root) = incremental_library("tagged", |music| {
        for folder in ["X", "Y", ".waveflow-managed"] {
            std::fs::create_dir_all(music.join(folder)).unwrap();
        }
        write_tagged_flac(&music.join("X/1.flac"), "One", "Split", 300);
        write_tagged_flac(&music.join("Y/2.flac"), "Two", "Split", 410);
        let managed = music.join(".waveflow-managed");
        write_tagged_flac(&managed.join("aa.flac"), "Three", "Sent", 520);
        write_tagged_flac(&managed.join("bb.flac"), "Four", "Sent", 630);
        write_tagged_flac(&managed.join("cc.flac"), "Five", "Split", 740);
        write_test_wav(&managed.join("dd.wav"));
    })
    .await;
    let expected = filed(&[
        (".waveflow-managed/aa.flac", "Lifecycle Artist/Sent"),
        (".waveflow-managed/bb.flac", "Lifecycle Artist/Sent"),
        (".waveflow-managed/cc.flac", "Lifecycle Artist/Split"),
        (".waveflow-managed/dd.wav", ""),
        ("X/1.flac", "X"),
        ("Y/2.flac", "Y"),
    ]);

    scan_once(&state, owner, library.clone()).await;
    assert_eq!(filing(&state).await, expected);
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        5
    );

    scan_once(&state, owner, library).await;
    assert_eq!(filing(&state).await, expected);
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        5
    );
}

/// Decision 2: the setting is the library's owner's to change, like its
/// name, and nobody else's among its members; every member reads it.
#[tokio::test]
async fn the_setting_is_the_owners_and_every_member_reads_it() {
    use waveflow_server::services::{LibraryActor, LibraryUpdate, ServiceError};

    let (_temp, state, _admin, library, _root) = library_with_albums("whose").await;
    let owner = insert_account(&state, "whose-owner", "user").await;
    let manager = insert_account(&state, "whose-manager", "user").await;
    sqlx::query("UPDATE library_member SET user_id = ? WHERE library_id = ?")
        .bind(owner.to_string())
        .bind(library.id.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    state
        .db
        .add_library_member(
            owner,
            library.id,
            manager,
            waveflow_server::storage::database::LibraryRole::Manager,
            now_ms(),
        )
        .await
        .unwrap();
    let turn_off = |account| {
        let state = state.clone();
        async move {
            state
                .services
                .update_library(
                    LibraryActor::operator(account),
                    library.id,
                    LibraryUpdate {
                        file_from_disk: Some(false),
                        ..Default::default()
                    },
                )
                .await
        }
    };
    let reads = |account| {
        let state = state.clone();
        async move { state.db.libraries_for_user(account).await.unwrap()[0].file_from_disk }
    };

    assert!(reads(manager).await, "on by default");
    assert!(matches!(
        turn_off(manager).await,
        Err(ServiceError::Forbidden)
    ));
    assert!(reads(manager).await);

    turn_off(owner).await.unwrap();
    assert!(!reads(manager).await);
}

/// Decision 3: an album's folder is found by what it was made for, wherever
/// its owner has moved it, and a file that is gone does not make its album
/// look filed in two places.
#[tokio::test]
async fn a_received_album_finds_its_folder_again_after_its_owner_moved_it() {
    let (_temp, state, owner, library, root) = incremental_library("moved-folder", |music| {
        for folder in ["X", "Y", ".waveflow-managed"] {
            std::fs::create_dir_all(music.join(folder)).unwrap();
        }
        write_tagged_flac(&music.join("X/1.flac"), "One", "Split", 300);
        write_tagged_flac(&music.join("Y/2.flac"), "Two", "Split", 410);
        write_tagged_flac(
            &music.join(".waveflow-managed/aa.flac"),
            "Three",
            "Sent",
            520,
        );
    })
    .await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM library_folder").await,
        4
    );

    // The album's folder moved to the root, its artist's folder deleted, and
    // one of the two files that split the other album taken off the disk.
    sqlx::query("UPDATE library_folder SET parent_id = NULL WHERE name = 'Sent'")
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("DELETE FROM library_folder WHERE name = 'Lifecycle Artist'")
        .execute(state.db.pool())
        .await
        .unwrap();
    std::fs::remove_file(root.join("Y/2.flac")).unwrap();
    let managed = root.join(".waveflow-managed");
    write_tagged_flac(&managed.join("bb.flac"), "Four", "Sent", 630);
    write_tagged_flac(&managed.join("cc.flac"), "Five", "Split", 740);

    scan_once(&state, owner, library).await;

    assert_eq!(
        filing(&state).await,
        filed(&[
            (".waveflow-managed/aa.flac", "Sent"),
            (".waveflow-managed/bb.flac", "Sent"),
            (".waveflow-managed/cc.flac", "X"),
            ("X/1.flac", "X"),
        ])
    );
    assert_eq!(
        count(
            &state,
            "SELECT COUNT(*) FROM library_folder WHERE name = 'Lifecycle Artist'"
        )
        .await,
        0
    );
}
