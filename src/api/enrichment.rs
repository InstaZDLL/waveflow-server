//! Completing a library from MusicBrainz (RFC-032 decision 10): the library's
//! switch, where the pass stands, what it found, and what is decided of it.
//!
//! Handlers orchestrate HTTP only; the rules live in `DomainServices`. Every
//! route here is for a library's owner and managers, and anyone else gets the
//! same `404` a library they are not in would.

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetEnrichmentRequest {
    /// Whether this library's album titles and artist names may be sent to
    /// MusicBrainz.
    pub enabled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DecideEnrichmentRequest {
    /// The `release.id` being decided on, as the album was read: another one the
    /// server has come to since is not decided on in its place.
    pub release_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AcceptConfidentRequest {
    /// `albums.confident_as_of` of the status the albums were counted in: one
    /// that changed since is left for another time.
    pub as_of: i64,
}

#[derive(Debug, Deserialize)]
pub struct EnrichmentAlbumsQuery {
    pub state: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

/// The one conflict these routes have: a switch that is off.
fn enrichment_error(error: crate::services::ServiceError) -> ApiError {
    match error {
        crate::services::ServiceError::Conflict => ApiError::EnrichmentOff,
        error => service_error(error),
    }
}

fn review_error(error: crate::services::ReviewError) -> ApiError {
    use crate::services::ReviewError;
    match error {
        ReviewError::Off => ApiError::EnrichmentOff,
        ReviewError::NotWaiting => ApiError::EnrichmentNotWaiting,
        ReviewError::Moved => ApiError::EnrichmentMoved,
        ReviewError::Unfit => ApiError::EnrichmentUnfit,
        ReviewError::Service(error) => service_error(error),
    }
}

/// Whether the enrichment is allowed here and on for this library, whether a
/// pass is running, and how many albums are in each state. Owners and
/// managers only.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/enrichment", tag = "enrichment", params(("library_id" = Uuid, Path)), responses((status = 200, body = crate::services::EnrichmentStatus), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn enrichment_status(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::EnrichmentStatus>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .enrichment_status(user.id, library_id)
        .await
        .map(Json)
        .map_err(enrichment_error)
}

/// Enrols the library, or takes it out. Enrolling starts a pass, and answers
/// **409** `enrichment_off` while the operator's switch is off; leaving is
/// always allowed, keeps what was found, and asks nothing more from the next
/// album on. Owners and managers only.
#[utoipa::path(patch, path = "/api/v2/libraries/{library_id}/enrichment", tag = "enrichment", params(("library_id" = Uuid, Path)), request_body = SetEnrichmentRequest, responses((status = 200, body = crate::services::EnrichmentStatus), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn set_enrichment(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<SetEnrichmentRequest>,
) -> Result<Json<crate::services::EnrichmentStatus>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .set_library_enrichment(user.id, library_id, request.enabled)
        .await
        .map(Json)
        .map_err(enrichment_error)
}

/// Asks for a pass over the albums not compared yet, those that changed since,
/// and those MusicBrainz knew nothing of thirty days ago. One already running
/// takes the request in. **409** `enrichment_off` while the operator's switch
/// or the library's is off. Owners and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/run", tag = "enrichment", params(("library_id" = Uuid, Path)), responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn run_enrichment(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .request_enrichment_pass(user.id, library_id)
        .await
        .map(|()| StatusCode::ACCEPTED)
        .map_err(enrichment_error)
}

/// One page of the library's albums with the release each was matched with,
/// the most recently decided first. **422** for a state the server does not
/// know. Owners and managers only.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/enrichment/albums", tag = "enrichment", params(("library_id" = Uuid, Path), ("state" = Option<crate::services::AlbumDecisionState>, Query), ("offset" = Option<i64>, Query), ("limit" = Option<i64>, Query)), responses((status = 200, body = [crate::services::EnrichmentAlbum]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn enrichment_albums(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    Query(query): Query<EnrichmentAlbumsQuery>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::EnrichmentAlbum>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let decision = match query.state.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => {
            Some(crate::services::AlbumDecisionState::parse(value).ok_or(ApiError::Validation)?)
        }
        None => None,
    };
    let page =
        crate::services::BrowsePage::new(query.offset, query.limit).map_err(service_error)?;
    state
        .services
        .enrichment_albums(user.id, library_id, decision, page)
        .await
        .map(Json)
        .map_err(enrichment_error)
}

/// Fills the album's empty fields from the release it waits with, whatever the
/// score. The release is looked up again first, and the album as it then reads
/// is what is answered. An album refused before can be accepted after all.
/// **409** `enrichment_off` while a switch is off, `enrichment_not_waiting`
/// when there is nothing to accept, `enrichment_moved` when the album changed
/// meanwhile or waits with another release than `release_id`, and `enrichment_unfit` when the release no longer has any of its
/// tracks; **503** when MusicBrainz does not answer. Owners and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/albums/{album_id}/accept", tag = "enrichment", params(("library_id" = Uuid, Path), ("album_id" = Uuid, Path)), request_body = DecideEnrichmentRequest, responses((status = 200, body = crate::services::EnrichmentAlbum), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn accept_enrichment_album(
    State(state): State<AppState>,
    Path((library_id, album_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<DecideEnrichmentRequest>,
) -> Result<Json<crate::services::EnrichmentAlbum>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .accept_enrichment_album(user.id, library_id, album_id, &request.release_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Refuses the release the album waits with, and takes back what an earlier
/// match filled. No pass looks at the album again unless it is retried. Works with the enrichment off.
/// **409** `enrichment_not_waiting` when there is nothing to refuse,
/// `enrichment_moved` when the album waits with another release. Owners and
/// managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/albums/{album_id}/reject", tag = "enrichment", params(("library_id" = Uuid, Path), ("album_id" = Uuid, Path)), request_body = DecideEnrichmentRequest, responses((status = 200, body = crate::services::EnrichmentAlbum), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn reject_enrichment_album(
    State(state): State<AppState>,
    Path((library_id, album_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<DecideEnrichmentRequest>,
) -> Result<Json<crate::services::EnrichmentAlbum>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .reject_enrichment_album(user.id, library_id, album_id, &request.release_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Empties the fields a match filled, and only those: a value the files or a
/// correction have given since stays. The album is then refused, so no pass
/// fills it again. Works with the enrichment off. **409**
/// `enrichment_not_waiting` when nothing was applied, `enrichment_moved` when
/// the decision is about another release. Owners and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/albums/{album_id}/undo", tag = "enrichment", params(("library_id" = Uuid, Path), ("album_id" = Uuid, Path)), request_body = DecideEnrichmentRequest, responses((status = 200, body = crate::services::EnrichmentAlbum), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn undo_enrichment_album(
    State(state): State<AppState>,
    Path((library_id, album_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(request): Json<DecideEnrichmentRequest>,
) -> Result<Json<crate::services::EnrichmentAlbum>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .undo_enrichment_album(user.id, library_id, album_id, &request.release_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Forgets what was decided of the album, taking back what it filled, and asks
/// for a pass to compare it afresh. **409** `enrichment_off` while a switch is
/// off, `enrichment_not_waiting` when it was not compared yet. Owners and
/// managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/albums/{album_id}/retry", tag = "enrichment", params(("library_id" = Uuid, Path), ("album_id" = Uuid, Path)), responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn retry_enrichment_album(
    State(state): State<AppState>,
    Path((library_id, album_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .retry_enrichment_album(user.id, library_id, album_id)
        .await
        .map(|()| StatusCode::ACCEPTED)
        .map_err(review_error)
}

/// Accepts every `confident` album of the library that was so in the status
/// `as_of` comes from. Answers at once; the
/// background pass looks each up again, ahead of the albums not compared yet,
/// and applies it if MusicBrainz still leaves no doubt. `albums.accepting` in
/// the status says how many are left. **409** `enrichment_off` while a switch
/// is off; turning the library's off forgets the ones left. Owners and managers
/// only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/albums/accept-confident", tag = "enrichment", params(("library_id" = Uuid, Path)), request_body = AcceptConfidentRequest, responses((status = 202, body = crate::services::EnrichmentStatus), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn accept_confident_albums(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<AcceptConfidentRequest>,
) -> Result<(StatusCode, Json<crate::services::EnrichmentStatus>), ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .accept_confident_albums(user.id, library_id, request.as_of)
        .await
        .map(|status| (StatusCode::ACCEPTED, Json(status)))
        .map_err(review_error)
}

/// The accept route, mounted apart as a job's approval is: it waits on
/// MusicBrainz for up to the same budget, which the ordinary timeout would cut
/// short.
pub fn enrichment_accept_router(state: AppState, ordinary: std::time::Duration) -> axum::Router {
    axum::Router::new()
        .route(
            "/api/v2/libraries/{library_id}/enrichment/albums/{album_id}/accept",
            axum::routing::post(accept_enrichment_album),
        )
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            ordinary.saturating_add(crate::services::APPROVAL_LOOKUP_BUDGET),
        ))
        .with_state(state)
}
