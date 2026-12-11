//! `POST /api/v2/catalog/lookup`: tracks, albums and artists read by id.

use super::*;
use uuid::Uuid;

async fn album_of(state: &waveflow_server::AppState, library: Uuid) -> String {
    sqlx::query_scalar("SELECT id FROM album WHERE library_id=?")
        .bind(library.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

async fn artist_of(state: &waveflow_server::AppState, library: Uuid) -> String {
    sqlx::query_scalar("SELECT id FROM artist WHERE library_id=? LIMIT 1")
        .bind(library.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

fn ids(items: &serde_json::Value) -> Vec<String> {
    items
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item["id"].as_str().expect("an id").to_owned())
        .collect()
}

/// What a client holding ids from the sync journal asks for, in one request:
/// each list in the order asked, each id once, and an id the account cannot
/// see left out rather than failing the batch (#507).
#[tokio::test]
async fn a_lookup_answers_what_the_account_can_see_in_the_order_asked() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "lookup-owner").await;
    let (stranger, _) = admin_with_api_token(&state, "lookup-stranger").await;
    let (library, tracks) =
        seed_titles(&state, &config, owner, "lookup-own", 0, &["One", "Two"]).await;
    let (foreign_library, foreign) = seed_titles(
        &state,
        &config,
        stranger,
        "lookup-foreign",
        10,
        &["Foreign"],
    )
    .await;
    let (album, artist) = (
        album_of(&state, library).await,
        artist_of(&state, library).await,
    );
    let (foreign_album, foreign_artist) = (
        album_of(&state, foreign_library).await,
        artist_of(&state, foreign_library).await,
    );
    let router = waveflow_server::app(&config, state.clone());

    let response = send_json(
        &router,
        "POST",
        "/api/v2/catalog/lookup",
        &token,
        Some(serde_json::json!({
            "tracks": [tracks[1], foreign[0], tracks[0], tracks[1], Uuid::new_v4()],
            "albums": [foreign_album, album],
            "artists": [artist, foreign_artist, artist],
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let found = json_body(response).await;
    assert_eq!(
        ids(&found["tracks"]),
        vec![tracks[1].to_string(), tracks[0].to_string()]
    );
    assert_eq!(found["tracks"][0]["title"], "Two");
    assert_eq!(ids(&found["albums"]), vec![album]);
    assert_eq!(found["albums"][0]["song_count"], 2);
    assert_eq!(ids(&found["artists"]), vec![artist]);

    // Every list is optional.
    let response = send_json(
        &router,
        "POST",
        "/api/v2/catalog/lookup",
        &token,
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        serde_json::json!({ "tracks": [], "albums": [], "artists": [] })
    );
}

/// A page's worth of ids of one kind at most: a client with more asks again.
#[tokio::test]
async fn a_lookup_past_a_page_is_refused() {
    let (_temp, config, state) = test_app().await;
    let (_owner, token) = admin_with_api_token(&state, "lookup-greedy").await;
    let router = waveflow_server::app(&config, state.clone());
    let lookup = |count: usize| {
        let router = router.clone();
        let token = token.clone();
        async move {
            let tracks: Vec<Uuid> = (0..count).map(|_| Uuid::new_v4()).collect();
            send_json(
                &router,
                "POST",
                "/api/v2/catalog/lookup",
                &token,
                Some(serde_json::json!({ "tracks": tracks })),
            )
            .await
            .status()
        }
    };
    assert_eq!(lookup(500).await, StatusCode::OK);
    assert_eq!(lookup(501).await, StatusCode::UNPROCESSABLE_ENTITY);
    // Three full lists fit the route's body ceiling.
    let full: Vec<Uuid> = (0..500).map(|_| Uuid::new_v4()).collect();
    let response = send_json(
        &router,
        "POST",
        "/api/v2/catalog/lookup",
        &token,
        Some(serde_json::json!({ "tracks": full, "albums": full, "artists": full })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}
