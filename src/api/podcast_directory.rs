//! The podcast directory (RFC-034): shows found by name or on a chart, and
//! subscribed by the directory's id.
//!
//! Tagged `podcasts`. Unlike the rest of that tag, these routes are every
//! enabled account's: browsing takes a reading credential and subscribing a
//! writing one, and neither asks for a manager. While podcasts are off the
//! status route says so and the others answer 404 without contacting anybody.
//!
//! No route here takes a feed address or answers one. A show is named by the
//! directory's id, and the server holds the feed.

use super::*;

use crate::services::{DirectoryFailure, DirectoryFull, DirectoryRate};

#[derive(Debug, Deserialize)]
pub struct DirectorySearchQuery {
    pub term: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectoryChartQuery {
    /// Read as text, so that a value that is no number is this route's `422`
    /// rather than the extractor's own refusal.
    pub genre: Option<String>,
}

/// The directory's id a path names, or the 404 an id that names no show
/// answers: read here rather than by the extractor, whose refusal of a path
/// that is no number would not be this API's.
fn show_id(raw: &str) -> Result<u64, DirectoryRejection> {
    raw.parse()
        .map_err(|_| DirectoryRejection::Api(ApiError::NotFound))
}

/// Whether the directory can be browsed here, the country it is asked about
/// and the genres a chart may be narrowed to. Asks nothing of the directory,
/// and answers while podcasts are off, with `available: false`.
#[utoipa::path(get, path = "/api/v2/podcasts/directory", tag = "podcasts", responses((status = 200, body = crate::services::PodcastDirectoryStatus), (status = 401, body = ErrorResponse)))]
pub async fn podcast_directory_status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<crate::services::PodcastDirectoryStatus>, ApiError> {
    authenticated(&state, &headers, Access::Read).await?;
    Ok(Json(state.services.podcast_directory_status()))
}

/// Shows found by name in the instance's storefront, asked by the server.
///
/// Up to 200 shows. None carries its feed address: a show is subscribed by
/// its `id`. `channel_id` is set on a show the instance already follows.
#[utoipa::path(get, path = "/api/v2/podcasts/directory/search", tag = "podcasts", params(
    ("term" = String, Query, description = "What to search for: one line, at most 100 characters"),
), responses((status = 200, body = crate::services::DirectoryShowList), (status = 401, body = ErrorResponse), (status = 404, description = "Podcasts are off", body = ErrorResponse), (status = 422, description = "Nothing to search for", body = ErrorResponse), (status = 429, description = "The account's minute, or the instance's, is spent; `Retry-After` says when to ask again", body = ErrorResponse), (status = 502, description = "The directory did not answer, or answered something unreadable", body = ErrorResponse)))]
pub async fn podcast_directory_search(
    State(state): State<AppState>,
    Query(query): Query<DirectorySearchQuery>,
    headers: HeaderMap,
) -> Result<Json<crate::services::DirectoryShowList>, DirectoryRejection> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    Ok(Json(
        state
            .services
            .podcast_directory_search(user.id, query.term.as_deref().unwrap_or(""))
            .await?,
    ))
}

/// The chart of the instance's country, or of one genre in it.
///
/// A chart alone does not say whether a show is explicit or how many episodes
/// it has: the server looks its shows up, and when that lookup fails the
/// chart is answered all the same with both fields `null`.
#[utoipa::path(get, path = "/api/v2/podcasts/directory/chart", tag = "podcasts", params(
    ("genre" = Option<u32>, Query, description = "One of the genres the status route lists; the whole chart without it"),
), responses((status = 200, body = crate::services::DirectoryShowList), (status = 401, body = ErrorResponse), (status = 404, description = "Podcasts are off", body = ErrorResponse), (status = 422, description = "Not a genre of the directory", body = ErrorResponse), (status = 429, description = "The account's minute, or the instance's, is spent; `Retry-After` says when to ask again", body = ErrorResponse), (status = 502, description = "The directory did not answer, or answered something unreadable", body = ErrorResponse)))]
pub async fn podcast_directory_chart(
    State(state): State<AppState>,
    Query(query): Query<DirectoryChartQuery>,
    headers: HeaderMap,
) -> Result<Json<crate::services::DirectoryShowList>, DirectoryRejection> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    Ok(Json(
        state
            .services
            .podcast_directory_chart(user.id, query.genre.as_deref())
            .await?,
    ))
}

/// The picture of a show the server listed, fetched by the server from the
/// directory's image host and kept in memory. 404 for an id it did not list,
/// for a show with no picture there, and while `WAVEFLOW_REMOTE_ARTWORK` is
/// off.
#[utoipa::path(get, path = "/api/v2/podcasts/directory/shows/{show_id}/artwork", tag = "podcasts", params(("show_id" = u64, Path, description = "The directory's id for the show")), responses((status = 200, description = "A JPEG, PNG or WebP image", content_type = "image/*"), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 429, description = "Too many pictures are being fetched; `Retry-After` says when to ask again", body = ErrorResponse)))]
pub async fn podcast_directory_artwork(
    State(state): State<AppState>,
    Path(show): Path<String>,
    headers: HeaderMap,
) -> Result<Response, DirectoryRejection> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let picture = state
        .services
        .podcast_directory_picture(user.id, show_id(&show)?)
        .await?;
    let content_type = match picture.format {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            // The address names a show, not a picture's content, so it is
            // kept for a day rather than for good; private, because the route
            // asks for a session.
            (header::CACHE_CONTROL, "private, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        picture.bytes.clone(),
    )
        .into_response())
}

/// Subscribes to a show by the directory's id, for everybody on this server.
///
/// Open to every enabled account. 201 with the new channel, or 200 with the
/// channel that already follows the show: a show already followed is never an
/// error, even when the list is full. Subscribing downloads no episode; an
/// episode is played once a manager has had it downloaded.
#[utoipa::path(post, path = "/api/v2/podcasts/directory/shows/{show_id}/subscription", tag = "podcasts", params(("show_id" = u64, Path, description = "The directory's id for the show")), responses((status = 201, description = "The channel, now in the instance's list", body = crate::services::PodcastChannelItem), (status = 200, description = "The channel that already follows this show", body = crate::services::PodcastChannelItem), (status = 401, body = ErrorResponse), (status = 404, description = "Podcasts are off, or the directory has no such show", body = ErrorResponse), (status = 409, description = "`podcast_list_full`, `podcast_accounts_share_full` or `podcast_account_full`: only a removal makes room", body = ErrorResponse), (status = 422, description = "The show's feed could not be fetched or read", body = FeedErrorResponse), (status = 429, description = "A budget or an hourly bound is spent; `Retry-After` says when to ask again", body = ErrorResponse), (status = 502, description = "The directory did not answer, or answered something unreadable", body = ErrorResponse)))]
pub async fn subscribe_from_podcast_directory(
    State(state): State<AppState>,
    Caller { user, .. }: Caller<Writes>,
    Path(show): Path<String>,
) -> Result<(StatusCode, Json<crate::services::PodcastChannelItem>), DirectoryRejection> {
    let (channel, created) = state
        .services
        .subscribe_from_directory(user.id, show_id(&show)?)
        .await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(channel)))
}

/// What a directory route refuses with.
#[derive(Debug)]
pub enum DirectoryRejection {
    Api(ApiError),
    Failure(DirectoryFailure),
}

impl From<ApiError> for DirectoryRejection {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<DirectoryFailure> for DirectoryRejection {
    fn from(failure: DirectoryFailure) -> Self {
        match failure {
            DirectoryFailure::Service(error) => Self::Api(service_error(error)),
            other => Self::Failure(other),
        }
    }
}

impl IntoResponse for DirectoryRejection {
    fn into_response(self) -> Response {
        let failure = match self {
            Self::Api(error) => return error.into_response(),
            Self::Failure(failure) => failure,
        };
        let answer = |status: StatusCode, code: &'static str, message: &'static str| {
            (status, Json(ErrorResponse { code, message })).into_response()
        };
        match failure {
            DirectoryFailure::Service(error) => service_error(error).into_response(),
            DirectoryFailure::Feed(reason) => PodcastRejection::Feed(reason).into_response(),
            DirectoryFailure::Unreached => answer(
                StatusCode::BAD_GATEWAY,
                "podcast_directory_unreached",
                "The podcast directory did not answer",
            ),
            // What only a removal gives back: no `Retry-After` would be true.
            DirectoryFailure::Full(full) => {
                let (code, message) = match full {
                    DirectoryFull::List => (
                        "podcast_list_full",
                        "This server follows as many podcasts as it may",
                    ),
                    DirectoryFull::Accounts => (
                        "podcast_accounts_share_full",
                        "Accounts that are not administrators have added as many podcasts as they may together",
                    ),
                    DirectoryFull::Account => (
                        "podcast_account_full",
                        "This account has added as many podcasts as one may",
                    ),
                };
                answer(StatusCode::CONFLICT, code, message)
            }
            // What time gives back, and how long that is at most.
            DirectoryFailure::Rate(rate) => {
                let (code, message, seconds) = match rate {
                    DirectoryRate::Budget => (
                        "podcast_directory_busy",
                        "The podcast directory is being asked as often as it allows; try again shortly",
                        "60",
                    ),
                    DirectoryRate::AccountAsks => (
                        "podcast_directory_budget_spent",
                        "Too many directory searches this minute; try again shortly",
                        "60",
                    ),
                    DirectoryRate::Attempts => (
                        "podcast_subscriptions_spent",
                        "Too many subscriptions this hour; try again later",
                        "3600",
                    ),
                    DirectoryRate::InstanceHour => (
                        "podcast_subscriptions_hour_spent",
                        "Too many podcasts were added to this server this hour; try again later",
                        "3600",
                    ),
                    DirectoryRate::FeedSlot => (
                        "podcast_subscription_busy",
                        "Other subscriptions are being made; try again shortly",
                        "5",
                    ),
                    DirectoryRate::Pictures => (
                        "podcast_directory_pictures_busy",
                        "Too many pictures are being fetched; try again shortly",
                        "5",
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

/// The directory routes that ask another host and may wait on it past an
/// ordinary request: `ordinary`, plus what a chart waits for at most — two
/// requests, each after its wait for a slot (`directory_budget`), which a
/// subscription's slot, lookup and feed slot stay under — and the feed's own
/// timeout. Every one of those has a bound of its own that answers first, so
/// this layer cuts none of them; and it would cut only the wait, since the
/// work runs in a task of its own.
pub fn podcast_directory_router(
    state: AppState,
    ordinary: Duration,
    directory_budget: Duration,
    feed_timeout: Duration,
) -> Router {
    Router::new()
        .route(
            "/api/v2/podcasts/directory/search",
            get(podcast_directory_search),
        )
        .route(
            "/api/v2/podcasts/directory/chart",
            get(podcast_directory_chart),
        )
        .route(
            "/api/v2/podcasts/directory/shows/{show_id}/subscription",
            post(subscribe_from_podcast_directory),
        )
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            ordinary
                .saturating_add(directory_budget)
                .saturating_add(feed_timeout),
        ))
        .with_state(state)
}
