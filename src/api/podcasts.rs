//! Podcasts (RFC-025).
//!
//! Tagged `podcasts`: one list per instance, so nothing here is user data in
//! the synchronization sense. Every write answers 404 to an account that may not
//! make it — the same blur `Forbidden` gets everywhere — and the overview says
//! in advance whether this account may manage (`can_manage`) and whether it
//! may have episodes downloaded (`downloads`).
//!
//! Two writes are every enabled account's (RFC-035): asking for an episode's
//! download, within a share, and giving back a copy it asked for. Each
//! episode says which of the two this account may do with it.

use super::*;

use crate::services::{DownloadFailure, DownloadFull, DownloadRate, PodcastFailure};

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreatePodcastChannelRequest {
    /// The feed's address: absolute https, or http where the operator allows
    /// it; no user information.
    pub url: String,
}

/// A feed that could not be subscribed to, and why, as a word from a fixed
/// list: `destination_refused`, `address_refused`, `too_many_redirects`,
/// `too_large`, `unreached`, `http_<status>` or `invalid_feed`.
#[derive(Debug, Serialize, ToSchema)]
pub struct FeedErrorResponse {
    /// Always `feed_rejected`.
    pub code: &'static str,
    pub message: &'static str,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct NewestQuery {
    pub count: Option<i64>,
}

#[utoipa::path(get, path = "/api/v2/podcasts", tag = "podcasts", responses((status = 200, body = crate::services::PodcastOverview), (status = 401, body = ErrorResponse)))]
pub async fn podcast_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<crate::services::PodcastOverview>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .podcast_overview(user.id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Subscribes: the feed is fetched and read before anything is stored, so a
/// typo or an unreachable host leaves nothing behind.
#[utoipa::path(post, path = "/api/v2/podcasts", tag = "podcasts", request_body = CreatePodcastChannelRequest, responses((status = 201, body = crate::services::PodcastChannelItem), (status = 401, body = ErrorResponse), (status = 404, description = "Podcasts are off, or this account may not manage them", body = ErrorResponse), (status = 409, description = "Already subscribed, or the instance holds as many channels as it may", body = ErrorResponse), (status = 422, description = "Not an address a feed may be fetched from, or the feed could not be read", body = FeedErrorResponse)))]
pub async fn create_podcast_channel(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Json(request): Json<CreatePodcastChannelRequest>,
) -> Result<(StatusCode, Json<crate::services::PodcastChannelItem>), PodcastRejection> {
    match state
        .services
        .create_podcast_channel(user.id, &request.url)
        .await
    {
        Ok(channel) => Ok((StatusCode::CREATED, Json(channel))),
        Err(PodcastFailure::Service(error)) => Err(service_error(error).into()),
        Err(PodcastFailure::Feed(reason)) => Err(PodcastRejection::Feed(reason)),
    }
}

/// What subscribing refuses with: the ordinary API error, or a feed that could
/// not be fetched or read.
#[derive(Debug)]
pub enum PodcastRejection {
    Api(ApiError),
    Feed(String),
}

impl From<ApiError> for PodcastRejection {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl IntoResponse for PodcastRejection {
    fn into_response(self) -> Response {
        match self {
            Self::Api(error) => error.into_response(),
            Self::Feed(reason) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(FeedErrorResponse {
                    code: "feed_rejected",
                    message: "The feed could not be fetched or read",
                    reason,
                }),
            )
                .into_response(),
        }
    }
}

/// Fetches every channel again, in the background.
#[utoipa::path(post, path = "/api/v2/podcasts/refresh", tag = "podcasts", responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn refresh_podcasts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .refresh_podcasts(user.id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::ACCEPTED)
}

#[utoipa::path(get, path = "/api/v2/podcasts/{channel_id}", tag = "podcasts", params(("channel_id" = Uuid, Path)), responses((status = 200, description = "The channel and its episodes, newest first, with this account's position in each", body = crate::services::PodcastChannelItem), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_podcast_channel(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::PodcastChannelItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .podcast_channel(user.id, channel_id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(delete, path = "/api/v2/podcasts/{channel_id}", tag = "podcasts", params(("channel_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn delete_podcast_channel(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .delete_podcast_channel(user.id, channel_id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v2/podcast-episodes/newest", tag = "podcasts", params(("count" = Option<i64>, Query, description = "20 by default, at most 500")), responses((status = 200, body = [crate::services::PodcastEpisodeItem]), (status = 401, body = ErrorResponse)))]
pub async fn newest_podcast_episodes(
    State(state): State<AppState>,
    Query(query): Query<NewestQuery>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::PodcastEpisodeItem>>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .newest_podcast_episodes(
            user.id,
            query
                .count
                .unwrap_or(crate::services::NEWEST_EPISODES_DEFAULT),
        )
        .await
        .map(Json)
        .map_err(service_error)
}

/// One episode. A stored one plays through
/// `POST /api/v2/tracks/{episode_id}/stream-ticket`, and its position is kept
/// with `PUT /api/v2/bookmarks/{episode_id}`, as a track's is.
#[utoipa::path(get, path = "/api/v2/podcast-episodes/{episode_id}", tag = "podcasts", params(("episode_id" = Uuid, Path)), responses((status = 200, body = crate::services::PodcastEpisodeItem), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn get_podcast_episode(
    State(state): State<AppState>,
    Path(episode_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<crate::services::PodcastEpisodeItem>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    state
        .services
        .podcast_episode(user.id, episode_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/// Queues the episode's download. Its status moves to `downloading`, then to
/// `completed` or `error`.
///
/// Every enabled account may ask (RFC-035). A manager is held to the
/// instance's quota. Any other account asks only for an episode of a channel
/// the directory knows — the episode's `can_download` says so — and is held
/// to a share in bytes, a number of downloads an hour and a number waiting at
/// once. An episode already stored or on its way answers 202 and costs
/// nothing.
#[utoipa::path(post, path = "/api/v2/podcast-episodes/{episode_id}/download", tag = "podcasts", params(("episode_id" = Uuid, Path)), responses((status = 202), (status = 401, body = ErrorResponse), (status = 404, description = "No such episode, or not one this account may have downloaded", body = ErrorResponse), (status = 409, description = "`podcast_download_share_full` or `podcast_downloads_share_full`: only giving a copy back makes room", body = ErrorResponse), (status = 429, description = "`podcast_downloads_busy` or `podcast_downloads_hour_spent`; `Retry-After` says when to ask again", body = ErrorResponse)))]
pub async fn download_podcast_episode(
    State(state): State<AppState>,
    Path(episode_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, DownloadRejection> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .download_podcast_episode(user.id, episode_id)
        .await?;
    Ok(StatusCode::ACCEPTED)
}

/// Gives the episode's copy back: the file is removed and the episode is
/// `new` again, still in the list, for anybody to ask for.
///
/// For the account that asked for it while it was not a manager, and for
/// every manager; the episode's `can_remove_download` says so. Not a
/// deletion: an episode a manager deleted answers 404 here, and so does one
/// with nothing to give back.
#[utoipa::path(delete, path = "/api/v2/podcast-episodes/{episode_id}/download", tag = "podcasts", params(("episode_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 503, description = "The file could not be removed; nothing was changed", body = ErrorResponse)))]
pub async fn remove_podcast_download(
    State(state): State<AppState>,
    Path(episode_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .remove_podcast_download(user.id, episode_id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

/// What asking for a download refuses with: the ordinary API error, or one of
/// the bounds an account that is not a manager is held to.
#[derive(Debug)]
pub enum DownloadRejection {
    Api(ApiError),
    Full(DownloadFull),
    Rate(DownloadRate),
}

impl From<ApiError> for DownloadRejection {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<DownloadFailure> for DownloadRejection {
    fn from(failure: DownloadFailure) -> Self {
        match failure {
            DownloadFailure::Service(error) => Self::Api(service_error(error)),
            DownloadFailure::Full(full) => Self::Full(full),
            DownloadFailure::Rate(rate) => Self::Rate(rate),
        }
    }
}

impl IntoResponse for DownloadRejection {
    fn into_response(self) -> Response {
        let answer = |status: StatusCode, code: &'static str, message: &'static str| {
            (status, Json(ErrorResponse { code, message })).into_response()
        };
        match self {
            Self::Api(error) => error.into_response(),
            // What only giving a copy back makes room for: no `Retry-After`
            // would be true.
            Self::Full(DownloadFull::Account) => answer(
                StatusCode::CONFLICT,
                "podcast_download_share_full",
                "The episodes this account had downloaded take as much room as one account may",
            ),
            Self::Full(DownloadFull::Listeners) => answer(
                StatusCode::CONFLICT,
                "podcast_downloads_share_full",
                "Accounts that are not administrators have had as much downloaded as they may together",
            ),
            Self::Rate(rate) => {
                let (code, message, seconds) = match rate {
                    DownloadRate::Busy => (
                        "podcast_downloads_busy",
                        "Too many episodes are waiting to be downloaded; try again shortly",
                        "60",
                    ),
                    DownloadRate::Hour => (
                        "podcast_downloads_hour_spent",
                        "Too many downloads this hour; try again later",
                        "3600",
                    ),
                };
                let mut response = answer(StatusCode::TOO_MANY_REQUESTS, code, message);
                response
                    .headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from_static(seconds));
                response
            }
        }
    }
}

/// Removes the episode's file and marks it deleted, so a refresh does not
/// bring it back.
#[utoipa::path(delete, path = "/api/v2/podcast-episodes/{episode_id}", tag = "podcasts", params(("episode_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 503, description = "The file could not be removed; nothing was changed", body = ErrorResponse)))]
pub async fn delete_podcast_episode(
    State(state): State<AppState>,
    Path(episode_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    state
        .services
        .delete_podcast_episode(user.id, episode_id)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}
