use super::covers::{cover_plan, CoverPlan, KnownCover, COVER_TTL_MS};
use super::download_line::DownloadLine;
use super::download_progress::{DownloadProgress, Progress};
use super::*;

/// RFC-035 decision 10: one download at a time, a manager's ahead of
/// listeners', and a listener's after two of managers' while it waited.
#[tokio::test]
async fn a_manager_goes_first_and_a_listener_is_not_left_waiting() {
    let line = DownloadLine::default();
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));
    let running = line.turn(true).await;
    let mut tasks = Vec::new();
    for (name, manager) in [
        ("listener-1", false),
        ("manager-1", true),
        ("manager-2", true),
        ("manager-3", true),
        ("listener-2", false),
    ] {
        let line = line.clone();
        let order = order.clone();
        tasks.push(tokio::spawn(async move {
            let _turn = line.turn(manager).await;
            order.lock().unwrap().push(name);
        }));
        // Each stands in line before the next asks.
        tokio::task::yield_now().await;
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(order.lock().unwrap().is_empty(), "one download at a time");
    drop(running);
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(
        *order.lock().unwrap(),
        [
            "manager-1",
            "manager-2",
            "listener-1",
            "manager-3",
            "listener-2"
        ]
    );
    // The line is free again once everybody passed.
    let _again = tokio::time::timeout(std::time::Duration::from_secs(1), line.turn(false))
        .await
        .expect("the turn is free");
}

#[test]
fn a_reader_is_shown_the_feeds_host_and_nothing_after_it() {
    assert_eq!(
        feed_origin("https://feeds.example.org/rss/secret-path.xml?token=secret#top"),
        "https://feeds.example.org/"
    );
    assert_eq!(
        feed_origin("http://user:pass@127.0.0.1:8080/feed/token/podcast.xml"),
        "http://127.0.0.1:8080/"
    );
    assert_eq!(feed_origin("not a url"), "");
}

#[test]
fn a_cover_is_fetched_when_it_is_new_changed_missing_or_stale() {
    let url = "https://cdn.example.org/cover.jpg";
    let now = 10 * COVER_TTL_MS;
    let held = KnownCover {
        hash: Some("a".repeat(64)),
        url: Some(url.to_owned()),
        fetched_at: Some(now - 1_000),
    };
    // Held, from this address, recently, with its file: nothing to do.
    assert_eq!(cover_plan(Some(url), &held, true, now), CoverPlan::Keep);
    // Nothing held yet, or a fetch that failed last time.
    assert_eq!(
        cover_plan(Some(url), &KnownCover::default(), false, now),
        CoverPlan::Fetch(url)
    );
    // The feed moved to another cover.
    let moved = "https://cdn.example.org/cover-2.jpg";
    assert_eq!(
        cover_plan(Some(moved), &held, true, now),
        CoverPlan::Fetch(moved)
    );
    // The file is gone from the store.
    assert_eq!(
        cover_plan(Some(url), &held, false, now),
        CoverPlan::Fetch(url)
    );
    // Older than the TTL.
    let stale = KnownCover {
        fetched_at: Some(now - COVER_TTL_MS),
        ..held
    };
    assert_eq!(
        cover_plan(Some(url), &stale, true, now),
        CoverPlan::Fetch(url)
    );
    // The feed names none any more: forgotten, and nothing to forget when
    // nothing was held.
    assert_eq!(cover_plan(None, &stale, true, now), CoverPlan::Clear);
    assert_eq!(
        cover_plan(None, &KnownCover::default(), false, now),
        CoverPlan::Keep
    );
}

/// The figure is the running download's and nobody else's: it follows what
/// is reported, and it is gone the moment the download is, however it ended.
#[test]
fn a_download_s_figure_ends_with_it() {
    let progress = DownloadProgress::default();
    assert_eq!(progress.read(), None);
    let (episode, attempt) = (Uuid::new_v4(), Uuid::new_v4());
    let running = progress.begin(episode, attempt);
    let figure = |received, expected| {
        Some(Progress {
            episode,
            attempt,
            received,
            expected,
        })
    };
    assert_eq!(progress.read(), figure(0, None));
    running.report(512, Some(2048));
    assert_eq!(progress.read(), figure(512, Some(2048)));
    drop(running);
    assert_eq!(progress.read(), None);
}
