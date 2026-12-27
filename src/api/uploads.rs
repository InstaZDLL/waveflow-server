//! Offering the server a file, and being told whether it wants it.
//!
//! Only the negotiation lives here for now. It is the half that decides, and
//! every refusal it can hand back costs the client nothing but the question.

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct NegotiateUploadsRequest {
    /// The files being offered. Bounded by `WAVEFLOW_UPLOAD_BATCH_LIMIT`: a
    /// batch exists so five thousand candidates are not five thousand round
    /// trips, not so they become one unbounded body.
    pub offers: Vec<crate::services::UploadOffer>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NegotiateUploadsResponse {
    /// One verdict per offer, each carrying the hash it answers rather than
    /// relying on position.
    pub verdicts: Vec<crate::services::UploadVerdict>,
}

#[utoipa::path(
    post,
    path = "/api/v2/libraries/{library_id}/uploads",
    tag = "catalog",
    params(("library_id" = Uuid, Path)),
    request_body = NegotiateUploadsRequest,
    responses(
        (status = 200, body = NegotiateUploadsResponse),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn negotiate_uploads(
    State(state): State<AppState>,
    // `Writes` rather than `Reads`: this opens sessions and reserves quota,
    // which is a mutation whatever the question sounds like.
    Caller { user, .. }: Caller<Writes>,
    Path(library_id): Path<Uuid>,
    Json(request): Json<NegotiateUploadsRequest>,
) -> Result<Json<NegotiateUploadsResponse>, ApiError> {
    state
        .services
        .negotiate_uploads(user.id, library_id, request.offers)
        .await
        .map(|verdicts| Json(NegotiateUploadsResponse { verdicts }))
        .map_err(service_error)
}

#[utoipa::path(
    get,
    path = "/api/v2/uploads/{session_id}",
    tag = "catalog",
    params(("session_id" = Uuid, Path)),
    responses(
        (status = 200, body = crate::services::UploadSessionState),
        (status = 401, body = ErrorResponse),
        (status = 403, description = "Forbidden. `code` is `forbidden`: the credential \
             authenticates, but its scopes do not admit this operation. Retrying is futile \
             — the token has to be reissued with wider scopes.", body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse)
    )
)]
pub async fn upload_session(
    State(state): State<AppState>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::UploadSessionState>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .upload_session_state(user.id, session_id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    put,
    path = "/api/v2/uploads/{session_id}/chunks/{index}",
    tag = "catalog",
    params(("session_id" = Uuid, Path), ("index" = i64, Path)),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses(
        (status = 200, body = crate::services::UploadSessionState),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn upload_chunk(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path((session_id, index)): Path<(Uuid, i64)>,
    body: axum::body::Bytes,
) -> Result<Json<crate::services::UploadSessionState>, ApiError> {
    state
        .services
        .receive_chunk(user.id, session_id, index, &body)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(
    post,
    path = "/api/v2/uploads/{session_id}/commit",
    tag = "catalog",
    params(("session_id" = Uuid, Path)),
    responses(
        (status = 201, body = crate::services::CommittedUpload),
        (status = 401, body = ErrorResponse),
        (status = 404, body = ErrorResponse),
        (status = 409, body = ErrorResponse),
        (status = 422, body = ErrorResponse),
        (status = 503, description = "The disk did not answer, or a file of these bytes that was deleted is still being removed: the session is kept, commit again. Or no file was found under the session's names, and the session is dropped: a `404` on the commit asked again means the bytes are to be offered and sent again", body = ErrorResponse)
    )
)]
pub async fn commit_upload(
    State(state): State<AppState>,
    Path(session_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<crate::services::CommittedUpload>), ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    let device = origin_device(&state, &headers, user.id).await?;
    let committed = state
        .services
        .commit_upload(user.id, session_id, device)
        .await
        .map_err(service_error)?;
    Ok((StatusCode::CREATED, Json(committed)))
}
