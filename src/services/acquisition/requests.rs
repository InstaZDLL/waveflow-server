//! The acquisition queue: requests, decisions, and the worker's claim/status
//! handshake. The worker is trusted to download; the server owns every fact
//! a client reads.

use std::str::FromStr;

use sqlx::{QueryBuilder, Row, Sqlite};
use uuid::Uuid;

use crate::{
    auth::authentication::now_ms,
    config::AcquisitionQuality,
    services::{DomainServices, LibraryActor, ServiceError},
};

use super::model::{
    AcquisitionQualityState, AcquisitionQuery, AcquisitionReleaseDetail, AcquisitionReleaseGroup,
    AcquisitionRequestItem, AcquisitionRequests, AcquisitionStatus, ApproveAcquisitionRequest,
    CreateAcquisitionRequest,
};
use super::worker::{AcquisitionWorkerJob, WorkerStatus};

const COLUMNS: &str = "r.id, r.library_id, l.name AS library_name, \
     a.username AS requested_by_name, d.username AS decided_by_name, \
     r.release_group_mbid, r.artist, r.title, r.year, r.requested_quality, \
     r.quality, r.status, r.error_code, r.error_detail, r.progress_bytes, \
     r.total_bytes, r.scan_id, r.created_at, r.updated_at, r.decided_at, \
     r.started_at, r.completed_at";
const FROM: &str = " FROM acquisition_request r \
     JOIN library l ON l.id = r.library_id \
     JOIN account a ON a.id = r.requested_by \
     LEFT JOIN account d ON d.id = r.decided_by";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Admin,
    Owner,
    Manager,
    Listener,
}

impl Standing {
    fn may_manage(self) -> bool {
        matches!(self, Self::Admin | Self::Owner | Self::Manager)
    }
}

fn role(value: &str) -> Option<Standing> {
    match value {
        "owner" => Some(Standing::Owner),
        "manager" => Some(Standing::Manager),
        "listener" => Some(Standing::Listener),
        _ => None,
    }
}

impl DomainServices {
    pub async fn acquisition_search(
        &self,
        actor: Uuid,
        query: &str,
    ) -> Result<Vec<AcquisitionReleaseGroup>, ServiceError> {
        self.acquisition.search(actor, query).await
    }

    pub async fn acquisition_release(
        &self,
        actor: Uuid,
        mbid: &str,
    ) -> Result<AcquisitionReleaseDetail, ServiceError> {
        self.acquisition.release(actor, mbid).await
    }

    pub async fn acquisition_cover(
        &self,
        mbid: &str,
        expires: i64,
        signature: &str,
        client_ip: Option<&str>,
    ) -> Result<(String, axum::body::Bytes), ServiceError> {
        if !self
            .acquisition
            .cover_signature_valid(mbid, expires, signature)
        {
            return Err(ServiceError::Forbidden);
        }
        self.acquisition.cover(mbid, client_ip).await
    }

    pub async fn acquisition_settings(&self) -> AcquisitionQualityState {
        self.acquisition.quality_state()
    }

    /// Creates a request for a release group, or returns the active one a
    /// second click would otherwise duplicate.
    pub async fn acquisition_create(
        &self,
        actor: LibraryActor,
        request: CreateAcquisitionRequest,
    ) -> Result<(AcquisitionRequestItem, bool), ServiceError> {
        if !self.acquisition.settings().enabled {
            return Err(ServiceError::Unavailable);
        }
        let _standing = self.acquisition_standing(actor, request.library_id).await?;
        let mbid = canonical_mbid(&request.mbid)?;
        let detail = self.acquisition.release(actor.id, &mbid).await?;

        let settings = self.acquisition.settings();
        let requested_quality = request
            .requested_quality
            .unwrap_or(settings.default_quality);
        if settings.quality_locked && requested_quality != settings.default_quality {
            return Err(ServiceError::Invalid);
        }

        // The writer gate makes the lookup and the insert one decision: two
        // clicks on one card, or two accounts asking together, cannot both
        // create an active row.
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT id FROM acquisition_request \
             WHERE library_id = ? AND release_group_mbid = ? \
               AND status IN ('pending', 'approved', 'acquiring', 'importing') \
             LIMIT 1",
        )
        .bind(request.library_id.to_string())
        .bind(&mbid)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = existing {
            tx.rollback().await?;
            let item = self
                .acquisition_request_row(
                    actor.id,
                    Uuid::parse_str(&id).map_err(|_| ServiceError::Invalid)?,
                )
                .await?;
            return Ok((item, false));
        }

        let id = Uuid::new_v4();
        let now = now_ms();
        sqlx::query(
            "INSERT INTO acquisition_request \
             (id, library_id, requested_by, release_group_mbid, artist, title, year, \
              requested_quality, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
        )
        .bind(id.to_string())
        .bind(request.library_id.to_string())
        .bind(actor.id.to_string())
        .bind(&mbid)
        .bind(&detail.artist)
        .bind(&detail.title)
        .bind(detail.year)
        .bind(requested_quality.as_str())
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        self.acquisition_event(&mut tx, id, "requested", Some(actor.id), None)
            .await?;
        tx.commit().await?;
        Ok((self.acquisition_request_row(actor.id, id).await?, true))
    }

    /// The queue as the caller may see it: their own rows, one library's rows
    /// for its owner/manager, or every row for an instance administrator.
    pub async fn acquisition_requests(
        &self,
        actor: LibraryActor,
        query: AcquisitionQuery,
    ) -> Result<AcquisitionRequests, ServiceError> {
        let limit = query.limit.unwrap_or(50).clamp(1, 100);
        let offset = query.offset.unwrap_or(0).max(0);
        let status = query.status;

        let where_sql = if let Some(library_id) = query.library_id {
            let standing = self.acquisition_standing(actor, library_id).await?;
            if !standing.may_manage() {
                return Err(ServiceError::NotFound);
            }
            format!("r.library_id = '{library_id}'")
        } else if query.all {
            if !self.acquisition_is_admin(actor).await? {
                return Err(ServiceError::NotFound);
            }
            "1 = 1".to_owned()
        } else {
            format!("r.requested_by = '{}'", actor.id)
        };

        let mut page =
            QueryBuilder::<Sqlite>::new(format!("SELECT {COLUMNS}{FROM} WHERE {where_sql}"));
        let mut count =
            QueryBuilder::<Sqlite>::new(format!("SELECT COUNT(*){FROM} WHERE {where_sql}"));
        if let Some(status) = status {
            page.push(" AND r.status = ").push_bind(status.as_str());
            count.push(" AND r.status = ").push_bind(status.as_str());
        }
        page.push(" ORDER BY r.created_at DESC, r.id LIMIT ")
            .push_bind(limit)
            .push(" OFFSET ")
            .push_bind(offset);
        let total: i64 = count.build_query_scalar().fetch_one(self.db.pool()).await?;
        let rows = page.build().fetch_all(self.db.pool()).await?;
        let mut requests = Vec::with_capacity(rows.len());
        for row in rows {
            requests.push(row_to_item(&row)?);
        }
        Ok(AcquisitionRequests { total, requests })
    }

    pub async fn acquisition_request(
        &self,
        actor: LibraryActor,
        id: Uuid,
    ) -> Result<AcquisitionRequestItem, ServiceError> {
        let (requested_by, library_id) = self.acquisition_owner(id).await?;
        if requested_by != actor.id {
            let standing = self.acquisition_standing(actor, library_id).await?;
            if !standing.may_manage() {
                return Err(ServiceError::NotFound);
            }
        }
        self.acquisition_request_row(actor.id, id).await
    }

    pub async fn acquisition_approve(
        &self,
        actor: LibraryActor,
        id: Uuid,
        request: ApproveAcquisitionRequest,
    ) -> Result<AcquisitionRequestItem, ServiceError> {
        let (requested_by, library_id) = self.acquisition_owner(id).await?;
        let _ = requested_by;
        let standing = self.acquisition_standing(actor, library_id).await?;
        if !standing.may_manage() {
            return Err(ServiceError::NotFound);
        }
        let (status, requested_quality): (String, String) = sqlx::query_as(
            "SELECT status, requested_quality FROM acquisition_request WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_one(self.db.pool())
        .await?;
        if status != "pending" {
            return Err(ServiceError::Conflict);
        }
        let requested_quality =
            AcquisitionQuality::from_str(&requested_quality).map_err(|_| ServiceError::Invalid)?;
        let settings = self.acquisition.settings();
        let quality = request.quality.unwrap_or(requested_quality);
        if settings.quality_locked && quality != settings.default_quality {
            return Err(ServiceError::Invalid);
        }
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let updated = sqlx::query(
            "UPDATE acquisition_request SET status = 'approved', quality = ?, \
             decided_by = ?, decided_at = ?, updated_at = ? WHERE id = ? AND status = 'pending'",
        )
        .bind(quality.as_str())
        .bind(actor.id.to_string())
        .bind(now)
        .bind(now)
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(ServiceError::Conflict);
        }
        self.acquisition_event(&mut tx, id, "approved", Some(actor.id), None)
            .await?;
        tx.commit().await?;
        self.acquisition_request_row(actor.id, id).await
    }

    pub async fn acquisition_refuse(
        &self,
        actor: LibraryActor,
        id: Uuid,
    ) -> Result<AcquisitionRequestItem, ServiceError> {
        let (_, library_id) = self.acquisition_owner(id).await?;
        let standing = self.acquisition_standing(actor, library_id).await?;
        if !standing.may_manage() {
            return Err(ServiceError::NotFound);
        }
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let updated = sqlx::query(
            "UPDATE acquisition_request SET status = 'refused', decided_by = ?, \
             decided_at = ?, updated_at = ? WHERE id = ? AND status = 'pending'",
        )
        .bind(actor.id.to_string())
        .bind(now)
        .bind(now)
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(ServiceError::Conflict);
        }
        self.acquisition_event(&mut tx, id, "refused", Some(actor.id), None)
            .await?;
        tx.commit().await?;
        self.acquisition_request_row(actor.id, id).await
    }

    pub async fn acquisition_cancel(
        &self,
        actor: LibraryActor,
        id: Uuid,
    ) -> Result<(), ServiceError> {
        let (requested_by, library_id) = self.acquisition_owner(id).await?;
        if requested_by != actor.id {
            let standing = self.acquisition_standing(actor, library_id).await?;
            if !standing.may_manage() {
                return Err(ServiceError::NotFound);
            }
        }
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let updated = sqlx::query(
            "UPDATE acquisition_request SET status = 'cancelled', updated_at = ? \
             WHERE id = ? AND status IN ('pending', 'approved')",
        )
        .bind(now)
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(ServiceError::Conflict);
        }
        self.acquisition_event(&mut tx, id, "cancelled", Some(actor.id), None)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Takes one approved request for a worker. The lease is the worker's
    /// promise to report; once it expires, another worker may take the row.
    pub async fn acquisition_claim(
        &self,
        worker_id: &str,
    ) -> Result<Option<AcquisitionWorkerJob>, ServiceError> {
        let settings = self.acquisition.settings();
        let now = now_ms();
        let lease_until = now + i64::try_from(settings.lease.as_millis()).unwrap_or(i64::MAX);
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let row = sqlx::query(
            "SELECT r.id, r.library_id, r.release_group_mbid, r.artist, r.title, r.year, \
                    r.requested_quality, r.quality, l.root_path \
             FROM acquisition_request r JOIN library l ON l.id = r.library_id \
             WHERE (r.status = 'approved' \
                    AND (r.lease_expires_at IS NULL OR r.lease_expires_at < ?)) \
                OR (r.status IN ('acquiring', 'importing') \
                    AND r.lease_expires_at IS NOT NULL AND r.lease_expires_at < ?) \
             ORDER BY r.created_at LIMIT 1",
        )
        .bind(now)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = row else {
            tx.rollback().await?;
            return Ok(None);
        };
        let id: String = row.try_get("id")?;
        let updated = sqlx::query(
            "UPDATE acquisition_request SET status = 'acquiring', worker_id = ?, \
             claimed_at = ?, lease_expires_at = ?, started_at = COALESCE(started_at, ?), \
             updated_at = ? WHERE id = ? \
               AND (status = 'approved' OR (status IN ('acquiring', 'importing') \
                    AND lease_expires_at IS NOT NULL AND lease_expires_at < ?))",
        )
        .bind(worker_id)
        .bind(now)
        .bind(lease_until)
        .bind(now)
        .bind(now)
        .bind(&id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(None);
        }
        let id = Uuid::parse_str(&id).map_err(|_| ServiceError::Invalid)?;
        self.acquisition_event(&mut tx, id, "claimed", None, Some(worker_id))
            .await?;
        let quality = row
            .try_get::<Option<String>, _>("quality")?
            .or_else(|| {
                row.try_get::<Option<String>, _>("requested_quality")
                    .ok()
                    .flatten()
            })
            .and_then(|value| AcquisitionQuality::from_str(&value).ok())
            .unwrap_or(settings.default_quality);
        let job = AcquisitionWorkerJob {
            id,
            library_id: Uuid::parse_str(row.try_get("library_id")?)
                .map_err(|_| ServiceError::Invalid)?,
            library_root: row.try_get("root_path")?,
            release_group_mbid: row.try_get("release_group_mbid")?,
            artist: row.try_get("artist")?,
            title: row.try_get("title")?,
            year: row.try_get("year")?,
            quality,
            lease_seconds: i64::try_from(settings.lease.as_secs()).unwrap_or(300),
        };
        tx.commit().await?;
        Ok(Some(job))
    }

    pub async fn acquisition_heartbeat(
        &self,
        worker_id: &str,
        id: Uuid,
        progress_bytes: Option<i64>,
        total_bytes: Option<i64>,
    ) -> Result<(), ServiceError> {
        let now = now_ms();
        let lease_until =
            now + i64::try_from(self.acquisition.settings().lease.as_millis()).unwrap_or(i64::MAX);
        let _writer = self.db.writer_guard().await;
        // A heartbeat carries live progress; `None` means the downloader had
        // no number this round, so the last known value stands.
        let updated = sqlx::query(
            "UPDATE acquisition_request SET lease_expires_at = ?, updated_at = ?, \
             progress_bytes = COALESCE(?, progress_bytes), \
             total_bytes = COALESCE(?, total_bytes) \
             WHERE id = ? AND worker_id = ? AND status IN ('acquiring', 'importing')",
        )
        .bind(lease_until)
        .bind(now)
        .bind(progress_bytes)
        .bind(total_bytes)
        .bind(id.to_string())
        .bind(worker_id)
        .execute(self.db.pool())
        .await?;
        if updated.rows_affected() == 0 {
            return Err(ServiceError::NotFound);
        }
        Ok(())
    }

    pub async fn acquisition_worker_status(
        &self,
        worker_id: &str,
        id: Uuid,
        report: WorkerStatus,
    ) -> Result<(), ServiceError> {
        if !matches!(
            report.status,
            AcquisitionStatus::Acquiring
                | AcquisitionStatus::Importing
                | AcquisitionStatus::Completed
                | AcquisitionStatus::NotFound
                | AcquisitionStatus::Failed
        ) {
            return Err(ServiceError::Invalid);
        }
        if !report
            .imported_paths
            .iter()
            .all(|path| safe_relative_path(path))
        {
            return Err(ServiceError::Invalid);
        }
        let now = now_ms();
        let terminal = report.status.is_decided();
        let detail = serde_json::json!({
            "status": report.status.as_str(),
            "progress_bytes": report.progress_bytes,
            "total_bytes": report.total_bytes,
            "error_code": report.error_code,
            "error_detail": report.error_detail,
            "imported_paths": report.imported_paths,
        })
        .to_string();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let current: Option<(String, String)> = sqlx::query_as(
            "SELECT library_id, status FROM acquisition_request WHERE id = ? AND worker_id = ? \
             AND status IN ('acquiring', 'importing')",
        )
        .bind(id.to_string())
        .bind(worker_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((library_id, current_status)) = current else {
            tx.rollback().await?;
            return Err(ServiceError::NotFound);
        };
        let updated = sqlx::query(
            "UPDATE acquisition_request SET status = ?, \
             progress_bytes = COALESCE(?, progress_bytes), total_bytes = COALESCE(?, total_bytes), \
             error_code = ?, error_detail = ?, completed_at = CASE WHEN ? THEN ? ELSE completed_at END, \
             updated_at = ? WHERE id = ? AND worker_id = ? AND status IN ('acquiring', 'importing')",
        )
        .bind(report.status.as_str())
        .bind(report.progress_bytes)
        .bind(report.total_bytes)
        .bind(&report.error_code)
        .bind(&report.error_detail)
        .bind(i64::from(terminal))
        .bind(now)
        .bind(now)
        .bind(id.to_string())
        .bind(worker_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(ServiceError::Conflict);
        }
        // The web client polls the queue, so a repeated status carrying only
        // new bytes is not history worth recording every few seconds. The
        // event trail keeps the transitions and the terminal report.
        if terminal || report.status.as_str() != current_status {
            self.acquisition_event(&mut tx, id, "status", None, Some(detail.as_str()))
                .await?;
        }
        tx.commit().await?;
        // The scan job takes the writer gate again; do not hold it while it
        // does, or the status call would wait for itself.
        drop(_writer);

        if report.status == AcquisitionStatus::Completed {
            let library_id = Uuid::parse_str(&library_id).map_err(|_| ServiceError::Invalid)?;
            match self.start_acquisition_scan(library_id).await {
                Ok(scan_id) => {
                    let _ = sqlx::query("UPDATE acquisition_request SET scan_id = ? WHERE id = ?")
                        .bind(scan_id.to_string())
                        .bind(id.to_string())
                        .execute(self.db.pool())
                        .await;
                }
                Err(error) => {
                    tracing::warn!(%id, %library_id, %error, "acquisition completed but the scan could not be queued");
                }
            }
        }
        Ok(())
    }

    async fn acquisition_owner(&self, id: Uuid) -> Result<(Uuid, Uuid), ServiceError> {
        let row =
            sqlx::query("SELECT requested_by, library_id FROM acquisition_request WHERE id = ?")
                .bind(id.to_string())
                .fetch_optional(self.db.pool())
                .await?
                .ok_or(ServiceError::NotFound)?;
        Ok((
            Uuid::parse_str(row.try_get("requested_by")?).map_err(|_| ServiceError::NotFound)?,
            Uuid::parse_str(row.try_get("library_id")?).map_err(|_| ServiceError::NotFound)?,
        ))
    }

    async fn acquisition_request_row(
        &self,
        _actor: Uuid,
        id: Uuid,
    ) -> Result<AcquisitionRequestItem, ServiceError> {
        let mut query =
            QueryBuilder::<Sqlite>::new(format!("SELECT {COLUMNS}{FROM} WHERE r.id = "));
        query.push_bind(id.to_string());
        let row = query
            .build()
            .fetch_optional(self.db.pool())
            .await?
            .ok_or(ServiceError::NotFound)?;
        row_to_item(&row)
    }

    async fn acquisition_standing(
        &self,
        actor: LibraryActor,
        library_id: Uuid,
    ) -> Result<Standing, ServiceError> {
        let row = sqlx::query(
            "SELECT (SELECT role FROM library_member WHERE library_id = l.id AND user_id = ?) AS role, \
                    EXISTS (SELECT 1 FROM account a WHERE a.id = ? AND a.role = 'admin' AND a.disabled = 0) AS admin \
             FROM library l WHERE l.id = ?",
        )
        .bind(actor.id.to_string())
        .bind(actor.id.to_string())
        .bind(library_id.to_string())
        .fetch_optional(self.db.pool())
        .await?
        .ok_or(ServiceError::NotFound)?;
        if actor.admin_credential && row.try_get::<i64, _>("admin")? != 0 {
            return Ok(Standing::Admin);
        }
        row.try_get::<Option<String>, _>("role")?
            .as_deref()
            .and_then(role)
            .ok_or(ServiceError::NotFound)
    }

    async fn acquisition_is_admin(&self, actor: LibraryActor) -> Result<bool, ServiceError> {
        if !actor.admin_credential {
            return Ok(false);
        }
        let admin: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM account WHERE id = ? AND role = 'admin' AND disabled = 0)",
        )
        .bind(actor.id.to_string())
        .fetch_one(self.db.pool())
        .await?;
        Ok(admin != 0)
    }

    async fn acquisition_event(
        &self,
        tx: &mut sqlx::Transaction<'_, Sqlite>,
        request_id: Uuid,
        kind: &str,
        actor_id: Option<Uuid>,
        detail_json: Option<&str>,
    ) -> Result<(), ServiceError> {
        sqlx::query(
            "INSERT INTO acquisition_event (id, request_id, at, kind, actor_id, detail_json) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(request_id.to_string())
        .bind(now_ms())
        .bind(kind)
        .bind(actor_id.map(|id| id.to_string()))
        .bind(detail_json)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

fn row_to_item(row: &sqlx::sqlite::SqliteRow) -> Result<AcquisitionRequestItem, ServiceError> {
    let requested_quality = AcquisitionQuality::from_str(row.try_get("requested_quality")?)
        .map_err(|_| ServiceError::Invalid)?;
    let quality = row
        .try_get::<Option<String>, _>("quality")?
        .map(|value| AcquisitionQuality::from_str(&value))
        .transpose()
        .map_err(|_| ServiceError::Invalid)?;
    let status =
        AcquisitionStatus::from_str(row.try_get("status")?).map_err(|_| ServiceError::Invalid)?;
    let scan_id = row
        .try_get::<Option<String>, _>("scan_id")?
        .map(|value| Uuid::parse_str(&value))
        .transpose()
        .map_err(|_| ServiceError::Invalid)?;
    Ok(AcquisitionRequestItem {
        id: Uuid::parse_str(row.try_get("id")?).map_err(|_| ServiceError::Invalid)?,
        library_id: Uuid::parse_str(row.try_get("library_id")?)
            .map_err(|_| ServiceError::Invalid)?,
        library_name: row.try_get("library_name")?,
        requested_by: row.try_get("requested_by_name")?,
        decided_by: row.try_get("decided_by_name")?,
        release_group_mbid: row.try_get("release_group_mbid")?,
        artist: row.try_get("artist")?,
        title: row.try_get("title")?,
        year: row.try_get("year")?,
        requested_quality,
        quality,
        status,
        error_code: row.try_get("error_code")?,
        error_detail: row.try_get("error_detail")?,
        progress_bytes: row.try_get("progress_bytes")?,
        total_bytes: row.try_get("total_bytes")?,
        scan_id,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        decided_at: row.try_get("decided_at")?,
        started_at: row.try_get("started_at")?,
        completed_at: row.try_get("completed_at")?,
    })
}

fn canonical_mbid(value: &str) -> Result<String, ServiceError> {
    Uuid::parse_str(value.trim())
        .map(|id| id.hyphenated().to_string())
        .map_err(|_| ServiceError::Invalid)
}

fn safe_relative_path(value: &str) -> bool {
    if value.is_empty() || value.len() > 4096 {
        return false;
    }
    let path = std::path::Path::new(value);
    !path.is_absolute()
        && path.components().all(|component| {
            !matches!(
                component,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
}
