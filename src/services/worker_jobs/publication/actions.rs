//! What an owner or a manager can do about a blocked publication (RFC-033
//! decision 6): retry it once the cause is gone, or abandon it, which deletes
//! the files the job staged and moved, and only those, and ends it `failed`.

use super::*;

impl DomainServices {
    /// Clears a publication's block and publishes it again, in the
    /// background. Only a blocked one: a publication running is already
    /// trying.
    pub async fn retry_publication(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let blocked = blocked_publication(&mut tx, actor_id, library_id, job_id).await?;
        sqlx::query(
            "UPDATE worker_job SET publication_blocked = NULL, publication_blocked_at = NULL, \
               updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ?",
        )
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "publication_retried",
            JobActor::account(actor_id),
            serde_json::json!({ "reason": blocked }),
            now,
        )
        .await?;
        audit(
            &mut tx,
            actor_id,
            "worker_job.publication_retried",
            job_id,
            serde_json::json!({ "library_id": library_id }),
            now,
        )
        .await?;
        let job = super::super::decisions::read_job(&mut tx, library_id, job_id).await?;
        tx.commit().await?;
        drop(_writer);
        self.spawn_publications(false);
        Ok(job)
    }

    /// Abandons a blocked publication: the files it moved to their final
    /// paths are deleted while they hold the delivered bytes and nothing else
    /// counts on them, and
    /// its staged files go with its sessions; the job ends `failed` with
    /// `publication_abandoned`. Nothing of it was ever visible.
    ///
    /// Run apart from the call that asked for it: reading what a release
    /// delivered can outlast a request, and one that timed out and was
    /// dropped midway would read everything again at every attempt. The
    /// abandonment goes on to its end; the job then reads `failed`, or still
    /// blocked if a file would not go. One at a time for a job: a second call
    /// while the first reads is a conflict, not the same reads queued again.
    pub async fn abandon_publication(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        // Refused here, before anything is set going.
        {
            let mut connection = self.db.pool().acquire().await?;
            blocked_publication(&mut connection, actor_id, library_id, job_id).await?;
        }
        let Some(under_way) = Abandoning::begin(&self.publications, job_id) else {
            return Err(ServiceError::Conflict);
        };
        let services = self.clone();
        tokio::spawn(async move {
            let _under_way = under_way;
            let ended = services
                .abandon_publication_now(actor_id, library_id, job_id)
                .await;
            // The call that asked may be gone: said here, or nowhere.
            if let Err(error) = &ended {
                tracing::warn!(%error, job = %job_id, "an abandonment did not complete, and the job stays blocked");
            }
            ended
        })
        .await
        .map_err(|_| ServiceError::Unavailable)?
    }

    /// How many abandonments are under way. Public so a test can tell one
    /// has started.
    pub fn abandonments_under_way(&self) -> usize {
        self.publications
            .abandoning
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    async fn abandon_publication_now(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        // No publication runs while this one is taken apart.
        let _running = self.publications.running.clone().lock_owned().await;
        // Read before the gate, as a member's commit and the publication
        // read theirs: hashing what a release delivered takes the time of
        // its size, and every write of the instance would wait behind it.
        let (root, candidates) = {
            let mut connection = self.db.pool().acquire().await?;
            blocked_publication(&mut connection, actor_id, library_id, job_id).await?;
            let root: String = sqlx::query_scalar("SELECT root_path FROM library WHERE id = ?")
                .bind(library_id.to_string())
                .fetch_one(&mut *connection)
                .await?;
            let candidates = moved_files(&mut connection, library_id, job_id, now_ms()).await?;
            (std::path::PathBuf::from(root), candidates)
        };
        let mut read: std::collections::HashMap<String, Read> = std::collections::HashMap::new();
        for (relative, full_hash) in candidates {
            let path = root.join(&relative);
            let stood = match tokio::fs::symlink_metadata(&path).await {
                Ok(meta) => stamp(&meta),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    read.insert(relative, Read::Absent);
                    continue;
                }
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "cannot look at a file of an abandoned publication");
                    return Err(ServiceError::Unavailable);
                }
            };
            let hashed =
                tokio::task::spawn_blocking(move || waveflow_core::scanner::hash_file_full(&path))
                    .await
                    .map_err(|_| ServiceError::Unavailable)?;
            match hashed {
                Ok(hash) if hash == full_hash => read.insert(relative, Read::Delivered(stood)),
                Ok(_) => read.insert(relative, Read::Other(stood)),
                // Gone between the look and the read.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    read.insert(relative, Read::Absent)
                }
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "cannot read a file of an abandoned publication");
                    return Err(ServiceError::Unavailable);
                }
            };
        }
        let now = now_ms();
        // The gate is held from the check to the last deletion, so no track
        // and no member's session for these bytes can appear in between: a
        // member negotiating the same file now either opened its session
        // before, and the file is kept, or brings its own bytes after.
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let blocked = blocked_publication(&mut tx, actor_id, library_id, job_id).await?;
        let moved = moved_files(&mut tx, library_id, job_id, now).await?;
        // A file this publication moved that another one, publishing the same
        // bytes, found in place: taking it back becomes that one's charge.
        sqlx::query(
            "UPDATE worker_publication_file SET renamed = 1 \
             WHERE renamed = 0 AND job_id <> ?1 \
               AND job_id IN (SELECT id FROM worker_job \
                              WHERE library_id = ?2 AND state = 'publishing') \
               AND relative_path IN (SELECT relative_path FROM worker_publication_file \
                                     WHERE job_id = ?1 AND renamed = 1)",
        )
        .bind(job_id.to_string())
        .bind(library_id.to_string())
        .execute(&mut *tx)
        .await?;
        // The files first: one that will not go leaves the job blocked, the
        // transaction unwritten, and the owner or manager can abandon it
        // again.
        for (relative, full_hash) in &moved {
            // An expired member session is the sweep's, unless a commit that
            // read it in time is still running: it holds the session's lock,
            // and the file may be the one it just moved into place. The
            // sweep holds that lock too while it works on the session, and
            // nothing here tells the two apart: the file left for it is
            // removed by the sweep, which looks at the final name and drops
            // the session's row in one hold of the gate, after this one.
            let expired: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM upload_session \
                 WHERE library_id = ?1 AND declared_hash = ?2 AND expires_at <= ?3 \
                   AND substr(?4, -length(extension) - 1) = '.' || extension",
            )
            .bind(library_id.to_string())
            .bind(full_hash)
            .bind(now)
            .bind(relative)
            .fetch_all(&mut *tx)
            .await?;
            let committing = expired.iter().any(|id| {
                id.parse::<Uuid>().ok().is_some_and(|id| {
                    self.upload_locks
                        .get(&id)
                        .is_some_and(|lock| lock.try_lock().is_err())
                })
            });
            if committing {
                continue;
            }
            let path = root.join(relative);
            // Only the bytes delivered: a file put there since is not this
            // publication's, and a move recorded but never made left none.
            // Absent is the one failure that means nothing to delete.
            let stands = match tokio::fs::symlink_metadata(&path).await {
                Ok(meta) => stamp(&meta),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "cannot look at a file of an abandoned publication");
                    return Err(ServiceError::Unavailable);
                }
            };
            match read.get(relative) {
                // The file that was read, untouched since.
                Some(Read::Delivered(stood)) if *stood == stands => {}
                // Other bytes when read, and still those: not this
                // publication's to delete.
                Some(Read::Other(stood)) if *stood == stands => continue,
                // Written or replaced since it was read, or become this
                // job's to take back meanwhile and never read: nothing says
                // what it holds now. Abandoning again reads it.
                _ => {
                    tracing::warn!(job = %job_id, "a file of a publication changed while it was abandoned");
                    return Err(ServiceError::Unavailable);
                }
            }
            match tokio::fs::remove_file(&path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "cannot delete a file of an abandoned publication");
                    return Err(ServiceError::Unavailable);
                }
            }
        }
        sqlx::query(
            "UPDATE worker_job SET state = 'failed', error_code = 'publication_abandoned', \
               error_detail = ?, publication_blocked = NULL, publication_blocked_at = NULL, \
               decided_by = ?, decided_at = ?, finished_at = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ?",
        )
        .bind(&blocked)
        .bind(actor_id.to_string())
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "publication_abandoned",
            JobActor::account(actor_id),
            serde_json::json!({ "reason": blocked }),
            now,
        )
        .await?;
        audit(
            &mut tx,
            actor_id,
            "worker_job.publication_abandoned",
            job_id,
            serde_json::json!({ "library_id": library_id }),
            now,
        )
        .await?;
        let job = super::super::decisions::read_job(&mut tx, library_id, job_id).await?;
        tx.commit().await?;
        drop(_writer);
        // Its sessions are over with it: the cleanup deletes what is still
        // staged, then their rows.
        self.spawn_delivery_cleanup();
        Ok(job)
    }
}

/// A file as it stood when looked at: its length and when it was written.
/// Enough to tell, under the gate, that the file hashed before it is the one
/// still there, without reading it again. Not its inode nor its change time:
/// a network or FUSE mount may number the same file anew between two looks,
/// and a tool that only touches its attributes moves the other.
type Stamp = (u64, Option<std::time::SystemTime>);

/// What abandoning found at a final path when it read it, before the gate.
enum Read {
    /// The delivered bytes, in a file that stood so.
    Delivered(Stamp),
    /// Other bytes, in a file that stood so.
    Other(Stamp),
    /// No file.
    Absent,
}

fn stamp(meta: &std::fs::Metadata) -> Stamp {
    (meta.len(), meta.modified().ok())
}

/// The files `job_id` moved to their final paths that nothing else counts
/// on, with the hash each was delivered under. Only what this publication
/// moved there itself, and only while nothing else counts on it: a track of
/// the library, another job publishing the same bytes, or a member's upload
/// of them still running, under the extension that leads to this name. An
/// expired one is the sweep's, which spares a file a publication holds:
/// whichever of the two lets go last deletes it.
async fn moved_files(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    job_id: Uuid,
    now: i64,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT f.relative_path, f.full_hash FROM worker_publication_file f \
         WHERE f.job_id = ?1 AND f.renamed = 1 \
           AND NOT EXISTS (SELECT 1 FROM track t \
                           WHERE t.library_id = ?2 AND t.relative_path = f.relative_path) \
           AND NOT EXISTS (SELECT 1 FROM worker_publication_file o \
                           JOIN worker_job oj ON oj.id = o.job_id \
                           WHERE oj.library_id = ?2 AND oj.state = 'publishing' \
                             AND o.job_id <> f.job_id AND o.relative_path = f.relative_path) \
           AND NOT EXISTS (SELECT 1 FROM upload_session u \
                           WHERE u.library_id = ?2 AND u.declared_hash = f.full_hash \
                             AND substr(f.relative_path, -length(u.extension) - 1) \
                                 = '.' || u.extension \
                             AND u.expires_at > ?3)",
    )
    .bind(job_id.to_string())
    .bind(library_id.to_string())
    .bind(now)
    .fetch_all(&mut *connection)
    .await
}

/// The reason a job of `library_id` is blocked, once `actor_id` is known to
/// be its owner or a manager. A job that is not publishing, or publishing
/// without a block, is a conflict.
async fn blocked_publication(
    connection: &mut SqliteConnection,
    actor_id: Uuid,
    library_id: Uuid,
    job_id: Uuid,
) -> Result<String, ServiceError> {
    require_steward(connection, actor_id, library_id).await?;
    let row = sqlx::query(
        "SELECT state, publication_blocked FROM worker_job WHERE id = ? AND library_id = ?",
    )
    .bind(job_id.to_string())
    .bind(library_id.to_string())
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    match (
        row.try_get::<String, _>("state")?.as_str(),
        row.try_get::<Option<String>, _>("publication_blocked")?,
    ) {
        ("publishing", Some(reason)) => Ok(reason),
        _ => Err(ServiceError::Conflict),
    }
}
