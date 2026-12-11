//! What `GET /api/v2/now-playing` answers, and for how long.

use super::*;
use uuid::Uuid;

/// The ids in a now-playing list, in order.
fn playing(entries: &serde_json::Value) -> Vec<String> {
    entries
        .as_array()
        .expect("a list of entries")
        .iter()
        .map(|entry| entry["song"]["id"].as_str().expect("a song id").to_owned())
        .collect()
}

async fn now_playing(router: &axum::Router, token: &str) -> Vec<String> {
    let response = send_json(router, "GET", "/api/v2/now-playing", token, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    playing(&json_body(response).await)
}

async fn scrobble(router: &axum::Router, token: &str, track: Uuid, submission: bool, at: i64) {
    let response = send_json(
        router,
        "POST",
        "/api/v2/scrobbles",
        token,
        Some(serde_json::json!({
            "track_id": track,
            "submission": submission,
            "played_at": at,
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

/// A client announces a track as it starts and submits the listen twenty
/// seconds in, while it is still playing; and its queue may deliver the listen
/// of an earlier track late. Neither ends the now-playing: a listen used to
/// clear the account's whole row, whatever track it was for (#506).
#[tokio::test]
async fn a_listen_leaves_the_now_playing_alone() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "now-playing-owner").await;
    let (_library, tracks) = seed_titles(
        &state,
        &config,
        owner,
        "now-playing",
        0,
        &["Earlier", "Current"],
    )
    .await;
    let router = waveflow_server::app(&config, state.clone());
    let started = now_ms();

    scrobble(&router, &token, tracks[1], false, started).await;
    let current = vec![tracks[1].to_string()];
    assert_eq!(now_playing(&router, &token).await, current);

    // Twenty seconds in, the listen of the track still playing.
    scrobble(&router, &token, tracks[1], true, started).await;
    assert_eq!(now_playing(&router, &token).await, current);

    // The listen of the track before it, from a queue that was offline.
    scrobble(&router, &token, tracks[0], true, started - 300_000).await;
    assert_eq!(now_playing(&router, &token).await, current);

    // The next now-playing replaces it.
    scrobble(&router, &token, tracks[0], false, now_ms()).await;
    assert_eq!(
        now_playing(&router, &token).await,
        vec![tracks[0].to_string()]
    );
}

/// When the entry of `account` ends, in milliseconds from now.
async fn ends_in(state: &waveflow_server::AppState, account: Uuid) -> i64 {
    let expires_at: i64 = sqlx::query_scalar("SELECT expires_at FROM now_playing WHERE user_id=?")
        .bind(account.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    expires_at - now_ms()
}

/// With nothing clearing it, a now-playing ends with its track: its duration
/// and a minute's margin from when the server received it, whatever
/// `played_at` the client sent; ten minutes and the margin when the duration
/// is not known. Fixed when written: a scan that lengthens the track later
/// does not bring back an entry already ended.
#[tokio::test]
async fn a_now_playing_ends_with_its_track() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "now-playing-expiry").await;
    let (_library, tracks) = seed_titles(
        &state,
        &config,
        owner,
        "now-playing-expiry",
        0,
        &["Ending", "Untimed"],
    )
    .await;
    let router = waveflow_server::app(&config, state.clone());
    let duration: i64 = sqlx::query_scalar("SELECT duration_ms FROM track WHERE id=?")
        .bind(tracks[0].to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert!(duration > 0, "the fixture's track has a duration");
    let set_duration = |track: Uuid, duration: i64| {
        let state = state.clone();
        async move {
            sqlx::query("UPDATE track SET duration_ms=? WHERE id=?")
                .bind(duration)
                .bind(track.to_string())
                .execute(state.db.pool())
                .await
                .unwrap();
        }
    };

    // Announced as having started an hour ago: the end counts from receipt.
    scrobble(&router, &token, tracks[0], false, now_ms() - 3_600_000).await;
    let left = ends_in(&state, owner).await;
    assert!(
        (duration + 50_000..=duration + 60_000).contains(&left),
        "{left}"
    );
    assert_eq!(
        now_playing(&router, &token).await,
        vec![tracks[0].to_string()]
    );

    // A track of unknown length is answered for ten minutes and the margin.
    set_duration(tracks[1], 0).await;
    scrobble(&router, &token, tracks[1], false, now_ms()).await;
    let left = ends_in(&state, owner).await;
    assert!((650_000..=660_000).contains(&left), "{left}");

    // Past its end it is gone, and a rescan that lengthens the track does
    // not bring it back.
    sqlx::query("UPDATE now_playing SET expires_at=? WHERE user_id=?")
        .bind(now_ms() - 1)
        .bind(owner.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(now_playing(&router, &token).await.is_empty());
    set_duration(tracks[1], 7_200_000).await;
    assert!(now_playing(&router, &token).await.is_empty());
}
