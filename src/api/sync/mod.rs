//! The sync journal: changes, snapshot, acknowledgement and the socket.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

#[derive(Debug, Deserialize)]
pub struct SyncQuery {
    pub after: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SyncAckRequest {
    pub device_id: Uuid,
    pub cursor: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SyncSnapshot {
    pub cursor: i64,
    pub playlists: Vec<crate::services::PlaylistItem>,
    pub favorites: Vec<StarredEntry>,
    pub ratings: Vec<crate::services::RatingItem>,
    pub queue: Option<crate::services::QueueItem>,
    pub history: Vec<crate::services::HistoryItem>,
    pub shares: Vec<ShareResponse>,
    pub bookmarks: Vec<crate::services::BookmarkItem>,
}

#[utoipa::path(
    get,
    path = "/api/v2/sync/changes",
    tag = "sync",
    params(("after" = Option<i64>, Query), ("limit" = Option<i64>, Query)),
    responses(
        (status = 200, body = crate::storage::sync::SyncPage),
        (status = 401, body = ErrorResponse),
        (
            status = 409,
            description = "`code` is `cursor_expired`: the cursor precedes the oldest \
                           retained event, so the gap cannot be replayed. Discard the local \
                           projection, take a fresh /sync/snapshot and resume from its \
                           cursor. Distinct from `conflict`, which is about operation ids.",
            body = ErrorResponse
        ),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn sync_changes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SyncQuery>,
) -> Result<Json<crate::storage::sync::SyncPage>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let after = query.after.unwrap_or(0);
    let limit = query
        .limit
        .unwrap_or(crate::storage::sync::DEFAULT_SYNC_LIMIT);
    if after < 0 || limit <= 0 || limit > crate::storage::sync::MAX_SYNC_LIMIT {
        return Err(ApiError::Validation);
    }
    state
        .sync
        .changes(user.id, after, limit)
        .await
        .map(Json)
        .map_err(sync_error)
}

#[utoipa::path(
    get,
    path = "/api/v2/sync/snapshot",
    tag = "sync",
    responses((status = 200, body = SyncSnapshot), (status = 401, body = ErrorResponse))
)]
pub async fn sync_snapshot(
    State(state): State<AppState>,
    ingress: crate::http::ingress::Ingress,
    headers: HeaderMap,
) -> Result<Json<SyncSnapshot>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let snapshot = state
        .services
        .sync_snapshot(user.id, crate::storage::sync::MAX_SYNC_LIMIT)
        .await
        .map_err(service_error)?;
    let favorites = snapshot
        .favorites
        .into_iter()
        .map(|(entity_type, entity_id, starred_at)| StarredEntry {
            entity_type,
            entity_id,
            starred_at,
        })
        .collect();
    let shares = snapshot
        .shares
        .into_iter()
        .map(|share| share_response(&state, &ingress, share))
        .collect();
    Ok(Json(SyncSnapshot {
        cursor: snapshot.cursor,
        playlists: snapshot.playlists,
        favorites,
        ratings: snapshot.ratings,
        queue: snapshot.queue,
        history: snapshot.history,
        shares,
        bookmarks: snapshot.bookmarks,
    }))
}

#[utoipa::path(
    put,
    path = "/api/v2/sync/ack",
    tag = "sync",
    request_body = SyncAckRequest,
    responses(
        (status = 204),
        (status = 401, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn sync_ack(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<SyncAckRequest>,
) -> Result<StatusCode, ApiError> {
    let user = authenticated(&state, &headers, Access::Write).await?;
    let acknowledged = state
        .sync
        .acknowledge(user.id, request.device_id, request.cursor)
        .await
        .map_err(db_error)?;
    if !acknowledged {
        return Err(ApiError::Validation);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The socket is an edge-triggered wake-up channel. A client always follows a
/// notice with `GET /sync/changes`; the durable cursor, not socket delivery, is
/// the synchronization guarantee.
#[utoipa::path(
    get,
    path = "/api/v2/sync/socket",
    tag = "sync",
    params(("after" = Option<i64>, Query)),
    responses(
        (status = 101, description = "WebSocket cursor notifications"),
        (status = 401, body = ErrorResponse),
        (status = 422, body = ErrorResponse)
    )
)]
pub async fn sync_socket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SyncQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let after = query.after.unwrap_or(0);
    if after < 0 {
        return Err(ApiError::Validation);
    }
    // Kept so the socket can ask again later (#478): the session by its id,
    // since a refresh rotates the access token it presented, and an API token
    // by its hash. Nothing else here authenticates a request.
    let credential = match user.session_id {
        Some(session_id) => crate::storage::database::LiveCredential::Session(session_id),
        None => {
            crate::storage::database::LiveCredential::ApiToken(crate::auth::security::token_hash(
                bearer_token(&headers).ok_or(ApiError::Unauthorized)?,
            ))
        }
    };
    let opened = OpenedBy {
        user_id: user.id,
        credential,
    };
    // The socket carries notices one way. What a client may send is a ping,
    // a pong or a close, each at most 125 bytes by RFC 6455, and anything else
    // is read and dropped. The library default buffers 64 MiB per message
    // before dropping it, so one connection could hold that much memory for
    // nothing; past this, the connection is closed (RFC-023 decision 5).
    Ok(upgrade
        .max_message_size(MAX_SOCKET_MESSAGE_BYTES)
        .max_frame_size(MAX_SOCKET_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve_sync_socket(socket, state, opened, after))
        .into_response())
}

/// The largest message or frame the sync socket accepts from a client.
const MAX_SOCKET_MESSAGE_BYTES: usize = 4 * 1024;

/// Who opened a sync socket, and with what.
pub(super) struct OpenedBy {
    pub user_id: Uuid,
    pub credential: crate::storage::database::LiveCredential,
}

/// The close code a socket ends with once its credential no longer
/// authenticates: 1008, policy violation (RFC 6455 §7.4.1). A client reads it
/// as "sign in again", not as a network failure worth retrying as it is.
const CREDENTIAL_ENDED: u16 = 1008;

/// The close code a socket ends with when its credential could not be asked
/// about at all, the database failing to answer: 1011, an unexpected condition
/// on the server. Nothing is known about the credential, so it is not called
/// ended; a client reconnects, and the upgrade answers 401 if it has.
const CREDENTIAL_UNCHECKED: u16 = 1011;

/// Why the socket must end now, as the close frame that says so; `None` while
/// the credential still authenticates. What cannot be confirmed is not
/// assumed: an error reading the database ends the socket too, under its own
/// code, and a client that is still entitled reconnects at the price of one
/// request.
async fn ending(state: &AppState, opened: &OpenedBy) -> Option<Message> {
    let (code, reason) = match state
        .db
        .connection_credential_live(
            &opened.credential,
            opened.user_id,
            crate::auth::authentication::now_ms(),
        )
        .await
    {
        Ok(true) => return None,
        Ok(false) => (
            CREDENTIAL_ENDED,
            "the credential that opened this socket no longer authenticates",
        ),
        Err(_) => (
            CREDENTIAL_UNCHECKED,
            "the credential that opened this socket could not be checked; reconnect",
        ),
    };
    Some(Message::Close(Some(axum::extract::ws::CloseFrame {
        code,
        reason: reason.into(),
    })))
}

/// Sends a notice, every one of them, the catch-up included, only once the
/// credential has been asked again: nothing more is said to a credential that
/// has ended, not even that the account it lost is still active. Answers
/// whether the socket goes on.
async fn send_entitled_notice(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    state: &AppState,
    opened: &OpenedBy,
    cursor: i64,
) -> bool {
    if let Some(close) = ending(state, opened).await {
        let _ = sender.send(close).await;
        return false;
    }
    send_sync_notice(sender, cursor).await.is_ok()
}

pub(super) async fn serve_sync_socket(
    socket: WebSocket,
    state: AppState,
    opened: OpenedBy,
    after: i64,
) {
    let user_id = opened.user_id;
    let (mut sender, mut receiver) = socket.split();
    let mut notices = state.sync.subscribe();
    if let Ok(cursor) = state.sync.latest_user_cursor(user_id).await {
        // The upgrade authenticated, but the credential may have ended while
        // the cursor was read: the catch-up is a notice like the others.
        if cursor > after && !send_entitled_notice(&mut sender, &state, &opened, cursor).await {
            return;
        }
    }
    let mut heartbeat = tokio::time::interval(state.sync_socket_heartbeat);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    heartbeat.tick().await;
    let mut awaiting_pong = false;
    loop {
        tokio::select! {
            incoming = receiver.next() => match incoming {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(Message::Pong(_))) => awaiting_pong = false,
                Some(Ok(Message::Ping(payload))) => {
                    if sender.send(Message::Pong(payload)).await.is_err() {
                        break;
                    }
                }
                Some(Ok(_)) => {}
            },
            notice = notices.recv() => match sync_notice_action(&state.sync, user_id, notice).await {
                Ok(SyncNoticeAction::Send(cursor)) => {
                    if !send_entitled_notice(&mut sender, &state, &opened, cursor).await {
                        break;
                    }
                }
                Ok(SyncNoticeAction::Continue) => {}
                Ok(SyncNoticeAction::Close) | Err(_) => break,
            },
            _ = heartbeat.tick() => {
                // The bound on how long a revoked socket lives: one heartbeat.
                if let Some(close) = ending(&state, &opened).await {
                    let _ = sender.send(close).await;
                    break;
                }
                if awaiting_pong || sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
                awaiting_pong = true;
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum SyncNoticeAction {
    Send(i64),
    Continue,
    Close,
}

pub(super) async fn sync_notice_action(
    sync: &crate::storage::sync::SyncService,
    user_id: Uuid,
    notice: Result<
        (Uuid, crate::storage::sync::SyncNotice),
        tokio::sync::broadcast::error::RecvError,
    >,
) -> Result<SyncNoticeAction, sqlx::Error> {
    match notice {
        Ok((notice_user, notice)) if notice_user == user_id => {
            Ok(SyncNoticeAction::Send(notice.cursor))
        }
        Ok(_) => Ok(SyncNoticeAction::Continue),
        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => sync
            .latest_user_cursor(user_id)
            .await
            .map(SyncNoticeAction::Send),
        Err(tokio::sync::broadcast::error::RecvError::Closed) => Ok(SyncNoticeAction::Close),
    }
}

pub(super) async fn send_sync_notice(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    cursor: i64,
) -> Result<(), axum::Error> {
    let body = serde_json::to_string(&crate::storage::sync::SyncNotice { cursor })
        .expect("sync notice serializes");
    sender.send(Message::Text(body.into())).await
}

#[cfg(test)]
mod tests;
