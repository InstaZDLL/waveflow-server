//! Accepting a `succeeded` report's manifest: the point of decision of
//! RFC-033 decision 6.

use super::super::delivery::{delivery_relative, held_delivery};
use super::*;
use crate::services::uploads::relative_final;
use crate::storage::database::WorkerIdentity;

impl DomainServices {
    /// Accepts a `succeeded` report's manifest and moves the job to
    /// `publishing`, in the report's transaction: the point of decision of
    /// RFC-033 decision 6. A revocation is ordered against it by the writer
    /// gate, and each order has one outcome: before it, the check below
    /// refuses and the attempt's files go; after it, the manifest publishes.
    pub(in crate::services::worker_jobs) async fn enter_publishing(
        &self,
        mut tx: sqlx::Transaction<'_, sqlx::Sqlite>,
        worker: &WorkerIdentity,
        job_id: Uuid,
        attempt_id: Uuid,
        report: &JobReport,
        now: i64,
    ) -> Result<ReportAnswer, JobError> {
        if let Err(error) = held_delivery(&mut tx, worker, job_id, attempt_id, now).await {
            return Err(self.settle_refusal(tx, error).await);
        }
        let manifest = report.manifest.as_deref().unwrap_or_default();
        let tracks: std::collections::HashSet<Uuid> = frozen_tracks(&mut tx, job_id)
            .await?
            .into_iter()
            .map(|track| track.track_mbid)
            .collect();
        let library_id: String =
            sqlx::query_scalar("SELECT library_id FROM worker_job WHERE id = ?")
                .bind(job_id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        let mut named = std::collections::HashSet::new();
        let mut sessions = std::collections::HashSet::new();
        let mut held = std::collections::HashSet::new();
        // The bytes each entry names: a staged file and a track the library
        // holds can be the same file, which is delivered once.
        let mut files = std::collections::HashSet::new();
        for (position, entry) in manifest.iter().enumerate() {
            // A track of the frozen tracklist, and no track twice.
            if !tracks.contains(&entry.track_mbid) || !named.insert(entry.track_mbid) {
                return Err(ServiceError::Invalid.into());
            }
            let insert = sqlx::query(
                "INSERT INTO worker_publication_file \
                   (job_id, track_mbid, position, session_id, staged_path, relative_path, \
                    full_hash, track_id) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(job_id.to_string())
            .bind(entry.track_mbid.to_string())
            .bind(position as i64);
            match (entry.session_id, entry.track_id) {
                (Some(session_id), None) => {
                    // Staged by this attempt, still open, and listed once.
                    let row = sqlx::query(
                        "SELECT declared_hash, extension FROM worker_upload_session \
                         WHERE id = ? AND job_id = ? AND attempt_id = ? AND worker_id = ? \
                           AND closed_at IS NULL AND staged_at IS NOT NULL",
                    )
                    .bind(session_id.to_string())
                    .bind(job_id.to_string())
                    .bind(attempt_id.to_string())
                    .bind(worker.id.to_string())
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(row) = row.filter(|_| sessions.insert(session_id)) else {
                        return Err(ServiceError::Invalid.into());
                    };
                    let hash: String = row.try_get("declared_hash")?;
                    let extension: String = row.try_get("extension")?;
                    if !files.insert(hash.clone()) {
                        return Err(ServiceError::Invalid.into());
                    }
                    insert
                        .bind(session_id.to_string())
                        .bind(delivery_relative(session_id, &extension))
                        .bind(relative_final(&hash, &extension))
                        .bind(&hash)
                        .bind(None::<String>)
                        .execute(&mut *tx)
                        .await?;
                }
                (None, Some(track_id)) => {
                    // A track this library holds, available, and listed once.
                    let present: Option<String> = sqlx::query_scalar(
                        "SELECT full_hash FROM track \
                         WHERE id = ? AND library_id = ? AND is_available = 1",
                    )
                    .bind(track_id.to_string())
                    .bind(&library_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(hash) = present.filter(|_| held.insert(track_id)) else {
                        return Err(ServiceError::Invalid.into());
                    };
                    if !files.insert(hash.clone()) {
                        return Err(ServiceError::Invalid.into());
                    }
                    insert
                        .bind(None::<String>)
                        .bind(None::<String>)
                        .bind(None::<String>)
                        .bind(&hash)
                        .bind(track_id.to_string())
                        .execute(&mut *tx)
                        .await?;
                }
                _ => return Err(ServiceError::Invalid.into()),
            }
        }
        sqlx::query(
            "UPDATE worker_job SET state = 'publishing', reported_attempt_id = ?, report_json = ?, \
               lease_expires_at = NULL, error_code = NULL, error_detail = ?, updated_at = MAX(updated_at + 1, ?) \
             WHERE id = ? AND state IN ('claimed', 'delivering')",
        )
        .bind(attempt_id.to_string())
        .bind(serde_json::to_string(report).map_err(|_| ServiceError::Invalid)?)
        .bind(&report.detail)
        .bind(now)
        .bind(job_id.to_string())
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "publishing",
            JobActor::worker(worker.id, &attempt_id.to_string()),
            serde_json::json!({ "delivered": manifest.len(), "total": tracks.len() }),
            now,
        )
        .await?;
        tx.commit().await?;
        // What the attempt staged and left out of the manifest goes; what it
        // listed is published.
        self.spawn_delivery_cleanup();
        self.spawn_publications(false);
        Ok(ReportAnswer {
            job_id,
            state: "publishing".to_owned(),
        })
    }
}
