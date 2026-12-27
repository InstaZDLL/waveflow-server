//! A final name unlinked outside the writer gate (RFC-036 decision 8,
//! *Removals out of the writer gate*): what a disk that does not answer
//! holds, and what it must not harm.

use super::removals::*;
use super::*;
use waveflow_server::services::{LibraryActor, LibraryUpdate, ServiceError};
use waveflow_server::storage::catalog::LibraryRecord;

/// The received version, its track gone and its file recorded as one to
/// remove: what a deletion leaves when the disk has not let go yet. Answers
/// the path and the bytes.
async fn waiting_removal(d: &Duplicated) -> (String, Vec<u8>) {
    let relative = d.relative_of(&d.received).await;
    let bytes = std::fs::read(d.root.join(&relative)).unwrap();
    sqlx::query("DELETE FROM track WHERE id = ?")
        .bind(&d.received)
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.record_removal(&relative, &d.root).await;
    (relative, bytes)
}

/// Starts a pass and waits until its unlink is out, held by `hold_unlinks`.
async fn pass_reaching_its_unlink(d: &Duplicated) -> tokio::task::JoinHandle<()> {
    let services = d.state.services.clone();
    let pass = tokio::spawn(async move { services.remove_recorded_files_now().await });
    for _ in 0..400 {
        if d.state.services.unlinks_in_flight() == 1 {
            return pass;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the pass never reached its unlink");
}

fn admin(d: &Duplicated) -> LibraryActor {
    LibraryActor {
        id: d.fixture.owner,
        admin_credential: true,
        as_server: true,
    }
}

#[tokio::test]
async fn an_unlink_that_does_not_return_leaves_a_write_to_another_library_answered() {
    let d = duplicated("held").await;
    let (relative, _) = waiting_removal(&d).await;
    let other_root = d.config.data_dir.join("other");
    std::fs::create_dir_all(&other_root).unwrap();
    let other = d
        .state
        .db
        .create_library(
            d.fixture.owner,
            "other",
            &std::fs::canonicalize(&other_root).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();

    // A disk that does not answer the unlink.
    let held = d.state.services.hold_unlinks().await;
    let pass = pass_reaching_its_unlink(&d).await;

    // A write to another library is answered, and soon: the gate is free.
    let renamed = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        d.state.services.update_library(
            admin(&d),
            other,
            LibraryUpdate {
                name: Some("renamed".into()),
                ..LibraryUpdate::default()
            },
        ),
    )
    .await
    .expect("a write waited on an unlink of another library");
    assert!(renamed.is_ok());
    // And a write to the library whose file it is.
    let own = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        d.state.services.update_library(
            admin(&d),
            d.fixture.library,
            LibraryUpdate {
                name: Some("still writing".into()),
                ..LibraryUpdate::default()
            },
        ),
    )
    .await
    .expect("a write waited on an unlink of its own library");
    assert!(own.is_ok());
    assert!(d.root.join(&relative).is_file());
    assert_eq!(d.records().await, 1);

    // The disk answers: the file goes, and its record, and its name.
    drop(held);
    pass.await.unwrap();
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);
    assert_eq!(d.state.services.unlinks_in_flight(), 0);
}

#[tokio::test]
async fn a_file_received_again_is_not_the_one_an_older_removal_unlinks() {
    let d = duplicated("again").await;
    let (relative, bytes) = waiting_removal(&d).await;
    let held = d.state.services.hold_unlinks().await;
    let pass = pass_reaching_its_unlink(&d).await;

    // The same bytes sent again while the unlink is out: taken, but not put
    // under the name, where the unlink would land on them.
    let session = open_session(&d.config, &d.state, &d.fixture, &bytes, "flac").await;
    let (status, _) = put_chunk(&d.config, &d.state, &d.fixture.token, &session, 0, &bytes).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = commit(&d.config, &d.state, &d.fixture.token, &session).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(open_sessions(&d.state).await, 1, "the session was not kept");
    assert_eq!(d.tracks().await, 1);

    // The unlink returns, on the old file. The commit asked again goes
    // through, and its file is there.
    drop(held);
    pass.await.unwrap();
    assert!(!d.root.join(&relative).exists());
    let (status, committed) = commit(&d.config, &d.state, &d.fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED, "{committed}");
    assert!(d.root.join(&relative).is_file());
    assert_eq!(d.tracks().await, 2);
    assert_eq!(d.records().await, 0);

    // Nothing is left that would remove it.
    d.state.services.remove_recorded_files_now().await;
    assert!(d.root.join(&relative).is_file());
}

#[tokio::test]
async fn a_removal_a_stop_cut_short_is_taken_up_again_and_twice_changes_nothing() {
    let d = duplicated("stopped").await;
    // A stop before the unlink: a record, a file, and no name in memory.
    let (relative, bytes) = waiting_removal(&d).await;
    assert_eq!(d.state.services.unlinks_in_flight(), 0);
    d.state.services.remove_recorded_files_now().await;
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);

    // A stop after the unlink, before the record went: a record and no
    // file.
    d.record_removal(&relative, &d.root).await;
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);

    // Taken up once more, the record made again over a file put back: it
    // does once what it is asked once.
    std::fs::write(d.root.join(&relative), &bytes).unwrap();
    d.record_removal(&relative, &d.root).await;
    d.state.services.remove_recorded_files_now().await;
    d.state.services.remove_recorded_files_now().await;
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);
    assert_eq!(d.state.services.unlinks_in_flight(), 0);
}

#[tokio::test]
async fn two_passes_on_one_record_unlink_one_file_once() {
    let d = duplicated("twice").await;
    let (relative, _) = waiting_removal(&d).await;
    let held = d.state.services.hold_unlinks().await;
    let first = pass_reaching_its_unlink(&d).await;

    // A second pass finds the name being unlinked and leaves it, at once.
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        d.state.services.remove_recorded_files_now(),
    )
    .await
    .expect("a second pass waited on the first one's unlink");
    assert_eq!(d.state.services.unlinks_in_flight(), 1);
    assert_eq!(d.records().await, 1);
    assert!(d.root.join(&relative).is_file());

    drop(held);
    first.await.unwrap();
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);
    assert_eq!(d.state.services.unlinks_in_flight(), 0);
}

#[tokio::test]
async fn a_library_is_neither_moved_nor_deleted_while_one_of_its_files_is_being_unlinked() {
    let d = duplicated("pinned").await;
    waiting_removal(&d).await;
    let elsewhere = d.config.data_dir.join("moved-to");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let elsewhere = std::fs::canonicalize(&elsewhere).unwrap();
    let held = d.state.services.hold_unlinks().await;
    let pass = pass_reaching_its_unlink(&d).await;

    assert!(matches!(
        d.state
            .services
            .update_library(
                admin(&d),
                d.fixture.library,
                LibraryUpdate {
                    path: Some(elsewhere.to_string_lossy().into_owned()),
                    ..LibraryUpdate::default()
                },
            )
            .await,
        Err(ServiceError::Conflict)
    ));
    assert!(matches!(
        d.state
            .services
            .delete_library(admin(&d), d.fixture.library, "pinned")
            .await,
        Err(ServiceError::Conflict)
    ));

    drop(held);
    pass.await.unwrap();
    d.state
        .services
        .delete_library(admin(&d), d.fixture.library, "pinned")
        .await
        .unwrap();
}

#[tokio::test]
async fn an_expired_session_lets_go_of_its_final_name_through_a_record() {
    let d = duplicated("let-go").await;
    let sender = plain_account(&d.state, "sender").await;
    let managed = d.root.join(".waveflow-managed");

    // A commit left the session's own bytes under its name; another left
    // other bytes; a third never committed.
    let own = b"the bytes this session declared";
    let own_hash = blake3_of(own);
    std::fs::write(managed.join(format!("{own_hash}.flac")), own).unwrap();
    let other_hash = "e".repeat(64);
    std::fs::write(
        managed.join(format!("{other_hash}.flac")),
        b"not the bytes the name says",
    )
    .unwrap();
    let none_hash = "f".repeat(64);
    for hash in [&own_hash, &other_hash, &none_hash] {
        session_row(&d.state, d.fixture.library, sender, (hash, "flac"), 1).await;
    }

    // A negotiation sweeps them: no session left, a record for each name,
    // and no file touched yet.
    let (status, _) = negotiate(&d.config, &d.state, &d.fixture, vec![offer(9, 10, "flac")]).await;
    assert_eq!(status, StatusCode::OK);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM upload_session WHERE user_id = ?")
        .bind(sender.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(d.records().await, 3);
    assert!(managed.join(format!("{own_hash}.flac")).is_file());

    // The pass removes the file that is its name's bytes, leaves the one
    // that is not, and drops the record of a name with no file.
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 0);
    assert!(!managed.join(format!("{own_hash}.flac")).exists());
    assert!(managed.join(format!("{other_hash}.flac")).is_file());
}

#[tokio::test]
async fn a_library_rooted_inside_another_leaves_out_a_file_the_others_record_names() {
    let d = duplicated("outer").await;
    let (relative, _) = waiting_removal(&d).await;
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
    assert_eq!(
        theirs, 0,
        "a scan made a track of a file another library is removing"
    );
    assert!(d.root.join(&relative).is_file());
}

#[tokio::test]
async fn a_pass_decides_nothing_while_the_library_is_scanned_and_holds_no_scan_while_it_unlinks() {
    let d = duplicated("scanned").await;
    let (relative, _) = waiting_removal(&d).await;

    // A scan of the record's own library is running: it may have read the
    // file for a track it has not written yet. The pass leaves the record.
    let scanning = d
        .state
        .scanner
        .try_lock_library(d.fixture.library)
        .expect("nothing else scans this library");
    d.state.services.remove_recorded_files_now().await;
    assert_eq!(d.records().await, 1);
    assert!(d.root.join(&relative).is_file());
    assert_eq!(d.state.services.unlinks_in_flight(), 0);
    drop(scanning);

    // The scan over, the pass unlinks, and holds no scan while the disk
    // does not answer.
    let held = d.state.services.hold_unlinks().await;
    let pass = pass_reaching_its_unlink(&d).await;
    let free = d.state.scanner.try_lock_library(d.fixture.library);
    assert!(free.is_some(), "an unlink held the scan of its library");
    drop(free);
    drop(held);
    pass.await.unwrap();
    assert!(!d.root.join(&relative).exists());
    assert_eq!(d.records().await, 0);
}

/// An account with one session that has received ten bytes, staged on disk.
async fn leaving_with_a_staged_file(
    d: &Duplicated,
) -> (uuid::Uuid, uuid::Uuid, std::path::PathBuf) {
    let leaving = plain_account(&d.state, "leaving-member").await;
    let session = session_row(
        &d.state,
        d.fixture.library,
        leaving,
        (&"b".repeat(64), "flac"),
        now_ms() + 600_000,
    )
    .await;
    let staged = d
        .root
        .join(".waveflow-managed")
        .join(format!("{session}.part"));
    std::fs::write(&staged, b"0123456789").unwrap();
    (leaving, session, staged)
}

async fn received_bytes(d: &Duplicated, session: uuid::Uuid) -> Option<i64> {
    sqlx::query_scalar("SELECT received_bytes FROM upload_session WHERE id = ?")
        .bind(session.to_string())
        .fetch_optional(d.state.db.pool())
        .await
        .unwrap()
}

async fn accounts(d: &Duplicated, account: uuid::Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE id = ?")
        .bind(account.to_string())
        .fetch_one(d.state.db.pool())
        .await
        .unwrap()
}

/// Starts the deletion and waits until its first hold is over, its sessions
/// emptied, and it stands at a staged file `hold_unlinks` keeps from going.
async fn deletion_reaching_the_disk(
    d: &Duplicated,
    session: uuid::Uuid,
) -> tokio::task::JoinHandle<Result<(), ServiceError>> {
    let (services, actor) = (d.state.services.clone(), d.fixture.owner);
    let deleting = tokio::spawn(async move { services.delete_user(actor, "leaving-member").await });
    for _ in 0..400 {
        if received_bytes(d, session).await == Some(0) {
            return deleting;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the deletion never emptied its session");
}

#[tokio::test]
async fn an_accounts_deletion_holds_no_write_while_a_staged_file_will_not_go() {
    let d = duplicated("slow-account").await;
    let (leaving, session, staged) = leaving_with_a_staged_file(&d).await;
    let held = d.state.services.hold_unlinks().await;
    let deleting = deletion_reaching_the_disk(&d, session).await;

    // The disk does not answer: a write is answered all the same.
    let written = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        d.state.services.update_library(
            admin(&d),
            d.fixture.library,
            LibraryUpdate {
                name: Some("still writing".into()),
                ..LibraryUpdate::default()
            },
        ),
    )
    .await
    .expect("a write waited on the staged file of an account being deleted");
    assert!(written.is_ok());
    assert!(staged.is_file());
    assert_eq!(accounts(&d, leaving).await, 1);

    drop(held);
    deleting.await.unwrap().unwrap();
    assert!(!staged.exists());
    assert_eq!(accounts(&d, leaving).await, 0);
    assert_eq!(received_bytes(&d, session).await, None);
}

#[tokio::test]
async fn an_accounts_deletion_does_not_drop_a_session_opened_between_its_two_holds() {
    let d = duplicated("late-session").await;
    let (leaving, session, staged) = leaving_with_a_staged_file(&d).await;
    let held = d.state.services.hold_unlinks().await;
    let deleting = deletion_reaching_the_disk(&d, session).await;

    // Nothing keeps a session from being opened while the gate is free.
    let late = session_row(
        &d.state,
        d.fixture.library,
        leaving,
        (&"c".repeat(64), "flac"),
        now_ms() + 600_000,
    )
    .await;
    drop(held);

    assert!(matches!(
        deleting.await.unwrap(),
        Err(ServiceError::Conflict)
    ));
    assert_eq!(accounts(&d, leaving).await, 1);
    // The late session is untouched; the first one is empty, its file gone.
    assert_eq!(received_bytes(&d, late).await, Some(10));
    assert_eq!(received_bytes(&d, session).await, Some(0));
    assert!(!staged.exists());

    // Asked again, the deletion takes both.
    d.state
        .services
        .delete_user(d.fixture.owner, "leaving-member")
        .await
        .unwrap();
    assert_eq!(accounts(&d, leaving).await, 0);
    assert_eq!(open_sessions(&d.state).await, 0);
}

#[tokio::test]
async fn an_account_given_a_library_between_the_two_holds_is_kept() {
    let d = duplicated("late-owner").await;
    let (leaving, session, _staged) = leaving_with_a_staged_file(&d).await;
    let held = d.state.services.hold_unlinks().await;
    let deleting = deletion_reaching_the_disk(&d, session).await;

    sqlx::query("UPDATE library SET owner_user_id = ? WHERE id = ?")
        .bind(leaving.to_string())
        .bind(d.fixture.library.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    drop(held);

    assert!(matches!(
        deleting.await.unwrap(),
        Err(ServiceError::Conflict)
    ));
    assert_eq!(accounts(&d, leaving).await, 1);
    assert_eq!(received_bytes(&d, session).await, Some(0));
    // The locks are let go: given back its library, the first owner
    // deletes the account, which still has its session.
    sqlx::query("UPDATE library SET owner_user_id = ? WHERE id = ?")
        .bind(d.fixture.owner.to_string())
        .bind(d.fixture.library.to_string())
        .execute(d.state.db.pool())
        .await
        .unwrap();
    d.state
        .services
        .delete_user(d.fixture.owner, "leaving-member")
        .await
        .unwrap();
    assert_eq!(accounts(&d, leaving).await, 0);
    assert_eq!(d.state.services.tracked_upload_locks(), 0);
}
