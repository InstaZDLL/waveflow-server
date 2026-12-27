//! The real quality of a file (RFC-016).
//!
//! Handlers orchestrate HTTP only; the rules live in `DomainServices`. Any
//! member of a library reads its quality; asking for an analysis again is for
//! its owners and managers, and everyone else gets the same `404` a library
//! they are not in would.

use super::*;

#[derive(Debug, Deserialize)]
pub struct QualityTracksQuery {
    pub verdict: Option<String>,
    pub codec: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

/// A library's counts per verdict, and how far the analysis has got.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/quality", tag = "catalog", params(("library_id" = Uuid, Path)), responses((status = 200, body = crate::services::QualitySummary), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn quality_summary(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::QualitySummary>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .quality_summary(user.id, library_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// One page of a library's files with their verdicts, worst first. `422` for
/// a verdict the server does not know.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/quality/tracks", tag = "catalog", params(("library_id" = Uuid, Path), ("verdict" = Option<String>, Query), ("codec" = Option<String>, Query), ("offset" = Option<i64>, Query), ("limit" = Option<i64>, Query)), responses((status = 200, body = [crate::services::QualityTrack]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn quality_tracks(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    Query(query): Query<QualityTracksQuery>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::QualityTrack>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let verdict = match query.verdict.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => {
            Some(crate::services::QualityVerdict::parse(value).ok_or(ApiError::Validation)?)
        }
        None => None,
    };
    let codec = query.codec.as_deref().filter(|value| !value.is_empty());
    let page =
        crate::services::BrowsePage::new(query.offset, query.limit).map_err(service_error)?;
    state
        .services
        .quality_tracks(user.id, library_id, verdict, codec, page)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Deletes the library's measurements and queues its files. Owners and
/// managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/quality/analysis", tag = "catalog", params(("library_id" = Uuid, Path)), responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn request_quality_analysis(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .request_quality_analysis(user.id, library_id)
        .await
        .map(|()| StatusCode::ACCEPTED)
        .map_err(service_error)
}

/// One track's verdict, the numbers behind it, and its averaged spectrum.
#[utoipa::path(get, path = "/api/v2/tracks/{track_id}/quality", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = crate::services::TrackQualityDetail), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn track_quality(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::TrackQualityDetail>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .track_quality(user.id, track_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// The versions of a track: itself and every other form of it the library
/// holds, the one that stands for them in listings first (RFC-036 decision
/// 6). One entry for a track that has no other version. Each answers by its
/// own id on every route that takes one.
#[utoipa::path(get, path = "/api/v2/tracks/{track_id}/versions", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = Vec<crate::services::TrackVersion>), (status = 401, body = ErrorResponse), (status = 404, description = "`track_not_found`: the account can see no such track", body = ErrorResponse)))]
pub async fn track_versions(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::TrackVersion>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .track_versions(user.id, track_id)
        .await
        .map(Json)
        .map_err(track_error)
}

/// A library's duplicates: every track that has another version, with its
/// versions, a page of groups at a time (RFC-036 decision 8). `exact` marks a
/// group two of whose files are the same bytes. For the library's owners and
/// managers; anyone else gets the `404` of a library they are not in.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/duplicates", tag = "catalog", params(("library_id" = Uuid, Path), ("offset" = Option<i64>, Query), ("limit" = Option<i64>, Query)), responses((status = 200, body = crate::services::DuplicateGroups), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn library_duplicates(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    Query(query): Query<DuplicatesQuery>,
    headers: HeaderMap,
) -> Result<Json<crate::services::DuplicateGroups>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let page =
        crate::services::BrowsePage::new(query.offset, query.limit).map_err(service_error)?;
    state
        .services
        .library_duplicates(user.id, library_id, page)
        .await
        .map(Json)
        .map_err(service_error)
}

#[derive(Debug, Deserialize)]
pub struct DuplicatesQuery {
    offset: Option<i64>,
    limit: Option<i64>,
}

/// Pins this version: it stands for its group in every listing, before the
/// rules that would otherwise choose (RFC-036 decisions 5 and 8). Of two
/// pinned versions of one group, the one pinned last. For the library's
/// owners and managers. Answers the group as it now stands.
#[utoipa::path(put, path = "/api/v2/tracks/{track_id}/preferred", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = Vec<crate::services::TrackVersion>), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, description = "`track_not_found`: the account can see no such track, or does not manage its library", body = ErrorResponse)))]
pub async fn pin_track_version(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::TrackVersion>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .set_version_pin(user.id, track_id, true)
        .await
        .map(Json)
        .map_err(track_error)
}

/// Takes the pin off this version: the choice goes back to the rules of
/// decision 5. Nothing changes for a version that was not pinned.
#[utoipa::path(delete, path = "/api/v2/tracks/{track_id}/preferred", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = Vec<crate::services::TrackVersion>), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, description = "`track_not_found`: the account can see no such track, or does not manage its library", body = ErrorResponse)))]
pub async fn unpin_track_version(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::TrackVersion>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .set_version_pin(user.id, track_id, false)
        .await
        .map(Json)
        .map_err(track_error)
}

/// What deleting this received file would take, and what stands in the way
/// of it as things are (RFC-036 decision 8): the favourites, ratings and
/// playlist entries set on this version over every account, whether it is
/// the last version of its track, and who else is on its name. Owners,
/// managers and administrators; writes nothing, and promises nothing: the
/// deletion sweeps expired upload sessions before it decides.
#[utoipa::path(get, path = "/api/v2/tracks/{track_id}/file/removal", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = crate::services::ReceivedFileRemoval), (status = 401, body = ErrorResponse), (status = 404, description = "`track_not_found`: no such track, not a file the server received, or a library the account does not manage", body = ErrorResponse)))]
pub async fn received_file_removal(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::ReceivedFileRemoval>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .received_file_removal(library_actor(&user), track_id)
        .await
        .map(Json)
        .map_err(track_error)
}

/// Deletes a file the server received, and its track with it (RFC-036
/// decision 8). Only a track under `.waveflow-managed`, and only while its
/// track has another available version. Not undone: the same bytes sent
/// again are a new track. Answers what went with it, and whether the file
/// has left the disk yet.
#[utoipa::path(delete, path = "/api/v2/tracks/{track_id}/file", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, body = crate::services::ReceivedFileRemoved), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, description = "`track_not_found`: no such track, not a file the server received, or a library the account does not manage", body = ErrorResponse), (status = 409, description = "The library is being scanned, the track has no other available version, or an upload or a worker's publication is on its name, or another library holds a track on the same file", body = ErrorResponse), (status = 503, description = "The disk did not say what is under the name: nothing was deleted, ask again", body = ErrorResponse)))]
pub async fn delete_received_file(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::ReceivedFileRemoved>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .delete_received_file(library_actor(&user), track_id)
        .await
        .map(Json)
        .map_err(track_error)
}

/// The track's spectrogram, drawn by FFmpeg on demand: WebP, or JPEG when
/// FFmpeg has no libwebp. The browser may keep it but asks again before every
/// use; the answer is `304` only once the caller's access has been checked.
/// `429` with `Retry-After` while the caller, or the server, is already drawing
/// as many as it may.
#[utoipa::path(get, path = "/api/v2/tracks/{track_id}/spectrogram", tag = "catalog", params(("track_id" = Uuid, Path)), responses((status = 200, description = "The picture", content_type = "image/webp"), (status = 304), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 429, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn track_spectrogram(
    State(state): State<AppState>,
    Path(track_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok());
    let answer = match state
        .services
        .track_spectrogram(user.id, track_id, if_none_match)
        .await
    {
        Ok(answer) => answer,
        Err(crate::services::ServiceError::Busy) => {
            let mut response = ApiError::TooManyRequests.into_response();
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
            return Ok(response);
        }
        Err(error) => return Err(service_error(error)),
    };
    let cache = HeaderValue::from_static("private, no-cache");
    Ok(match answer {
        crate::services::Spectrogram::NotModified { etag } => (
            StatusCode::NOT_MODIFIED,
            [
                (header::CACHE_CONTROL, cache),
                (
                    header::ETAG,
                    HeaderValue::from_str(&etag).map_err(|_| ApiError::Unavailable)?,
                ),
            ],
        )
            .into_response(),
        crate::services::Spectrogram::Picture {
            etag,
            bytes,
            content_type,
        } => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
                (header::CACHE_CONTROL, cache),
                (
                    header::ETAG,
                    HeaderValue::from_str(&etag).map_err(|_| ApiError::Unavailable)?,
                ),
            ],
            bytes,
        )
            .into_response(),
    })
}
