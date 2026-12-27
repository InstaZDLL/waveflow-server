//! The publication itself (RFC-033 decision 6): every file of the manifest
//! renamed to its reserved path, then one transaction that creates the
//! tracks, writes their library events, records them on the job and marks it
//! `succeeded`. Nothing of the job shows before that transaction: the scan
//! skips a reserved path, and the transaction is the only writer of the
//! tracks. A server stopped in the middle finds the job `publishing` at boot
//! and runs the publication again, from wherever it stopped.

use super::*;
use crate::library::scanner::ReadFailure;
use crate::storage::catalog::CatalogApply;

/// Why a publication stopped, as the job carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocked {
    /// The final path holds other bytes, or something other than a file.
    FinalPathTaken,
    /// The staged file is gone and nothing holds its final path.
    FileMissing,
    /// The file no longer reads as the scan reads it.
    Unreadable,
    /// The file is not the bytes the manifest accepted: a staged file
    /// replaced, or a held track whose file changed since.
    FileChanged,
    /// The disk refused: a rename, a read, a folder.
    DiskError,
    /// The server failed at it, its log says how: the database refused a
    /// track, typically.
    ServerError,
}

impl Blocked {
    fn code(self) -> &'static str {
        match self {
            Self::FinalPathTaken => "final_path_taken",
            Self::FileMissing => "file_missing",
            Self::Unreadable => "unreadable",
            Self::FileChanged => "file_changed",
            Self::DiskError => "disk_error",
            Self::ServerError => "server_error",
        }
    }
}

/// One staged file of a manifest, as the publication moves it.
struct StagedEntry {
    track_mbid: String,
    staged_path: String,
    relative_path: String,
    full_hash: String,
}

/// How a file reached its final path.
enum Placed {
    /// The publication moved it there.
    Renamed,
    /// The same bytes were already there: a member's upload in the meantime,
    /// or a previous run of this publication.
    Found,
}

impl DomainServices {
    /// Publishes, in the background, every job waiting in `publishing`, and
    /// the blocked ones too when `blocked_too` — at boot, where RFC-033 tries
    /// them again. A pass already running is left to finish: the sweep's next
    /// tick takes what it missed, and the blocked ones too until a pass over
    /// them has completed.
    pub(in crate::services) fn spawn_publications(&self, blocked_too: bool) {
        use std::sync::atomic::Ordering;
        if blocked_too {
            self.publications.blocked_owed.store(true, Ordering::SeqCst);
        }
        let Ok(running) = self.publications.running.clone().try_lock_owned() else {
            return;
        };
        let blocked_too = self.publications.blocked_owed.load(Ordering::SeqCst);
        let services = self.clone();
        tokio::spawn(async move {
            match services.publish_waiting(blocked_too).await {
                Ok(_) if blocked_too => {
                    services
                        .publications
                        .blocked_owed
                        .store(false, Ordering::SeqCst);
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, "could not publish what the workers delivered");
                }
            }
            drop(running);
        });
    }

    /// Publishes every job waiting in `publishing`, one at a time, after the
    /// pass in progress if there is one; the blocked ones too when
    /// `blocked_too`, and otherwise only one a pass failed for and could not
    /// mark. Returns how many it published. Public so a test can run
    /// it as the boot does.
    pub async fn publish_pending(&self, blocked_too: bool) -> Result<usize, ServiceError> {
        let _running = self.publications.running.clone().lock_owned().await;
        self.publish_waiting(blocked_too).await
    }

    /// One pass, the caller holding the publications' lock.
    async fn publish_waiting(&self, blocked_too: bool) -> Result<usize, ServiceError> {
        let jobs: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT id, publication_blocked FROM worker_job \
             WHERE state = 'publishing' ORDER BY updated_at, id",
        )
        .fetch_all(self.db.pool())
        .await?;
        let mut published = 0;
        let mut failed = None;
        for (job_id, blocked) in jobs {
            let Ok(job_id) = parse_id(&job_id) else {
                continue;
            };
            // A blocked one waits for its owner or for the boot, unless a
            // pass failed for it and could not say so.
            if blocked.is_some() && !blocked_too && !self.publications.owed(job_id) {
                continue;
            }
            let error = match self.publish_job(job_id).await {
                Ok(done) => {
                    self.publications.ran(job_id);
                    published += usize::from(done);
                    continue;
                }
                Err(error) => error,
            };
            // One job's failure is its own, and the jobs after it still
            // publish. A cause that may pass is left to the next pass, a few
            // times: the pass has failed, and takes the job again.
            if may_pass(&error) && self.publications.failed_again(job_id) < PASSES_MAX {
                tracing::warn!(%error, job = %job_id, "a publication could not run");
                failed.get_or_insert(error);
                continue;
            }
            // Anything else would fail the same way, and so does a cause
            // that does not pass: the job is blocked, where its owner sees
            // it and can retry or abandon it, and no later pass reads its
            // files to fail again. Left to run, it could be neither.
            tracing::warn!(%error, job = %job_id, "a publication failed");
            match self
                .block_publication(job_id, Blocked::ServerError, None)
                .await
            {
                Ok(()) => self.publications.ran(job_id),
                // Neither published nor recorded as blocked for this, and
                // one the boot's pass took may still say its old reason:
                // the next pass takes this job again, blocked or not, and
                // no other for it. Its count stands, so a cause that did
                // not pass goes straight to being recorded.
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "could not mark a failed publication blocked");
                    self.publications.undealt_with(job_id);
                }
            }
        }
        match failed {
            Some(error) => Err(error),
            None => Ok(published),
        }
    }

    /// Publishes one job's manifest; whether the job ended `succeeded`.
    async fn publish_job(&self, job_id: Uuid) -> Result<bool, ServiceError> {
        let Some(row) = sqlx::query(
            "SELECT j.library_id, l.root_path FROM worker_job j \
             JOIN library l ON l.id = j.library_id \
             WHERE j.id = ? AND j.state = 'publishing'",
        )
        .bind(job_id.to_string())
        .fetch_optional(self.db.pool())
        .await?
        else {
            return Ok(false);
        };
        let library_id = parse_id(&row.try_get::<String, _>("library_id")?)?;
        let root = std::path::PathBuf::from(row.try_get::<String, _>("root_path")?);
        let staged = sqlx::query(
            "SELECT track_mbid, staged_path, relative_path, full_hash \
             FROM worker_publication_file \
             WHERE job_id = ? AND session_id IS NOT NULL ORDER BY position",
        )
        .bind(job_id.to_string())
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(|row| {
            Ok(StagedEntry {
                track_mbid: row.try_get("track_mbid")?,
                staged_path: row.try_get("staged_path")?,
                relative_path: row.try_get("relative_path")?,
                full_hash: row.try_get("full_hash")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        // Every file to its final path first. A move is recorded before it is
        // made, so a stop between the two still leaves the file this job's to
        // take back: abandoning deletes those whose bytes are still the
        // delivered ones and that nothing else holds. A staged copy whose
        // bytes were found in place is kept until the tracks are written:
        // the file found may be a member's commit that has yet to hold.
        // A name being unlinked is neither moved onto nor counted on: the
        // unlink may land at any moment (RFC-036 decision 8). Not a block,
        // which waits for its owner or for a start of the server: the job
        // stays as it is and is taken again at the next pass. Read without
        // the gate: a name is entered only by a removal that found no
        // publication naming the path, and this one's rows have named it
        // since its manifest was accepted.
        if staged
            .iter()
            .any(|entry| self.is_being_unlinked(&root.join(&entry.relative_path)))
        {
            return Ok(false);
        }
        for entry in &staged {
            let free = match tokio::fs::symlink_metadata(root.join(&entry.relative_path)).await {
                Ok(_) => false,
                Err(error) => error.kind() == std::io::ErrorKind::NotFound,
            };
            if free {
                let _writer = self.db.writer_guard().await;
                sqlx::query(
                    "UPDATE worker_publication_file SET renamed = 1 \
                     WHERE job_id = ? AND track_mbid = ?",
                )
                .bind(job_id.to_string())
                .bind(&entry.track_mbid)
                .execute(self.db.pool())
                .await?;
            }
            // A mark left on a file a member's commit put there in between
            // costs nothing: abandoning spares a file a track or a member's
            // session still holds, and a member's sweep may have handed the
            // file to this publication meanwhile, which a reset would undo.
            match place(&root, entry).await {
                Ok(_) => {}
                Err(blocked) => {
                    self.block_publication(job_id, blocked, Some(&entry.track_mbid))
                        .await?;
                    return Ok(false);
                }
            }
        }

        // Read as a scan reads them, outside the gate: what lands is what a
        // scan would have written.
        let mut inputs = Vec::with_capacity(staged.len());
        for entry in &staged {
            match self
                .scanner
                .read_track_input(&root, &entry.relative_path)
                .await
            {
                // What is read is what lands: it must be what was accepted.
                Ok(input) if input.full_hash != entry.full_hash => {
                    self.block_publication(job_id, Blocked::FileChanged, Some(&entry.track_mbid))
                        .await?;
                    return Ok(false);
                }
                Ok(input) => inputs.push(input),
                Err(failure) => {
                    let blocked = match failure {
                        ReadFailure::Disk(error) => {
                            tracing::warn!(%error, job = %job_id, "cannot read a file being published");
                            Blocked::DiskError
                        }
                        ReadFailure::Content(error) => {
                            tracing::warn!(%error, job = %job_id, "a file being published no longer reads");
                            Blocked::Unreadable
                        }
                    };
                    self.block_publication(job_id, blocked, Some(&entry.track_mbid))
                        .await?;
                    return Ok(false);
                }
            }
        }

        // The tracks the manifest found in the library, read too: a row says
        // what the last scan saw, and the file may have gone or changed
        // since. Hashed only, since nothing of them is written.
        let held: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT f.track_mbid, f.full_hash, t.relative_path \
             FROM worker_publication_file f LEFT JOIN track t ON t.id = f.track_id \
             WHERE f.job_id = ? AND f.session_id IS NULL ORDER BY f.position",
        )
        .bind(job_id.to_string())
        .fetch_all(self.db.pool())
        .await?;
        for (track_mbid, full_hash, relative_path) in &held {
            let blocked = match relative_path {
                None => Some(Blocked::FileMissing),
                Some(relative_path) => {
                    let path = root.join(relative_path);
                    let hashed = tokio::task::spawn_blocking(move || {
                        waveflow_core::scanner::hash_file_full(&path)
                    })
                    .await
                    .map_err(|_| ServiceError::Unavailable)?;
                    match hashed {
                        Ok(hash) if &hash == full_hash => None,
                        Ok(_) => Some(Blocked::FileChanged),
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                            Some(Blocked::FileMissing)
                        }
                        Err(error) => {
                            tracing::warn!(%error, job = %job_id, "cannot read a track a publication counts on");
                            Some(Blocked::DiskError)
                        }
                    }
                }
            };
            if let Some(blocked) = blocked {
                self.block_publication(job_id, blocked, Some(track_mbid))
                    .await?;
                return Ok(false);
            }
        }

        // One transaction: the tracks, their events, the job's record of
        // them and its success appear together or not at all.
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let state: Option<String> = sqlx::query_scalar("SELECT state FROM worker_job WHERE id = ?")
            .bind(job_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
        if state.as_deref() != Some("publishing") {
            return Ok(false);
        }
        // A track the manifest found in the library must still be there, with
        // the bytes it had: a scan may have found its file gone, or changed.
        let lost: Option<(String, i64)> = sqlx::query_as(
            "SELECT f.track_mbid, t.id IS NOT NULL AND t.is_available = 1 \
             FROM worker_publication_file f \
             LEFT JOIN track t ON t.id = f.track_id \
             WHERE f.job_id = ? AND f.session_id IS NULL \
               AND (t.id IS NULL OR t.is_available = 0 OR t.full_hash <> f.full_hash) \
             ORDER BY f.position LIMIT 1",
        )
        .bind(job_id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((track_mbid, there)) = lost {
            drop(tx);
            drop(_writer);
            let blocked = if there == 1 {
                Blocked::FileChanged
            } else {
                Blocked::FileMissing
            };
            self.block_publication(job_id, blocked, Some(&track_mbid))
                .await?;
            return Ok(false);
        }
        let now = now_ms();
        let decisions = crate::storage::catalog::credit_decisions(&mut tx, library_id).await?;
        let mut published = Vec::with_capacity(staged.len());
        // The sets the tracks that were already there stood in, drawn again
        // below in case the apply moved one out of its own.
        let mut left = Vec::new();
        for (entry, input) in staged.iter().zip(inputs) {
            let existing_id = track_at(&mut tx, library_id, &entry.relative_path).await?;
            if let Some(existing) = existing_id {
                left.extend(
                    crate::services::track_versions::set_of(&mut tx, &existing.to_string()).await?,
                );
            }
            crate::storage::database::Database::apply_catalog_track_in_transaction(
                &mut tx,
                self.db.pid(),
                library_id,
                // No scan walked for this file.
                None,
                &CatalogApply {
                    input,
                    existing_id,
                    moved: false,
                    origin_device_id: None,
                },
                &decisions,
                now,
            )
            .await?;
            // Read back: the apply owns whether the row is new or revived.
            let track_id = track_at(&mut tx, library_id, &entry.relative_path)
                .await?
                .ok_or(ServiceError::Unavailable)?;
            sqlx::query(
                "UPDATE worker_publication_file SET track_id = ? \
                 WHERE job_id = ? AND track_mbid = ?",
            )
            .bind(track_id.to_string())
            .bind(job_id.to_string())
            .bind(&entry.track_mbid)
            .execute(&mut *tx)
            .await?;
            published.push(track_id.to_string());
        }
        // Which of the library's tracks these are versions of (RFC-036
        // decision 5), once every track of the delivery is there.
        crate::services::track_versions::draw_sets(&mut tx, library_id, &left, now).await?;
        crate::services::track_versions::draw_versions_of(&mut tx, library_id, &published, now)
            .await?;
        // What the catalogue derives from its tracks, as a scan closes: the
        // albums' credits, the artists' counts and their index, without
        // which a new artist is in no listing and no search until a scan.
        if !staged.is_empty() {
            crate::storage::database::Database::consolidate_sort_names_in(&mut tx, library_id)
                .await?;
            crate::storage::database::Database::consolidate_catalog_derivations_in(
                &mut tx, library_id,
            )
            .await?;
        }
        // Under the managed folder like a file a client sent, and filed the
        // same way (RFC-036 decision 3). Once every track of the delivery is
        // there, a revived one included, and in one call: where an album goes
        // must not hang on the order its files were listed in.
        // A filing that fails leaves them in To sort and publishes all the
        // same.
        crate::services::file_received_tracks(&mut tx, library_id, &published, now).await?;
        // The sessions' files are the tracks' files now. Closed rather than
        // deleted: the cleanup removes each one's row once its staged copy,
        // kept where the bytes were found in place, is gone, so a stop or a
        // disk that refuses leaves the copy recorded and retried.
        sqlx::query(
            "UPDATE worker_upload_session SET closed_at = ?1 WHERE job_id = ?2 \
               AND closed_at IS NULL \
               AND id IN (SELECT session_id FROM worker_publication_file \
                          WHERE job_id = ?2 AND session_id IS NOT NULL)",
        )
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE worker_job SET state = 'succeeded', publication_blocked = NULL, \
               publication_blocked_at = NULL, finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ? AND state = 'publishing'",
        )
        .bind(now)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        let delivery = delivery_of(&mut tx, job_id).await?;
        job_event(
            &mut tx,
            job_id,
            "published",
            JobActor::default(),
            serde_json::json!({
                "delivered": delivery.as_ref().map_or(0, |delivery| delivery.delivered),
                "total": delivery.as_ref().map_or(0, |delivery| delivery.total),
            }),
            now,
        )
        .await?;
        tx.commit().await?;
        // The cleanup takes the closed sessions, their kept copies and their
        // locks.
        self.spawn_delivery_cleanup();
        Ok(true)
    }

    /// Marks a publication blocked, with the reason and the file it stopped
    /// at, when it stopped at one. The job stays `publishing`, its
    /// reservations and files kept. One already blocked for that reason is
    /// left as it is: a pass that tries it again and stops the same way has
    /// nothing new to record.
    async fn block_publication(
        &self,
        job_id: Uuid,
        blocked: Blocked,
        track_mbid: Option<&str>,
    ) -> Result<(), ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let marked = sqlx::query(
            "UPDATE worker_job SET publication_blocked = ?1, publication_blocked_at = ?2, \
               updated_at = MAX(updated_at + 1, ?2) \
             WHERE id = ?3 AND state = 'publishing' AND publication_blocked IS NOT ?1",
        )
        .bind(blocked.code())
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if marked == 1 {
            job_event(
                &mut tx,
                job_id,
                "publication_blocked",
                JobActor::default(),
                match track_mbid {
                    Some(track_mbid) => {
                        serde_json::json!({ "reason": blocked.code(), "track_mbid": track_mbid })
                    }
                    None => serde_json::json!({ "reason": blocked.code() }),
                },
                now,
            )
            .await?;
        }
        tx.commit().await?;
        tracing::warn!(job = %job_id, reason = blocked.code(), "a publication is blocked");
        Ok(())
    }
}

/// How many passes in a row a job may fail for a cause that may pass before
/// it is blocked like any other failure.
const PASSES_MAX: u8 = 3;

/// Whether a failure may pass by itself: a lock, memory, an interruption, a
/// disk error or a full disk as SQLite reports them (`SQLITE_BUSY`,
/// `SQLITE_LOCKED`, `SQLITE_NOMEM`, `SQLITE_INTERRUPT`, `SQLITE_IOERR`,
/// `SQLITE_FULL`, in the low byte of the code), or a pool that timed out.
/// Everything else is the same statement meeting the same refusal.
fn may_pass(error: &ServiceError) -> bool {
    match error {
        ServiceError::Database(sqlx::Error::Database(refusal)) => refusal
            .code()
            .and_then(|code| code.parse::<i64>().ok())
            .is_some_and(|code| matches!(code & 0xff, 5 | 6 | 7 | 9 | 10 | 13)),
        ServiceError::Database(sqlx::Error::PoolTimedOut | sqlx::Error::Io(_)) => true,
        _ => false,
    }
}

/// The track at `relative_path` in the library, whatever its availability.
async fn track_at(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    library_id: Uuid,
    relative_path: &str,
) -> Result<Option<Uuid>, ServiceError> {
    let id: Option<String> =
        sqlx::query_scalar("SELECT id FROM track WHERE library_id = ? AND relative_path = ?")
            .bind(library_id.to_string())
            .bind(relative_path)
            .fetch_optional(&mut **tx)
            .await?;
    id.as_deref().map(parse_id).transpose()
}

/// Brings one staged file to its final path. Never overwrites and never
/// deletes a file the job did not stage: a final path already holding the
/// same bytes is reused, the staged copy kept until the tracks are written;
/// one holding anything
/// else blocks the publication.
async fn place(root: &std::path::Path, entry: &StagedEntry) -> Result<Placed, Blocked> {
    let staged = root.join(&entry.staged_path);
    let target = root.join(&entry.relative_path);
    let staged_there = match tokio::fs::symlink_metadata(&staged).await {
        Ok(meta) => meta.is_file(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            tracing::warn!(%error, "cannot look at a staged file");
            return Err(Blocked::DiskError);
        }
    };
    match tokio::fs::symlink_metadata(&target).await {
        Ok(meta) => {
            // A link, a folder or a device is never taken for the file.
            if !meta.is_file() {
                return Err(Blocked::FinalPathTaken);
            }
            let hashed = {
                let target = target.clone();
                tokio::task::spawn_blocking(move || waveflow_core::scanner::hash_file_full(&target))
                    .await
                    .map_err(|_| Blocked::DiskError)?
            };
            match hashed {
                Ok(hash) if hash == entry.full_hash => {}
                Ok(_) => return Err(Blocked::FinalPathTaken),
                Err(error) => {
                    tracing::warn!(%error, "cannot read a final path to compare it");
                    return Err(Blocked::DiskError);
                }
            }
            Ok(Placed::Found)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if !staged_there {
                return Err(Blocked::FileMissing);
            }
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent).await.map_err(|error| {
                    tracing::warn!(%error, "cannot make the folder of a final path");
                    Blocked::DiskError
                })?;
            }
            tokio::fs::rename(&staged, &target).await.map_err(|error| {
                tracing::warn!(%error, "cannot move a delivered file into place");
                Blocked::DiskError
            })?;
            Ok(Placed::Renamed)
        }
        Err(error) => {
            tracing::warn!(%error, "cannot look at a final path");
            Err(Blocked::DiskError)
        }
    }
}
