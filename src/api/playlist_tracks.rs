//! Putting a set of tracks in a playlist, and taking it back: what an
//! "add to a playlist" window asks (which playlists hold these tracks, add
//! the missing ones, undo it).

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct PlaylistTracksRequest {
    /// The tracks, 10,000 at most. One named twice counts once.
    pub track_ids: Vec<Uuid>,
}

/// How many of the tracks named each of the caller's own playlists holds.
///
/// A read, sent as a `POST` because an artist's tracks do not fit an address.
/// A playlist that holds none of them is left out, and so is another
/// account's public one: nothing could be added to it.
// Not tagged `user-data`: every `POST` under that tag is documented as taking
// an operation id, and this one changes nothing.
#[utoipa::path(post, path = "/api/v2/playlists/membership", tag = "catalog", request_body = PlaylistTracksRequest, responses((status = 200, body = [crate::services::PlaylistMembership]), (status = 401, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn playlist_membership(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Reads>,
    Json(request): Json<PlaylistTracksRequest>,
) -> Result<Json<Vec<crate::services::PlaylistMembership>>, ApiError> {
    state
        .services
        .playlist_membership(user.id, &request.track_ids)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Appends the tracks the playlist does not hold yet, in the order given, and
/// answers which they were. The `add` of an update appends every track it is
/// given, a second copy included.
#[utoipa::path(post, path = "/api/v2/playlists/{playlist_id}/add-missing", tag = "user-data", params(("playlist_id" = Uuid, Path)), request_body = PlaylistTracksRequest, responses((status = 200, body = crate::services::PlaylistAddition), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn add_missing_playlist_tracks(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path(playlist_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<PlaylistTracksRequest>,
) -> Result<Json<crate::services::PlaylistAddition>, ApiError> {
    let context = mutation_context(&state, &headers, user.id).await?;
    state
        .services
        .add_missing_playlist_tracks(user.id, playlist_id, &request.track_ids, context)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Removes every entry the caller is shown of the tracks named, repeats
/// included, and answers which tracks went. A track the playlist does not hold
/// is passed over, so asking twice is asking once.
#[utoipa::path(post, path = "/api/v2/playlists/{playlist_id}/remove-tracks", tag = "user-data", params(("playlist_id" = Uuid, Path)), request_body = PlaylistTracksRequest, responses((status = 200, body = crate::services::PlaylistRemoval), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn remove_playlist_tracks(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path(playlist_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<PlaylistTracksRequest>,
) -> Result<Json<crate::services::PlaylistRemoval>, ApiError> {
    let context = mutation_context(&state, &headers, user.id).await?;
    state
        .services
        .remove_playlist_tracks(user.id, playlist_id, &request.track_ids, context)
        .await
        .map(Json)
        .map_err(service_error)
}

/// These three routes, each taking as many tracks as a playlist may hold.
pub(super) fn playlist_tracks_router() -> Router<AppState> {
    Router::new()
        .route("/api/v2/playlists/membership", post(playlist_membership))
        .route(
            "/api/v2/playlists/{playlist_id}/add-missing",
            post(add_missing_playlist_tracks),
        )
        .route(
            "/api/v2/playlists/{playlist_id}/remove-tracks",
            post(remove_playlist_tracks),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            crate::services::playlist_write_body_limit(),
        ))
}
