//! The work external workers do (RFC-033 decisions 3 to 5), on three
//! surfaces: a library's owner or manager grants workers, sets what each kind
//! of job needs and decides the jobs; a member asks and follows their
//! requests; a worker claims, heartbeats and reports.
//!
//! Every refusal about a library the caller does not steward answers 404, as
//! everywhere else: whether the library exists is not theirs to learn.

use super::*;
use crate::services::{
    DeliveryOffers, DeliverySession, DeliveryVerdict, HeartbeatAnswer, JobDetail, JobPage,
    JobPolicy, JobProgress, JobReport, JobSummary, LibraryWorker, NewRequest, Page, ReportAnswer,
    RequestCapabilities, RequestPage, StagedFile, WorkerJob, WorkerRequestView,
};

/// What a library grants a worker.
#[derive(Debug, Deserialize, ToSchema)]
pub struct GrantWorkerRequest {
    /// The library capabilities granted, from `catalog:read`, `audio:read`,
    /// `library:deliver`, `request:create` and `job:<kind>`. An empty list
    /// withdraws the grant.
    pub capabilities: Vec<String>,
    /// The grant as the caller last read it, the `granted` of the worker.
    /// When it is given and is no longer what the library grants, nothing is
    /// written and the answer is 412: the grant is replaced whole, and one
    /// built on an old reading would hand back what was taken away since.
    /// Left out, the grant is replaced whatever it was.
    #[serde(default)]
    pub expected: Option<Vec<String>>,
}

/// The policies to set; a kind left out keeps its own.
#[derive(Debug, Deserialize, ToSchema)]
pub struct JobPoliciesRequest {
    pub policies: Vec<JobPolicy>,
}

/// Which jobs to list.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct JobListQuery {
    /// Only the jobs in this state, such as `pending`.
    #[serde(default)]
    pub state: Option<String>,
    /// How many jobs, from one to two hundred; a hundred when absent.
    #[serde(default)]
    pub limit: Option<i64>,
    /// The `next_cursor` of the page before.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Which page of the caller's requests.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct RequestListQuery {
    /// How many requests, from one to two hundred; a hundred when absent.
    #[serde(default)]
    pub limit: Option<i64>,
    /// The `next_cursor` of the page before.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// An approval. A release job needs its edition, named by its MusicBrainz
/// identifier; without one, the edition the request named. The server reads
/// its tracklist from MusicBrainz: the worker fetches that edition, and a
/// delivery is checked against that tracklist.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ApproveJobRequest {
    #[serde(default)]
    pub release_mbid: Option<Uuid>,
}

/// A claim.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ClaimJobsRequest {
    /// The kinds wanted, such as `acquire.release`. Only those the worker
    /// declared in its `hello` and a library grants it are handed out.
    pub kinds: Vec<String>,
    /// How many jobs at most, from one to sixteen; one when absent. Never
    /// more than the room `max_jobs` leaves.
    #[serde(default = "one")]
    pub count: i64,
    /// How long to wait for a job when there is none, in seconds, up to
    /// thirty; thirty when absent.
    #[serde(default)]
    pub wait_seconds: Option<u64>,
}

fn one() -> i64 {
    1
}

/// What a claim hands over: empty when nothing came within the wait.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClaimJobsAnswer {
    pub jobs: Vec<WorkerJob>,
}

/// A heartbeat.
#[derive(Debug, Deserialize, ToSchema)]
pub struct HeartbeatRequest {
    pub attempt_id: Uuid,
    #[serde(flatten)]
    pub progress: JobProgress,
}

/// A report.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportRequest {
    pub attempt_id: Uuid,
    #[serde(flatten)]
    pub report: JobReport,
}

#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/workers", tag = "workers", params(("library_id" = Uuid, Path)), responses((status = 200, body = [LibraryWorker]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "No such library, or the caller is not its owner or a manager")))]
pub async fn list_library_workers(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<LibraryWorker>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .library_workers(user.id, library_id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/workers/{worker_id}", tag = "workers", params(("library_id" = Uuid, Path), ("worker_id" = Uuid, Path)), responses((status = 200, body = LibraryWorker), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_library_worker(
    State(state): State<AppState>,
    Path((library_id, worker_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<LibraryWorker>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .library_worker(user.id, library_id, worker_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Sets what this library grants a worker. Narrowing or withdrawing a grant
/// ends, at once, the attempts the worker holds here on what it no longer
/// covers.
#[utoipa::path(put, path = "/api/v2/libraries/{library_id}/workers/{worker_id}", tag = "workers", params(("library_id" = Uuid, Path), ("worker_id" = Uuid, Path)), request_body = GrantWorkerRequest, responses((status = 200, body = LibraryWorker), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 412, body = ErrorResponse, description = "`expected` was given and is no longer the grant: nothing was written"), (status = 422, body = ErrorResponse, description = "A capability that is not a library capability of the core")))]
pub async fn grant_library_worker(
    State(state): State<AppState>,
    Path((library_id, worker_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<GrantWorkerRequest>,
) -> Result<Json<LibraryWorker>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .grant_worker(
            user.id,
            library_id,
            worker_id,
            &request.capabilities,
            request.expected.as_deref(),
        )
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/job-policies", tag = "workers", params(("library_id" = Uuid, Path)), responses((status = 200, body = [JobPolicy]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_job_policies(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<JobPolicy>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .job_policies(user.id, library_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Sets what a new job of each kind needs. `off` and `manual` only for now:
/// `auto` waits until files can be delivered.
#[utoipa::path(put, path = "/api/v2/libraries/{library_id}/job-policies", tag = "workers", params(("library_id" = Uuid, Path)), request_body = JobPoliciesRequest, responses((status = 200, body = [JobPolicy]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn put_job_policies(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<JobPoliciesRequest>,
) -> Result<Json<Vec<JobPolicy>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .set_job_policies(user.id, library_id, &request.policies)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/jobs", tag = "workers", params(("library_id" = Uuid, Path), JobListQuery), responses((status = 200, body = JobPage), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse, description = "A limit out of range, or a cursor this server did not hand out")))]
pub async fn list_library_jobs(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    Query(query): Query<JobListQuery>,
    headers: HeaderMap,
) -> Result<Json<JobPage>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let page = Page::parse(query.limit, query.cursor.as_deref()).map_err(service_error)?;
    state
        .services
        .library_jobs(user.id, library_id, query.state.as_deref(), page)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/jobs/{job_id}", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), responses((status = 200, body = JobDetail), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_library_job(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<JobDetail>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .library_job(user.id, library_id, job_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Approves a pending job, which queues it, with the edition it fetches. A
/// job that named no edition, approved with one another live job already
/// fetches, ends `merged` and its requests join that job, which is answered.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/jobs/{job_id}/approve", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), request_body = ApproveJobRequest, responses((status = 200, body = JobSummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "The job is not pending, or another live job fetches this edition under another release group"), (status = 422, body = ErrorResponse, description = "No edition, one MusicBrainz does not know, not the edition the request named, or `edition_not_in_group`"), (status = 503, body = ErrorResponse, description = "`musicbrainz_unavailable`: MusicBrainz could not be asked; approve again later")))]
pub async fn approve_library_job(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<ApproveJobRequest>,
) -> Result<Json<JobSummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .approve_job(user.id, library_id, job_id, request.release_mbid)
        .await
        .map(Json)
        .map_err(job_error)
}

/// Refuses a job no worker holds yet.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/jobs/{job_id}/refuse", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), responses((status = 200, body = JobSummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "The job is held by a worker or has ended")))]
pub async fn refuse_library_job(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<JobSummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .refuse_job(user.id, library_id, job_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Publishes again a publication that stopped: once the cause is gone, the
/// whole manifest is published, in the background.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/jobs/{job_id}/publication/retry", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), responses((status = 200, body = JobSummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "The job is not publishing, or its publication is not blocked")))]
pub async fn retry_library_job_publication(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<JobSummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .retry_publication(user.id, library_id, job_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Abandons a publication that stopped: the files the job staged and moved
/// are deleted, and only those, and the job ends `failed` with
/// `publication_abandoned`.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/jobs/{job_id}/publication/abandon", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), responses((status = 200, body = JobSummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "The job is not publishing, its publication is not blocked, or an abandonment of it is already under way"), (status = 503, body = ErrorResponse, description = "A file the publication moved would not go, or changed while it was read: the job stays blocked, and the call can be made again"), (status = 408, description = "The abandonment outlasted the request and goes on: the job reads `failed` once it is done, or still blocked if a file would not go")))]
pub async fn abandon_library_job_publication(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<JobSummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .abandon_publication(user.id, library_id, job_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Cancels a job, even one a worker holds: its next heartbeat hears `410`.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/jobs/{job_id}/cancel", tag = "workers", params(("library_id" = Uuid, Path), ("job_id" = Uuid, Path)), responses((status = 200, body = JobSummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "The job has ended")))]
pub async fn cancel_library_job(
    State(state): State<AppState>,
    Path((library_id, job_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<Json<JobSummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .cancel_job(user.id, library_id, job_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Asks for a record in a library the caller belongs to.
#[utoipa::path(post, path = "/api/v2/requests", tag = "workers", request_body = NewRequest, responses((status = 201, body = WorkerRequestView), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "Not a member of the library"), (status = 409, body = ErrorResponse, description = "`job_kind_off`, or the caller already asked for this"), (status = 422, body = ErrorResponse), (status = 429, body = ErrorResponse, description = "`request_limit_reached`")))]
pub async fn create_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<NewRequest>,
) -> Result<(StatusCode, Json<WorkerRequestView>), ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .create_worker_request(user.id, request)
        .await
        .map(|view| (StatusCode::CREATED, Json(view)))
        .map_err(job_error)
}

/// What the caller may ask each of their libraries for: the kinds whose
/// policy is not `off` and that a worker the library grants could fetch and
/// deliver there, and whether one of those workers was heard in the last
/// five minutes. A client offers "Request" where a kind is listed, and
/// nowhere else.
#[utoipa::path(get, path = "/api/v2/capabilities", tag = "workers", responses((status = 200, body = RequestCapabilities), (status = 401, body = ErrorResponse)))]
pub async fn get_capabilities(
    State(state): State<AppState>,
    axum::Extension(settings): axum::Extension<crate::config::WorkerSettings>,
    headers: HeaderMap,
) -> Result<Json<RequestCapabilities>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .request_capabilities(user.id, settings.enabled)
        .await
        .map(Json)
        .map_err(service_error)
}

/// The caller's requests in the libraries they belong to, the newest first.
#[utoipa::path(get, path = "/api/v2/requests", tag = "workers", params(RequestListQuery), responses((status = 200, body = RequestPage), (status = 401, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn list_requests(
    State(state): State<AppState>,
    Query(query): Query<RequestListQuery>,
    headers: HeaderMap,
) -> Result<Json<RequestPage>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let page = Page::parse(query.limit, query.cursor.as_deref()).map_err(service_error)?;
    state
        .services
        .worker_requests(user.id, page)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Withdraws the caller's request. The job is cancelled with it only when no
/// other request stands and no worker has claimed it.
#[utoipa::path(delete, path = "/api/v2/requests/{request_id}", tag = "workers", params(("request_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn withdraw_request(
    State(state): State<AppState>,
    Path(request_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .withdraw_worker_request(user.id, request_id)
        .await
        .map(|()| StatusCode::NO_CONTENT)
        .map_err(service_error)
}

/// Claims queued jobs, oldest first. An empty answer waits up to thirty
/// seconds for one; a worker holding its `max_jobs` is answered at once. A
/// job that ends in a delivery is handed only to a worker that declares and
/// is granted `library:deliver`, in a library that accepts uploads.
#[utoipa::path(post, path = "/api/v2/worker/jobs/claim", tag = "workers", request_body = ClaimJobsRequest, responses((status = 200, body = ClaimJobsAnswer), (status = 401, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_hello_required`"), (status = 422, body = ErrorResponse)))]
pub async fn claim_worker_jobs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ClaimJobsRequest>,
) -> Result<Json<ClaimJobsAnswer>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    let wait = request.wait_seconds.map_or(
        crate::services::CLAIM_WAIT_MAX,
        std::time::Duration::from_secs,
    );
    state
        .services
        .claim_jobs(&worker, &request.kinds, request.count, wait)
        .await
        .map(|jobs| Json(ClaimJobsAnswer { jobs }))
        .map_err(job_error)
}

/// Extends the attempt's lease and says what the worker is doing.
#[utoipa::path(post, path = "/api/v2/worker/jobs/{job_id}/heartbeat", tag = "workers", params(("job_id" = Uuid, Path)), request_body = HeartbeatRequest, responses((status = 200, body = HeartbeatAnswer), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`: drop the job"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`: stop"), (status = 422, body = ErrorResponse), (status = 503, body = ErrorResponse, description = "The leases a restart left are not resumed yet: call again")))]
pub async fn heartbeat_worker_job(
    State(state): State<AppState>,
    Path(job_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<HeartbeatRequest>,
) -> Result<Json<HeartbeatAnswer>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .heartbeat_job(&worker, job_id, request.attempt_id, &request.progress)
        .await
        .map(Json)
        .map_err(job_error)
}

/// Ends the attempt with its outcome. `succeeded` carries the manifest of
/// what was delivered: accepted, it moves the job to `publishing`, and the
/// server publishes. The same report repeated answers what the first did.
#[utoipa::path(post, path = "/api/v2/worker/jobs/{job_id}/report", tag = "workers", params(("job_id" = Uuid, Path)), request_body = ReportRequest, responses((status = 200, body = ReportAnswer), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`worker_delivery_not_granted`, for `succeeded`"), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`, `library_closed` for `succeeded`, or a different report for an attempt already reported"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`"), (status = 422, body = ErrorResponse, description = "A malformed report, or a manifest that does not match what the attempt staged or the edition lists"), (status = 503, body = ErrorResponse, description = "The leases a restart left are not resumed yet: call again")))]
pub async fn report_worker_job(
    State(state): State<AppState>,
    Path(job_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ReportRequest>,
) -> Result<Json<ReportAnswer>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .report_job(&worker, job_id, request.attempt_id, &request.report)
        .await
        .map(Json)
        .map_err(job_error)
}

/// What the server decided about each offered file.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeliveryVerdicts {
    pub verdicts: Vec<DeliveryVerdict>,
}

/// Offers the attempt's files, and opens a receiving session for each one the
/// server wants (RFC-033 decision 6). The job's files share one ceiling, and
/// RFC-008's quota applies on top.
#[utoipa::path(post, path = "/api/v2/worker/jobs/{job_id}/uploads", tag = "workers", params(("job_id" = Uuid, Path)), request_body = DeliveryOffers, responses((status = 200, body = DeliveryVerdicts), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`worker_delivery_not_granted`"), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`, or `library_closed`"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`"), (status = 422, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn offer_worker_delivery(
    State(state): State<AppState>,
    Path(job_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<DeliveryOffers>,
) -> Result<Json<DeliveryVerdicts>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .offer_delivery(&worker, job_id, &request)
        .await
        .map(|verdicts| Json(DeliveryVerdicts { verdicts }))
        .map_err(job_error)
}

/// Where a receiving session stands. Only the worker it is bound to reads it.
#[utoipa::path(get, path = "/api/v2/worker/uploads/{session_id}", tag = "workers", params(("session_id" = Uuid, Path)), responses((status = 200, body = DeliverySession), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`worker_delivery_not_granted`"), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`, or `library_closed`"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`"), (status = 503, body = ErrorResponse)))]
pub async fn worker_delivery_session(
    State(state): State<AppState>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<DeliverySession>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .delivery_session(&worker, session_id)
        .await
        .map(Json)
        .map_err(job_error)
}

/// One fragment of a delivered file, at the size the session advertises.
#[utoipa::path(put, path = "/api/v2/worker/uploads/{session_id}/chunks/{index}", tag = "workers", params(("session_id" = Uuid, Path), ("index" = i64, Path)), request_body(content = Vec<u8>, content_type = "application/octet-stream"), responses((status = 200, body = DeliverySession), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`worker_delivery_not_granted`"), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`, `library_closed`, a fragment out of order, or a file already staged"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`"), (status = 422, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn worker_delivery_chunk(
    State(state): State<AppState>,
    Path((session_id, index)): Path<(Uuid, i64)>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<DeliverySession>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .receive_delivery_chunk(&worker, session_id, index, &body)
        .await
        .map(Json)
        .map_err(job_error)
}

/// Ends a delivered file: its hash is checked and the file read, then it is
/// staged until the job's manifest publishes it. A file that fails either is
/// deleted with its session.
#[utoipa::path(post, path = "/api/v2/worker/uploads/{session_id}/commit", tag = "workers", params(("session_id" = Uuid, Path)), responses((status = 200, body = StagedFile), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "`worker_delivery_not_granted`"), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`worker_attempt_ended`, or `library_closed`"), (status = 410, body = ErrorResponse, description = "`worker_job_stopped`"), (status = 422, body = ErrorResponse, description = "Incomplete, not the bytes announced, or not a file the catalogue can read"), (status = 503, body = ErrorResponse)))]
pub async fn commit_worker_delivery(
    State(state): State<AppState>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<StagedFile>, ApiError> {
    let worker = authenticated_worker(&state, &headers).await?;
    state
        .services
        .commit_delivery(&worker, session_id)
        .await
        .map(Json)
        .map_err(job_error)
}

/// The largest report body: a manifest of five hundred files, each named by
/// two identifiers, and the detail, with room to spare.
const REPORT_BODY_LIMIT: usize = 128 * 1024;

/// The routes of the job surfaces. The worker's are mounted only while
/// `WAVEFLOW_WORKERS` is on; the others are kept, so grants and policies can
/// be prepared before workers are let in.
pub(super) fn job_routes(
    router: Router<AppState>,
    workers_enabled: bool,
    offer_body_limit: usize,
    chunk_body_limit: usize,
) -> Router<AppState> {
    let router = router
        .route(
            "/api/v2/libraries/{library_id}/workers",
            get(list_library_workers),
        )
        .route(
            "/api/v2/libraries/{library_id}/workers/{worker_id}",
            get(get_library_worker).put(grant_library_worker),
        )
        .route(
            "/api/v2/libraries/{library_id}/job-policies",
            get(get_job_policies).put(put_job_policies),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs",
            get(list_library_jobs),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}",
            get(get_library_job),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}/refuse",
            post(refuse_library_job),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}/cancel",
            post(cancel_library_job),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}/publication/retry",
            post(retry_library_job_publication),
        )
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}/publication/abandon",
            post(abandon_library_job_publication),
        )
        .route("/api/v2/capabilities", get(get_capabilities))
        .route("/api/v2/requests", get(list_requests).post(create_request))
        .route(
            "/api/v2/requests/{request_id}",
            axum::routing::delete(withdraw_request),
        );
    if !workers_enabled {
        return router;
    }
    router
        .route(
            "/api/v2/worker/jobs/{job_id}/heartbeat",
            post(heartbeat_worker_job),
        )
        // A manifest names up to an edition's five hundred tracks, which the
        // ordinary ceiling would not hold.
        .route(
            "/api/v2/worker/jobs/{job_id}/report",
            post(report_worker_job).layer(axum::extract::DefaultBodyLimit::max(REPORT_BODY_LIMIT)),
        )
        // As many offers as a member's negotiation, so the body ceiling of
        // one, and only here.
        .route(
            "/api/v2/worker/jobs/{job_id}/uploads",
            post(offer_worker_delivery)
                .layer(axum::extract::DefaultBodyLimit::max(offer_body_limit)),
        )
        .route(
            "/api/v2/worker/uploads/{session_id}",
            get(worker_delivery_session),
        )
        .route(
            "/api/v2/worker/uploads/{session_id}/chunks/{index}",
            axum::routing::put(worker_delivery_chunk)
                .layer(axum::extract::DefaultBodyLimit::max(chunk_body_limit)),
        )
        .route(
            "/api/v2/worker/uploads/{session_id}/commit",
            post(commit_worker_delivery),
        )
}

/// The approval of a job, mounted apart from the other routes: it reads the
/// edition from MusicBrainz, which may take longer than the ordinary timeout,
/// so it is given that timeout plus the lookup's own budget and answers 503
/// `musicbrainz_unavailable` past it rather than 408.
pub fn job_approval_router(state: AppState, ordinary: std::time::Duration) -> Router {
    Router::new()
        .route(
            "/api/v2/libraries/{library_id}/jobs/{job_id}/approve",
            post(approve_library_job),
        )
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            ordinary.saturating_add(crate::services::APPROVAL_LOOKUP_BUDGET),
        ))
        .with_state(state)
}

/// The catalogue search, mounted apart for the same reason: it waits on
/// MusicBrainz for up to its budget, and answers `musicbrainz_unavailable`
/// past it, which a shorter ordinary timeout would cut short.
pub fn catalogue_search_router(state: AppState, ordinary: std::time::Duration) -> Router {
    Router::new()
        .route(
            "/api/v2/catalog-search/releases",
            get(super::search_catalogue_releases),
        )
        .route(
            "/api/v2/catalog-search/releases/{release_mbid}",
            get(super::get_catalogue_release),
        )
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            ordinary.saturating_add(crate::services::CATALOGUE_SEARCH_BUDGET),
        ))
        .with_state(state)
}

/// The claim, mounted apart from the other routes while `WAVEFLOW_WORKERS` is
/// on: an empty claim waits up to thirty seconds, which the ordinary timeout
/// would cut short, so it is given that timeout plus the longest wait.
pub fn worker_claim_router(
    state: AppState,
    settings: crate::config::WorkerSettings,
    ordinary: std::time::Duration,
) -> Router {
    if !settings.enabled {
        return Router::new();
    }
    Router::new()
        .route("/api/v2/worker/jobs/claim", post(claim_worker_jobs))
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            ordinary.saturating_add(crate::services::CLAIM_WAIT_MAX),
        ))
        .with_state(state)
}
