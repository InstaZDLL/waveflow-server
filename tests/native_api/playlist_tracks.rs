//! An "add to a playlist" window: which playlists hold a set of tracks, the
//! missing ones added, the addition taken back, and an artist's tracks.

use super::*;

async fn post(
    router: &axum::Router,
    token: &str,
    uri: &str,
    tracks: &[String],
) -> axum::response::Response {
    let body = serde_json::json!({ "track_ids": tracks });
    send_json(router, "POST", uri, token, Some(body)).await
}

async fn create(router: &axum::Router, token: &str, name: &str, tracks: &[String]) -> String {
    let body = serde_json::json!({ "name": name, "track_ids": tracks });
    let created = send_json(router, "POST", "/api/v2/playlists", token, Some(body)).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    json_body(created).await["id"].as_str().unwrap().to_owned()
}

async fn stored(state: &waveflow_server::AppState, id: &str) -> Vec<String> {
    sqlx::query_scalar("SELECT track_id FROM playlist_track WHERE playlist_id=? ORDER BY position")
        .bind(id)
        .fetch_all(state.db.pool())
        .await
        .unwrap()
}

async fn journalled(state: &waveflow_server::AppState) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM sync_event WHERE entity_type='playlist'")
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

/// Each playlist of the caller's is counted once per distinct track, over the
/// tracks it can read, and nobody else's is named.
#[tokio::test]
async fn membership_counts_the_callers_own_playlists_and_no_others() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "held-owner").await;
    let (_other, stranger) = admin_with_api_token(&state, "held-stranger").await;
    let (_library, ids) = seed_titles(
        &state,
        &config,
        owner,
        "held-music",
        4_000,
        &["One", "Two", "Gone"],
    )
    .await;
    let [a, b, gone] = [ids[0], ids[1], ids[2]].map(|id| id.to_string());
    let router = waveflow_server::app(&config, state.clone());

    let all = create(&router, &token, "All", &[a.clone(), b.clone(), a.clone()]).await;
    let some = create(&router, &token, "Some", &[b.clone(), gone.clone()]).await;
    create(&router, &token, "None", &[]).await;
    sqlx::query("UPDATE playlist SET public=1")
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE track SET is_available=0 WHERE id=?")
        .bind(&gone)
        .execute(state.db.pool())
        .await
        .unwrap();

    let uri = "/api/v2/playlists/membership";
    let asked = [a, b, gone];
    let answer = post(&router, &token, uri, &asked).await;
    assert_eq!(answer.status(), StatusCode::OK);
    let mut held: Vec<(String, i64)> = json_body(answer)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["playlist_id"].as_str().unwrap().to_owned(),
                row["held"].as_i64().unwrap(),
            )
        })
        .collect();
    let mut expected = vec![(all, 2), (some, 1)];
    held.sort();
    expected.sort();
    assert_eq!(held, expected);

    let other = post(&router, &stranger, uri, &asked).await;
    assert_eq!(json_body(other).await, serde_json::json!([]));
}

/// An addition repeats nothing and answers what it appended, which is what
/// taking it back names.
#[tokio::test]
async fn an_addition_repeats_no_track_and_can_be_taken_back() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "add-owner").await;
    let (_other, stranger) = admin_with_api_token(&state, "add-stranger").await;
    let (_library, ids) = seed_titles(
        &state,
        &config,
        owner,
        "add-music",
        4_100,
        &["One", "Two", "Three"],
    )
    .await;
    let [a, b, c] = [ids[0], ids[1], ids[2]].map(|id| id.to_string());
    let router = waveflow_server::app(&config, state.clone());
    let id = create(&router, &token, "Evening", std::slice::from_ref(&b)).await;
    let add = format!("/api/v2/playlists/{id}/add-missing");
    let remove = format!("/api/v2/playlists/{id}/remove-tracks");

    let album = [a.clone(), b.clone(), c.clone(), a.clone()];
    let answer = post(&router, &token, &add, &album).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(
        json_body(answer).await,
        serde_json::json!({ "added": [a, c] })
    );
    assert_eq!(stored(&state, &id).await, [b.clone(), a.clone(), c.clone()]);

    let before = journalled(&state).await;
    let again = post(&router, &token, &add, &album).await;
    assert_eq!(json_body(again).await, serde_json::json!({ "added": [] }));
    assert_eq!(stored(&state, &id).await, [b.clone(), a.clone(), c.clone()]);

    // Another account's playlist, and a track nobody can read.
    let foreign = post(&router, &stranger, &add, &[]).await;
    assert_eq!(foreign.status(), StatusCode::NOT_FOUND);
    let foreign = post(&router, &stranger, &remove, std::slice::from_ref(&a)).await;
    assert_eq!(foreign.status(), StatusCode::NOT_FOUND);
    let unknown = [uuid::Uuid::new_v4().to_string()];
    let refused = post(&router, &token, &add, &unknown).await;
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);

    let undone = post(&router, &token, &remove, &[a.clone(), c.clone()]).await;
    assert_eq!(undone.status(), StatusCode::OK);
    assert_eq!(
        json_body(undone).await,
        serde_json::json!({ "removed": [a, c] })
    );
    assert_eq!(stored(&state, &id).await, [b]);
    assert_eq!(journalled(&state).await, before + 2);
}

/// An edit that found nothing to do is an operation all the same: repeated
/// after the playlist has changed, it is recognised and not applied.
#[tokio::test]
async fn an_edit_without_effect_is_not_applied_by_its_repeat() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "repeat-owner").await;
    let (_library, ids) =
        seed_titles(&state, &config, owner, "repeat-music", 4_300, &["One"]).await;
    let track = ids[0].to_string();
    let router = waveflow_server::app(&config, state.clone());
    let id = create(&router, &token, "Evening", &[]).await;
    let operation = uuid::Uuid::new_v4().to_string();
    let remove = async || {
        router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v2/playlists/{id}/remove-tracks"))
                    .header("authorization", format!("Bearer {token}"))
                    .header("content-type", "application/json")
                    .header("x-waveflow-operation-id", &operation)
                    .body(Body::from(
                        serde_json::json!({ "track_ids": [track] }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap()
    };

    let first = json_body(remove().await).await;
    assert_eq!(first, serde_json::json!({ "removed": [] }));
    let add = format!("/api/v2/playlists/{id}/add-missing");
    let added = post(&router, &token, &add, std::slice::from_ref(&track)).await;
    assert_eq!(added.status(), StatusCode::OK);
    let repeat = json_body(remove().await).await;
    assert_eq!(repeat, serde_json::json!({ "removed": null }));
    assert_eq!(stored(&state, &id).await, [track.as_str()]);
}

/// Every copy of a track goes, and an entry the caller is not shown stays.
#[tokio::test]
async fn taking_tracks_back_removes_every_copy_and_keeps_hidden_entries() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "back-owner").await;
    let (_library, ids) = seed_titles(
        &state,
        &config,
        owner,
        "back-music",
        4_200,
        &["One", "Hidden"],
    )
    .await;
    let [a, hidden] = [ids[0], ids[1]].map(|id| id.to_string());
    let router = waveflow_server::app(&config, state.clone());
    let entries = [a.clone(), hidden.clone(), a.clone()];
    let id = create(&router, &token, "Evening", &entries).await;
    sqlx::query("UPDATE track SET is_available=0 WHERE id=?")
        .bind(&hidden)
        .execute(state.db.pool())
        .await
        .unwrap();

    let uri = format!("/api/v2/playlists/{id}/remove-tracks");
    let undone = post(&router, &token, &uri, &[a.clone(), hidden.clone()]).await;
    assert_eq!(undone.status(), StatusCode::OK);
    // The hidden one is still there, so it is not answered as gone.
    assert_eq!(
        json_body(undone).await,
        serde_json::json!({ "removed": [a] })
    );
    assert_eq!(stored(&state, &id).await, [hidden]);
}

/// The ceiling of a playlist holds for an addition too, and its body fits.
#[tokio::test]
async fn an_addition_stops_at_what_a_playlist_may_hold() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "full-owner").await;
    let (_library, ids) =
        seed_titles(&state, &config, owner, "full-music", 4_300, &["One", "Two"]).await;
    let [a, b] = [ids[0], ids[1]].map(|id| id.to_string());
    let router = waveflow_server::app(&config, state.clone());
    let id = create(&router, &token, "Full", &vec![a.clone(); 10_000]).await;
    let uri = format!("/api/v2/playlists/{id}/add-missing");

    let fits = post(&router, &token, &uri, &vec![a.clone(); 10_000]).await;
    assert_eq!(fits.status(), StatusCode::OK);
    let over = post(&router, &token, &uri, &[b]).await;
    assert_eq!(over.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let uri = "/api/v2/playlists/membership";
    let over = post(&router, &token, uri, &vec![a; 10_001]).await;
    assert_eq!(over.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// An artist's tracks come record by record, the oldest first, in pages; the
/// artist of a library the caller is not in answers as one that does not
/// exist.
#[tokio::test]
async fn an_artists_tracks_come_record_by_record() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "songs-owner").await;
    let (_other, stranger) = admin_with_api_token(&state, "songs-stranger").await;
    seed_records(
        &state,
        &config,
        owner,
        "songs-music",
        &[
            ("Army of Me", "Post", "Björk"),
            ("Hyperballad", "Post", "Björk"),
            ("Roads", "Dummy", "Portishead"),
            ("Human Behaviour", "Debut", "Björk"),
            ("Aura", "Undated", "Björk"),
        ],
    )
    .await;
    for (title, year) in [
        ("Post", Some(1995)),
        ("Debut", Some(1993)),
        ("Undated", None),
    ] {
        sqlx::query("UPDATE album SET year=? WHERE title=?")
            .bind(year)
            .bind(title)
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    // One record whose files spell its title differently keeps its own order.
    sqlx::query("UPDATE track SET album_title='Zost' WHERE title='Army of Me'")
        .execute(state.db.pool())
        .await
        .unwrap();
    let artist: String = sqlx::query_scalar("SELECT id FROM artist WHERE name='Björk'")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let uri = format!("/api/v2/artists/{artist}/songs");
    let titles = |body: serde_json::Value| -> Vec<String> {
        body.as_array()
            .unwrap()
            .iter()
            .map(|song| song["title"].as_str().unwrap().to_owned())
            .collect()
    };

    let all = send_json(&router, "GET", &uri, &token, None).await;
    assert_eq!(all.status(), StatusCode::OK);
    assert_eq!(
        titles(json_body(all).await),
        ["Human Behaviour", "Army of Me", "Hyperballad", "Aura"]
    );
    let page = format!("{uri}?offset=1&limit=2");
    let page = send_json(&router, "GET", &page, &token, None).await;
    assert_eq!(titles(json_body(page).await), ["Army of Me", "Hyperballad"]);
    let foreign = send_json(&router, "GET", &uri, &stranger, None).await;
    assert_eq!(foreign.status(), StatusCode::NOT_FOUND);
}
