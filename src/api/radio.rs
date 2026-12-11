//! Internet radio stations.
//!
//! Tagged `radio` rather than `user-data`, and that is a decision rather than a
//! spelling: the `user-data` tag selects the routes that carry the operation-id
//! protocol and appear in the desktop's journal, and a station does not. It is
//! per-account configuration, beside the API tokens and the scrobbling links.
//! See `src/services/radio.rs` for the same decision stated where the table
//! is.

use super::*;
use crate::services::{DirectoryAdd, ServiceError};

/// A station to store, whole.
///
/// The same body creates and replaces, because the protocol's
/// `updateInternetRadioStation` requires the name and the address every time.
/// Omitting `homepage_url` therefore clears it: a station is replaced, not
/// patched, and the two surfaces answer identically.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RadioStationRequest {
    /// Trimmed. A name that is empty, or only spaces, is refused.
    pub name: String,
    /// Absolute `http` or `https`, with a host. Anything else is refused — the
    /// server never fetches this, and a column of unvalidated addresses would
    /// be waiting for the first feature that did.
    pub stream_url: String,
    #[serde(default)]
    pub homepage_url: Option<String>,
    /// An image for the station, absolute `http` or `https`, which the server
    /// fetches once into the artwork store and hands out as `artwork_hash`.
    ///
    /// The one field that is not replaced by omission: absent, the image stays
    /// as it is; `null` or blank, it is cleared. A client written before the
    /// field existed — or a Subsonic one, which has no such parameter — must
    /// not take a station's image away by renaming it.
    #[serde(default, deserialize_with = "crate::services::present")]
    #[schema(value_type = Option<String>, nullable)]
    pub image_url: Option<Option<String>>,
}

impl RadioStationRequest {
    fn image(&self) -> crate::services::StationImage<'_> {
        match &self.image_url {
            None => crate::services::StationImage::Keep,
            Some(value) => crate::services::StationImage::Set(value.as_deref()),
        }
    }
}

#[utoipa::path(get, path = "/api/v2/radio-stations", tag = "radio", responses((status = 200, body = [crate::services::RadioStationItem]), (status = 401, body = ErrorResponse)))]
pub async fn list_radio_stations(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::RadioStationItem>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .radio_stations(user.id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(get, path = "/api/v2/radio-stations/{station_id}", tag = "radio", params(("station_id" = Uuid, Path)), responses((status = 200, body = crate::services::RadioStationItem), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_radio_station(
    State(state): State<AppState>,
    Path(station_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::RadioStationItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .radio_station(user.id, station_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// A station the account did not have, so `POST` and a 201. The 409 is the
/// per-account ceiling: the request is well formed and the list is full.
#[utoipa::path(post, path = "/api/v2/radio-stations", tag = "radio", request_body = RadioStationRequest, responses((status = 201, body = crate::services::RadioStationItem), (status = 401, body = ErrorResponse), (status = 409, description = "The account already holds as many stations as it may", body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn create_radio_station(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<RadioStationRequest>,
) -> Result<(StatusCode, Json<crate::services::RadioStationItem>), ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    let station = state
        .services
        .create_radio_station(
            user.id,
            &request.name,
            &request.stream_url,
            request.homepage_url.as_deref(),
            request.image_url.as_ref().and_then(Option::as_deref),
        )
        .await
        .map_err(service_error)?;
    Ok((StatusCode::CREATED, Json(station)))
}

/// `PUT` and not `PATCH`: the body carries every field, and sending it twice
/// leaves the same station. A station the account cannot see answers 404, like
/// one that does not exist.
#[utoipa::path(put, path = "/api/v2/radio-stations/{station_id}", tag = "radio", params(("station_id" = Uuid, Path)), request_body = RadioStationRequest, responses((status = 200, body = crate::services::RadioStationItem), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse)))]
pub async fn replace_radio_station(
    State(state): State<AppState>,
    Path(station_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<RadioStationRequest>,
) -> Result<Json<crate::services::RadioStationItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .update_radio_station(
            user.id,
            station_id,
            &request.name,
            &request.stream_url,
            request.homepage_url.as_deref(),
            request.image(),
        )
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(delete, path = "/api/v2/radio-stations/{station_id}", tag = "radio", params(("station_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn delete_radio_station(
    State(state): State<AppState>,
    Path(station_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .delete_radio_station(user.id, station_id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a reader filters the radio directory by. Every field is optional.
#[derive(Debug, Deserialize)]
pub struct RadioDirectoryQuery {
    pub order: Option<String>,
    pub tag: Option<String>,
    pub country: Option<String>,
    pub q: Option<String>,
    pub offset: Option<u32>,
}

/// Whether the directory can be browsed here. Asks nothing of it, so a client
/// can decide whether to show it at all.
#[utoipa::path(get, path = "/api/v2/radio/directory", tag = "radio", responses((status = 200, body = crate::services::RadioDirectoryStatus), (status = 401, body = ErrorResponse)))]
pub async fn radio_directory_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<crate::services::RadioDirectoryStatus>, ApiError> {
    authenticated(&state, &headers, Access::Read).await?;
    Ok(Json(state.services.radio_directory_status()))
}

/// A page of stations from radio-browser.info, asked by the server.
///
/// The filters combine. A station whose name or stream address could not be
/// saved is left out of the page, so `has_more` says whether the directory
/// had more, not how many are shown. 503 when the directory is off
/// (`WAVEFLOW_RADIO_DIRECTORY`) or did not answer.
#[utoipa::path(get, path = "/api/v2/radio/directory/stations", tag = "radio", params(
    ("order" = Option<String>, Query, description = "`popular` (the default: most played) or `trending`"),
    ("tag" = Option<String>, Query, description = "A genre tag, matched exactly"),
    ("country" = Option<String>, Query, description = "An ISO 3166-1 alpha-2 code"),
    ("q" = Option<String>, Query, description = "Text searched for in station names, at most 100 characters"),
    ("offset" = Option<u32>, Query, description = "Stations to skip, at most 1000; a page holds 50"),
), responses((status = 200, body = crate::services::DirectoryStationPage), (status = 401, body = ErrorResponse), (status = 422, body = ErrorResponse), (status = 429, description = "The account has sent the directory as many questions as an hour allows", body = ErrorResponse), (status = 503, description = "The directory is off, or did not answer", body = ErrorResponse)))]
pub async fn radio_directory_stations(
    State(state): State<AppState>,
    Query(query): Query<RadioDirectoryQuery>,
    headers: HeaderMap,
) -> Result<Json<crate::services::DirectoryStationPage>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .radio_directory_stations(
            user.id,
            crate::services::DirectoryRequest {
                order: query.order.as_deref(),
                tag: query.tag.as_deref(),
                country: query.country.as_deref(),
                search: query.q.as_deref(),
                offset: query.offset,
            },
        )
        .await
        .map(Json)
        .map_err(directory_error)
}

/// The genre tags most of the directory's stations carry, most first.
#[utoipa::path(get, path = "/api/v2/radio/directory/tags", tag = "radio", responses((status = 200, body = [crate::services::DirectoryTagItem]), (status = 401, body = ErrorResponse), (status = 429, description = "The account has sent the directory as many questions as an hour allows", body = ErrorResponse), (status = 503, description = "The directory is off, or did not answer", body = ErrorResponse)))]
pub async fn radio_directory_tags(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::DirectoryTagItem>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .radio_directory_tags(user.id)
        .await
        .map(Json)
        .map_err(directory_error)
}

/// Every country with stations in the directory, most stations first.
#[utoipa::path(get, path = "/api/v2/radio/directory/countries", tag = "radio", responses((status = 200, body = [crate::services::DirectoryCountryItem]), (status = 401, body = ErrorResponse), (status = 429, description = "The account has sent the directory as many questions as an hour allows", body = ErrorResponse), (status = 503, description = "The directory is off, or did not answer", body = ErrorResponse)))]
pub async fn radio_directory_countries(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::DirectoryCountryItem>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .radio_directory_countries(user.id)
        .await
        .map(Json)
        .map_err(directory_error)
}

/// What the client was shown of a directory station, to add that and nothing
/// else. The body is optional: without it, the station is added as the
/// directory gives it.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AddDirectoryStationRequest {
    /// The stream address the client showed, and checked it could play.
    pub stream_url: Option<String>,
}

/// Adds the directory's station to the account's list: the same station a
/// typed one is, within the same ceiling (409), its image fetched once.
/// 404 when the directory has no such station; 412 when the body names an
/// address the directory no longer gives, and nothing was added.
#[utoipa::path(post, path = "/api/v2/radio/directory/stations/{directory_id}", tag = "radio", params(("directory_id" = Uuid, Path, description = "The directory's own station id")), request_body(content = Option<AddDirectoryStationRequest>, description = "The address the client was shown, to add that one only"), responses((status = 201, body = crate::services::RadioStationItem), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, description = "The account already holds as many stations as it may", body = ErrorResponse), (status = 412, description = "The directory now gives the station another address", body = ErrorResponse), (status = 429, description = "The account has sent the directory as many questions as an hour allows", body = ErrorResponse), (status = 503, description = "The directory is off, or did not answer", body = ErrorResponse)))]
pub async fn add_radio_station_from_directory(
    State(state): State<AppState>,
    Path(directory_id): Path<Uuid>,
    headers: HeaderMap,
    body: Option<Json<AddDirectoryStationRequest>>,
) -> Result<(StatusCode, Json<crate::services::RadioStationItem>), ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    let expected = body
        .as_ref()
        .and_then(|Json(body)| body.stream_url.as_deref());
    match state
        .services
        .add_radio_station_from_directory(user.id, directory_id, expected)
        .await
        .map_err(directory_error)?
    {
        DirectoryAdd::Added(station) => Ok((StatusCode::CREATED, Json(station))),
        DirectoryAdd::Changed => Err(ApiError::DirectoryStationChanged),
    }
}

/// A directory route's failure: the directory off or unreached is said as
/// such, everything else as any route says it.
fn directory_error(error: ServiceError) -> ApiError {
    match error {
        ServiceError::Unavailable => ApiError::DirectoryUnavailable,
        // On these routes, the only thing busy is the account's hour.
        ServiceError::Busy => ApiError::DirectoryBudgetSpent,
        other => service_error(other),
    }
}
