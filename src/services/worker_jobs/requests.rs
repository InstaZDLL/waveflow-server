//! What a member asks for (RFC-033 decision 4). A request is not the job: two
//! members asking for one record make two requests on one job, and a member
//! withdraws their request, never the job.

use super::grants::policy_of;
use super::publication::delivery_of;
use super::*;

/// A request a member makes.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewRequest {
    pub library_id: Uuid,
    /// A job kind the library offers, such as `acquire.release`.
    pub kind: String,
    /// The MusicBrainz release group asked for.
    pub release_group_mbid: Uuid,
    /// The edition, when the member chose one. Without it the request joins
    /// a live job for an edition of that group only when there is exactly
    /// one, and otherwise waits for the edition to be chosen at approval.
    #[serde(default)]
    pub release_mbid: Option<Uuid>,
    /// What the member was looking at, shown in the review and their own
    /// list; nothing is decided on it.
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub note: String,
}

/// The job behind a request, as the member who made it follows it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RequestJob {
    pub id: Uuid,
    /// `pending` (awaiting a decision), `queued`, `claimed`, `delivering`,
    /// `publishing`, then how it ended: `succeeded`, `not_found`, `failed`,
    /// `refused`, `cancelled`, `expired`, `merged`.
    pub state: String,
    /// The edition frozen at approval, once there is one.
    pub release_mbid: Option<Uuid>,
    /// What a heartbeat last said the worker was doing.
    pub phase: Option<String>,
    pub error_code: Option<String>,
    /// Once the worker's manifest was accepted: what it delivered of the
    /// edition, "4 of 12" with the missing tracks named.
    pub delivery: Option<JobDelivery>,
}

/// A page of a member's requests.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RequestPage {
    pub requests: Vec<WorkerRequestView>,
    /// Pass it back as `cursor` for the next page; `null` on the last.
    pub next_cursor: Option<String>,
}

/// A member's request, with the job it follows.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct WorkerRequestView {
    pub id: Uuid,
    pub library_id: Uuid,
    pub kind: String,
    pub release_group_mbid: Option<Uuid>,
    pub release_mbid: Option<Uuid>,
    pub title: String,
    pub artist: String,
    pub note: String,
    pub created_at: i64,
    /// When the member withdrew it; `null` while it stands.
    pub withdrawn_at: Option<i64>,
    pub job: RequestJob,
}

macro_rules! request_select {
    () => {
        "SELECT r.id, r.library_id, r.kind, r.release_group_mbid, r.release_mbid, r.title, \
                r.artist, r.note, r.created_at, r.withdrawn_at, j.id AS job_id, \
                j.state AS job_state, j.release_mbid AS job_release_mbid, \
                j.progress_phase AS job_phase, j.error_code AS job_error_code \
         FROM worker_request r JOIN worker_job j ON j.id = r.job_id "
    };
}

impl DomainServices {
    /// Records a member's request, joining the live job for the same subject
    /// or opening one, `pending` until an owner or a manager decides it.
    pub async fn create_worker_request(
        &self,
        user_id: Uuid,
        request: NewRequest,
    ) -> Result<WorkerRequestView, JobError> {
        if !OFFERED_JOB_KINDS.contains(&request.kind.as_str()) {
            return Err(ServiceError::Invalid.into());
        }
        let title = display_text(&request.title, TEXT_MAX_CHARS)?;
        let artist = display_text(&request.artist, TEXT_MAX_CHARS)?;
        let note = note_text(&request.note)?;
        let library_id = request.library_id;
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let member: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM library_member m JOIN account a ON a.id = m.user_id \
             WHERE m.library_id = ? AND m.user_id = ? AND a.disabled = 0",
        )
        .bind(library_id.to_string())
        .bind(user_id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if member.is_none() {
            return Err(ServiceError::NotFound.into());
        }
        let policy = policy_of(&mut tx, library_id, &request.kind).await?;
        if policy == "off" {
            return Err(JobError::KindOff);
        }
        let live: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM worker_request r JOIN worker_job j ON j.id = r.job_id \
             WHERE r.user_id = ? AND r.library_id = ? AND r.withdrawn_at IS NULL \
               AND j.state IN ('pending', 'queued', 'claimed', 'delivering', 'publishing')",
        )
        .bind(user_id.to_string())
        .bind(library_id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if live >= MAX_LIVE_REQUESTS {
            return Err(JobError::RequestLimit);
        }
        let group = request.release_group_mbid;
        let job_id = match request.release_mbid {
            Some(release) => {
                let job = live_job(
                    &mut tx,
                    &request.kind,
                    library_id,
                    &format!("release:{release}"),
                )
                .await?;
                if let Some(job) = job {
                    // An edition is one record's: a request naming it under
                    // another group does not join the job that fetches it.
                    let job_group: Option<String> = sqlx::query_scalar(
                        "SELECT release_group_mbid FROM worker_job WHERE id = ?",
                    )
                    .bind(job.to_string())
                    .fetch_one(&mut *tx)
                    .await?;
                    if job_group.as_deref() != Some(group.to_string().as_str()) {
                        return Err(ServiceError::Invalid.into());
                    }
                }
                job
            }
            None => {
                // One live edition of the group: the request joins it. None
                // or several: it waits on the group's own job until the
                // edition is chosen. Only jobs that name an edition count.
                let editions: Vec<String> = sqlx::query_scalar(
                    "SELECT id FROM worker_job \
                     WHERE kind = ? AND library_id = ? AND release_group_mbid = ? \
                       AND release_mbid IS NOT NULL \
                       AND state IN ('pending', 'queued', 'claimed', 'delivering', 'publishing')",
                )
                .bind(&request.kind)
                .bind(library_id.to_string())
                .bind(group.to_string())
                .fetch_all(&mut *tx)
                .await?;
                match editions.as_slice() {
                    [only] => Some(parse_id(only)?),
                    _ => {
                        live_job(
                            &mut tx,
                            &request.kind,
                            library_id,
                            &format!("release-group:{group}"),
                        )
                        .await?
                    }
                }
            }
        };
        let job_id = match job_id {
            Some(job_id) => {
                let already: Option<i64> = sqlx::query_scalar(
                    "SELECT 1 FROM worker_request \
                     WHERE job_id = ? AND user_id = ? AND withdrawn_at IS NULL",
                )
                .bind(job_id.to_string())
                .bind(user_id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
                if already.is_some() {
                    return Err(ServiceError::Conflict.into());
                }
                job_id
            }
            None => {
                let job_id = Uuid::new_v4();
                let subject = match request.release_mbid {
                    Some(release) => format!("release:{release}"),
                    None => format!("release-group:{group}"),
                };
                sqlx::query(
                    "INSERT INTO worker_job \
                       (id, kind, library_id, subject, release_group_mbid, release_mbid, state, \
                        created_at, updated_at) \
                     VALUES (?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
                )
                .bind(job_id.to_string())
                .bind(&request.kind)
                .bind(library_id.to_string())
                .bind(&subject)
                .bind(group.to_string())
                .bind(request.release_mbid.map(|id| id.to_string()))
                .bind(now)
                .bind(now)
                .execute(&mut *tx)
                .await?;
                job_event(
                    &mut tx,
                    job_id,
                    "created",
                    JobActor::account(user_id),
                    serde_json::json!({ "subject": subject }),
                    now,
                )
                .await?;
                job_id
            }
        };
        let request_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO worker_request \
               (id, job_id, user_id, library_id, kind, release_group_mbid, release_mbid, title, \
                artist, note, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(request_id.to_string())
        .bind(job_id.to_string())
        .bind(user_id.to_string())
        .bind(library_id.to_string())
        .bind(&request.kind)
        .bind(group.to_string())
        .bind(request.release_mbid.map(|id| id.to_string()))
        .bind(&title)
        .bind(&artist)
        .bind(&note)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        job_event(
            &mut tx,
            job_id,
            "request_attached",
            JobActor::account(user_id),
            serde_json::json!({ "request_id": request_id }),
            now,
        )
        .await?;
        let view = read_request(&mut tx, user_id, request_id).await?;
        tx.commit().await?;
        drop(_writer);
        // A library that approves on its own queues a job naming its edition
        // as soon as the edition is read; the request is answered first.
        if policy == "auto" && view.job.state == "pending" {
            self.spawn_automatic_approvals();
        }
        Ok(view)
    }

    /// The member's own requests, the newest first, each with its job, a
    /// page at a time. Only in the libraries they still belong to: one they
    /// left tells them nothing more of what became of its jobs.
    pub async fn worker_requests(
        &self,
        user_id: Uuid,
        page: Page,
    ) -> Result<RequestPage, ServiceError> {
        let (after_at, after_id) = page.after_bounds();
        let mut read = self.db.pool().begin().await?;
        let rows = sqlx::query(concat!(
            request_select!(),
            "WHERE r.user_id = ? \
               AND EXISTS (SELECT 1 FROM library_member m \
                           WHERE m.library_id = r.library_id AND m.user_id = r.user_id) \
               AND (? IS NULL OR r.created_at < ? OR (r.created_at = ? AND r.id > ?)) \
             ORDER BY r.created_at DESC, r.id LIMIT ?"
        ))
        .bind(user_id.to_string())
        .bind(after_at)
        .bind(after_at)
        .bind(after_at)
        .bind(after_id)
        .bind(page.limit + 1)
        .fetch_all(&mut *read)
        .await?;
        let mut requests = rows
            .into_iter()
            .map(request_from_row)
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = page.next(&mut requests, |request| (request.created_at, request.id));
        // In the same read as the jobs' states, so a job never shows a
        // manifest its state says was not accepted yet.
        for request in &mut requests {
            request.job.delivery = delivery_of(&mut read, request.job.id).await?;
        }
        read.commit().await?;
        Ok(RequestPage {
            requests,
            next_cursor,
        })
    }

    /// Withdraws a member's request, in a library they still belong to. A job
    /// left with no standing request before any worker first claimed it is
    /// cancelled; once claimed, it runs on for the library — requeued or not —
    /// and only an owner or a manager can stop it.
    pub async fn withdraw_worker_request(
        &self,
        user_id: Uuid,
        request_id: Uuid,
    ) -> Result<(), ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let job: Option<String> = sqlx::query_scalar(
            "UPDATE worker_request SET withdrawn_at = ? \
             WHERE id = ? AND user_id = ? AND withdrawn_at IS NULL \
               AND EXISTS (SELECT 1 FROM library_member m \
                           WHERE m.library_id = worker_request.library_id \
                             AND m.user_id = worker_request.user_id) \
             RETURNING job_id",
        )
        .bind(now)
        .bind(request_id.to_string())
        .bind(user_id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let Some(job) = job else {
            return Err(ServiceError::NotFound);
        };
        let job_id = parse_id(&job)?;
        job_event(
            &mut tx,
            job_id,
            "request_withdrawn",
            JobActor::account(user_id),
            serde_json::json!({ "request_id": request_id }),
            now,
        )
        .await?;
        abandon_if_unrequested(
            &mut tx,
            job_id,
            JobActor::account(user_id),
            serde_json::json!({}),
            now,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// The live job of a kind, library and subject, if there is one.
pub(super) async fn live_job(
    connection: &mut SqliteConnection,
    kind: &str,
    library_id: Uuid,
    subject: &str,
) -> Result<Option<Uuid>, ServiceError> {
    let id: Option<String> = sqlx::query_scalar(
        "SELECT id FROM worker_job WHERE kind = ? AND library_id = ? AND subject = ? \
           AND state IN ('pending', 'queued', 'claimed', 'delivering', 'publishing')",
    )
    .bind(kind)
    .bind(library_id.to_string())
    .bind(subject)
    .fetch_optional(connection)
    .await?;
    id.as_deref().map(parse_id).transpose()
}

async fn read_request(
    connection: &mut SqliteConnection,
    user_id: Uuid,
    request_id: Uuid,
) -> Result<WorkerRequestView, ServiceError> {
    let row = sqlx::query(concat!(
        request_select!(),
        "WHERE r.id = ? AND r.user_id = ?"
    ))
    .bind(request_id.to_string())
    .bind(user_id.to_string())
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    let mut view = request_from_row(row)?;
    view.job.delivery = delivery_of(connection, view.job.id).await?;
    Ok(view)
}

pub(super) fn optional_id(value: Option<String>) -> Result<Option<Uuid>, ServiceError> {
    value.as_deref().map(parse_id).transpose()
}

fn request_from_row(row: sqlx::sqlite::SqliteRow) -> Result<WorkerRequestView, ServiceError> {
    Ok(WorkerRequestView {
        id: parse_id(&row.try_get::<String, _>("id")?)?,
        library_id: parse_id(&row.try_get::<String, _>("library_id")?)?,
        kind: row.try_get("kind")?,
        release_group_mbid: optional_id(row.try_get("release_group_mbid")?)?,
        release_mbid: optional_id(row.try_get("release_mbid")?)?,
        title: row.try_get("title")?,
        artist: row.try_get("artist")?,
        note: row.try_get("note")?,
        created_at: row.try_get("created_at")?,
        withdrawn_at: row.try_get("withdrawn_at")?,
        job: RequestJob {
            id: parse_id(&row.try_get::<String, _>("job_id")?)?,
            state: row.try_get("job_state")?,
            release_mbid: optional_id(row.try_get("job_release_mbid")?)?,
            phase: row.try_get("job_phase")?,
            error_code: row.try_get("job_error_code")?,
            delivery: None,
        },
    })
}
