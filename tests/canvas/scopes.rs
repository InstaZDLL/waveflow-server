//! What a credential's scope lets it do to a canvas: reading it takes a read,
//! and placing or removing one takes a write.

use super::*;

fn authorized(request: axum::http::request::Builder, token: &str) -> axum::http::request::Builder {
    request.header("authorization", format!("Bearer {token}"))
}

/// The same person's token, limited to `scopes`.
async fn scoped_token(
    state: &waveflow_server::AppState,
    fixture: &Fixture,
    username: &str,
    scopes: &[&str],
) -> String {
    let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
    state
        .services
        .create_api_token(
            fixture.owner,
            waveflow_server::services::MintingCredential::OPERATOR,
            username,
            &scopes.join("-"),
            &scopes,
        )
        .await
        .unwrap()
        .1
}

/// The hash of the loop the track carries, as its own route answers it.
async fn carried(router: &axum::Router, track: uuid::Uuid, token: &str) -> Option<String> {
    let response = router
        .clone()
        .oneshot(
            authorized(
                Request::get(format!("/api/v2/tracks/{track}/canvas")),
                token,
            )
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    match response.status() {
        StatusCode::OK => Some(
            response.headers()["etag"]
                .to_str()
                .unwrap()
                .trim_matches('"')
                .to_owned(),
        ),
        StatusCode::NOT_FOUND => None,
        other => panic!("reading the canvas answered {other}"),
    }
}

/// Placing and removing a loop are writes. Both went through the door of the
/// reads, so the owner's token limited to reading replaced and deleted loops:
/// the account was entitled, and nothing asked what the credential was.
#[tokio::test]
async fn a_credential_that_only_reads_neither_places_nor_removes_a_canvas() {
    let (temp, config, state) = canvas_app(|_| {}).await;
    let fixture = fixture(&config, &state, "canvas-scopes", 1).await;
    let router = waveflow_server::app(&config, state.clone());
    let track = fixture.tracks[0];
    let first = canvas_bytes(temp.path(), "first.mp4", "1", "black");
    let second = canvas_bytes(temp.path(), "second.mp4", "1", "white");
    let reader = scoped_token(&state, &fixture, "canvas-scopes", &["read"]).await;
    let writer = scoped_token(&state, &fixture, "canvas-scopes", &["write"]).await;

    let put = |token: String, bytes: Vec<u8>| {
        let router = router.clone();
        async move {
            router
                .oneshot(
                    authorized(
                        Request::put(format!("/api/v2/tracks/{track}/canvas")),
                        &token,
                    )
                    .body(Body::from(bytes))
                    .unwrap(),
                )
                .await
                .unwrap()
                .status()
        }
    };
    let delete = |token: String| {
        let router = router.clone();
        async move {
            router
                .oneshot(
                    authorized(
                        Request::delete(format!("/api/v2/tracks/{track}/canvas")),
                        &token,
                    )
                    .body(Body::empty())
                    .unwrap(),
                )
                .await
                .unwrap()
                .status()
        }
    };

    // Nothing there yet, and the reading token places nothing.
    assert_eq!(
        put(reader.clone(), first.clone()).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(carried(&router, track, &fixture.token).await, None);
    assert!(stored_files(&config).is_empty());

    // The session places one, as it always could.
    assert_eq!(
        put(fixture.token.clone(), first.clone()).await,
        StatusCode::OK
    );
    let placed = carried(&router, track, &fixture.token)
        .await
        .expect("the session's loop");
    let files = stored_files(&config);

    // The reading token neither replaces it nor takes it away, and it still
    // reads it: the refusal is about the write, not about the track.
    assert_eq!(
        put(reader.clone(), second.clone()).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(delete(reader.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(
        carried(&router, track, &reader).await.as_deref(),
        Some(placed.as_str())
    );
    assert_eq!(stored_files(&config), files);
    let ticket = router
        .clone()
        .oneshot(
            authorized(
                Request::post(format!("/api/v2/tracks/{track}/canvas-ticket")),
                &reader,
            )
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ticket.status(), StatusCode::OK);

    // A token nobody holds is a 401 as before: who is asking comes first.
    assert_eq!(
        put("wf_nobody".to_owned(), second.clone()).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        delete("wf_nobody".to_owned()).await,
        StatusCode::UNAUTHORIZED
    );

    // And the same person's writing token does both.
    assert_eq!(put(writer.clone(), second).await, StatusCode::OK);
    let replaced = carried(&router, track, &fixture.token)
        .await
        .expect("the writing token's loop");
    assert_ne!(replaced, placed);
    // A writing scope reads too: it is not barred from what it changes.
    assert_eq!(
        carried(&router, track, &writer).await.as_deref(),
        Some(replaced.as_str())
    );
    assert_eq!(delete(writer).await, StatusCode::NO_CONTENT);
    assert_eq!(carried(&router, track, &fixture.token).await, None);

    // `admin` implies `write`, here as on every other route.
    let admin = scoped_token(&state, &fixture, "canvas-scopes", &["admin"]).await;
    assert_eq!(put(admin.clone(), first).await, StatusCode::OK);
    assert_eq!(delete(admin).await, StatusCode::NO_CONTENT);
}

/// The contract says what the refusal is: a bare status, as every refusal of
/// the media routes is.
#[tokio::test]
async fn the_contract_names_the_refusal_of_a_reading_credential() {
    let (_temp, config, state) = canvas_app(|_| {}).await;
    let router = waveflow_server::app(&config, state);
    let document = json_body(
        router
            .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    let route = &document["paths"]["/api/v2/tracks/{track_id}/canvas"];
    for method in ["put", "delete"] {
        let refusal = &route[method]["responses"]["403"];
        assert!(refusal.is_object(), "{method} does not document its 403");
        // The document gives every writing route a 403 with a JSON body of its
        // own accord. These two answer as the media routes do, with a status
        // and nothing else, and must say so rather than promise a `code`.
        assert!(
            refusal["content"].is_null(),
            "{method} promises a body its 403 does not carry: {refusal}"
        );
    }
}
