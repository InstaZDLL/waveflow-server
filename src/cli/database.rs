//! `database backup` and `database restore`: the database and its key, as one
//! bundle.

use super::{BackupArgs, RestoreArgs};
use crate::{auth::security, storage::database::Database, AppState};
use std::path::{Path, PathBuf};

pub(super) async fn backup(state: &AppState, args: BackupArgs) -> anyhow::Result<()> {
    if args.output.exists() {
        anyhow::bail!("backup output already exists: {}", args.output.display());
    }
    tokio::fs::create_dir_all(&args.output).await?;
    let database = args.output.join("waveflow.db");
    state.db.backup_to(&database).await?;
    tokio::fs::copy(&state.instance_key_path, args.output.join("instance.key")).await?;
    if !Database::check_file(&database).await? {
        anyhow::bail!("created backup failed integrity check");
    }
    let backup_key = tokio::fs::read(args.output.join("instance.key")).await?;
    if !Database::check_file_instance_key(&database, &security::bytes_hash(&backup_key)).await? {
        anyhow::bail!("created backup database and instance.key do not match");
    }
    println!("Backup created at {}", args.output.display());
    Ok(())
}

pub async fn restore(config: &crate::Config, args: RestoreArgs) -> anyhow::Result<()> {
    // Before the bundle is even read: the pair this would set aside is not
    // the one the installation ran on, if its database is still elsewhere.
    Database::refuse_a_database_left_behind(config).await?;
    let source_db = args.input.join("waveflow.db");
    let source_key = args.input.join("instance.key");
    if !Database::check_file(&source_db).await? {
        anyhow::bail!("backup SQLite integrity check failed");
    }
    let source_key_bytes = tokio::fs::read(&source_key).await?;
    if source_key_bytes.len() != 32 {
        anyhow::bail!("backup instance.key must contain exactly 32 bytes");
    }
    if !Database::check_file_instance_key(&source_db, &security::bytes_hash(&source_key_bytes))
        .await?
    {
        anyhow::bail!("backup database and instance.key do not match");
    }
    tokio::fs::create_dir_all(&config.data_dir).await?;
    let suffix = uuid::Uuid::new_v4();
    let staged_db = config.data_dir.join(format!(".restore-{suffix}.db"));
    let staged_key = config.data_dir.join(format!(".restore-{suffix}.key"));
    // Through SQLite and not as a file: a bundle that is a database set aside
    // by an earlier restore may have its last writes in a log beside it.
    Database::copy_file(&source_db, &staged_db).await?;
    tokio::fs::copy(&source_key, &staged_key).await?;
    if !Database::check_file(&staged_db).await? {
        anyhow::bail!("staged SQLite restore failed integrity check");
    }
    let recovery = config.data_dir.join(format!(
        "pre-restore-{}",
        crate::auth::authentication::now_ms()
    ));
    tokio::fs::create_dir_all(&recovery).await?;
    if config.database_path.exists() {
        tokio::fs::rename(&config.database_path, recovery.join("waveflow.db")).await?;
    }
    // The log goes with the database it was written for, whether or not that
    // database was there to move. Nothing in a log names its database, and
    // SQLite replays the one it finds beside a file it opens: left here, the
    // previous database's last writes would land in the restored one.
    for suffix in ["-wal", "-shm"] {
        let left = sibling(&config.database_path, suffix);
        if left.exists() {
            tokio::fs::rename(&left, recovery.join(format!("waveflow.db{suffix}"))).await?;
        }
    }
    if config.instance_key_path.exists() {
        tokio::fs::rename(&config.instance_key_path, recovery.join("instance.key")).await?;
    }
    tokio::fs::rename(&staged_db, &config.database_path).await?;
    tokio::fs::rename(&staged_key, &config.instance_key_path).await?;
    println!(
        "Backup restored; previous files are recoverable from {}",
        recovery.display()
    );
    Ok(())
}

/// The file SQLite keeps beside `database` under `suffix`.
fn sibling(database: &Path, suffix: &str) -> PathBuf {
    let mut name = database.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    database.with_file_name(name)
}
