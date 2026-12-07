//! Acquisition requests, the queue's permissions, and the worker handshake
//! (RFC-032). The worker is a local double: the test exercises the server's
//! contract, not an indexer or a torrent client.

use axum::{
    body::Bytes,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;
use waveflow_server::config::AcquisitionQuality;
use waveflow_server::storage::database::LibraryRole;
use waveflow_server::Config;

use super::*;

const MBID: &str = "599dffe0-62d3-44e2-a4bf-1171d6a9fa4e";
const WORKER_TOKEN: &str = "test-worker-token";

fn authorized(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value == format!("Bearer {WORKER_TOKEN}"))
}

async fn fake_search(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    if !authorized(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(json!([{
        "mbid": MBID,
        "title": "Post",
        "artist": "Björk",
        "year": 1995,
        "kind": "Album"
    }])))
}

async fn fake_release(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    if !authorized(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(json!({
        "mbid": MBID,
        "title": "Post",
        "artist": "Björk",
        "year": 1995,
        "kind": "Album",
        "tracks": [
            {"position": 1, "title": "Army of Me", "length_ms": 228000},
            {"position": 2, "title": "Hyperballad", "length_ms": 321000}
        ]
    })))
}

async fn fake_cover(headers: HeaderMap) -> Result<impl IntoResponse, StatusCode> {
    if !authorized(&headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok((
        [(header::CONTENT_TYPE, "image/jpeg")],
        Bytes::from_static(b"a cover"),
    ))
}

/// A worker that answers the three metadata calls. The queue and worker
/// handshake are tested against the server alone.
async fn start_worker() -> String {
    let app = Router::new()
        .route("/search", get(fake_search))
        .route("/release", get(fake_release))
        .route("/cover", get(fake_cover))
        .with_state(());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{address}")
}

struct Fixture {
    _temp: TempDir,
    state: waveflow_server::AppState,
    router: axum::Router,
    library_id: uuid::Uuid,
    owner_token: String,
    listener_token: String,
    stranger_token: String,
}

async fn fixture() -> Fixture {
    let worker = start_worker().await;
    let temp = tempfile::tempdir().unwrap();
    let mut config = Config::for_data_dir(temp.path().join("data"));
    config.acquisition.enabled = true;
    config.acquisition.worker_url = Some(worker);
    config.acquisition.worker_token = Some(WORKER_TOKEN.to_owned());
    config.acquisition.default_quality = AcquisitionQuality::Source;
    let state = waveflow_server::initialize(&config).await.unwrap();
    let router = waveflow_server::app(&config, state.clone());

    let password = uuid::Uuid::new_v4().to_string();
    let hash = security::hash_password(&password).unwrap();
    let owner = state
        .db
        .create_account("acq-owner", &hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let listener_password = uuid::Uuid::new_v4().to_string();
    let listener_hash = security::hash_password(&listener_password).unwrap();
    let listener = state
        .db
        .create_account("acq-listener", &listener_hash, AccountRole::User, now_ms())
        .await
        .unwrap();
    let stranger_password = uuid::Uuid::new_v4().to_string();
    let stranger_hash = security::hash_password(&stranger_password).unwrap();
    state
        .db
        .create_account("acq-stranger", &stranger_hash, AccountRole::User, now_ms())
        .await
        .unwrap();

    let music = temp.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let library_id = state
        .db
        .create_library(
            owner,
            "Music",
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    state
        .db
        .add_library_member(owner, library_id, listener, LibraryRole::Listener, now_ms())
        .await
        .unwrap();
    let owner_token = login_token(&router, "acq-owner", &password).await;
    let listener_token = login_token(&router, "acq-listener", &listener_password).await;
    let stranger_token = login_token(&router, "acq-stranger", &stranger_password).await;

    Fixture {
        _temp: temp,
        state,
        router,
        library_id,
        owner_token,
        listener_token,
        stranger_token,
    }
}

async fn call(
    router: &axum::Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let response = send_json(router, method, uri, token, body).await;
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, body)
}

#[tokio::test]
async fn a_listener_requests_the_owner_approves_and_the_worker_completes() {
    let fixture = fixture().await;
    let create = json!({
        "library_id": fixture.library_id,
        "mbid": MBID,
        "requested_quality": "source"
    });

    let (status, created) = call(
        &fixture.router,
        "POST",
        "/api/v2/acquisition/requests",
        &fixture.listener_token,
        Some(create.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["status"], "pending");
    assert_eq!(created["requested_by"], "acq-listener");
    assert_eq!(created["title"], "Post");
    let id = created["id"].as_str().unwrap().to_owned();

    // The second click returns the active row, not a second one.
    let (status, duplicate) = call(
        &fixture.router,
        "POST",
        "/api/v2/acquisition/requests",
        &fixture.listener_token,
        Some(create),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(duplicate["id"], id);

    // An administrator's own list is still their own; the whole queue needs
    // the explicit `all` flag.
    let (_admin_id, admin_token) = admin_with_api_token(&fixture.state, "acq-admin").await;
    let (status, own) = call(
        &fixture.router,
        "GET",
        "/api/v2/acquisition/requests",
        &admin_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(own["total"], 0);
    let (status, all) = call(
        &fixture.router,
        "GET",
        "/api/v2/acquisition/requests?all=true",
        &admin_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all["total"], 1);

    // A listener may not approve, and a stranger may not request into the
    // library at all.
    let (status, _) = call(
        &fixture.router,
        "POST",
        &format!("/api/v2/acquisition/requests/{id}/approve"),
        &fixture.listener_token,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(
        &fixture.router,
        "POST",
        "/api/v2/acquisition/requests",
        &fixture.stranger_token,
        Some(json!({ "library_id": fixture.library_id, "mbid": MBID })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, approved) = call(
        &fixture.router,
        "POST",
        &format!("/api/v2/acquisition/requests/{id}/approve"),
        &fixture.owner_token,
        Some(json!({ "quality": "flac" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["status"], "approved");
    assert_eq!(approved["quality"], "flac");

    // The worker needs its own token, not a user session.
    let (status, _) = call(
        &fixture.router,
        "POST",
        "/api/v2/acquisition/worker/claim",
        &fixture.owner_token,
        Some(json!({ "worker_id": "w1" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, job) = call(
        &fixture.router,
        "POST",
        "/api/v2/acquisition/worker/claim",
        WORKER_TOKEN,
        Some(json!({ "worker_id": "w1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{job}");
    assert_eq!(job["id"], id);
    assert_eq!(job["quality"], "flac");
    assert!(job["library_root"].as_str().unwrap().ends_with("music"));

    let (status, _) = call(
        &fixture.router,
        "POST",
        &format!("/api/v2/acquisition/worker/jobs/{id}/status"),
        WORKER_TOKEN,
        Some(json!({
            "worker_id": "w1",
            "status": "acquiring",
            "progress_bytes": 10,
            "total_bytes": 100
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The heartbeat renews the lease and carries live bytes without writing a
    // status row of its own.
    let (status, _) = call(
        &fixture.router,
        "POST",
        &format!("/api/v2/acquisition/worker/jobs/{id}/heartbeat"),
        WORKER_TOKEN,
        Some(json!({
            "worker_id": "w1",
            "progress_bytes": 40,
            "total_bytes": 100
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, live) = call(
        &fixture.router,
        "GET",
        &format!("/api/v2/acquisition/requests/{id}"),
        &fixture.owner_token,
        None,
    )
    .await;
    assert_eq!(live["progress_bytes"], 40);
    assert_eq!(live["total_bytes"], 100);

    let (status, _) = call(
        &fixture.router,
        "POST",
        &format!("/api/v2/acquisition/worker/jobs/{id}/status"),
        WORKER_TOKEN,
        Some(json!({
            "worker_id": "w1",
            "status": "completed",
            "imported_paths": ["Björk/Post/01 - Army of Me.opus"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, completed) = call(
        &fixture.router,
        "GET",
        &format!("/api/v2/acquisition/requests/{id}"),
        &fixture.owner_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{completed}");
    assert_eq!(completed["status"], "completed");
    assert!(completed["scan_id"].is_string());

    // Only the transition is history: the repeated `acquiring` status and the
    // heartbeat did not each write an event row.
    let transitions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM acquisition_event WHERE request_id = ? AND kind = 'status'",
    )
    .bind(&id)
    .fetch_one(fixture.state.db.pool())
    .await
    .unwrap();
    assert_eq!(transitions, 1);

    let scans: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM scan_job WHERE library_id = ? AND trigger = 'manual'",
    )
    .bind(fixture.library_id.to_string())
    .fetch_one(fixture.state.db.pool())
    .await
    .unwrap();
    assert_eq!(scans, 1);
}

#[tokio::test]
async fn search_release_and_cover_go_through_the_server() {
    let fixture = fixture().await;

    let (status, results) = call(
        &fixture.router,
        "GET",
        "/api/v2/acquisition/search?q=Post",
        &fixture.owner_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{results}");
    assert_eq!(results[0]["mbid"], MBID);
    assert_eq!(results[0]["title"], "Post");
    let cover = results[0]["cover_url"]
        .as_str()
        .expect("the search signs a cover link")
        .to_owned();
    assert!(cover.contains("expires=") && cover.contains("signature="));

    let (status, detail) = call(
        &fixture.router,
        "GET",
        &format!("/api/v2/acquisition/releases/{MBID}"),
        &fixture.owner_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["tracks"][0]["title"], "Army of Me");
    assert!(detail["cover_url"].as_str().unwrap().starts_with(&format!(
        "/api/v2/acquisition/releases/{MBID}/cover?expires="
    )));

    let response = fixture
        .router
        .clone()
        .oneshot(Request::get(&cover).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/jpeg"
    );

    // Without the signature the cover is not a public door, and a made-up one
    // does not open it either.
    for uri in [
        format!("/api/v2/acquisition/releases/{MBID}/cover"),
        format!(
            "/api/v2/acquisition/releases/{MBID}/cover?expires=9999999999999&signature=deadbeef"
        ),
        format!("/api/v2/acquisition/releases/{MBID}/cover?expires=1&signature=deadbeef"),
    ] {
        let response = fixture
            .router
            .clone()
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert!(
            !response.status().is_success(),
            "an unsigned or stale cover must not be served"
        );
    }

    let response = fixture
        .router
        .clone()
        .oneshot(
            Request::get("/api/v2/acquisition/search?q=Post")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
