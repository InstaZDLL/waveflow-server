//! The queue's revision (RFC-033 decision 8, issue #515): what
//! `GET /api/v2/queue` answers, and the precondition `PUT /api/v2/queue`
//! takes on it.

use super::*;
use uuid::Uuid;

/// The queue as `GET /api/v2/queue` answers it, `null` included.
async fn read_queue(router: &axum::Router, token: &str) -> serde_json::Value {
    let response = send_json(router, "GET", "/api/v2/queue", token, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

/// A `PUT /api/v2/queue` of `tracks`, naming `revision` when it is given and
/// sending `operation` as its operation id when that is.
async fn put_queue(
    router: &axum::Router,
    token: &str,
    tracks: &[Uuid],
    revision: Option<i64>,
    operation: Option<Uuid>,
) -> axum::response::Response {
    let mut body = serde_json::json!({
        "track_ids": tracks,
        "current": tracks.first(),
        "position_ms": 1500,
        "client": "revision-test",
    });
    if let Some(revision) = revision {
        body["revision"] = revision.into();
    }
    let mut request = Request::builder()
        .method("PUT")
        .uri("/api/v2/queue")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json");
    if let Some(operation) = operation {
        request = request.header("x-waveflow-operation-id", operation.to_string());
    }
    router
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap()
}

fn queued(queue: &serde_json::Value) -> Vec<String> {
    song_ids(&queue["songs"])
}

fn ids(tracks: &[Uuid]) -> Vec<String> {
    tracks.iter().map(Uuid::to_string).collect()
}

/// Every write moves the revision by one, the Subsonic `savePlayQueue` path
/// included, and a write that names none replaces the queue as it always
/// did, whatever moved it meanwhile.
#[tokio::test]
async fn every_queue_write_moves_its_revision_and_one_naming_none_replaces_it() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "revision-moves").await;
    let (_library, tracks) =
        seed_titles(&state, &config, owner, "revision-moves", 0, &["One", "Two"]).await;
    let router = waveflow_server::app(&config, state.clone());

    // No queue is answered as before: `null`, which the guide reads as 0.
    assert!(read_queue(&router, &token).await.is_null());

    let saved = put_queue(&router, &token, &tracks[..1], None, None).await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    let queue = read_queue(&router, &token).await;
    assert_eq!(queue["revision"], 1);
    assert_eq!(queued(&queue), ids(&tracks[..1]));

    // The method Subsonic's `savePlayQueue` calls moves it too.
    state
        .services
        .save_queue(owner, &tracks, Some(tracks[1]), 0, Some("DSub"))
        .await
        .unwrap();
    let queue = read_queue(&router, &token).await;
    assert_eq!(queue["revision"], 2);
    assert_eq!(queue["changed_by"], "DSub");

    // Naming no revision overwrites what another client left.
    let saved = put_queue(&router, &token, &[], None, None).await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    let queue = read_queue(&router, &token).await;
    assert_eq!(queue["revision"], 3);
    assert!(queued(&queue).is_empty());
}

/// The sequence of #515: a device that read the queue at one revision sends
/// its empty queue after another device saved its own. The late write is
/// refused and the other device's queue stays; the same write naming the
/// current revision lands and moves it.
#[tokio::test]
async fn a_write_naming_a_revision_that_moved_is_refused_and_changes_nothing() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "revision-stale").await;
    let (_library, tracks) = seed_titles(
        &state,
        &config,
        owner,
        "revision-stale",
        0,
        &["Kept", "Other"],
    )
    .await;
    let router = waveflow_server::app(&config, state.clone());

    // Device A expects no queue (revision 0) and saves one.
    let saved = put_queue(&router, &token, &tracks[..1], Some(0), None).await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    // Device B, which read revision 1, saves its own.
    let saved = put_queue(&router, &token, &tracks, Some(1), None).await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    let before = read_queue(&router, &token).await;
    assert_eq!(before["revision"], 2);

    // A's empty queue, naming the revision A last knew, lands late.
    for stale in [0, 1, 3] {
        let refused = put_queue(&router, &token, &[], Some(stale), None).await;
        assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED, "{stale}");
        assert_eq!(json_body(refused).await["code"], "queue_revision_moved");
    }
    let after = read_queue(&router, &token).await;
    assert_eq!(after["revision"], 2);
    assert_eq!(queued(&after), ids(&tracks));
    assert_eq!(after["updated_at"], before["updated_at"]);

    // Named as it stands, the same write lands.
    let saved = put_queue(&router, &token, &[], Some(2), None).await;
    assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    let cleared = read_queue(&router, &token).await;
    assert_eq!(cleared["revision"], 3);
    assert!(queued(&cleared).is_empty());

    // A revision no counter can hold is malformed, not stale.
    let invalid = put_queue(&router, &token, &[], Some(-1), None).await;
    assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(read_queue(&router, &token).await["revision"], 3);
}

/// A write sent again with its operation id answers as it did the first time,
/// although its own write has moved the revision past the one it names; and
/// writes nothing more.
#[tokio::test]
async fn a_replayed_write_answers_its_first_answer_and_not_a_conflict() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "revision-replay").await;
    let (_library, tracks) =
        seed_titles(&state, &config, owner, "revision-replay", 0, &["Played"]).await;
    let router = waveflow_server::app(&config, state.clone());

    let operation = Uuid::new_v4();
    let first = put_queue(&router, &token, &tracks, Some(0), Some(operation)).await;
    assert_eq!(first.status(), StatusCode::NO_CONTENT);
    let replay = put_queue(&router, &token, &tracks, Some(0), Some(operation)).await;
    assert_eq!(replay.status(), StatusCode::NO_CONTENT);
    assert_eq!(read_queue(&router, &token).await["revision"], 1);

    // The same operation id naming another revision is another request, not
    // a replay: the revision is part of what the operation id stands for.
    let reused = put_queue(&router, &token, &tracks, Some(1), Some(operation)).await;
    assert_eq!(reused.status(), StatusCode::CONFLICT);
    assert_eq!(json_body(reused).await["code"], "conflict");
    assert_eq!(read_queue(&router, &token).await["revision"], 1);

    // A refused write is not recorded: sent again once its revision is the
    // queue's, it is a new write and lands.
    let late = Uuid::new_v4();
    let refused = put_queue(&router, &token, &[], Some(5), Some(late)).await;
    assert_eq!(refused.status(), StatusCode::PRECONDITION_FAILED);
    let other = put_queue(&router, &token, &[], Some(1), Some(late)).await;
    assert_eq!(other.status(), StatusCode::NO_CONTENT);
    assert_eq!(read_queue(&router, &token).await["revision"], 2);
}

/// The journal carries the revision a write left, so a client following it
/// knows what to name next without reading the queue again.
#[tokio::test]
async fn the_journal_names_the_revision_a_queue_write_left() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "revision-journal").await;
    let (_library, tracks) =
        seed_titles(&state, &config, owner, "revision-journal", 0, &["Logged"]).await;
    let router = waveflow_server::app(&config, state.clone());

    for revision in [0, 1] {
        let saved = put_queue(&router, &token, &tracks, Some(revision), None).await;
        assert_eq!(saved.status(), StatusCode::NO_CONTENT);
    }
    let changes = send_json(&router, "GET", "/api/v2/sync/changes?after=0", &token, None).await;
    assert_eq!(changes.status(), StatusCode::OK);
    let changes = json_body(changes).await;
    let revisions = changes["changes"]
        .as_array()
        .expect("a list of changes")
        .iter()
        .filter(|change| change["entity_type"] == "queue")
        .map(|change| change["payload"]["revision"].clone())
        .collect::<Vec<_>>();
    assert_eq!(revisions, vec![serde_json::json!(1), serde_json::json!(2)]);
}
