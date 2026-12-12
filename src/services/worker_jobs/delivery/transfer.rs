//! A session's state, its fragments, and the commit that stages its file.
//!
//! Each call finds the session by the worker it is bound to, then checks
//! everything again under the writer gate before it acts: a session is not an
//! authorisation the worker carries away, and the attempt behind it may have
//! ended since the last fragment.

use super::*;
use crate::library::scanner::ReadFailure;
use crate::services::uploads::staging_is_gone;

/// A session as the code acting on it reads it.
struct SessionRow {
    job_id: Uuid,
    attempt_id: Uuid,
    declared_hash: String,
    declared_size: i64,
    extension: String,
    next_chunk: i64,
    received_bytes: i64,
    staged: bool,
}

impl SessionRow {
    fn state(&self, session_id: Uuid, chunk_bytes: i64, expires_at: i64) -> DeliverySession {
        DeliverySession {
            session_id,
            next_chunk: self.next_chunk,
            received_bytes: self.received_bytes,
            chunk_bytes,
            staged: self.staged,
            expires_at,
        }
    }
}

/// The session `session_id` if `worker` holds it. Another worker's session,
/// a member's, and one that is gone are all `NotFound`, alike.
async fn session_row(
    connection: &mut SqliteConnection,
    worker: &WorkerIdentity,
    session_id: Uuid,
) -> Result<SessionRow, JobError> {
    let row = sqlx::query(
        "SELECT job_id, attempt_id, declared_hash, declared_size, extension, next_chunk, \
                received_bytes, staged_at \
         FROM worker_upload_session WHERE id = ? AND worker_id = ? AND closed_at IS NULL",
    )
    .bind(session_id.to_string())
    .bind(worker.id.to_string())
    .fetch_optional(connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    Ok(SessionRow {
        job_id: parse_id(&row.try_get::<String, _>("job_id")?)?,
        attempt_id: parse_id(&row.try_get::<String, _>("attempt_id")?)?,
        declared_hash: row.try_get("declared_hash")?,
        declared_size: row.try_get("declared_size")?,
        extension: row.try_get("extension")?,
        next_chunk: row.try_get("next_chunk")?,
        received_bytes: row.try_get("received_bytes")?,
        staged: row.try_get::<Option<i64>, _>("staged_at")?.is_some(),
    })
}

impl DomainServices {
    /// Reads a session and checks, under the writer gate, that its attempt may
    /// still act on it. What the check ended is committed.
    async fn checked_session(
        &self,
        worker: &WorkerIdentity,
        session_id: Uuid,
    ) -> Result<(SessionRow, DeliveryJob), JobError> {
        self.require_leases_resumed()?;
        let _writer = self.db.writer_guard().await;
        // Read once the gate is held: a lease that ran out while this call
        // waited for it has run out.
        let now = now_ms();
        let mut tx = self.db.begin_write(&_writer).await?;
        let session = session_row(&mut tx, worker, session_id).await?;
        match held_delivery(&mut tx, worker, session.job_id, session.attempt_id, now).await {
            Ok(job) => {
                tx.commit().await?;
                Ok((session, job))
            }
            Err(error) => Err(self.settle_refusal(tx, error).await),
        }
    }

    /// Where a session stands, so a worker that restarted asks rather than
    /// assumes.
    pub async fn delivery_session(
        &self,
        worker: &WorkerIdentity,
        session_id: Uuid,
    ) -> Result<DeliverySession, JobError> {
        let (session, job) = self.checked_session(worker, session_id).await?;
        Ok(session.state(session_id, self.uploads.chunk_bytes, job.expires_at))
    }

    /// Takes one fragment, as RFC-008's `receive_chunk` does: a fragment
    /// already written is answered again, one from the future is a conflict,
    /// and every fragment but the last is exactly the advertised size.
    pub async fn receive_delivery_chunk(
        &self,
        worker: &WorkerIdentity,
        session_id: Uuid,
        index: i64,
        bytes: &[u8],
    ) -> Result<DeliverySession, JobError> {
        // Found before a lock exists for it, so a caller cannot mint a lock
        // for every identifier it can type.
        session_row(&mut *self.db.pool().acquire().await?, worker, session_id).await?;
        let lock = self.session_lock(session_id);
        let _held = lock.lock().await;
        let (session, job) = self.checked_session(worker, session_id).await?;
        if session.staged {
            return Err(ServiceError::Conflict.into());
        }
        if index < 0 {
            return Err(ServiceError::Invalid.into());
        }
        if index < session.next_chunk {
            return Ok(session.state(session_id, self.uploads.chunk_bytes, job.expires_at));
        }
        if index > session.next_chunk {
            return Err(ServiceError::Conflict.into());
        }
        let remaining = session
            .declared_size
            .saturating_sub(session.received_bytes)
            .max(0);
        let expected = remaining.min(self.uploads.chunk_bytes);
        if expected == 0 || i64::try_from(bytes.len()).unwrap_or(i64::MAX) != expected {
            return Err(ServiceError::Invalid.into());
        }
        let path = job
            .root
            .join(delivery_relative(session_id, &session.extension));
        write_at(&path, session.received_bytes, bytes).await?;

        // Checked again before the session moves: an attempt that ended while
        // the bytes were written moves nothing, and the cleanup that takes
        // this session's lock after us deletes what was written.
        let _writer = self.db.writer_guard().await;
        let now = now_ms();
        let mut tx = self.db.begin_write(&_writer).await?;
        if let Err(error) =
            held_delivery(&mut tx, worker, session.job_id, session.attempt_id, now).await
        {
            return Err(self.settle_refusal(tx, error).await);
        }
        // Closed while the bytes were written — a grant withdrawn and given
        // back — it is gone, whatever the check above found.
        session_row(&mut tx, worker, session_id).await?;
        let received = session.received_bytes + expected;
        let moved = sqlx::query(
            "UPDATE worker_upload_session SET next_chunk = ?, received_bytes = ? \
             WHERE id = ? AND next_chunk = ? AND staged_at IS NULL AND closed_at IS NULL",
        )
        .bind(index + 1)
        .bind(received)
        .bind(session_id.to_string())
        .bind(session.next_chunk)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;
        tx.commit().await?;
        if !moved {
            return Err(ServiceError::Conflict.into());
        }
        Ok(DeliverySession {
            next_chunk: index + 1,
            received_bytes: received,
            ..session.state(session_id, self.uploads.chunk_bytes, job.expires_at)
        })
    }

    /// Ends a file: its hash recomputed, the file read as a scan reads it —
    /// the chapter guard included — and the session marked staged. Nothing is
    /// published: the file stays where no walk looks until the job's manifest
    /// publishes the job's files together. A file that does not match its
    /// hash, or cannot be read, is deleted with its session.
    pub async fn commit_delivery(
        &self,
        worker: &WorkerIdentity,
        session_id: Uuid,
    ) -> Result<StagedFile, JobError> {
        session_row(&mut *self.db.pool().acquire().await?, worker, session_id).await?;
        let lock = self.session_lock(session_id);
        let _held = lock.lock().await;
        let (session, job) = self.checked_session(worker, session_id).await?;
        let staged = StagedFile {
            session_id,
            full_hash: session.declared_hash.clone(),
            size_bytes: session.declared_size,
        };
        if session.staged {
            return Ok(staged);
        }
        if session.received_bytes != session.declared_size {
            return Err(ServiceError::Invalid.into());
        }
        let relative = delivery_relative(session_id, &session.extension);
        let path = job.root.join(&relative);
        let hashed = {
            let path = path.clone();
            tokio::task::spawn_blocking(move || waveflow_core::scanner::hash_file_full(&path))
                .await
                .map_err(|_| ServiceError::Unavailable)?
        };
        let refusal = match hashed {
            Ok(hash) if hash == session.declared_hash => {
                match self.scanner.read_track_input(&job.root, &relative).await {
                    Ok(_) => None,
                    // The disk again, after the hash read the file whole: the
                    // file may be fine, so the session and its file stay.
                    Err(ReadFailure::Disk(error)) => {
                        tracing::warn!(%error, "cannot read a delivered file");
                        return Err(ServiceError::Unavailable.into());
                    }
                    Err(ReadFailure::Content(error)) => {
                        tracing::warn!(%error, "a delivered file is not one the catalogue can read");
                        Some(ServiceError::Invalid)
                    }
                }
            }
            // What arrived is not what was promised.
            Ok(_) => Some(ServiceError::Invalid),
            // The disk, not the file: the session stays, and the worker
            // commits again once it answers.
            Err(_) => return Err(ServiceError::Unavailable.into()),
        };
        if let Some(refusal) = refusal {
            // Closed before its file goes: a file that will not go is left to
            // the cleanup, and its session is offered to no one again.
            self.close_delivery(session_id).await?;
            if self.drop_delivery(session_id, &path).await {
                drop(_held);
                self.upload_locks.remove(&session_id);
            }
            return Err(refusal.into());
        }

        let _writer = self.db.writer_guard().await;
        let now = now_ms();
        let mut tx = self.db.begin_write(&_writer).await?;
        if let Err(error) =
            held_delivery(&mut tx, worker, session.job_id, session.attempt_id, now).await
        {
            return Err(self.settle_refusal(tx, error).await);
        }
        // As for a fragment: closed while the file was read, it stages nothing.
        session_row(&mut tx, worker, session_id).await?;
        sqlx::query(
            "UPDATE worker_upload_session SET staged_at = ? \
             WHERE id = ? AND staged_at IS NULL AND received_bytes = declared_size \
               AND closed_at IS NULL",
        )
        .bind(now)
        .bind(session_id.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(staged)
    }

    /// Closes a session for good: no call finds it again, and the cleanup
    /// deletes its file if the caller does not.
    async fn close_delivery(&self, session_id: Uuid) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        sqlx::query(
            "UPDATE worker_upload_session SET closed_at = ? WHERE id = ? AND closed_at IS NULL",
        )
        .bind(now_ms())
        .bind(session_id.to_string())
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Drops a session and its file: the file first, then the row, which is
    /// kept while the file will not go so that something still remembers it.
    /// The caller holds the session's lock; true once both are gone, when the
    /// caller may forget the lock too.
    pub(super) async fn drop_delivery(&self, session_id: Uuid, path: &std::path::Path) -> bool {
        if !staging_is_gone(path, session_id).await {
            return false;
        }
        let _writer = self.db.writer_guard().await;
        match sqlx::query("DELETE FROM worker_upload_session WHERE id = ?")
            .bind(session_id.to_string())
            .execute(self.db.pool())
            .await
        {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(%error, session = %session_id, "cannot close a delivery session");
                false
            }
        }
    }
}

/// Writes `bytes` at `offset` of `path`, creating the file and its folder,
/// and syncs them before the session moves.
async fn write_at(path: &std::path::Path, offset: i64, bytes: &[u8]) -> Result<(), ServiceError> {
    use tokio::io::{AsyncSeekExt, AsyncWriteExt};
    let unavailable = |error: std::io::Error| {
        tracing::error!(%error, "cannot write a delivered fragment");
        ServiceError::Unavailable
    };
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(unavailable)?;
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .await
        .map_err(unavailable)?;
    file.seek(std::io::SeekFrom::Start(u64::try_from(offset).unwrap_or(0)))
        .await
        .map_err(unavailable)?;
    file.write_all(bytes).await.map_err(unavailable)?;
    // Flushed first: tokio's `sync_data` keeps the error of a write still in
    // flight for the next call and answers success, which would confirm a
    // fragment the disk refused.
    file.flush().await.map_err(unavailable)?;
    file.sync_data().await.map_err(unavailable)
}
