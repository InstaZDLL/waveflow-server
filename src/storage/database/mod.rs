//! SQLite v2 connection, migrations and tenant-safe foundation repositories.

use std::{path::Path, str::FromStr, sync::Arc};

use sha2::{Digest, Sha384};
use sqlx::{
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Connection, SqliteConnection, SqlitePool,
};
use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

use crate::config::Config;

mod accounts;
mod api_tokens;
mod keys;
mod libraries;
mod metadata;
mod session_id_tokens;
mod session_origin;
mod sessions;
mod subsonic_credentials;
mod sync_operations;
pub mod worker_jobs;
mod workers;

pub use accounts::{AccountRecord, AccountRole};
pub(crate) use api_tokens::revoke_lineage_of_account;
pub use api_tokens::{ApiTokenRecord, NewApiToken};
pub use keys::{KeyMaterial, Rekey};
pub use libraries::{LibraryRole, LibraryVisibility};
pub use session_id_tokens::{EndedSession, SignOut};
pub use session_origin::{CredentialKind, SessionOrigin};
pub use sessions::{
    AccessRecord, AuthorizationRecord, LiveCredential, NewAuthorization, NewSession,
    ProviderOnlyEnforced, SessionRecord, SessionTimes,
};
pub use subsonic_credentials::SubsonicCredentialStatus;
pub(crate) use sync_operations::SyncOperationReservation;
pub use workers::{
    worker_name_key, NewWorker, WorkerActor, WorkerChange, WorkerGreeting, WorkerIdentity,
    WorkerRecord, WorkerRefusal, WorkerWrite,
};

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations-v2");

/// What this binary's migrations find in a database.
///
/// Asked before anything is applied, because the key commands promise a
/// reading that changes nothing and applying a migration is a change. It is
/// also what lets [`Database::key_material`] count without guarding each
/// table: `Current` means every migration this binary carries has run, so
/// every table it creates is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaState {
    /// No migration has run. The file is not a WaveFlow database yet.
    Empty,
    /// Every migration this binary carries has run.
    Current,
    /// This binary carries migrations the database has not run.
    Behind(usize),
}

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
    writer: Arc<Mutex<()>>,
    /// The rules this instance derives catalogue identifiers under.
    ///
    /// They live on the writer rather than on the scanner because identity is
    /// the writer's business: the test suite applies catalogue rows directly,
    /// and putting the specs anywhere else would have those tests exercise a
    /// different identity path than production.
    pid: crate::library::pid::PidSpecs,
}

/// `path` as SQLite reads it for the file the file system means by it.
///
/// sqlx opens every connection with `SQLITE_OPEN_URI`, and SQLite reads a
/// name that opens with the five bytes `file:` as a URI: `file:other/x.db` is
/// `other/x.db` to it, and a file in the directory `file:other` to everything
/// else. Only a relative path can open that way, so such a path is given
/// another head, which names the same file and is a URI to nobody. Every
/// other path is handed over as it came.
pub(crate) fn plain_name(path: &Path) -> std::borrow::Cow<'_, Path> {
    if path.is_relative() && path.as_os_str().as_encoded_bytes().starts_with(b"file:") {
        std::borrow::Cow::Owned(Path::new(".").join(path))
    } else {
        std::borrow::Cow::Borrowed(path)
    }
}

/// The file SQLite opened for `path` while it read it as a URI, if it did.
///
/// As SQLite reads one: the name less its scheme, up to a query or a
/// fragment, with each `%HH` escape decoded, and past an authority when it is
/// empty or `localhost`, the two SQLite accepts. With any other it opened
/// nothing, so there is no former place.
fn read_as_a_uri(path: &Path) -> Option<std::path::PathBuf> {
    if !path.is_relative() {
        return None;
    }
    let rest = path.to_str()?.strip_prefix("file:")?;
    let rest = match rest.strip_prefix("//") {
        Some(after) => {
            let (authority, path) = after.split_at(after.find('/')?);
            if !authority.is_empty() && authority != "localhost" {
                return None;
            }
            path
        }
        None => rest,
    };
    let rest = rest.split(['?', '#']).next()?.as_bytes();
    let mut name = Vec::with_capacity(rest.len());
    let mut at = 0;
    while at < rest.len() {
        let escaped = (rest[at] == b'%')
            .then(|| rest.get(at + 1..at + 3))
            .flatten()
            // Two digits and nothing else: `from_str_radix` takes a sign.
            .filter(|digits| digits.iter().all(u8::is_ascii_hexdigit))
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        match escaped {
            // What follows an escaped zero is dropped with it.
            Some(0) => break,
            Some(byte) => {
                name.push(byte);
                at += 3;
            }
            None => {
                name.push(rest[at]);
                at += 1;
            }
        }
    }
    if name.is_empty() {
        return None;
    }
    // An escape can spell a byte no UTF-8 name holds, and SQLite opened the
    // file so named where a name is bytes.
    #[cfg(unix)]
    let name = <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(name);
    #[cfg(not(unix))]
    let name = String::from_utf8(name).ok()?;
    Some(std::path::PathBuf::from(name))
}

impl Database {
    pub async fn open(config: &Config) -> anyhow::Result<Self> {
        Self::refuse_a_database_left_behind(config).await?;
        tokio::fs::create_dir_all(&config.data_dir).await?;
        let options = SqliteConnectOptions::new()
            .filename(plain_name(&config.database_path))
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(config.sqlite_busy_timeout)
            // Numbers in names by value, for listings paged in SQL; see
            // `natural_order` for why no schema object may name it.
            .collation(
                crate::storage::natural_order::COLLATION,
                crate::storage::natural_order::compare,
            );

        let pool = SqlitePoolOptions::new()
            .max_connections(config.db_max_connections)
            .acquire_timeout(config.db_acquire_timeout)
            .connect_with(options)
            .await
            .map_err(|error| anyhow::anyhow!("sqlite connect failed: {error}"))?;

        Ok(Self {
            pool,
            writer: Arc::new(Mutex::new(())),
            pid: config.pid.clone(),
        })
    }

    /// Stops before a database is made, or installed, at a path whose former
    /// reading left one elsewhere.
    ///
    /// An installation that ran on a relative name opening with `file:`
    /// before #552 has its database where SQLite read the name. A boot would
    /// make an empty one beside its key, bind it to that key and serve it in
    /// its place; a restore would install another and set aside a key with no
    /// database, under a message that says the previous files can be had
    /// back. Neither says anything, so both ask here first.
    pub async fn refuse_a_database_left_behind(config: &Config) -> anyhow::Result<()> {
        if let Some(former) = read_as_a_uri(&config.database_path) {
            // Asked so that an error is one: a directory that cannot be read
            // is not a directory with no database in it. And asked of the
            // former place only while this one is empty: once the database
            // is here, nothing there has a say in whether it opens.
            let here = tokio::fs::try_exists(&config.database_path).await?;
            let there = !here
                && match tokio::fs::metadata(&former).await {
                    Ok(found) => found.is_file(),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                        ) =>
                    {
                        false
                    }
                    Err(error) => anyhow::bail!(
                        "cannot tell whether a database was left at {former:?}: {error}"
                    ),
                };
            if there {
                anyhow::bail!(
                    "there is a database at {former:?}, where earlier versions opened the one of this data directory, and none at {}; stop here. If that file belongs to this installation, create {} if it is missing, move the file to {}, and the -wal and -shm files beside it to that name with their suffix, then start again. Otherwise leave it in place and set another WAVEFLOW_DATA_DIR",
                    config.database_path.display(),
                    config.data_dir.display(),
                    config.database_path.display()
                );
            }
        }
        Ok(())
    }

    pub async fn migrate(&self) -> anyhow::Result<()> {
        let _writer = self.writer_guard().await;
        // The connection is detached rather than returned to the pool: the
        // migration turns foreign-key enforcement off on whatever connection
        // it runs on, and a connection left unenforced is one every later
        // query would inherit.
        let mut connection = self.pool.acquire().await?.detach();
        let outcome = Self::migrate_on(&mut connection).await;
        connection.close().await.ok();
        outcome
    }

    /// Every pending migration, on a connection nobody else is using.
    ///
    /// Two callers, and the exclusivity is what they have in common rather
    /// than how they get it: [`Self::migrate`] detaches a connection behind
    /// the writer gate, while the offline key commands hold the database file
    /// itself (see [`Self::open_alone`]). An upgrade that two writers shared
    /// would be a different thing entirely, which is why neither path runs
    /// this on a pool.
    ///
    /// The caller owns the connection afterwards, foreign keys and all — see
    /// below.
    pub(crate) async fn migrate_on(connection: &mut SqliteConnection) -> anyhow::Result<()> {
        let normalized = Self::normalize_legacy_crlf_migration_checksums(connection)
            .await
            .map_err(|error| {
                anyhow::anyhow!("legacy migration checksum normalization failed: {error}")
            })?;
        if normalized > 0 {
            tracing::warn!(
                normalized,
                "normalized legacy Windows CRLF migration checksums"
            );
        }

        // Migrations run with enforcement off, which is the procedure SQLite
        // documents for a table rebuild and the only one open to us here.
        //
        // A rebuild drops the old parent, and SQLite runs an implicit
        // `DELETE FROM` before dropping a table. Two children of `album` and
        // `artist` carry `ON DELETE RESTRICT`, so that delete is a constraint
        // violation on any database holding a single track. Deferring does not
        // save it: `defer_foreign_keys` moves the check to the commit, but the
        // counter the drop raised is never cleared, so the commit fails while
        // `PRAGMA foreign_key_check` reports nothing wrong — and an empty
        // database migrates cleanly, which is why a suite that only ever
        // migrates fresh databases cannot see this at all.
        //
        // A migration file cannot turn enforcement off for itself: `PRAGMA
        // foreign_keys` is a no-op inside a transaction and every migration
        // runs in one. So the runner does it, and answers for it below — and
        // leaves it off, so a caller that keeps the connection has to put it
        // back before writing anything a foreign key should govern.
        Self::run_migrations_unenforced(connection).await
    }

    /// Runs every pending migration on a connection with foreign keys off,
    /// then answers for what enforcement would have caught.
    ///
    /// The check is `PRAGMA foreign_key_check` over the whole database rather
    /// than per migration: a rebuild that dropped a parent row instead of
    /// carrying it shows up here as an orphan, and refusing to start is the
    /// only safe answer — the alternative is serving a catalogue whose
    /// relations silently lost rows.
    async fn run_migrations_unenforced(connection: &mut SqliteConnection) -> anyhow::Result<()> {
        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&mut *connection)
            .await
            .map_err(|error| anyhow::anyhow!("could not suspend foreign keys: {error}"))?;
        MIGRATOR
            .run(&mut *connection)
            .await
            .map_err(|error| anyhow::anyhow!("v2 migration failed: {error}"))?;
        let violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&mut *connection)
            .await
            .map_err(|error| anyhow::anyhow!("foreign key check failed: {error}"))?;
        if !violations.is_empty() {
            anyhow::bail!(
                "v2 migration left {} broken foreign key reference(s); \
                 the database has not been changed further and needs restoring from backup",
                violations.len()
            );
        }
        Ok(())
    }

    /// Early Windows builds embedded migrations after Git had converted their
    /// LF line endings to CRLF. SQLx hashes the exact bytes, so databases made
    /// by those builds are rejected after `.gitattributes` made the checkout
    /// byte-stable even though the SQL itself is unchanged.
    ///
    /// Only the checksum of the current migration with every LF converted to
    /// CRLF is accepted. Any other mismatch is left untouched for SQLx to
    /// reject normally.
    async fn normalize_legacy_crlf_migration_checksums(
        connection: &mut SqliteConnection,
    ) -> Result<u64, sqlx::Error> {
        let mut tx = connection.begin().await?;
        let migrations_table_exists: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master \
             WHERE type = 'table' AND name = '_sqlx_migrations')",
        )
        .fetch_one(&mut *tx)
        .await?;
        if migrations_table_exists == 0 {
            tx.commit().await?;
            return Ok(0);
        }

        let mut normalized = 0;
        for migration in MIGRATOR.iter() {
            let sql = migration.sql.as_str();
            if sql.contains('\r') || !sql.contains('\n') {
                continue;
            }
            let legacy_checksum = Sha384::digest(sql.replace('\n', "\r\n").as_bytes());
            let result = sqlx::query(
                "UPDATE _sqlx_migrations SET checksum = ? \
                 WHERE version = ? AND success = TRUE AND checksum = ?",
            )
            .bind(migration.checksum.as_ref())
            .bind(migration.version)
            .bind(&legacy_checksum[..])
            .execute(&mut *tx)
            .await?;
            normalized += result.rows_affected();
        }
        tx.commit().await?;
        Ok(normalized)
    }

    pub async fn ping(&self) -> Result<(), sqlx::Error> {
        sqlx::query_scalar::<_, i64>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .map(|_| ())
    }

    pub async fn integrity_check(&self) -> Result<bool, sqlx::Error> {
        let result: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&self.pool)
            .await?;
        Ok(result == "ok")
    }

    pub async fn backup_to(&self, destination: &Path) -> anyhow::Result<()> {
        if destination.exists() {
            anyhow::bail!("backup database already exists: {}", destination.display());
        }
        if let Some(parent) = destination.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let destination = plain_name(destination);
        let destination = destination
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("backup path is not valid UTF-8"))?;
        let _writer = self.writer_guard().await;
        sqlx::query("VACUUM INTO ?")
            .bind(destination)
            .execute(&self.pool)
            .await
            .map_err(|error| anyhow::anyhow!("SQLite backup failed: {error}"))?;
        Ok(())
    }

    pub async fn check_file(path: &Path) -> anyhow::Result<bool> {
        let options = SqliteConnectOptions::new()
            .filename(plain_name(path))
            .read_only(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        let result: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await?;
        pool.close().await;
        Ok(result == "ok")
    }

    /// Writes the database at `source` into `destination` as one file.
    ///
    /// Not a copy of the file: a database a server was killed on has its last
    /// writes in the `-wal` beside it, and the file alone is that database
    /// less those writes. `VACUUM INTO` reads through the log, as every
    /// reader does, and what it writes needs none. The source is opened read
    /// only: its database and its log are left as they were, and SQLite may
    /// leave a `-shm` index beside them.
    ///
    /// `destination` must not exist. It is created here, empty and on Unix
    /// for its owner alone, before SQLite writes a byte into it, and takes
    /// the source's mode once it is whole, with its owner's right to read
    /// and write it whatever the source said: a database the server cannot
    /// write is no restore. A copy that returns an error takes its file away
    /// first; one that is interrupted leaves it, still its owner's alone.
    pub async fn copy_file(source: &Path, destination: &Path) -> anyhow::Result<()> {
        // One name for the file created here and the one SQLite writes. Its
        // connections take URI filenames, and a relative path that opens
        // with `file:` is one to SQLite and a plain name to the file system:
        // the copy would go to one file and the mode, and the restore after
        // it, to another left empty. Only those five bytes at its head make a
        // URI of a filename, so a relative path is given another head. Not
        // made absolute: that would bring the working directory into a path
        // that has to be UTF-8, which the data directory alone had to be.
        let anchored;
        let destination = if destination.is_relative() {
            anchored = Path::new(".").join(destination);
            anchored.as_path()
        } else {
            destination
        };
        let target = destination
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("the data directory's path is not valid UTF-8"))?;
        Self::create_for_owner(destination).await.map_err(|error| {
            anyhow::anyhow!(
                "creating {} for the copy failed: {error}",
                destination.display()
            )
        })?;
        let copied = Self::copy_into(source, destination, target).await;
        if copied.is_err() {
            // Ours, since `create_new` made it: a file that was already
            // there never reaches this line.
            let _ = tokio::fs::remove_file(destination).await;
        }
        copied
    }

    /// Creates `path`, empty, refusing one that is already there.
    ///
    /// SQLite would create the file under the umask, and a database kept from
    /// other accounts would be theirs to open for as long as the copy lasts:
    /// a handle opened then keeps reading after the mode is put right.
    /// `VACUUM INTO` accepts a file that is there and empty, and the journal
    /// SQLite keeps beside it takes that file's mode.
    async fn create_for_owner(path: &Path) -> std::io::Result<()> {
        let mut create = tokio::fs::OpenOptions::new();
        create.write(true).create_new(true);
        #[cfg(unix)]
        create.mode(0o600);
        create.open(path).await.map(drop)
    }

    async fn copy_into(source: &Path, destination: &Path, target: &str) -> anyhow::Result<()> {
        let options = SqliteConnectOptions::new()
            .filename(plain_name(source))
            .read_only(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        let copied = sqlx::query("VACUUM INTO ?")
            .bind(target)
            .execute(&pool)
            .await;
        pool.close().await;
        copied.map_err(|error| anyhow::anyhow!("copying the SQLite database failed: {error}"))?;
        // A copy of the file would have carried the source's mode, and the
        // restored database keeps it, less what would keep its owner out: a
        // bundle made read-only to protect it must not restore a database
        // the server cannot write. Unix only, for the same reason: what
        // Windows would carry over is the read-only attribute.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = tokio::fs::metadata(source).await?.permissions().mode();
            tokio::fs::set_permissions(
                destination,
                std::fs::Permissions::from_mode(mode & 0o777 | 0o600),
            )
            .await?;
        }
        #[cfg(not(unix))]
        let _ = destination;
        Ok(())
    }

    /// Opens the database for an offline operation, refusing to share it.
    ///
    /// `locking_mode=EXCLUSIVE` followed at once by `BEGIN EXCLUSIVE` is the
    /// only question SQLite answers honestly here: a running server keeps
    /// connections open against this file, and the lock cannot be taken while
    /// one of them exists. It then stays taken until this connection closes,
    /// so the refusal is not a check with a gap after it — it is the same lock
    /// the work is then done under.
    ///
    /// That is strictly more than [`Self::writer_guard`] offers. The writer
    /// gate keeps two tasks of *one* process apart; an offline command has one
    /// task and a different hazard, which is the other process.
    ///
    /// The file must already exist. `create_if_missing` would turn "the
    /// database is not where you said" into an empty database bound to a fresh
    /// key, which is the one outcome worse than the error.
    pub async fn open_alone(
        path: &Path,
        busy_timeout: std::time::Duration,
    ) -> anyhow::Result<SqliteConnection> {
        if !path.exists() {
            anyhow::bail!("no SQLite database at {}", path.display());
        }
        let mut connection = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(plain_name(path))
                .create_if_missing(false)
                .foreign_keys(true)
                .journal_mode(SqliteJournalMode::Wal)
                .busy_timeout(busy_timeout),
        )
        .await
        .map_err(|error| anyhow::anyhow!("sqlite connect failed: {error}"))?;
        sqlx::query("PRAGMA locking_mode = EXCLUSIVE")
            .execute(&mut connection)
            .await
            .map_err(|error| anyhow::anyhow!("could not ask for an exclusive lock: {error}"))?;
        sqlx::query("BEGIN EXCLUSIVE")
            .execute(&mut connection)
            .await
            .map_err(|_| {
                anyhow::anyhow!(
                    "{} is open in another process; stop the server before running this",
                    path.display()
                )
            })?;
        sqlx::query("COMMIT")
            .execute(&mut connection)
            .await
            .map_err(|error| anyhow::anyhow!("could not take the database: {error}"))?;
        Ok(connection)
    }

    /// Where this database stands against the migrations this binary carries.
    pub async fn schema_state(connection: &mut SqliteConnection) -> anyhow::Result<SchemaState> {
        let has_table = sqlx::query_scalar::<_, i64>(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master \
             WHERE type = 'table' AND name = '_sqlx_migrations')",
        )
        .fetch_one(&mut *connection)
        .await?;
        if has_table == 0 {
            return Ok(SchemaState::Empty);
        }
        let applied = sqlx::query_scalar::<_, i64>(
            "SELECT version FROM _sqlx_migrations WHERE success = TRUE",
        )
        .fetch_all(&mut *connection)
        .await?;
        if applied.is_empty() {
            return Ok(SchemaState::Empty);
        }
        let pending = MIGRATOR
            .iter()
            .filter(|migration| !applied.contains(&migration.version))
            .count();
        Ok(if pending == 0 {
            SchemaState::Current
        } else {
            SchemaState::Behind(pending)
        })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// The identity rules the catalogue is written under.
    pub fn pid(&self) -> &crate::library::pid::PidSpecs {
        &self.pid
    }

    pub(crate) async fn writer_guard(&self) -> OwnedMutexGuard<()> {
        Arc::clone(&self.writer).lock_owned().await
    }

    /// How many handles hold the writer gate's `Arc`: every clone of this
    /// database, the guard held, and each caller of [`Self::writer_guard`]
    /// waiting for it, which clones the `Arc` before it awaits the lock. A
    /// test holding the gate reads a waiter arriving as this count rising.
    #[cfg(test)]
    pub(crate) fn writer_handles(&self) -> usize {
        Arc::strong_count(&self.writer)
    }

    /// A write transaction, opened `BEGIN IMMEDIATE` under the writer gate.
    ///
    /// The gate is not the whole of the lock. A transaction dropped on an
    /// error path does not roll back where it is dropped: sqlx queues the
    /// `ROLLBACK` to its connection's worker thread, the gate is given back at
    /// once, and the next writer — on another connection — can find SQLite's
    /// write lock still held for as long as that thread takes to run it.
    ///
    /// A deferred `BEGIN` cannot wait that out. Its first read opens a read
    /// transaction, and SQLite never calls the busy handler to upgrade one, so
    /// the first write fails at once with `SQLITE_BUSY` — a 503, whatever
    /// `busy_timeout` says. `BEGIN IMMEDIATE` takes the write lock before
    /// anything is read, where the busy handler does apply. A read-only
    /// transaction keeps a plain `begin()`: it needs no lock, and must not
    /// take one.
    pub(crate) async fn begin_write(
        &self,
        _writer_guard: &OwnedMutexGuard<()>,
    ) -> Result<sqlx::Transaction<'static, sqlx::Sqlite>, sqlx::Error> {
        self.pool.begin_with("BEGIN IMMEDIATE").await
    }
}

fn parse_uuid(value: String) -> Result<Uuid, sqlx::Error> {
    Uuid::parse_str(&value).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

fn parse_role(value: String) -> Result<AccountRole, sqlx::Error> {
    AccountRole::from_str(&value).map_err(|error| sqlx::Error::Decode(error.into_boxed_dyn_error()))
}

async fn insert_audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    actor_id: Option<Uuid>,
    kind: &str,
    subject_id: Option<Uuid>,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at) VALUES (?, ?, ?, ?)",
    )
    .bind(actor_id.map(|id| id.to_string()))
    .bind(kind)
    .bind(subject_id.map(|id| id.to_string()))
    .bind(now_ms)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
