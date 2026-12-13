//! The catalogue search (RFC-033, step 4): MusicBrainz, asked by the server
//! for a member looking for a record or an approver choosing an edition.

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use super::{authenticated, job_error, Access, ApiError, ErrorResponse};
use crate::app::AppState;
use crate::services::{CatalogueEdition, CatalogueQuery, CatalogueReleases};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CatalogueSearchQuery {
    /// The record's title, up to 200 characters.
    pub q: String,
    /// Its artist, to narrow the search.
    pub artist: Option<String>,
    /// Keep only the editions of this MusicBrainz release group.
    pub release_group: Option<Uuid>,
    /// How many releases at most, from 1 to 25; 25 when absent.
    pub limit: Option<u32>,
}

/// Searches MusicBrainz for the editions of a record, through the server.
/// Open to a member of a library that lets releases be asked for, and to an
/// owner or a manager of any; one search runs at a time for an account.
#[utoipa::path(get, path = "/api/v2/catalog-search/releases", tag = "workers", params(CatalogueSearchQuery), responses((status = 200, body = CatalogueReleases), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "The caller could neither ask for a release nor decide a job in any library"), (status = 422, body = ErrorResponse), (status = 503, body = ErrorResponse, description = "`musicbrainz_unavailable`")))]
pub async fn search_catalogue_releases(
    State(state): State<AppState>,
    Query(query): Query<CatalogueSearchQuery>,
    headers: HeaderMap,
) -> Result<Json<CatalogueReleases>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .search_catalogue(
            user.id,
            CatalogueQuery {
                title: query.q,
                artist: query.artist,
                release_group_mbid: query.release_group,
                limit: query.limit,
            },
        )
        .await
        .map(Json)
        .map_err(job_error)
}

/// One edition with its tracklist, as an approval would freeze it.
#[utoipa::path(get, path = "/api/v2/catalog-search/releases/{release_mbid}", tag = "workers", params(("release_mbid" = Uuid, Path)), responses((status = 200, body = CatalogueEdition), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "MusicBrainz knows no such release, or the caller may not search"), (status = 422, body = ErrorResponse, description = "A tracklist no edition can be frozen from"), (status = 503, body = ErrorResponse, description = "`musicbrainz_unavailable`")))]
pub async fn get_catalogue_release(
    State(state): State<AppState>,
    Path(release_mbid): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<CatalogueEdition>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .catalogue_edition(user.id, release_mbid)
        .await
        .map(Json)
        .map_err(job_error)
}
