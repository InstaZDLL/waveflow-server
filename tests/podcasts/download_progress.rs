//! How far a download has got, as an episode says it while it is fetched.
//!
//! The figure is the server's own count of what has arrived, kept in memory
//! for the one download that runs. Each test holds an enclosure's answer at
//! the suite's host after its first bytes, so that the download is still
//! running when the episode is read.

use super::directory::*;
use super::download_attempts::{asked_for, point_at};
use super::downloads::*;
use super::*;

use waveflow_server::remote::podcast_directory::Limits;

/// What the host sends before it waits for the gate.
const FIRST_BYTES: u64 = 16 * 1024;

/// Reads the episode until what has arrived of it is all the host has sent.
async fn arrived(suite: &Suite, token: &str, id: Uuid) -> serde_json::Value {
    let mut last = serde_json::Value::Null;
    for _ in 0..1_000 {
        last = read(suite, token, id).await;
        if last["downloaded_bytes"] == FIRST_BYTES {
            return last;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panic!("the download never said the first bytes had arrived: {last}");
}

/// An episode being fetched says what has arrived and what its host said
/// would, to every account; one that waits for its turn says neither, and
/// neither does one that is stored.
#[tokio::test]
async fn a_download_says_how_far_it_has_got() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let running = uuid_of(episode(&channel, "Through a redirect"));
    point_at(&suite, running, "/sized-half-audio.mp3").await;
    let waiting = uuid_of(episode(&channel, "Too large"));
    point_at(&suite, waiting, "/audio.mp3").await;
    let (_, other) = another_listener(&suite, "dl-progress").await;

    let before = read(&suite, &suite.listener, running).await;
    assert!(before.get("downloaded_bytes").is_none(), "{before}");
    assert!(before.get("download_total_bytes").is_none(), "{before}");

    ask(&suite, &suite.listener, running).await;
    asked_for(&suite, "/sized-half-audio.mp3", 1).await;
    let (status, _) = ask(&suite, &suite.listener, waiting).await;
    assert_eq!(status, StatusCode::ACCEPTED);

    let whole = audio().len() as u64;
    assert!(whole > FIRST_BYTES);
    for token in [&suite.listener, &other, &suite.admin] {
        let episode = arrived(&suite, token, running).await;
        assert_eq!(episode["status"], "downloading");
        assert_eq!(episode["download_total_bytes"], whole, "{episode}");
    }
    // In the list of its channel too, which is what a page reads.
    let (_, listed) = get(
        &suite,
        &suite.listener,
        &format!("/api/v2/podcasts/{}", channel["id"].as_str().unwrap()),
    )
    .await;
    let of = |id: Uuid| {
        listed["episodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|episode| episode["id"] == id.to_string())
            .unwrap()
            .clone()
    };
    assert_eq!(of(running)["downloaded_bytes"], FIRST_BYTES);
    // Accepted, and behind the first: `downloading`, with no figure.
    let queued = of(waiting);
    assert_eq!(queued["status"], "downloading");
    assert!(queued.get("downloaded_bytes").is_none(), "{queued}");
    assert!(queued.get("download_total_bytes").is_none(), "{queued}");

    suite.feeds.gate_open.store(true, Ordering::SeqCst);
    let stored = settled(&suite.state, suite.listener_id, running).await;
    assert_eq!(stored["status"], "completed");
    settled(&suite.state, suite.listener_id, waiting).await;
    for id in [running, waiting] {
        let episode = read(&suite, &suite.listener, id).await;
        assert!(episode.get("downloaded_bytes").is_none(), "{episode}");
        assert!(episode.get("download_total_bytes").is_none(), "{episode}");
    }
}

/// A host that does not say how long its answer is: what has arrived is
/// said, and no total. A download given back leaves no figure behind.
#[tokio::test]
async fn a_download_of_unknown_length_says_only_what_has_arrived() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    point_at(&suite, id, "/half-audio.mp3").await;
    ask(&suite, &suite.listener, id).await;

    let episode = arrived(&suite, &suite.listener, id).await;
    assert!(episode.get("download_total_bytes").is_none(), "{episode}");

    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );
    let given_back = read(&suite, &suite.listener, id).await;
    assert_eq!(given_back["status"], "new");
    assert!(given_back.get("downloaded_bytes").is_none(), "{given_back}");
}
