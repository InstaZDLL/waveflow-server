//! A route that takes a body knows its caller before it reads it.
//!
//! The routes are read from the OpenAPI document rather than listed, so one
//! added tomorrow is held to this the day it is documented.

use super::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The routes whose body is the credential, or carries it: nobody is signed
/// in yet, so there is no caller to know first. The same list, with each
/// reason, as `scripts/check-auth-before-body.sh` allows.
const ANONYMOUS: [&str; 7] = [
    "/api/v2/auth/login",
    "/api/v2/auth/refresh",
    "/api/v2/web/auth/login",
    "/api/v2/setup",
    "/api/v2/oauth/token",
    "/api/v2/web/auth/oidc/start",
    "/api/v2/web/auth/oidc/complete",
];

/// A body that records whether anything asked for it.
fn watched(content: &'static str) -> (Body, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let flag = read.clone();
    let stream = futures_util::stream::once(async move {
        flag.store(true, Ordering::SeqCst);
        Ok::<_, std::convert::Infallible>(axum::body::Bytes::from_static(content.as_bytes()))
    });
    (Body::from_stream(stream), read)
}

/// One request with a watched body: its status, and whether the body was read.
async fn send_watched(
    router: &axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    content: &'static str,
) -> (StatusCode, bool) {
    let (body, read) = watched(content);
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = router
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    (response.status(), read.load(Ordering::SeqCst))
}

/// Every operation of the document that takes a body, as a method and a path
/// with its parameters filled in.
async fn routes_with_a_body(router: &axum::Router) -> Vec<(String, String)> {
    let request = Request::get("/openapi.json").body(Body::empty()).unwrap();
    let document = json_body(router.clone().oneshot(request).await.unwrap()).await;
    let id = uuid::Uuid::new_v4().to_string();
    let mut routes = Vec::new();
    for (path, operations) in document["paths"].as_object().unwrap() {
        for (method, operation) in operations.as_object().unwrap() {
            if operation.get("requestBody").is_none() || ANONYMOUS.contains(&path.as_str()) {
                continue;
            }
            let mut uri = String::new();
            for (index, piece) in path.split(['{', '}']).enumerate() {
                uri.push_str(if index % 2 == 0 { piece } else { &id });
            }
            routes.push((method.to_uppercase(), uri));
        }
    }
    routes
}

/// Without a session, and with a token that names nobody, every route that
/// takes a body answers 401 and has not asked for one byte of it. A worker's
/// routes say the same to an account's session, which is no worker's token.
#[tokio::test]
async fn no_route_reads_a_body_before_it_knows_its_caller() {
    let (_temp, mut config, state) = test_app().await;
    config.workers.enabled = true;
    let router = waveflow_server::app(&config, state.clone());
    let (_admin, admin) = admin_with_api_token(&state, "body-order-admin").await;
    let stranger = uuid::Uuid::new_v4().to_string();

    let routes = routes_with_a_body(&router).await;
    // The count on the day this was written, so a document that lost its
    // request bodies cannot pass by holding nothing to this.
    assert!(routes.len() >= 66, "{} routes take a body", routes.len());
    for (method, uri) in &routes {
        let mut callers = vec![None, Some(stranger.as_str())];
        if uri.starts_with("/api/v2/worker/") {
            callers.push(Some(admin.as_str()));
        }
        for caller in callers {
            let (status, read) = send_watched(&router, method, uri, caller, "{}").await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "{method} {uri} {caller:?}"
            );
            assert!(!read, "{method} {uri} read its body for {caller:?}");
        }
    }
}

/// A credential that may not do what the route does is refused before the
/// body too; and one that may has its body read, which is what shows the
/// watch above would have seen a read.
#[tokio::test]
async fn a_body_is_read_for_the_caller_the_route_admits_and_no_other() {
    let (_temp, config, state) = test_app().await;
    let router = waveflow_server::app(&config, state.clone());
    let (admin, writer) = admin_with_api_token(&state, "body-order-writer").await;
    let (_, reader) = state
        .services
        .create_api_token(
            admin,
            waveflow_server::services::MintingCredential::OPERATOR,
            "body-order-writer",
            "reads",
            &["read".to_owned()],
        )
        .await
        .unwrap();

    let playlist = r#"{"name": "Watched"}"#;
    for (method, uri) in [
        ("POST", "/api/v2/playlists"),
        ("POST", "/api/v2/playlists/import"),
        ("POST", "/api/v2/admin/users"),
        (
            "PATCH",
            "/api/v2/libraries/5b1e2c0a-0000-4000-8000-000000000000",
        ),
    ] {
        let (status, read) = send_watched(&router, method, uri, Some(&reader), playlist).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}");
        assert!(
            !read,
            "{method} {uri} read its body for a token that only reads"
        );
    }
    // A read asks for less: the same token is let in, and its body is read.
    let lookup = "/api/v2/catalog/lookup";
    let (status, read) = send_watched(&router, "POST", lookup, Some(&reader), "{}").await;
    assert_eq!(status, StatusCode::OK);
    assert!(read);
    let (status, read) = send_watched(
        &router,
        "POST",
        "/api/v2/playlists",
        Some(&writer),
        playlist,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(read);
}
