//! The backup bundle, and a refused boot that gives the database back.

use super::*;

#[tokio::test]
async fn sqlite_and_instance_key_backup_restore_as_one_consistent_bundle() {
    let (_temp, config, state) = test_app().await;
    let password = "backup-web-password";
    let user = state
        .db
        .create_account(
            "backup-admin",
            &security::hash_password(password).unwrap(),
            AccountRole::Admin,
            now_ms(),
        )
        .await
        .unwrap();
    let encrypted = state.secret_box.encrypt(b"backup-subsonic-secret").unwrap();
    state
        .db
        .set_subsonic_credential(
            user,
            user,
            &encrypted,
            &security::token_hash("wfsk_backup"),
            now_ms(),
        )
        .await
        .unwrap();
    let bundle = config.data_dir.with_file_name("backup-bundle");
    std::fs::create_dir_all(&bundle).unwrap();
    state
        .db
        .backup_to(&bundle.join("waveflow.db"))
        .await
        .unwrap();
    std::fs::copy(&config.instance_key_path, bundle.join("instance.key")).unwrap();
    assert!(
        waveflow_server::storage::database::Database::check_file(&bundle.join("waveflow.db"))
            .await
            .unwrap()
    );
    state.db.pool().close().await;
    drop(state);

    let mismatched_bundle = config.data_dir.with_file_name("mismatched-backup-bundle");
    std::fs::create_dir_all(&mismatched_bundle).unwrap();
    std::fs::copy(
        bundle.join("waveflow.db"),
        mismatched_bundle.join("waveflow.db"),
    )
    .unwrap();
    std::fs::write(mismatched_bundle.join("instance.key"), [9u8; 32]).unwrap();
    let database_before = std::fs::read(&config.database_path).unwrap();
    let key_before = std::fs::read(&config.instance_key_path).unwrap();
    let error = waveflow_server::cli::restore(
        &config,
        waveflow_server::cli::RestoreArgs {
            input: mismatched_bundle,
        },
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("do not match"));
    assert_eq!(
        std::fs::read(&config.database_path).unwrap(),
        database_before
    );
    assert_eq!(
        std::fs::read(&config.instance_key_path).unwrap(),
        key_before
    );

    waveflow_server::cli::restore(
        &config,
        waveflow_server::cli::RestoreArgs {
            input: bundle.clone(),
        },
    )
    .await
    .unwrap();
    let restored = waveflow_server::initialize(&config).await.unwrap();
    let credential = restored
        .services
        .credential_by_username("backup-admin")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        restored
            .services
            .decrypt_subsonic_password(&credential)
            .unwrap(),
        b"backup-subsonic-secret"
    );
    assert!(restored.db.integrity_check().await.unwrap());
}

/// A boot that is refused closes the database before it says so.
///
/// Dropping a pool is not closing it: sqlx closes each connection on its own
/// thread after the drop has returned, and the last of them checkpoints the
/// WAL under an exclusive lock. A refusal that only dropped left whoever opens
/// the file next — the operator retrying, or a test right after the refusal —
/// racing that close, and losing it as `database is locked`. A zero
/// `busy_timeout` makes the next open fail rather than wait, so a lock still
/// held is seen however briefly it lasts.
#[tokio::test]
async fn a_refused_boot_gives_the_database_back_before_it_returns() {
    let (_temp, config, state) = test_app().await;
    state.db.pool().close().await;
    drop(state);
    std::fs::write(&config.instance_key_path, [7u8; 32]).unwrap();
    let mut impatient = config.clone();
    impatient.sqlite_busy_timeout = std::time::Duration::ZERO;

    for attempt in 0..30 {
        let refusal = match waveflow_server::initialize(&config).await {
            Ok(_) => panic!("a key that is not the database's must stop the boot"),
            Err(error) => format!("{error:#}"),
        };
        assert!(
            refusal.contains("instance.key does not match"),
            "attempt {attempt}: refused for another reason: {refusal}"
        );
        let next = waveflow_server::storage::database::Database::open(&impatient)
            .await
            .unwrap_or_else(|error| {
                panic!("attempt {attempt}: the refused boot still held the database: {error}")
            });
        next.pool().close().await;
    }
}

/// An account that exists only to be looked for, inserted rather than created.
async fn marker_account(state: &waveflow_server::AppState, username: &str) {
    let now = now_ms();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-never-authenticates', 'user', 0, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(username)
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await
    .unwrap();
}

fn beside(database: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let mut name = database.file_name().unwrap().to_os_string();
    name.push(suffix);
    database.with_file_name(name)
}

/// A restore takes the write-ahead log away with the database it belongs to.
///
/// A server that was killed leaves `waveflow.db-wal` beside the database, and
/// SQLite replays whatever log it finds beside a file it opens: nothing in a
/// log names the database it was written for. Left where it was, the log of
/// the database being replaced is replayed over the one restored — pages of
/// one catalogue written into another. And the database moved aside without
/// it is not the previous database either, but that one less its last writes.
#[tokio::test]
async fn a_restore_moves_the_write_ahead_log_aside_with_its_database() {
    let (_temp, config, state) = test_app().await;
    marker_account(&state, "before-the-backup").await;
    let bundle = config.data_dir.with_file_name("backup-bundle");
    std::fs::create_dir_all(&bundle).unwrap();
    state
        .db
        .backup_to(&bundle.join("waveflow.db"))
        .await
        .unwrap();
    std::fs::copy(&config.instance_key_path, bundle.join("instance.key")).unwrap();

    // What a killed server leaves: the log as it stood with a write in it, and
    // a database file that write never reached.
    marker_account(&state, "after-the-backup").await;
    let log = beside(&config.database_path, "-wal");
    let killed = std::fs::read(&log).unwrap();
    assert!(
        killed.len() > 32,
        "the write is not in the log, so this test has nothing to leave behind"
    );
    let index = beside(&config.database_path, "-shm");
    let index_as_killed = std::fs::read(&index).unwrap();
    let database_as_killed = std::fs::read(&config.database_path).unwrap();
    state.db.pool().close().await;
    drop(state);
    std::fs::write(&config.database_path, &database_as_killed).unwrap();
    std::fs::write(&log, &killed).unwrap();
    std::fs::write(&index, &index_as_killed).unwrap();

    // A log longer than its header proves nothing by itself: a checkpoint
    // folds it into the file and leaves it its length. The file alone must
    // not have the write, or setting the log aside would not be what keeps it.
    use sqlx::{ConnectOptions, Connection};
    let alone = config.data_dir.with_file_name("the-file-alone.db");
    std::fs::write(&alone, &database_as_killed).unwrap();
    let mut connection = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&alone)
        .connect()
        .await
        .unwrap();
    let names: Vec<String> = sqlx::query_scalar("SELECT username FROM account")
        .fetch_all(&mut connection)
        .await
        // A file no checkpoint has reached has no such table yet, which is
        // the same answer.
        .unwrap_or_default();
    connection.close().await.unwrap();
    assert!(
        !names.iter().any(|name| name == "after-the-backup"),
        "the write reached the file, so this test has nothing to leave in the log"
    );

    waveflow_server::cli::restore(
        &config,
        waveflow_server::cli::RestoreArgs {
            input: bundle.clone(),
        },
    )
    .await
    .unwrap();

    assert!(
        !log.exists(),
        "the log of the database that was replaced is still beside the restored one"
    );
    let staging: Vec<_> = std::fs::read_dir(&config.data_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with(".restore-"))
        .collect();
    assert!(staging.is_empty(), "the restore left {staging:?} behind");
    let recovery = std::fs::read_dir(&config.data_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("pre-restore-")
        })
        .expect("a restore keeps what it replaced");
    assert_eq!(
        std::fs::read(recovery.join("waveflow.db-wal")).unwrap(),
        killed,
        "the previous database was set aside without its last writes"
    );
    assert!(
        !index.exists() && recovery.join("waveflow.db-shm").exists(),
        "the log's index stayed behind without its log"
    );

    let restored = waveflow_server::initialize(&config).await.unwrap();
    assert!(restored.db.integrity_check().await.unwrap());
    let names: Vec<String> = sqlx::query_scalar("SELECT username FROM account ORDER BY username")
        .fetch_all(restored.db.pool())
        .await
        .unwrap();
    assert_eq!(
        names,
        ["before-the-backup"],
        "the restored database is not the one in the bundle"
    );
    restored.db.pool().close().await;
    drop(restored);

    // And what was set aside is a way back: the pair, with the write the
    // server was killed before it could fold in.
    waveflow_server::cli::restore(
        &config,
        waveflow_server::cli::RestoreArgs { input: recovery },
    )
    .await
    .unwrap();
    let previous = waveflow_server::initialize(&config).await.unwrap();
    let names: Vec<String> = sqlx::query_scalar("SELECT username FROM account ORDER BY username")
        .fetch_all(previous.db.pool())
        .await
        .unwrap();
    assert_eq!(names, ["after-the-backup", "before-the-backup"]);
}

/// A restored database is no more readable than the bundle it came from.
///
/// SQLite writes the restored file, and a file it creates takes its mode from
/// the umask: a bundle kept to its owner would otherwise come back readable
/// by every account on the host, with every password hash in it.
#[cfg(unix)]
#[tokio::test]
async fn a_restore_keeps_the_mode_of_the_database_it_was_given() {
    use std::os::unix::fs::PermissionsExt;
    let (_temp, config, state) = test_app().await;
    let bundle = config.data_dir.with_file_name("backup-bundle");
    std::fs::create_dir_all(&bundle).unwrap();
    state
        .db
        .backup_to(&bundle.join("waveflow.db"))
        .await
        .unwrap();
    std::fs::copy(&config.instance_key_path, bundle.join("instance.key")).unwrap();
    state.db.pool().close().await;
    drop(state);

    // The last is a bundle made read-only to protect it: the database comes
    // back with its group's right as given, and its owner able to write it.
    for (mode, restored) in [(0o600, 0o600), (0o640, 0o640), (0o440, 0o640)] {
        std::fs::set_permissions(
            bundle.join("waveflow.db"),
            std::fs::Permissions::from_mode(mode),
        )
        .unwrap();
        waveflow_server::cli::restore(
            &config,
            waveflow_server::cli::RestoreArgs {
                input: bundle.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(
            std::fs::metadata(&config.database_path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            restored,
            "the restored database does not have its bundle's mode"
        );
    }
}

/// A copy that fails leaves no file behind, and never writes over one.
///
/// The destination is created before SQLite is asked for anything, so that it
/// is never readable by another account while it fills. Created first, it has
/// to be taken away when the copy does not happen — and only then: a file
/// that was already there is someone else's, refused and left as it was.
#[tokio::test]
async fn a_copy_that_fails_leaves_nothing_and_writes_over_nothing() {
    use waveflow_server::storage::database::Database;
    let temp = tempfile::TempDir::new().unwrap();
    let source = temp.path().join("not-a-database.db");
    std::fs::write(&source, vec![b'x'; 8192]).unwrap();
    let destination = temp.path().join("copy.db");

    assert!(Database::copy_file(&source, &destination).await.is_err());
    assert!(
        !destination.exists(),
        "a copy that failed left its file behind"
    );

    std::fs::write(&destination, b"someone else's").unwrap();
    assert!(Database::copy_file(&source, &destination).await.is_err());
    assert_eq!(
        std::fs::read(&destination).unwrap(),
        b"someone else's",
        "a file that was already there was written over or removed"
    );
}

/// Directories and files a test made beside the manifest, taken away when it
/// ends however it ends.
#[cfg(unix)]
struct Removed(Vec<std::path::PathBuf>);

#[cfg(unix)]
impl Drop for Removed {
    fn drop(&mut self) {
        for directory in &self.0 {
            let _ = std::fs::remove_dir_all(directory);
            let _ = std::fs::remove_file(directory);
        }
    }
}

/// A directory whose relative name opens with `file:`, and the one SQLite
/// would use in its place if it read that name as a URI. Both exist, so a
/// write that goes astray succeeds and is seen, instead of failing for a
/// directory that is not there.
#[cfg(unix)]
fn uri_named_directory(label: &str) -> (std::path::PathBuf, std::path::PathBuf, Removed) {
    let name = format!("{label}-{}", uuid::Uuid::new_v4());
    let literal = std::path::PathBuf::from(format!("file:{name}"));
    let redirected = std::path::PathBuf::from(&name);
    let removed = Removed(vec![literal.clone(), redirected.clone()]);
    std::fs::create_dir(&literal).unwrap();
    std::fs::create_dir(&redirected).unwrap();
    (literal, redirected, removed)
}

/// A copy lands in the file it was asked for, whatever that file is called.
///
/// SQLite reads a filename that opens with `file:` as a URI, and the file
/// system reads it as a name. A data directory given as `file:data` named two
/// files that way: the copy went to `data/` and the file created for it, the
/// one a restore then checks and installs, stayed empty in `file:data/` — an
/// empty database passes the integrity check.
#[cfg(unix)]
#[tokio::test]
async fn a_copy_lands_in_a_directory_whose_name_reads_as_a_uri() {
    use waveflow_server::storage::database::Database;
    let (_temp, config, _state) = test_app().await;
    // Relative, since that is the only path that can open with `file:`, and
    // so beside the manifest, where a test runs. The second directory is
    // where SQLite would write if it took the first for a URI.
    let (literal, redirected, _removed) = uri_named_directory("copy-test");

    Database::copy_file(&config.database_path, &literal.join("copy.db"))
        .await
        .unwrap();

    assert!(
        std::fs::metadata(literal.join("copy.db")).unwrap().len() > 0,
        "the file the copy was asked for is empty"
    );
    assert!(
        !redirected.join("copy.db").exists(),
        "the copy went to the file its name reads as, as a URI"
    );
}

/// The same reading, everywhere else a path reaches SQLite (#552). A bundle
/// written into `file:out` had its database in `out/` and its key in
/// `file:out/`, both checks read the database back through the same reading
/// and passed, and the command named a bundle with no database in it.
#[cfg(unix)]
#[tokio::test]
async fn a_bundle_in_a_directory_whose_name_reads_as_a_uri_holds_its_database() {
    use waveflow_server::storage::database::Database;
    let (_temp, config, state) = test_app().await;
    marker_account(&state, "kept-by-the-bundle").await;
    let (literal, redirected, _removed) = uri_named_directory("bundle-test");

    state
        .db
        .backup_to(&literal.join("waveflow.db"))
        .await
        .unwrap();
    std::fs::copy(&config.instance_key_path, literal.join("instance.key")).unwrap();
    state.db.pool().close().await;
    drop(state);

    assert!(
        literal.join("waveflow.db").exists(),
        "the bundle has no database"
    );
    assert!(
        !redirected.join("waveflow.db").exists(),
        "the database went to the directory the bundle's name reads as, as a URI"
    );
    // The two reads a backup and a restore check a bundle with: of the file
    // the bundle holds, where the other directory holds none to answer for it.
    assert!(Database::check_file(&literal.join("waveflow.db"))
        .await
        .unwrap());
    let key = std::fs::read(literal.join("instance.key")).unwrap();
    assert!(Database::check_file_instance_key(
        &literal.join("waveflow.db"),
        &security::bytes_hash(&key)
    )
    .await
    .unwrap());

    waveflow_server::cli::restore(
        &config,
        waveflow_server::cli::RestoreArgs {
            input: literal.clone(),
        },
    )
    .await
    .unwrap();
    let restored = Database::open(&config).await.unwrap();
    let kept: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE username = 'kept-by-the-bundle'")
            .fetch_one(restored.pool())
            .await
            .unwrap();
    assert_eq!(kept, 1, "the restore did not read the bundle's database");
}

/// And the data directory itself: the database of `WAVEFLOW_DATA_DIR=file:x`
/// was opened in `x/`, away from the key and from everything else the server
/// keeps under the name it was given.
#[cfg(unix)]
#[tokio::test]
async fn a_data_directory_whose_name_reads_as_a_uri_holds_its_database() {
    use waveflow_server::storage::database::Database;
    let (literal, redirected, _removed) = uri_named_directory("data-test");
    let config = waveflow_server::Config::for_data_dir(literal.clone());

    let database = Database::open(&config).await.unwrap();
    database.migrate().await.unwrap();
    database.pool().close().await;

    assert!(
        literal.join("waveflow.db").exists(),
        "the data directory has no database"
    );
    assert!(
        !redirected.join("waveflow.db").exists(),
        "the database went to the directory the name reads as, as a URI"
    );
}

/// The installation that fix finds on its way in: one that ran on such a
/// name before it has its database in the directory the name reads as. A
/// boot that made an empty one beside the key would bind it to that key and
/// serve it, with every account and the catalogue left on disk, unread.
#[cfg(unix)]
#[tokio::test]
async fn a_database_left_where_the_name_read_as_a_uri_refuses_the_boot() {
    use waveflow_server::storage::database::Database;
    let (literal, redirected, _removed) = uri_named_directory("left-test");
    let former = Database::open(&waveflow_server::Config::for_data_dir(redirected.clone()))
        .await
        .unwrap();
    former.migrate().await.unwrap();
    former.pool().close().await;

    let refused = Database::open(&waveflow_server::Config::for_data_dir(literal.clone())).await;

    let reason = refused.err().expect("the boot went on").to_string();
    assert!(
        reason.contains(&redirected.join("waveflow.db").display().to_string()),
        "the refusal does not say where the database is: {reason}"
    );
    assert!(
        !literal.join("waveflow.db").exists(),
        "an empty database was made beside the key"
    );

    // A restore is refused on the same ground, before it reads its bundle:
    // it would set aside a key with no database and call that recoverable.
    let restore = waveflow_server::cli::restore(
        &waveflow_server::Config::for_data_dir(literal.clone()),
        waveflow_server::cli::RestoreArgs {
            input: literal.join("no-such-bundle"),
        },
    )
    .await;
    let reason = restore.err().expect("the restore went on").to_string();
    assert!(
        reason.contains(&redirected.join("waveflow.db").display().to_string()),
        "the restore was refused for another reason: {reason}"
    );

    // Moved as the refusal says, the database opens, and the place it left
    // has no more say: unreadable, it stops nothing.
    use std::os::unix::fs::PermissionsExt;
    std::fs::rename(redirected.join("waveflow.db"), literal.join("waveflow.db")).unwrap();
    std::fs::set_permissions(&redirected, std::fs::Permissions::from_mode(0o000)).unwrap();
    let moved = Database::open(&waveflow_server::Config::for_data_dir(literal.clone())).await;
    std::fs::set_permissions(&redirected, std::fs::Permissions::from_mode(0o755)).unwrap();
    moved
        .expect("the place the database left stopped the boot")
        .pool()
        .close()
        .await;
}

/// The recovery the refusal describes, where the two names differ most. A
/// query ends the name SQLite read, so the database of `file:<name>?x` was
/// the *file* `<name>`, not a `waveflow.db` in a directory: moved "into the
/// data directory" under the name it had, it would be found by nobody and
/// the next boot would make an empty one. So the refusal names the file to
/// move it to, and following it to the letter brings the accounts back.
#[cfg(unix)]
#[tokio::test]
async fn the_refusal_names_the_file_a_database_left_behind_moves_to() {
    use waveflow_server::storage::database::Database;
    let (_temp, made, state) = test_app().await;
    marker_account(&state, "left-behind").await;
    state.db.pool().close().await;
    drop(state);
    let name = format!("query-test-{}", uuid::Uuid::new_v4());
    let former = std::path::PathBuf::from(&name);
    let literal = std::path::PathBuf::from(format!("file:{name}?x"));
    let _removed = Removed(vec![literal.clone(), former.clone()]);
    std::fs::copy(&made.database_path, &former).unwrap();
    let config = waveflow_server::Config::for_data_dir(literal.clone());

    let reason = Database::open(&config)
        .await
        .err()
        .expect("the boot went on")
        .to_string();

    let destination = literal.join("waveflow.db").display().to_string();
    assert!(
        reason.contains(&format!("{former:?}")),
        "the refusal does not name the file found: {reason}"
    );
    assert!(
        reason.contains(&format!("move the file to {destination}")),
        "the refusal does not name the file to move it to: {reason}"
    );
    assert!(
        reason.contains("-wal") && reason.contains("-shm"),
        "the refusal leaves the log behind: {reason}"
    );

    std::fs::create_dir(&literal).unwrap();
    std::fs::rename(&former, &destination).unwrap();
    let recovered = Database::open(&config).await.unwrap();
    let kept: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM account WHERE username = 'left-behind'")
            .fetch_one(recovered.pool())
            .await
            .unwrap();
    recovered.pool().close().await;
    assert_eq!(kept, 1, "the database moved as told is not the one opened");
}
