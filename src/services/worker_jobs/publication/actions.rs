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
               updated_at = ? \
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
    /// paths are deleted, unless a track of the library holds one by now, and
    /// its staged files go with its sessions; the job ends `failed` with
    /// `publication_abandoned`. Nothing of it was ever visible.
    pub async fn abandon_publication(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        job_id: Uuid,
    ) -> Result<JobSummary, ServiceError> {
        // No publication runs while this one is taken apart.
        let _running = self.publications.running.clone().lock_owned().await;
        let (root, moved) = {
            let mut connection = self.db.pool().acquire().await?;
            blocked_publication(&mut connection, actor_id, library_id, job_id).await?;
            let root: String = sqlx::query_scalar("SELECT root_path FROM library WHERE id = ?")
                .bind(library_id.to_string())
                .fetch_one(&mut *connection)
                .await?;
            let moved: Vec<String> = sqlx::query_scalar(
                "SELECT f.relative_path FROM worker_publication_file f \
                 WHERE f.job_id = ? AND f.renamed = 1 \
                   AND NOT EXISTS (SELECT 1 FROM track t \
                                   WHERE t.library_id = ? AND t.relative_path = f.relative_path)",
            )
            .bind(job_id.to_string())
            .bind(library_id.to_string())
            .fetch_all(&mut *connection)
            .await?;
            (std::path::PathBuf::from(root), moved)
        };
        // The files first: one that will not go leaves the job blocked, and
        // the owner or manager can abandon it again.
        for relative in &moved {
            match tokio::fs::remove_file(root.join(relative)).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(%error, job = %job_id, "cannot delete a file of an abandoned publication");
                    return Err(ServiceError::Unavailable);
                }
            }
        }
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let blocked = blocked_publication(&mut tx, actor_id, library_id, job_id).await?;
        sqlx::query(
            "UPDATE worker_job SET state = 'failed', error_code = 'publication_abandoned', \
               error_detail = ?, publication_blocked = NULL, publication_blocked_at = NULL, \
               decided_by = ?, decided_at = ?, finished_at = ?, updated_at = ? \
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
