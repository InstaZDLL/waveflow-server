//! The counted playlist listing: `GET /api/v2/playlists?summary=true`.

use super::*;

/// A counted listing says, for each playlist, what opening it would show the
/// same reader: as many entries, as long, and nothing else.
///
/// The count is taken in SQL rather than from the songs, so it has to apply
/// the rule the songs are resolved by on its own. Each way it could drift is
/// seeded here: a track in a library the reader is not a member of, one whose
/// file has gone, a track listed twice, and a playlist with nothing in it.
#[tokio::test]
async fn a_counted_listing_agrees_with_the_tracks_each_reader_is_shown() {
    let (_temp, config, state) = test_app().await;
    let (owner, owner_token) = admin_with_api_token(&state, "summary-owner").await;
    let (viewer, viewer_token) = admin_with_api_token(&state, "summary-viewer").await;
    let (shared, open) = seed_titles(
        &state,
        &config,
        owner,
        "summary-shared",
        4_100,
        &["Open One", "Open Two", "Gone"],
    )
    .await;
    let (_private, kept) = seed_titles(
        &state,
        &config,
        owner,
        "summary-private",
        4_200,
        &["Kept Back"],
    )
    .await;
    state
        .db
        .add_library_member(
            owner,
            shared,
            viewer,
            waveflow_server::storage::database::LibraryRole::Listener,
            now_ms(),
        )
        .await
        .unwrap();
    for (track, length) in [
        (open[0], 61_500),
        (open[1], 62_700),
        (open[2], 1_000),
        (kept[0], 90_000),
    ] {
        sqlx::query("UPDATE track SET duration_ms=? WHERE id=?")
            .bind(length)
            .bind(track.to_string())
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    let router = waveflow_server::app(&config, state.clone());

    let created = json_body(
        send_json(
            &router,
            "POST",
            "/api/v2/playlists",
            &owner_token,
            Some(serde_json::json!({
                "name": "Counted",
                "track_ids": [open[0], kept[0], open[1], open[0], open[2]]
            })),
        )
        .await,
    )
    .await;
    let id = created["id"]
        .as_str()
        .unwrap_or_else(|| panic!("not created: {created}"))
        .to_owned();
    let published = send_json(
        &router,
        "PATCH",
        &format!("/api/v2/playlists/{id}"),
        &owner_token,
        Some(serde_json::json!({ "public": true })),
    )
    .await;
    assert_eq!(published.status(), StatusCode::OK);
    // Its file goes once it is on the list: still listed, played by nobody.
    sqlx::query("UPDATE track SET is_available=0 WHERE id=?")
        .bind(open[2].to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    let empty = send_json(
        &router,
        "POST",
        "/api/v2/playlists",
        &viewer_token,
        Some(serde_json::json!({ "name": "Nothing yet" })),
    )
    .await;
    assert_eq!(empty.status(), StatusCode::CREATED);

    let read = |token: &str, query: &str| {
        let (router, token, uri) = (
            router.clone(),
            token.to_owned(),
            format!("/api/v2/playlists?{query}"),
        );
        async move {
            let response = send_json(&router, "GET", &uri, &token, None).await;
            assert_eq!(response.status(), StatusCode::OK, "{uri}");
            json_body(response).await
        }
    };

    for token in [&owner_token, &viewer_token] {
        let whole = read(token, "include_public=true").await;
        let counted = read(token, "include_public=true&summary=true").await;
        let (whole, counted) = (whole.as_array().unwrap(), counted.as_array().unwrap());
        assert_eq!(whole.len(), counted.len());
        for (whole, counted) in whole.iter().zip(counted) {
            assert_eq!(counted["id"], whole["id"]);
            assert_eq!(counted["name"], whole["name"]);
            assert_eq!(counted["owner_username"], whole["owner_username"]);
            assert!(omits(counted, "songs"), "a summary carried tracks");
            assert!(
                omits(counted, "duration_seconds"),
                "an internal total leaked"
            );
            let songs = whole["songs"].as_array().unwrap();
            assert_eq!(counted["song_count"], songs.len());
            assert_eq!(
                counted["duration_ms"],
                songs
                    .iter()
                    .map(|song| song["duration_ms"].as_i64().unwrap())
                    .sum::<i64>()
            );
        }
    }

    // And the numbers themselves, so that agreeing with a wrong whole listing
    // is not enough. The owner reaches both libraries: two copies of Open One,
    // Kept Back and Open Two; the viewer reaches only the shared one.
    let counted = |listing: &serde_json::Value, name: &str| {
        let found = listing
            .as_array()
            .unwrap()
            .iter()
            .find(|playlist| playlist["name"] == name)
            .unwrap_or_else(|| panic!("{name} is not listed: {listing}"))
            .clone();
        (found["song_count"].clone(), found["duration_ms"].clone())
    };
    let owners = read(&owner_token, "summary=true").await;
    assert_eq!(owners.as_array().unwrap().len(), 1, "{owners}");
    assert_eq!(
        counted(&owners, "Counted"),
        (serde_json::json!(4), serde_json::json!(275_700))
    );
    let viewers = read(&viewer_token, "include_public=true&summary=true").await;
    assert_eq!(
        counted(&viewers, "Counted"),
        (serde_json::json!(3), serde_json::json!(185_700))
    );
    assert_eq!(
        counted(&viewers, "Nothing yet"),
        (serde_json::json!(0), serde_json::json!(0))
    );
    // Without `include_public` the viewer's own, as the whole listing answers.
    let own = read(&viewer_token, "summary=true").await;
    assert_eq!(own.as_array().unwrap().len(), 1, "{own}");
    assert_eq!(own[0]["name"], "Nothing yet");
}
