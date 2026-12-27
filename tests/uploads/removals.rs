//! Deleting a received file (RFC-036 decision 8): the track first, the file
//! after, and what must not be harmed in between.

use super::*;
use waveflow_server::services::{LibraryActor, LibraryUpdate, ServiceError};
use waveflow_server::storage::catalog::LibraryRecord;

/// A library holding one track on disk and one received version of it.
pub(super) struct Duplicated {
    pub(super) _temp: tempfile::TempDir,
    pub(super) config: waveflow_server::Config,
    pub(super) state: waveflow_server::AppState,
    pub(super) fixture: Fixture,
    pub(super) root: std::path::PathBuf,
    pub(super) on_disk: String,
    pub(super) received: String,
}

impl Duplicated {
    pub(super) fn record(&self) -> LibraryRecord {
        LibraryRecord {
            id: self.fixture.library,
            name: "library".into(),
            root_path: self.root.clone(),
        }
    }

    pub(super) async fn relative_of(&self, track: &str) -> String {
        sqlx::query_scalar("SELECT relative_path FROM track WHERE id = ?")
            .bind(track)
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }

    pub(super) async fn records(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM managed_file_removal")
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }

    pub(super) async fn tracks(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM track")
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }

    /// Records a path as one whose file is to go, as a deletion does.
    pub(super) async fn record_removal(&self, relative: &str, root: &std::path::Path) {
        sqlx::query(
            "INSERT INTO managed_file_removal \
               (library_id, relative_path, root_path, generation, created_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(self.fixture.library.to_string())
        .bind(relative)
        .bind(root.to_string_lossy().into_owned())
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(now_ms())
        .execute(self.state.db.pool())
        .await
        .unwrap();
    }

    pub(super) async fn call(&self, method: &str, uri: String) -> (StatusCode, serde_json::Value) {
        let response = waveflow_server::app(&self.config, self.state.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header("authorization", format!("Bearer {}", self.fixture.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        (status, json_body(response).await)
    }
}

/// Sends a tagged FLAC and commits it; answers the track it became.
pub(super) async fn send(
    config: &waveflow_server::Config,
    state: &waveflow_server::AppState,
    fixture: &Fixture,
    (title, album, frequency): (&str, &str, usize),
) -> String {
    let source = config.data_dir.join("to-send.flac");
    write_tagged_flac(&source, title, album, frequency);
    let bytes = std::fs::read(&source).unwrap();
    std::fs::remove_file(&source).unwrap();
    let session = open_session(config, state, fixture, &bytes, "flac").await;
    let (status, _) = put_chunk(config, state, &fixture.token, &session, 0, &bytes).await;
    assert_eq!(status, StatusCode::OK);
    let (status, committed) = commit(config, state, &fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED);
    committed["track_id"].as_str().unwrap().to_owned()
}

pub(super) async fn duplicated(name: &str) -> Duplicated {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.quality_parallelism = 0;
    let state = waveflow_server::initialize(&config).await.unwrap();
    let (fixture, _) = ready_to_send(&config, &state, name).await;
    let root = std::fs::canonicalize(config.data_dir.join(name)).unwrap();
    write_tagged_flac(&root.join("on-disk.flac"), "Same", "Sent", 300);
    scan_once(
        &state,
        fixture.owner,
        LibraryRecord {
            id: fixture.library,
            name: name.into(),
            root_path: root.clone(),
        },
    )
    .await;
    let on_disk: String = sqlx::query_scalar("SELECT id FROM track")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    let received = send(&config, &state, &fixture, ("Same", "Sent", 410)).await;
    Duplicated {
        _temp: temp,
        config,
        state,
        fixture,
        root,
        on_disk,
        received,
    }
}

/// An account that is nobody's administrator, written as a row: no password
/// is ever asked of it.
pub(super) async fn plain_account(state: &waveflow_server::AppState, name: &str) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'x', 'user', 0, ?, ?)",
    )
    .bind(id.to_string())
    .bind(name)
    .bind(now_ms())
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();
    id
}

/// A session of `user` for bytes of that hash, as a negotiation would have
/// opened it. Answers its id.
pub(super) async fn session_row(
    state: &waveflow_server::AppState,
    library: uuid::Uuid,
    user: uuid::Uuid,
    (hash, extension): (&str, &str),
    expires_at: i64,
) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO upload_session (id, library_id, user_id, declared_hash, declared_size, \
            extension, received_bytes, next_chunk, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 10, ?, 10, 1, ?, ?)",
    )
    .bind(id.to_string())
    .bind(library.to_string())
    .bind(user.to_string())
    .bind(hash)
    .bind(extension)
    .bind(now_ms())
    .bind(expires_at)
    .execute(state.db.pool())
    .await
    .unwrap();
    id
}

pub(super) fn hash_in(relative: &str) -> String {
    relative
        .trim_start_matches(".waveflow-managed/")
        .split('.')
        .next()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn deleting_a_received_file_takes_its_track_and_its_file() {
    let d = duplicated("deleted").await;
    let relative = d.relative_of(&d.received).await;
    assert!(d.root.join(&relative).is_file());
    for statement in [
        "INSERT INTO user_star (user_id, entity_type, entity_id, starred_at) \
         VALUES (?, 'track', ?, ?)",
        "INSERT INTO user_rating (user_id, entity_type, entity_id, rating, updated_at) \
         VALUES (?, 'track', ?, 4, ?)",
    ] {
        sqlx::query(statement)
            .bind(d.fixture.owner.to_string())
            .bind(&d.received)
            .bind(now_ms())
            .execute(d.state.db.pool())
            .await
            .unwrap();
    }

    // The read before it says what would go, and writes nothing.
    let (status, preview) = d
        .call("GET", format!("/api/v2/tracks/{}/file/removal", d.received))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(preview["favorites"], 1);
    assert_eq!(preview["ratings"], 1);
    assert_eq!(preview["playlist_entries"], 0);
    assert_eq!(preview["last_version"], false);
    assert_eq!(preview["upload_sessions"], 0);
    assert_eq!(preview["publishing"], false);
    assert_eq!(d.tracks().await, 2);
    assert_eq!(d.records().await, 0);

    let (status, removed) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(removed["favorites"], 1);
    assert_eq!(removed["ratings"], 1);
    assert_eq!(removed["file_removed"], true);
    assert_eq!(removed["removal_pending"], false);
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);

    // The version that stays stands alone, and the feed says the other went.
    let left: Vec<(String, Option<String>, i64)> =
        sqlx::query_as("SELECT id, version_of, version_count FROM track")
            .fetch_all(d.state.db.pool())
            .await
            .unwrap();
    assert_eq!(left, vec![(d.on_disk.clone(), None, 1)]);
    let told: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event \
         WHERE entity_type = 'track' AND entity_id = ? AND action = 'delete'",
    )
    .bind(&d.received)
    .fetch_one(d.state.db.pool())
    .await
    .unwrap();
    assert_eq!(told, 1);
    let stars: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_star")
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stars, 0);
    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_event WHERE kind = 'library.received_file_deleted'",
    )
    .fetch_one(d.state.db.pool())
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn only_a_duplicate_under_the_managed_folder_is_deleted() {
    let d = duplicated("refused").await;
    // A file the operator filed is not one the server may delete.
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.on_disk))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = d
        .call("GET", format!("/api/v2/tracks/{}/file/removal", d.on_disk))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A listener is told nothing of either route.
    let listener = plain_account(&d.state, "listener").await;
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) \
         VALUES (?, ?, 'listener', ?)",
    )
    .bind(d.fixture.library.to_string())
    .bind(listener.to_string())
    .bind(now_ms())
    .execute(d.state.db.pool())
    .await
    .unwrap();
    let actor = LibraryActor {
        id: listener,
        admin_credential: false,
        as_server: true,
    };
    let track = uuid::Uuid::parse_str(&d.received).unwrap();
    assert!(matches!(
        d.state.services.delete_received_file(actor, track).await,
        Err(ServiceError::Forbidden | ServiceError::NotFound)
    ));
    assert!(matches!(
        d.state.services.received_file_removal(actor, track).await,
        Err(ServiceError::Forbidden | ServiceError::NotFound)
    ));

    // The last version of a track is not deleted here.
    let alone = send(&d.config, &d.state, &d.fixture, ("Alone", "Other", 640)).await;
    let (_, preview) = d
        .call("GET", format!("/api/v2/tracks/{alone}/file/removal"))
        .await;
    assert_eq!(preview["last_version"], true);
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{alone}/file"))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let relative = d.relative_of(&alone).await;
    assert!(d.root.join(relative).is_file());
    assert_eq!(d.tracks().await, 3);
    assert_eq!(d.records().await, 0);
}

#[tokio::test]
async fn a_session_on_the_name_refuses_the_deletion_until_it_is_swept() {
    let d = duplicated("claimed").await;
    let relative = d.relative_of(&d.received).await;
    let other = plain_account(&d.state, "sender").await;
    let session = session_row(
        &d.state,
        d.fixture.library,
        other,
        (&hash_in(&relative), "flac"),
        now_ms() + 600_000,
    )
    .await;
    let (_, preview) = d
        .call("GET", format!("/api/v2/tracks/{}/file/removal", d.received))
        .await;
    assert_eq!(preview["upload_sessions"], 1);
    assert_eq!(preview["expired_upload_sessions"], 0);
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(d.tracks().await, 2);
    assert!(d.root.join(&relative).is_file());

    // Expired, it is answered as such, and the deletion sweeps it first.
    sqlx::query("UPDATE upload_session SET expires_at = 1 WHERE id = ?")
        .bind(session.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    let (_, preview) = d
        .call("GET", format!("/api/v2/tracks/{}/file/removal", d.received))
        .await;
    assert_eq!(preview["upload_sessions"], 0);
    assert_eq!(preview["expired_upload_sessions"], 1);
    let (status, removed) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(removed["file_removed"], true);
    assert!(!d.root.join(&relative).exists());
}

#[tokio::test]
async fn a_pass_removes_only_the_file_whose_deletion_was_asked() {
    let d = duplicated("passes").await;
    let managed = d.root.join(".waveflow-managed");

    // Other bytes under the name: left where they are, the record dropped.
    let replaced = format!(".waveflow-managed/{}.flac", "a".repeat(64));
    std::fs::write(d.root.join(&replaced), b"not the bytes the name says").unwrap();
    d.record_removal(&replaced, &d.root).await;
    // A root the library is no longer on: nothing is resolved under it.
    let elsewhere = d.config.data_dir.join("old-root");
    std::fs::create_dir_all(elsewhere.join(".waveflow-managed")).unwrap();
    let bytes = b"bytes of a library that moved";
    let moved = format!(".waveflow-managed/{}.flac", blake3_of(bytes));
    std::fs::write(elsewhere.join(&moved), bytes).unwrap();
    d.record_removal(&moved, &elsewhere).await;
    // A track at the path: the file is that track's.
    let held = d.relative_of(&d.received).await;
    d.record_removal(&held, &d.root).await;
    assert_eq!(d.records().await, 3);

    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(d.root.join(&replaced).is_file());
    assert!(elsewhere.join(&moved).is_file());
    assert!(d.root.join(&held).is_file());

    // The bytes the name says, and somebody on the name: nothing is done
    // until they are gone, then the file is.
    let bytes = b"bytes nobody holds any more";
    let hash = blake3_of(bytes);
    let waiting = format!(".waveflow-managed/{hash}.flac");
    std::fs::write(d.root.join(&waiting), bytes).unwrap();
    d.record_removal(&waiting, &d.root).await;
    let sender = plain_account(&d.state, "sender").await;
    let session = session_row(
        &d.state,
        d.fixture.library,
        sender,
        (&hash, "flac"),
        now_ms() + 600_000,
    )
    .await;
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 1);
    assert!(d.root.join(&waiting).is_file());
    sqlx::query("DELETE FROM upload_session WHERE id = ?")
        .bind(session.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(!d.root.join(&waiting).exists());
    // A pass run again changes nothing.
    d.state.services.remove_recorded_files_now().await;
    assert!(managed.is_dir());
    assert_eq!(d.tracks().await, 2);
}

#[tokio::test]
async fn a_root_that_is_not_there_keeps_its_records() {
    let d = duplicated("unmounted").await;
    let bytes = b"bytes on a disk that went away";
    let relative = format!(".waveflow-managed/{}.flac", blake3_of(bytes));
    let away = d.config.data_dir.join("away");
    sqlx::query("UPDATE library SET root_path = ? WHERE id = ?")
        .bind(away.to_string_lossy().into_owned())
        .bind(d.fixture.library.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.record_removal(&relative, &away).await;

    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 1);
    // The root back and the folder not: still a disk that is not all there.
    std::fs::create_dir_all(&away).unwrap();
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 1);

    // Back with its file, the pass that follows removes it.
    std::fs::create_dir_all(away.join(".waveflow-managed")).unwrap();
    std::fs::write(away.join(&relative), bytes).unwrap();
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(!away.join(&relative).exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_recorded_path_that_became_a_link_is_not_followed() {
    let d = duplicated("linked").await;
    let bytes = b"bytes behind a link";
    let relative = format!(".waveflow-managed/{}.flac", blake3_of(bytes));
    let target = d.config.data_dir.join("target.flac");
    std::fs::write(&target, bytes).unwrap();
    std::os::unix::fs::symlink(&target, d.root.join(&relative)).unwrap();
    d.record_removal(&relative, &d.root).await;

    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(target.is_file());
    assert!(d.root.join(&relative).symlink_metadata().is_ok());
}

#[tokio::test]
async fn a_scan_leaves_a_recorded_file_alone_and_the_same_bytes_are_received_again() {
    let d = duplicated("rescanned").await;
    let relative = d.relative_of(&d.received).await;
    let bytes = std::fs::read(d.root.join(&relative)).unwrap();
    // The track deleted and its file still there: a disk that would not let
    // go, as the record remembers.
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::OK);
    std::fs::write(d.root.join(&relative), &bytes).unwrap();
    d.record_removal(&relative, &d.root).await;
    // Somebody on the name keeps the pass off the file, as a disk that
    // refuses would.
    let sender = plain_account(&d.state, "sender").await;
    let session = session_row(
        &d.state,
        d.fixture.library,
        sender,
        (&hash_in(&relative), "flac"),
        now_ms() + 600_000,
    )
    .await;

    let scan = scan_once(&d.state, d.fixture.owner, d.record()).await;
    assert_eq!(
        d.tracks().await,
        1,
        "a scan made a track of a recorded file"
    );
    assert_eq!(d.records().await, 1);
    // Left out before it was read, not held back once it had been: the scan
    // counts one file, the one on disk.
    let walked: i64 = sqlx::query_scalar("SELECT total_files FROM scan_job WHERE id = ?")
        .bind(scan.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(walked, 1);

    // Sent again, the bytes are received: a new track, which takes the file
    // and the record with it.
    sqlx::query("DELETE FROM upload_session WHERE id = ?")
        .bind(session.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    let session = open_session(&d.config, &d.state, &d.fixture, &bytes, "flac").await;
    let (status, _) = put_chunk(&d.config, &d.state, &d.fixture.token, &session, 0, &bytes).await;
    assert_eq!(status, StatusCode::OK);
    let (status, committed) = commit(&d.config, &d.state, &d.fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED, "{committed}");
    assert_ne!(committed["track_id"].as_str().unwrap(), d.received);
    assert_eq!(d.records().await, 0);
    assert!(d.root.join(&relative).is_file());

    // And a scan sees the new track's file, and marks nothing gone, even
    // with a record on its path that no pass has removed yet.
    d.record_removal(&relative, &d.root).await;
    scan_once(&d.state, d.fixture.owner, d.record()).await;
    let available: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM track WHERE is_available = 1")
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(available, 2);
}

#[tokio::test]
async fn an_account_is_deleted_with_its_sessions_let_go_of_and_never_under_one_at_work() {
    let d = duplicated("leaving").await;
    let leaving = plain_account(&d.state, "leaving-member").await;
    let hash = "b".repeat(64);
    let session = session_row(
        &d.state,
        d.fixture.library,
        leaving,
        (&hash, "flac"),
        now_ms() + 600_000,
    )
    .await;
    let staged = d
        .root
        .join(".waveflow-managed")
        .join(format!("{session}.part"));
    std::fs::write(&staged, b"0123456789").unwrap();

    // A transfer or a commit at work on it refuses the deletion, and the
    // session keeps what it had received.
    let lock = d.state.services.upload_session_lock(session);
    let held = lock.lock().await;
    assert!(matches!(
        d.state
            .services
            .delete_user(d.fixture.owner, "leaving-member")
            .await,
        Err(ServiceError::Conflict)
    ));
    let received: i64 =
        sqlx::query_scalar("SELECT received_bytes FROM upload_session WHERE id = ?")
            .bind(session.to_string())
            .fetch_one(d.state.db.pool())
            .await
            .unwrap();
    assert_eq!(received, 10);
    assert!(staged.is_file());
    drop(held);

    d.state
        .services
        .delete_user(d.fixture.owner, "leaving-member")
        .await
        .unwrap();
    assert!(!staged.exists());
    assert_eq!(open_sessions(&d.state).await, 0);
    let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE id = ?")
        .bind(leaving.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(accounts, 0);
}

#[tokio::test]
async fn a_commit_that_finds_its_session_gone_makes_no_track() {
    let d = duplicated("orphaned").await;
    let source = d.config.data_dir.join("late.flac");
    write_tagged_flac(&source, "Late", "Other", 700);
    let bytes = std::fs::read(&source).unwrap();
    std::fs::remove_file(&source).unwrap();
    let session = open_session(&d.config, &d.state, &d.fixture, &bytes, "flac").await;
    let (status, _) = put_chunk(&d.config, &d.state, &d.fixture.token, &session, 0, &bytes).await;
    assert_eq!(status, StatusCode::OK);
    let final_path = d
        .root
        .join(".waveflow-managed")
        .join(format!("{}.flac", blake3_of(&bytes)));

    // The commit is held where it writes, past its rename, and its session
    // taken from under it there: the database's own write lock is held by
    // this test, on one connection, until the session is gone.
    let mut holding = d.state.db.pool().acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *holding)
        .await
        .unwrap();
    let committing = tokio::spawn({
        let (config, state, token) = (d.config.clone(), d.state.clone(), d.fixture.token.clone());
        let session = session.clone();
        async move { commit(&config, &state, &token, &session).await }
    });
    for _ in 0..200 {
        if final_path.is_file() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(final_path.is_file(), "the commit never renamed its file");
    sqlx::query("DELETE FROM upload_session WHERE id = ?")
        .bind(&session)
        .execute(&mut *holding)
        .await
        .unwrap();
    sqlx::query("COMMIT").execute(&mut *holding).await.unwrap();
    drop(holding);

    let (status, _) = committing.await.unwrap();
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(d.tracks().await, 2);
    // Let go of through a record, which the pass takes up.
    d.state.services.remove_recorded_files_now().await;
    assert!(!final_path.exists());
    assert_eq!(d.records().await, 0);
}

#[tokio::test]
async fn a_root_does_not_move_under_an_open_upload() {
    let d = duplicated("moving").await;
    let sender = plain_account(&d.state, "sender").await;
    let session = session_row(
        &d.state,
        d.fixture.library,
        sender,
        (&"c".repeat(64), "flac"),
        now_ms() + 600_000,
    )
    .await;
    let staged = d
        .root
        .join(".waveflow-managed")
        .join(format!("{session}.part"));
    std::fs::write(&staged, b"0123456789").unwrap();
    let elsewhere = d.config.data_dir.join("new-root");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let elsewhere = std::fs::canonicalize(&elsewhere).unwrap();
    let actor = LibraryActor {
        id: d.fixture.owner,
        admin_credential: true,
        as_server: true,
    };
    let to = || LibraryUpdate {
        path: Some(elsewhere.to_string_lossy().into_owned()),
        ..LibraryUpdate::default()
    };

    assert!(matches!(
        d.state
            .services
            .update_library(actor, d.fixture.library, to())
            .await,
        Err(ServiceError::Conflict)
    ));
    assert_eq!(open_sessions(&d.state).await, 1);

    // Expired, the session goes with the move and its file stays behind.
    sqlx::query("UPDATE upload_session SET expires_at = 1 WHERE id = ?")
        .bind(session.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.state
        .services
        .update_library(actor, d.fixture.library, to())
        .await
        .unwrap();
    assert_eq!(open_sessions(&d.state).await, 0);
    assert!(staged.is_file());
    let root: String = sqlx::query_scalar("SELECT root_path FROM library WHERE id = ?")
        .bind(d.fixture.library.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(std::path::PathBuf::from(root), elsewhere);
}

#[tokio::test]
async fn deleting_the_version_that_stood_for_the_track_lets_the_other_stand() {
    let d = duplicated("preferred").await;
    let (status, _) = d
        .call("PUT", format!("/api/v2/tracks/{}/preferred", d.received))
        .await;
    assert_eq!(status, StatusCode::OK);
    let pointing: Option<String> = sqlx::query_scalar("SELECT version_of FROM track WHERE id = ?")
        .bind(&d.on_disk)
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(pointing.as_deref(), Some(d.received.as_str()));
    let before: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(cursor), 0) FROM library_event")
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();

    let (status, removed) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::OK, "{removed}");

    // The one that pointed at it stands alone, and the feed says so.
    let left: Vec<(String, Option<String>, i64)> =
        sqlx::query_as("SELECT id, version_of, version_count FROM track")
            .fetch_all(d.state.db.pool())
            .await
            .unwrap();
    assert_eq!(left, vec![(d.on_disk.clone(), None, 1)]);
    let told: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event \
         WHERE cursor > ? AND entity_type = 'track' AND entity_id = ? AND action = 'upsert'",
    )
    .bind(before)
    .bind(&d.on_disk)
    .fetch_one(d.state.db.pool())
    .await
    .unwrap();
    assert!(told >= 1, "the version left was not announced");
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_that_is_no_longer_the_servers_is_not_deleted_with_its_track() {
    let d = duplicated("not-ours").await;
    let relative = d.relative_of(&d.received).await;
    // Other bytes under the name since the track was read.
    std::fs::write(d.root.join(&relative), b"somebody else's bytes").unwrap();
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(d.tracks().await, 2);
    assert_eq!(d.records().await, 0);
    assert!(d.root.join(&relative).is_file());

    // And a link where the file was.
    let target = d.config.data_dir.join("elsewhere.flac");
    std::fs::rename(d.root.join(&relative), &target).unwrap();
    std::os::unix::fs::symlink(&target, d.root.join(&relative)).unwrap();
    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(d.tracks().await, 2);
    assert!(target.is_file());
}

#[tokio::test]
async fn the_sweep_of_an_expired_session_leaves_a_recorded_file_to_its_record() {
    let d = duplicated("swept").await;
    // A file whose track was deleted and that waits to be removed, and a
    // session for its name that expired having put nothing there.
    let bytes = b"what an operator put under the name since";
    let hash = "d".repeat(64);
    let waiting = format!(".waveflow-managed/{hash}.flac");
    std::fs::write(d.root.join(&waiting), bytes).unwrap();
    d.record_removal(&waiting, &d.root).await;
    let sender = plain_account(&d.state, "sender").await;
    session_row(&d.state, d.fixture.library, sender, (&hash, "flac"), 1).await;

    // A negotiation sweeps what has expired before it answers.
    let (status, _) = negotiate(&d.config, &d.state, &d.fixture, vec![offer(7, 10, "flac")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM upload_session WHERE user_id = ?")
            .bind(sender.to_string())
            .fetch_one(d.state.db.pool())
            .await
            .unwrap(),
        0,
        "the expired session was not swept"
    );
    assert!(
        d.root.join(&waiting).is_file(),
        "the sweep removed, unread, a file the pass reads first"
    );

    // The pass reads it: not the bytes its name says, so it stays.
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(d.root.join(&waiting).is_file());
}

#[tokio::test]
async fn a_file_another_library_holds_is_not_deleted() {
    let d = duplicated("shared").await;
    let relative = d.relative_of(&d.received).await;
    // A second library rooted in the first one's managed folder: the same
    // file, under a path of its own, and its only copy there.
    let inside = d.root.join(".waveflow-managed");
    let nested = d
        .state
        .db
        .create_library(
            d.fixture.owner,
            "nested",
            &inside,
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    scan_once(
        &d.state,
        d.fixture.owner,
        LibraryRecord {
            id: nested,
            name: "nested".into(),
            root_path: inside,
        },
    )
    .await;
    let theirs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM track WHERE library_id = ?")
        .bind(nested.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(theirs, 1, "the nested library did not index the file");

    let (status, _) = d
        .call("DELETE", format!("/api/v2/tracks/{}/file", d.received))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(d.root.join(&relative).is_file());
    assert_eq!(d.tracks().await, 3);
    assert_eq!(d.records().await, 0);

    // And a record made before that library was there removes nothing.
    sqlx::query("DELETE FROM track WHERE id = ?")
        .bind(&d.received)
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.record_removal(&relative, &d.root).await;
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(d.root.join(&relative).is_file());
}
