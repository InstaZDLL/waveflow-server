//! Reading and changing a library's settings, and deleting a library.

use super::purge::Removed;
use super::*;

/// A root as creating a library accepts one: an existing directory, not
/// itself a link, holding none of the server's own folders, stored canonical.
async fn validated_root(
    path: &str,
    own_dirs: &crate::library::own_dirs::OwnDirs,
) -> Result<PathBuf, ServiceError> {
    let path = PathBuf::from(path);
    let metadata = tokio::fs::symlink_metadata(&path)
        .await
        .map_err(|_| ServiceError::Invalid)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(ServiceError::Invalid);
    }
    let canonical = tokio::fs::canonicalize(&path)
        .await
        .map_err(|_| ServiceError::Invalid)?;
    if own_dirs.held_by(&canonical).is_some() {
        return Err(ServiceError::Invalid);
    }
    Ok(canonical)
}

impl DomainServices {
    /// The settings an administrator manages, the root included.
    pub async fn library_settings(
        &self,
        actor: LibraryActor,
        library_id: Uuid,
    ) -> Result<LibrarySettings, ServiceError> {
        if !actor.admin_credential {
            return Err(ServiceError::Forbidden);
        }
        self.require_admin(actor.id).await?;
        let settings = self
            .db
            .library_scan_settings(library_id)
            .await?
            .ok_or(ServiceError::NotFound)?;
        Ok(LibrarySettings {
            id: settings.library.id,
            name: settings.library.name,
            path: settings.library.root_path.to_string_lossy().into_owned(),
            follow_links: settings.follow_links,
            watch: settings.watch,
            accepts_uploads: settings.accepts_uploads,
            file_from_disk: settings.file_from_disk,
        })
    }

    /// Renames a library, moves its root, or changes whether its walk follows
    /// links (RFC-021 decision 5).
    ///
    /// A new name is the owner's or an administrator's to give; the path and
    /// the links setting are an administrator's. A new root, or a changed links
    /// setting, queues a scan; since tracks are matched by their path relative
    /// to the root, a root moved with its tree intact keeps every identifier.
    /// Either refuses while the library is being scanned.
    pub async fn update_library(
        &self,
        actor: LibraryActor,
        library_id: Uuid,
        update: LibraryUpdate,
    ) -> Result<LibraryUpdated, ServiceError> {
        if !update.is_the_owners() && !update.is_administrative() {
            return Err(ServiceError::Invalid);
        }
        let standing = {
            let mut connection = self.db.pool().acquire().await?;
            standing_on(&mut connection, actor, library_id).await?
        };
        let allowed = if update.is_administrative() {
            standing == Standing::Admin
        } else {
            matches!(standing, Standing::Admin | Standing::Owner)
        };
        if !allowed {
            return Err(ServiceError::Forbidden);
        }
        let name = match update.name.as_deref().map(str::trim) {
            Some(name) if name.is_empty() || name.chars().count() > 160 => {
                return Err(ServiceError::Invalid)
            }
            other => other.map(str::to_owned),
        };
        let root = match update.path.as_deref() {
            Some(path) => Some(validated_root(path, self.scanner.own_dirs()).await?),
            None => None,
        };
        // Only what changes how the library is walked has to wait for no scan;
        // a new name is a label.
        let _scan_lock = if update.changes_the_walk() {
            Some(
                self.scanner
                    .try_lock_library(library_id)
                    .ok_or(ServiceError::Conflict)?,
            )
        } else {
            None
        };
        let before = self
            .db
            .library_scan_settings(library_id)
            .await?
            .ok_or(ServiceError::NotFound)?;
        let moved = root
            .as_ref()
            .is_some_and(|root| *root != before.library.root_path);
        let relinked = update
            .follow_links
            .is_some_and(|follow| follow != before.follow_links);
        let rewatched = update.watch.is_some_and(|watch| watch != before.watch);
        // A library that takes files proves it can (RFC-036 decision 1):
        // opened, or moved while open, its root makes the managed folder and
        // holds a file, or the edit is refused. Before the writer, since it
        // is the disk that answers, and so on what `before` says; the
        // transaction below holds the edit to the folder that was tried.
        // Only as the server: the command line is another account.
        let opening = update.accepts_uploads == Some(true);
        let stays_open = before.accepts_uploads && update.accepts_uploads != Some(false);
        let tried = if actor.as_server && (opening || (moved && stays_open)) {
            let target = root.as_deref().unwrap_or(&before.library.root_path);
            if let Err(error) = uploads::prove_writable(target).await {
                tracing::warn!(%library_id, %error, "the library's folder cannot be written");
                return Err(ServiceError::LibraryNotWritable);
            }
            Some(target.to_path_buf())
        } else {
            None
        };
        let scan_id = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // What the library is now, under the writer: another request may
            // have moved it, or opened it, since `before` was read. If this
            // edit leaves it open on a folder it was not open on, that folder
            // must be the one tried above; otherwise the library changed
            // underneath, and the retry tries the right one.
            if actor.as_server {
                let stored: Option<(String, i64)> =
                    sqlx::query_as("SELECT root_path, accepts_uploads FROM library WHERE id = ?")
                        .bind(library_id.to_string())
                        .fetch_optional(&mut *tx)
                        .await?;
                if let Some((stored_root, stored_open)) = stored {
                    let stored_root = std::path::PathBuf::from(stored_root);
                    let was_open = stored_open != 0;
                    let ends_at = root.as_ref().unwrap_or(&stored_root);
                    let ends_open = update.accepts_uploads.unwrap_or(was_open);
                    let newly_there = ends_open && (!was_open || *ends_at != stored_root);
                    // An opening asked for in so many words is answered for
                    // the folder the library is on, even already open there:
                    // moved from the command line meanwhile, a success would
                    // read as a check of a folder that was never tried.
                    if (newly_there || opening) && tried.as_ref() != Some(ends_at) {
                        return Err(ServiceError::Conflict);
                    }
                }
            }
            // A worker's files wait under the root, named by the session that
            // received them (RFC-033): moved away from them, the session
            // would write and clear a folder that is not theirs.
            if moved {
                let delivering: Option<i64> = sqlx::query_scalar(
                    "SELECT 1 FROM worker_upload_session s \
                     JOIN worker_job j ON j.id = s.job_id WHERE j.library_id = ? LIMIT 1",
                )
                .bind(library_id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
                if delivering.is_some() {
                    return Err(ServiceError::Conflict);
                }
            }
            // Nor does a root move under a member's upload (RFC-036 decision
            // 8): a session's files are found from the root the library has
            // when they are looked for, so one opened under a root and
            // transferred, committed or swept after a move would write and
            // clear a folder its bytes never were in. One that has not
            // expired refuses the move, and so does one at work, its lock
            // tried and never waited for. Those that have expired go with
            // the move, their files left under the old root with everything
            // else that was there: a library is moved off a disk that died
            // as well as off one that works, and a session whose file can no
            // longer be removed must not hold the library on it. Their locks
            // are kept to the end of the hold.
            let mut left_behind = Vec::new();
            // Nor while one of its files is being unlinked: the server
            // knows what it is unlinking, and under which root.
            if moved && self.unlinking_in_library(library_id) {
                return Err(ServiceError::Conflict);
            }
            if moved {
                let now = now_ms();
                let sessions: Vec<(String, i64)> = sqlx::query_as(
                    "SELECT id, expires_at FROM upload_session WHERE library_id = ?",
                )
                .bind(library_id.to_string())
                .fetch_all(&mut *tx)
                .await?;
                for (session, expires_at) in sessions {
                    if expires_at > now {
                        return Err(ServiceError::Conflict);
                    }
                    let session = parse_uuid(session)?;
                    let held = self
                        .session_lock(session)
                        .try_lock_owned()
                        .map_err(|_| ServiceError::Conflict)?;
                    left_behind.push((session, held));
                }
                sqlx::query("DELETE FROM upload_session WHERE library_id = ? AND expires_at <= ?")
                    .bind(library_id.to_string())
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
            }
            // Read under the writer, for the audit below: `before` was read
            // ahead of it, and two edits crossing would otherwise leave the
            // log saying the opposite of what is stored.
            let filed: Option<bool> =
                sqlx::query_scalar::<_, i64>("SELECT file_from_disk FROM library WHERE id = ?")
                    .bind(library_id.to_string())
                    .fetch_optional(&mut *tx)
                    .await?
                    .map(|filed| filed != 0);
            let written = sqlx::query(
                "UPDATE library SET name = COALESCE(?, name), \
                   root_path = COALESCE(?, root_path), \
                   follow_links = COALESCE(?, follow_links), \
                   watch = COALESCE(?, watch), \
                   file_from_disk = COALESCE(?, file_from_disk), updated_at = ? \
                 WHERE id = ?",
            )
            .bind(name.as_deref())
            .bind(
                root.as_ref()
                    .map(|root| root.to_string_lossy().into_owned()),
            )
            .bind(update.follow_links.map(i64::from))
            .bind(update.watch.map(i64::from))
            .bind(update.file_from_disk.map(i64::from))
            .bind(now_ms())
            .bind(library_id.to_string())
            .execute(&mut *tx)
            .await;
            match written {
                Ok(result) if result.rows_affected() == 0 => return Err(ServiceError::NotFound),
                Ok(_) => {}
                // Another library already has that root.
                Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                    return Err(ServiceError::Conflict)
                }
                Err(error) => return Err(error.into()),
            }
            if let Some(name) = name.as_deref().filter(|name| *name != before.library.name) {
                audit(
                    &mut tx,
                    Some(actor.id),
                    "library.renamed",
                    library_id,
                    serde_json::json!({ "name": name }),
                )
                .await?;
            }
            if moved {
                audit(
                    &mut tx,
                    Some(actor.id),
                    "library.moved",
                    library_id,
                    serde_json::json!({}),
                )
                .await?;
            }
            if relinked {
                audit(
                    &mut tx,
                    Some(actor.id),
                    "library.follow_links_set",
                    library_id,
                    serde_json::json!({ "follow_links": update.follow_links }),
                )
                .await?;
            }
            if let Some(files) = update.file_from_disk.filter(|files| Some(*files) != filed) {
                audit(
                    &mut tx,
                    Some(actor.id),
                    "library.file_from_disk_set",
                    library_id,
                    serde_json::json!({ "file_from_disk": files }),
                )
                .await?;
            }
            if rewatched {
                audit(
                    &mut tx,
                    Some(actor.id),
                    "library.watch_set",
                    library_id,
                    serde_json::json!({ "watch": update.watch }),
                )
                .await?;
            }
            // The command line's own write, so the two doors cannot drift. It
            // reads the value again in this transaction, under the writer:
            // opening a library takes no scan lock, so `before` may be stale.
            if let Some(accepts) = update.accepts_uploads {
                Database::set_library_accepts_uploads_in(
                    &mut tx,
                    actor.id,
                    library_id,
                    accepts,
                    now_ms(),
                )
                .await?;
            }
            // The scan a new root or links setting owes is queued in the same
            // transaction: a change committed without its job would leave the
            // catalogue on the old walk until some other scan came along —
            // and with no interval set, none would.
            let scan_id = if moved || relinked {
                Some(
                    Database::insert_scan_job_in(
                        &mut tx,
                        library_id,
                        Some(actor.id),
                        if moved { "library_moved" } else { "manual" },
                    )
                    .await?,
                )
            } else {
                None
            };
            tx.commit().await?;
            for (session, held) in left_behind {
                drop(held);
                self.upload_locks.remove(&session);
            }
            scan_id
        };
        drop(_scan_lock);
        // A library that now takes files may make a queued job claimable: one
        // that ends in a delivery is handed over only where it would be taken.
        if update.accepts_uploads == Some(true) {
            self.wake_claims();
        }
        // The watcher reads which libraries to watch, and how, again.
        if moved || rewatched || relinked {
            self.scanner.libraries_changed();
        }
        let Some(scan_id) = scan_id else {
            return Ok(LibraryUpdated { scan_id: None });
        };
        // Started from what this call already knows, with nothing that can
        // fail between the commit and the start: the scan reads the library
        // again when it runs anyway. A process that stops right here leaves
        // the job queued, and the next boot runs it (`ScanManager::boot`).
        self.scanner.spawn(
            scan_id,
            crate::storage::catalog::LibraryRecord {
                id: library_id,
                name: name.unwrap_or(before.library.name),
                root_path: root.unwrap_or(before.library.root_path),
            },
        );
        Ok(LibraryUpdated {
            scan_id: Some(scan_id),
        })
    }

    /// Deletes a library from the catalogue, and nothing from the disk
    /// (RFC-021 decision 5). An administrator's, confirmed by the library's
    /// current name, and refused while the library is being scanned.
    ///
    /// Every track goes, with everything that cascades from it for every
    /// member — playlist entries, favourites, plays, corrections — and every
    /// album, artist and genre, with their favourites and search rows; then the
    /// library row, which takes the rest with it. Received files stay where
    /// they are; the staging files of transfers still open are removed after
    /// the commit.
    pub async fn delete_library(
        &self,
        actor: LibraryActor,
        library_id: Uuid,
        confirm: &str,
    ) -> Result<LibraryDeleted, ServiceError> {
        let standing = {
            let mut connection = self.db.pool().acquire().await?;
            standing_on(&mut connection, actor, library_id).await?
        };
        if standing != Standing::Admin {
            return Err(ServiceError::Forbidden);
        }
        let settings = self
            .db
            .library_scan_settings(library_id)
            .await?
            .ok_or(ServiceError::NotFound)?;
        if confirm != settings.library.name {
            return Err(ServiceError::Invalid);
        }
        let _scan_lock = self
            .scanner
            .try_lock_library(library_id)
            .ok_or(ServiceError::Conflict)?;
        let library = library_id.to_string();
        let deleted;
        let root: PathBuf;
        let staging: Vec<String>;
        let deliveries: Vec<(String, String)>;
        let canvases: Vec<String>;
        let receipts: Vec<(Uuid, MutationReceipt)>;
        {
            let _writer = self.db.writer_guard().await;
            // Not while one of its files is being unlinked: its records go
            // with it, and with them what keeps the scan of a library
            // rooted inside it off a file whose unlink is still to land.
            if self.unlinking_in_library(library_id) {
                return Err(ServiceError::Conflict);
            }
            let mut tx = self.db.begin_write(&_writer).await?;
            // Read again under the scan lock and the gate: the root read above
            // may have moved since, and the files below live under this one.
            root = PathBuf::from(
                sqlx::query_scalar::<_, String>("SELECT root_path FROM library WHERE id = ?")
                    .bind(&library)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(ServiceError::NotFound)?,
            );
            let (tracks, albums, artists): (i64, i64, i64) = sqlx::query_as(
                "SELECT (SELECT COUNT(*) FROM track WHERE library_id = ?1), \
                        (SELECT COUNT(*) FROM album WHERE library_id = ?1), \
                        (SELECT COUNT(*) FROM artist WHERE library_id = ?1)",
            )
            .bind(&library)
            .fetch_one(&mut *tx)
            .await?;
            staging = sqlx::query_scalar("SELECT id FROM upload_session WHERE library_id = ?")
                .bind(&library)
                .fetch_all(&mut *tx)
                .await?;
            // A worker's sessions cascade with the library's jobs: their files
            // are named here, before nothing else would.
            deliveries = sqlx::query_as(
                "SELECT s.id, s.extension FROM worker_upload_session s \
                 JOIN worker_job j ON j.id = s.job_id WHERE j.library_id = ?",
            )
            .bind(&library)
            .fetch_all(&mut *tx)
            .await?;
            // The loops the library's tracks carry: their links cascade, the
            // blobs do not, and another library may share them.
            canvases = sqlx::query_scalar(
                "SELECT DISTINCT canvas_hash FROM track_canvas WHERE library_id = ?",
            )
            .bind(&library)
            .fetch_all(&mut *tx)
            .await?;
            // What every account loses, read as it goes, so that each one's
            // journal can say so (RFC-021, what was still open).
            let mut removed = Removed {
                playlists: sqlx::query_scalar(
                    "SELECT DISTINCT pt.playlist_id FROM playlist_track pt \
                     JOIN track t ON t.id = pt.track_id WHERE t.library_id = ?",
                )
                .bind(&library)
                .fetch_all(&mut *tx)
                .await?,
                ..Removed::default()
            };
            removed.stars = sqlx::query_as(
                "DELETE FROM user_star WHERE \
                   (entity_type = 'track' AND entity_id IN (SELECT id FROM track WHERE library_id = ?1)) \
                   OR (entity_type = 'album' AND entity_id IN (SELECT id FROM album WHERE library_id = ?1)) \
                   OR (entity_type = 'artist' AND entity_id IN (SELECT id FROM artist WHERE library_id = ?1)) \
                 RETURNING user_id, entity_type, entity_id",
            )
            .bind(&library)
            .fetch_all(&mut *tx)
            .await?;
            removed.ratings = sqlx::query_as(
                "DELETE FROM user_rating WHERE \
                   (entity_type = 'track' AND entity_id IN (SELECT id FROM track WHERE library_id = ?1)) \
                   OR (entity_type = 'album' AND entity_id IN (SELECT id FROM album WHERE library_id = ?1)) \
                   OR (entity_type = 'artist' AND entity_id IN (SELECT id FROM artist WHERE library_id = ?1)) \
                 RETURNING user_id, entity_type, entity_id",
            )
            .bind(&library)
            .fetch_all(&mut *tx)
            .await?;
            for statement in [
                // Virtual tables: nothing cascades into them.
                "DELETE FROM track_fts WHERE library_id = ?1",
                "DELETE FROM artist_fts WHERE library_id = ?1",
                // In this order, because a track restricts the deletion of its
                // album and an album that of its album artist: left to the
                // library's cascade, which visits them in no promised order,
                // the deletion could trip over its own rows.
                "DELETE FROM track WHERE library_id = ?1",
                "DELETE FROM album_participant WHERE library_id = ?1",
                "DELETE FROM album WHERE library_id = ?1",
                "DELETE FROM artist WHERE library_id = ?1",
                "DELETE FROM genre WHERE library_id = ?1",
            ] {
                sqlx::query(statement)
                    .bind(&library)
                    .execute(&mut *tx)
                    .await?;
            }
            audit(
                &mut tx,
                Some(actor.id),
                "library.deleted",
                library_id,
                serde_json::json!({
                    "name": settings.library.name,
                    "tracks": tracks,
                    "albums": albums,
                    "artists": artists,
                }),
            )
            .await?;
            sqlx::query("DELETE FROM library WHERE id = ?")
                .bind(&library)
                .execute(&mut *tx)
                .await?;
            receipts = self.journal_removed(&_writer, &mut tx, &removed).await?;
            tx.commit().await?;
            deleted = LibraryDeleted {
                tracks,
                albums,
                artists,
            };
        }
        for (user_id, receipt) in receipts {
            self.sync.publish(user_id, receipt);
        }
        // After the commit, and best effort: a file left behind is litter in
        // the server's own folder, and the rows that named it are gone.
        let managed = root.join(uploads::MANAGED_DIR);
        for session in staging {
            let _ = tokio::fs::remove_file(managed.join(format!("{session}.part"))).await;
        }
        for (session, extension) in deliveries {
            if let Ok(session) = Uuid::parse_str(&session) {
                self.forget_delivery(&root, session, &extension).await;
            }
        }
        for hash in &canvases {
            self.release_canvas_blob(hash).await;
        }
        self.scanner.libraries_changed();
        Ok(deleted)
    }
}
