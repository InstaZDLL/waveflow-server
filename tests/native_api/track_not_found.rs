//! The code of a request naming a track the account cannot see, and how it
//! differs from a path no route handles.

use super::*;
use uuid::Uuid;

/// The status and the error body of one request.
async fn refusal(
    router: &axum::Router,
    token: &str,
    (verb, uri, body): (&str, String, Option<serde_json::Value>),
) -> (StatusCode, serde_json::Value) {
    let response = send_json(router, verb, &uri, token, body).await;
    let status = response.status();
    (status, json_body(response).await)
}

/// Every request whose only resource is `track`.
fn requests_about(track: Uuid) -> Vec<(&'static str, String, Option<serde_json::Value>)> {
    let scrobble = |submission: bool| {
        (
            "POST",
            "/api/v2/scrobbles".to_owned(),
            Some(serde_json::json!({ "track_id": track, "submission": submission })),
        )
    };
    vec![
        scrobble(true),
        scrobble(false),
        ("GET", format!("/api/v2/tracks/{track}"), None),
        ("GET", format!("/api/v2/tracks/{track}/lyrics"), None),
    ]
}

/// A client with listens to deliver drops one on `track_not_found` and keeps
/// it on any other 404, so the two must not be confused (#538). And the code
/// says nothing of why: a track of somebody else's library, one whose file is
/// gone and one that never was answer the same body.
#[tokio::test]
async fn a_track_the_account_cannot_see_has_its_own_code() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "gone-owner").await;
    let (stranger, _) = admin_with_api_token(&state, "gone-stranger").await;
    let (_, tracks) = seed_titles(&state, &config, owner, "gone-own", 0, &["Kept", "Gone"]).await;
    let (_, foreign) =
        seed_titles(&state, &config, stranger, "gone-foreign", 10, &["Foreign"]).await;
    sqlx::query("UPDATE track SET is_available=0 WHERE id=?")
        .bind(tracks[1].to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());

    for track in [Uuid::new_v4(), tracks[1], foreign[0]] {
        for request in requests_about(track) {
            let named = format!("{} {}", request.0, request.1);
            assert_eq!(
                refusal(&router, &token, request).await,
                (
                    StatusCode::NOT_FOUND,
                    serde_json::json!({
                        "code": "track_not_found",
                        "message": "No such track for this account",
                    })
                ),
                "{named}"
            );
        }
    }

    // The same requests on a track that is there are served.
    for (verb, uri, body) in requests_about(tracks[0]) {
        let response = send_json(&router, verb, &uri, &token, body).await;
        assert!(response.status().is_success(), "{verb} {uri}");
    }

    // A path no route handles keeps the generic code.
    for uri in ["/api/v2/scrobble", "/api/v3/scrobbles"] {
        let (status, body) = refusal(
            &router,
            &token,
            (
                "POST",
                uri.to_owned(),
                Some(serde_json::json!({ "track_id": tracks[0] })),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(body["code"], "not_found", "{uri}");
    }
}

/// What a client generated from the contract reads: the code is named on each
/// route that answers it.
#[tokio::test]
async fn the_contract_names_the_code_of_an_unknown_track() {
    let (_temp, config, state) = test_app().await;
    let (_, token) = admin_with_api_token(&state, "gone-contract").await;
    let router = waveflow_server::app(&config, state);
    let document = json_body(send_json(&router, "GET", "/openapi.json", &token, None).await).await;
    for (path, method) in [
        ("/api/v2/scrobbles", "post"),
        ("/api/v2/tracks/{track_id}", "get"),
        ("/api/v2/tracks/{track_id}/lyrics", "get"),
    ] {
        let described = document["paths"][path][method]["responses"]["404"]["description"]
            .as_str()
            .unwrap_or_default();
        assert!(
            described.contains("`track_not_found`"),
            "{method} {path}: {described:?}"
        );
    }
}
