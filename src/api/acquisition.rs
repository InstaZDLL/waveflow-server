//! Acquisition requests over `/api/v2` (RFC-032).
//!
//! The server owns search, the queue and decisions. The worker has a token of
//! its own, claims approved jobs, and reports progress; it never sees a user's
//! bearer, and a client never sees the worker.

use super::*;
use subtle::ConstantTimeEq;

#[derive(Debug, Deserialize)]
pub struct AcquisitionSearchQuery {
    pub q: String,
}

#[derive(Debug, Deserialize)]
pub struct AcquisitionCoverQuery {
    expires: i64,
    signature: String,
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/search",
    tag = "acquisition",
    params(("q" = String, Query, description = "Title, album or artist")),
    responses(
        (status = 200, body = [crate::services::AcquisitionReleaseGroup]),
        (status = 401, body = ErrorResponse),
        (status = 429, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn acquisition_search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AcquisitionSearchQuery>,
) -> Result<Json<Vec<crate::services::AcquisitionReleaseGroup>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .acquisition_search(user.id, &query.q)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/releases/{mbid}",
    tag = "acquisition",
    params(("mbid" = Uuid, Path, description = "MusicBrainz release-group id")),
    responses(
        (status = 200, body = crate::services::AcquisitionReleaseDetail),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 429, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn acquisition_release(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(mbid): Path<String>,
) -> Result<Json<crate::services::AcquisitionReleaseDetail>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .acquisition_release(user.id, &mbid)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/releases/{mbid}/cover",
    tag = "acquisition",
    params(
        ("mbid" = Uuid, Path, description = "MusicBrainz release-group id"),
        ("expires" = i64, Query, description = "Unix milliseconds the link stops working"),
        ("signature" = String, Query, description = "Keyed digest from the search result")
    ),
    responses(
        (status = 200, description = "The front cover", content_type = "image/jpeg"),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 429, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn acquisition_cover(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(mbid): Path<String>,
    Query(signature): Query<AcquisitionCoverQuery>,
) -> Result<Response, ApiError> {
    // An `<img>` cannot send a bearer; it carries a short-lived signature the
    // authenticated search result handed it instead. The worker also
    // rate-limits the address, which is the one nginx names, not the caller.
    let (content_type, bytes) = state
        .services
        .acquisition_cover(
            &mbid,
            signature.expires,
            &signature.signature,
            client_address(&headers),
        )
        .await
        .map_err(service_error)?;
    let mut response = bytes.into_response();
    if let Ok(value) = HeaderValue::from_str(&content_type) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    // The link itself expires; let the browser keep the picture for about as
    // long, but not a shared cache beyond the signature's life.
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=900"),
    );
    Ok(response)
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/requests",
    tag = "acquisition",
    request_body = crate::services::CreateAcquisitionRequest,
    responses(
        (status = 201, body = crate::services::AcquisitionRequestItem),
        (status = 200, body = crate::services::AcquisitionRequestItem, description = "The active duplicate"),
        (status = 401, body = ErrorResponse),
        (status = 403, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 422, body = ErrorResponse),
        (status = 429, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn acquisition_create_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<crate::services::CreateAcquisitionRequest>,
) -> Result<Response, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    let (item, created) = state
        .services
        .acquisition_create(library_actor(&user), request)
        .await
        .map_err(service_error)?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(item)).into_response())
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/requests",
    tag = "acquisition",
    params(
        ("status" = Option<String>, Query, description = "pending, approved, acquiring, importing, completed, not_found, failed, refused or cancelled"),
        ("library_id" = Option<Uuid>, Query, description = "One library, for its owner/manager or an administrator"),
        ("limit" = Option<i64>, Query, description = "Default 50, at most 100"),
        ("offset" = Option<i64>, Query, description = "Default 0")
    ),
    responses(
        (status = 200, body = crate::services::AcquisitionRequests),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse)
    )
)]
pub async fn acquisition_list_requests(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<crate::services::AcquisitionQuery>,
) -> Result<Json<crate::services::AcquisitionRequests>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .acquisition_requests(library_actor(&user), query)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/requests/{id}",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = crate::services::AcquisitionRequestItem),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse)
    )
)]
pub async fn acquisition_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<crate::services::AcquisitionRequestItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .acquisition_request(library_actor(&user), id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/requests/{id}/approve",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    request_body = crate::services::ApproveAcquisitionRequest,
    responses(
        (status = 200, body = crate::services::AcquisitionRequestItem),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn acquisition_approve_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(request): Json<crate::services::ApproveAcquisitionRequest>,
) -> Result<Json<crate::services::AcquisitionRequestItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .acquisition_approve(library_actor(&user), id, request)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/requests/{id}/refuse",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = crate::services::AcquisitionRequestItem),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse)
    )
)]
pub async fn acquisition_refuse_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<crate::services::AcquisitionRequestItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .acquisition_refuse(library_actor(&user), id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/requests/{id}/cancel",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse)
    )
)]
pub async fn acquisition_cancel_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .acquisition_cancel(library_actor(&user), id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v2/acquisition/settings",
    tag = "acquisition",
    responses(
        (status = 200, body = crate::services::AcquisitionQualityState),
        (status = 401, body = ErrorResponse)
    )
)]
pub async fn acquisition_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<crate::services::AcquisitionQualityState>, ApiError> {
    let _user = authenticated(&state, &headers, Access::Read).await?;
    Ok(Json(state.services.acquisition_settings().await))
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/worker/claim",
    tag = "acquisition",
    request_body = crate::services::WorkerClaim,
    responses(
        (status = 200, body = crate::services::AcquisitionWorkerJob),
        (status = 204, description = "Nothing is waiting"),
        (status = 401, body = ErrorResponse),
        (status = 503, body = ErrorResponse)
    )
)]
pub async fn acquisition_worker_claim(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(claim): Json<crate::services::WorkerClaim>,
) -> Result<Response, ApiError> {
    require_worker(&state, &headers)?;
    if claim.worker_id.trim().is_empty() || claim.worker_id.len() > 128 {
        return Err(ApiError::Validation);
    }
    match state
        .services
        .acquisition_claim(claim.worker_id.trim())
        .await
        .map_err(service_error)?
    {
        Some(job) => Ok((StatusCode::OK, Json(job)).into_response()),
        None => Ok(StatusCode::NO_CONTENT.into_response()),
    }
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/worker/jobs/{id}/heartbeat",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    request_body = crate::services::WorkerHeartbeat,
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse)
    )
)]
pub async fn acquisition_worker_heartbeat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(beat): Json<crate::services::WorkerHeartbeat>,
) -> Result<StatusCode, ApiError> {
    require_worker(&state, &headers)?;
    state
        .services
        .acquisition_heartbeat(
            beat.worker_id.trim(),
            id,
            beat.progress_bytes,
            beat.total_bytes,
        )
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v2/acquisition/worker/jobs/{id}/status",
    tag = "acquisition",
    params(("id" = Uuid, Path)),
    request_body = crate::services::WorkerStatus,
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn acquisition_worker_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(report): Json<crate::services::WorkerStatus>,
) -> Result<StatusCode, ApiError> {
    require_worker(&state, &headers)?;
    let worker_id = report.worker_id.trim().to_owned();
    state
        .services
        .acquisition_worker_status(&worker_id, id, report)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

fn require_worker(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if !state.acquisition.enabled {
        return Err(ApiError::Unavailable);
    }
    let expected = state
        .acquisition
        .worker_token
        .as_deref()
        .ok_or(ApiError::Unavailable)?;
    let provided = bearer_token(headers).ok_or(ApiError::Unauthorized)?;
    if provided.as_bytes().ct_eq(expected.as_bytes()).into() {
        Ok(())
    } else {
        Err(ApiError::Unauthorized)
    }
}

fn client_address(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-real-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(',').next().unwrap_or(value).trim())
        .filter(|value| !value.is_empty())
}
