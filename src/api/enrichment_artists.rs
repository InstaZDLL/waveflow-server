//! The artists of an enrolled library, compared with MusicBrainz (RFC-032
//! decisions 5 and 10): the review of what a pass found for each.

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::access::{Caller, Writes};
use super::enrichment::{enrichment_error, review_error};
use super::{authenticated, service_error, Access, ApiError, ErrorResponse};
use crate::app::AppState;

#[derive(Debug, Deserialize, ToSchema)]
pub struct DecideEnrichmentArtistRequest {
    /// The `candidate.id` being decided on, as the artist was read: another
    /// one the server has come to since is not decided on in its place.
    pub musicbrainz_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RetryEnrichmentArtistRequest {
    /// The artist as it was read: its `state`, its `candidate.id` if it had
    /// one, and its `updated_at`. A decision taken since is not forgotten in
    /// the place of the one that was looked at, be it within the millisecond.
    pub state: String,
    pub musicbrainz_id: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AcceptCreditedArtistsRequest {
    /// `artists.credited_token` of the status the artists were counted in:
    /// it names them, and others are not accepted in their place.
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct EnrichmentArtistsQuery {
    pub state: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

/// One page of the library's artists with the MusicBrainz artist each was
/// compared with, the most recently decided first. **422** for a state the
/// server does not know. Owners and managers only.
#[utoipa::path(get, path = "/api/v2/libraries/{library_id}/enrichment/artists", tag = "enrichment", params(("library_id" = Uuid, Path), ("state" = Option<crate::services::ArtistDecisionState>, Query), ("offset" = Option<i64>, Query), ("limit" = Option<i64>, Query)), responses((status = 200, body = [crate::services::EnrichmentArtist]), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn enrichment_artists(
    State(state): State<AppState>,
    Path(library_id): Path<Uuid>,
    Query(query): Query<EnrichmentArtistsQuery>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::EnrichmentArtist>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let decision = match query.state.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => {
            Some(crate::services::ArtistDecisionState::parse(value).ok_or(ApiError::Validation)?)
        }
        None => None,
    };
    let page =
        crate::services::BrowsePage::new(query.offset, query.limit).map_err(service_error)?;
    state
        .services
        .enrichment_artists(user.id, library_id, decision, page)
        .await
        .map(Json)
        .map_err(enrichment_error)
}

/// Accepts the MusicBrainz artist the artist waits with: its record is read
/// again first, and its facts are what the artist's page then shows. One
/// refused before can be accepted after all. **409** `enrichment_off` while a
/// switch is off, `enrichment_not_waiting` when there is nothing to accept,
/// `enrichment_moved` when the artist changed meanwhile or waits with another
/// artist than `musicbrainz_id`, and `enrichment_unfit` when MusicBrainz no
/// longer has that artist; **503** when MusicBrainz does not answer. Owners and
/// managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/artists/{artist_id}/accept", tag = "enrichment", params(("library_id" = Uuid, Path), ("artist_id" = Uuid, Path)), request_body = DecideEnrichmentArtistRequest, responses((status = 200, body = crate::services::EnrichmentArtist), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 503, body = ErrorResponse)))]
pub async fn accept_enrichment_artist(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path((library_id, artist_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<DecideEnrichmentArtistRequest>,
) -> Result<Json<crate::services::EnrichmentArtist>, ApiError> {
    state
        .services
        .accept_enrichment_artist(user.id, library_id, artist_id, &request.musicbrainz_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Refuses the MusicBrainz artist the artist waits with. No pass looks at the
/// artist again unless it is retried. Works with the enrichment off. **409**
/// `enrichment_not_waiting` when there is nothing to refuse, `enrichment_moved`
/// when the artist waits with another one. Owners and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/artists/{artist_id}/reject", tag = "enrichment", params(("library_id" = Uuid, Path), ("artist_id" = Uuid, Path)), request_body = DecideEnrichmentArtistRequest, responses((status = 200, body = crate::services::EnrichmentArtist), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn reject_enrichment_artist(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path((library_id, artist_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<DecideEnrichmentArtistRequest>,
) -> Result<Json<crate::services::EnrichmentArtist>, ApiError> {
    state
        .services
        .reject_enrichment_artist(user.id, library_id, artist_id, &request.musicbrainz_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Takes an acceptance back: the artist's page no longer shows the facts, and
/// the artist is refused, so no pass proposes it again. Works with the
/// enrichment off. **409** `enrichment_not_waiting` when the artist was not
/// accepted, `enrichment_moved` when it was accepted as another one. Owners
/// and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/artists/{artist_id}/undo", tag = "enrichment", params(("library_id" = Uuid, Path), ("artist_id" = Uuid, Path)), request_body = DecideEnrichmentArtistRequest, responses((status = 200, body = crate::services::EnrichmentArtist), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn undo_enrichment_artist(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path((library_id, artist_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<DecideEnrichmentArtistRequest>,
) -> Result<Json<crate::services::EnrichmentArtist>, ApiError> {
    state
        .services
        .undo_enrichment_artist(user.id, library_id, artist_id, &request.musicbrainz_id)
        .await
        .map(Json)
        .map_err(review_error)
}

/// Forgets what was decided of the artist, and asks for a pass to compare it
/// afresh. The body is the artist as it was read, by its `state`, its
/// candidate and its `updated_at`: **409** `enrichment_moved` when it was
/// decided of since, so that an acceptance made meanwhile is not taken back
/// unseen, and **422** for a state the server does not know. **409** `enrichment_off` while a
/// switch is off, `enrichment_not_waiting` when it was not compared yet.
/// Owners and managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/artists/{artist_id}/retry", tag = "enrichment", params(("library_id" = Uuid, Path), ("artist_id" = Uuid, Path)), request_body = RetryEnrichmentArtistRequest, responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn retry_enrichment_artist(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path((library_id, artist_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<RetryEnrichmentArtistRequest>,
) -> Result<StatusCode, ApiError> {
    let read = crate::services::ArtistRead {
        state: crate::services::ArtistDecisionState::parse(&request.state)
            .ok_or(ApiError::Validation)?,
        musicbrainz_id: request.musicbrainz_id,
        updated_at: request.updated_at,
    };
    state
        .services
        .retry_enrichment_artist(user.id, library_id, artist_id, read)
        .await
        .map(|()| StatusCode::ACCEPTED)
        .map_err(review_error)
}

/// Accepts every artist of the library that waits with a MusicBrainz artist
/// one of its matched albums vouches for: the release credits that artist
/// alone, under the very name the artist has here. Nothing is asked of
/// MusicBrainz; what is accepted is the record a pass read, so an artist whose
/// candidate came from a search by name alone is left to be accepted one at a
/// time. `artists.credited` in the status says how many this takes and
/// `artists.credited_token`, sent back as `token`, which ones: **409**
/// `enrichment_moved`, and nothing accepted, when they are no longer those,
/// by one artist more, one less or another candidate. The status answered is
/// the one after. **409** `enrichment_off` while a switch is off. Owners and
/// managers only.
#[utoipa::path(post, path = "/api/v2/libraries/{library_id}/enrichment/artists/accept-credited", tag = "enrichment", params(("library_id" = Uuid, Path)), request_body = AcceptCreditedArtistsRequest, responses((status = 200, body = crate::services::EnrichmentStatus), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse)))]
pub async fn accept_credited_artists(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path(library_id): Path<Uuid>,
    Json(request): Json<AcceptCreditedArtistsRequest>,
) -> Result<Json<crate::services::EnrichmentStatus>, ApiError> {
    state
        .services
        .accept_credited_artists(user.id, library_id, &request.token)
        .await
        .map(|(_, status)| Json(status))
        .map_err(review_error)
}
