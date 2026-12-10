//! A sync socket ends once the credential that opened it no longer
//! authenticates (#478): the session signed out, the API token revoked, the
//! account disabled or deleted — and goes on through a refresh, which rotates
//! the access token but not the session.
//!
//! The heartbeat is shortened so the bound is seconds, not thirty of them.
//! Each ending is told apart from a socket that merely went quiet by its close
//! code: 1008 is said only by the re-check.

use super::*;

use futures_util::SinkExt;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::Message;

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

const HEARTBEAT: std::time::Duration = std::time::Duration::from_millis(200);

/// A server on a port, with the heartbeat shortened.
async fn serve() -> (
    tempfile::TempDir,
    waveflow_server::AppState,
    axum::Router,
    std::net::SocketAddr,
    tokio::task::JoinHandle<()>,
) {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.sync_socket_heartbeat = HEARTBEAT;
    let state = waveflow_server::initialize(&config).await.unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let served = router.clone();
    let server = tokio::spawn(async move {
        axum::serve(listener, served).await.unwrap();
    });
    (temp, state, router, address, server)
}

async fn open(address: std::net::SocketAddr, token: &str) -> Socket {
    let mut request = format!("ws://{address}/api/v2/sync/socket?after=0")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("authorization", format!("Bearer {token}").parse().unwrap());
    tokio_tungstenite::connect_async(request).await.unwrap().0
}

/// The close code the socket ends with, read past its pings. `None` when it
/// is still open after `wait`.
async fn ending(socket: &mut Socket, wait: std::time::Duration) -> Option<CloseCode> {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        match tokio::time::timeout_at(deadline, socket.next()).await {
            Err(_) => return None,
            Ok(Some(Ok(Message::Close(frame)))) => {
                return Some(frame.map_or(CloseCode::Status, |frame| frame.code))
            }
            Ok(Some(Ok(Message::Ping(payload)))) => {
                let _ = socket.send(Message::Pong(payload)).await;
            }
            Ok(Some(Ok(_))) => {}
            Ok(Some(Err(_))) | Ok(None) => return Some(CloseCode::Abnormal),
        }
    }
}

/// An account that signs in with a password, and its first session.
async fn signed_in(
    state: &waveflow_server::AppState,
    router: &axum::Router,
    username: &str,
) -> (Uuid, serde_json::Value) {
    let password = Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    let id = state
        .db
        .create_account(username, &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let response = router
        .clone()
        .oneshot(json_request(
            "/api/v2/auth/login",
            serde_json::json!({
                "username": username,
                "password": password,
                "device_name": "socket test",
            }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    (id, json_body(response).await)
}

async fn post_with_token(
    router: &axum::Router,
    uri: &str,
    token: &str,
    body: serde_json::Value,
) -> StatusCode {
    let mut request = json_request(uri, body);
    request
        .headers_mut()
        .insert("authorization", format!("Bearer {token}").parse().unwrap());
    router.clone().oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn a_signed_out_session_closes_its_socket_and_a_refresh_does_not() {
    let (_temp, state, router, address, server) = serve().await;
    let (_id, session) = signed_in(&state, &router, "socket-session").await;
    let access = session["access_token"].as_str().unwrap();
    let mut socket = open(address, access).await;

    // A refresh rotates the access token the socket presented; the session
    // goes on, and so does the socket, across several heartbeats.
    let refreshed = router
        .clone()
        .oneshot(json_request(
            "/api/v2/auth/refresh",
            serde_json::json!({ "refresh_token": session["refresh_token"] }),
        ))
        .await
        .unwrap();
    assert_eq!(refreshed.status(), StatusCode::OK);
    let refreshed = json_body(refreshed).await;
    assert_eq!(
        ending(&mut socket, HEARTBEAT * 5).await,
        None,
        "a refresh is not a revocation"
    );

    let fresh = refreshed["access_token"].as_str().unwrap();
    assert_eq!(
        post_with_token(&router, "/api/v2/auth/logout", fresh, serde_json::json!({})).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ending(&mut socket, HEARTBEAT * 10).await,
        Some(CloseCode::Policy),
        "the socket of a signed-out session ends, and says why"
    );
    server.abort();
}

#[tokio::test]
async fn a_disabled_account_closes_its_socket() {
    let (_temp, state, router, address, server) = serve().await;
    let (id, session) = signed_in(&state, &router, "socket-disabled").await;
    let mut socket = open(address, session["access_token"].as_str().unwrap()).await;
    assert_eq!(ending(&mut socket, HEARTBEAT * 3).await, None);

    set_disabled(&state, id, true).await;
    assert_eq!(
        ending(&mut socket, HEARTBEAT * 10).await,
        Some(CloseCode::Policy)
    );
    server.abort();
}

#[tokio::test]
async fn a_revoked_api_token_closes_its_socket() {
    let (_temp, state, _router, address, server) = serve().await;
    let (owner, token) = admin_with_api_token(&state, "socket-token").await;
    let mut socket = open(address, &token).await;
    assert_eq!(ending(&mut socket, HEARTBEAT * 3).await, None);

    sqlx::query("UPDATE api_token SET revoked_at = ? WHERE user_id = ?")
        .bind(now_ms())
        .bind(owner.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    assert_eq!(
        ending(&mut socket, HEARTBEAT * 10).await,
        Some(CloseCode::Policy)
    );
    server.abort();
}

#[tokio::test]
async fn a_deleted_account_closes_its_socket() {
    let (_temp, state, router, address, server) = serve().await;
    let (_admin, admin_token) = admin_with_api_token(&state, "socket-admin").await;
    let (_id, session) = signed_in(&state, &router, "socket-deleted").await;
    let mut socket = open(address, session["access_token"].as_str().unwrap()).await;
    assert_eq!(ending(&mut socket, HEARTBEAT * 3).await, None);

    let mut request = Request::delete("/api/v2/admin/users/socket-deleted")
        .body(Body::empty())
        .unwrap();
    request.headers_mut().insert(
        "authorization",
        format!("Bearer {admin_token}").parse().unwrap(),
    );
    assert_eq!(
        router.clone().oneshot(request).await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ending(&mut socket, HEARTBEAT * 10).await,
        Some(CloseCode::Policy)
    );
    server.abort();
}

/// Before a notice, not only on the heartbeat: a change made after the
/// session ended reaches nobody, however soon after it comes.
#[tokio::test]
async fn a_notice_after_revocation_is_not_sent() {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    // Longer than the test: only the check before a notice can end it.
    config.sync_socket_heartbeat = std::time::Duration::from_secs(600);
    let state = waveflow_server::initialize(&config).await.unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let served = router.clone();
    let server = tokio::spawn(async move {
        axum::serve(listener, served).await.unwrap();
    });
    let (owner, token) = admin_with_api_token(&state, "socket-notice").await;
    // A second credential of the same account, which stays: the change below
    // is the account's own, made by a script the revocation did not touch.
    let (_second, other) = state
        .services
        .create_api_token(
            owner,
            waveflow_server::services::MintingCredential::OPERATOR,
            "socket-notice",
            "still valid",
            &[],
        )
        .await
        .unwrap();
    let mut socket = open(address, &token).await;

    sqlx::query("UPDATE api_token SET revoked_at = ? WHERE token_hash = ?")
        .bind(now_ms())
        .bind(security::token_hash(&token).as_slice())
        .execute(state.db.pool())
        .await
        .unwrap();
    assert_eq!(
        post_with_token(
            &router,
            "/api/v2/playlists",
            &other,
            serde_json::json!({ "name": "after the revocation" }),
        )
        .await,
        StatusCode::CREATED
    );

    let next = tokio::time::timeout(std::time::Duration::from_secs(10), socket.next())
        .await
        .expect("the socket neither spoke nor closed")
        .expect("the socket ended without a frame")
        .unwrap();
    match next {
        Message::Close(Some(frame)) => assert_eq!(frame.code, CloseCode::Policy),
        other => panic!("a revoked token was told {other:?}"),
    }
    server.abort();
}
