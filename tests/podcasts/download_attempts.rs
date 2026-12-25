//! What two attempts on one episode do to each other, and what a restart
//! finds (RFC-035 decisions 2, 3, 5 and 10).
//!
//! A copy can be given back while its download runs, and the episode asked
//! for again by another account. Each of these holds an enclosure's answer
//! at the suite's host, so that the old attempt is still running when the
//! new one is queued.

use super::directory::*;
use super::downloads::*;
use super::*;

use waveflow_server::remote::podcast_directory::Limits;

pub(super) async fn point_at(suite: &Suite, id: Uuid, enclosure: &str) {
    sqlx::query("UPDATE podcast_episode SET enclosure_url=? WHERE id=?")
        .bind(format!("{}{enclosure}", suite.feeds.base))
        .bind(id.to_string())
        .execute(suite.state.db.pool())
        .await
        .unwrap();
}

/// Waits until the suite's host has been asked for `path` `times` times.
pub(super) async fn asked_for(suite: &Suite, path: &str, times: usize) {
    for _ in 0..1_000 {
        if suite.feeds.count(path) >= times {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    panic!(
        "{path} was asked {} times, not {times}",
        suite.feeds.count(path)
    );
}

/// Decision 2: an account asks, gives the episode back while its download
/// runs, and another account asks for it. The episode is `downloading` again
/// — for the other account — and what tells the two downloads apart is the
/// attempt each one names. The first records nothing and puts no file under
/// the episode's name; the copy that is stored is the one the second attempt
/// fetched, counted against the account that asked for it.
#[tokio::test]
async fn an_attempt_that_lost_its_episode_records_nothing_under_the_next_one() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    point_at(&suite, id, "/gated-audio.mp3").await;
    let (second_id, second) = another_listener(&suite, "dl-second").await;

    let (status, _) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    asked_for(&suite, "/gated-audio.mp3", 1).await;
    let (_, _, _, first_attempt) = asked_by(&suite, id).await;

    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        asked_by(&suite, id).await,
        ("new".to_owned(), None, None, None)
    );
    let (status, _) = ask(&suite, &second, id).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, by, role, second_attempt) = asked_by(&suite, id).await;
    assert_eq!(status, "downloading");
    assert_eq!(by, Some(second_id.to_string()));
    assert_eq!(role.as_deref(), Some("listener"));
    assert_ne!(first_attempt, second_attempt, "each request draws its own");

    suite.feeds.gate_open.store(true, Ordering::SeqCst);
    let ended = settled(&suite.state, second_id, id).await;
    assert_eq!(ended["status"], "completed", "{ended}");
    // The second attempt fetched its own copy: the first one's was not
    // recorded for it.
    assert_eq!(suite.feeds.count("/gated-audio.mp3"), 2);
    let (_, by, _, attempt) = asked_by(&suite, id).await;
    assert_eq!(by, Some(second_id.to_string()));
    assert_eq!(attempt, second_attempt);
    // One file, the episode's, whole; the first attempt's staging file is
    // gone and it unlinked nothing of the second's.
    let stored: Vec<_> = std::fs::read_dir(suite.podcast_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(stored.len(), 1, "{stored:?}");
    assert_eq!(std::fs::read(&stored[0]).unwrap(), audio());
    let (_, overview) = get(&suite, &second, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], audio().len());
    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], 0);
}

/// Decisions 2 and 5: a copy given back while its download runs stops the
/// download. The host sent the first bytes and holds the rest for longer
/// than the test: the one turn is free again all the same, for the next
/// episode, the half-written file is gone, and the episode given back is
/// `new`.
#[tokio::test]
async fn a_download_given_back_while_it_runs_stores_nothing() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    point_at(&suite, id, "/half-audio.mp3").await;
    ask(&suite, &suite.listener, id).await;
    // Bytes are on disk, in the attempt's own file.
    let mut written = 0;
    for _ in 0..1_000 {
        written = std::fs::read_dir(suite.podcast_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "part"))
            // Read, not asked of the directory: a size listed for a file
            // still open is not kept up to date everywhere.
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .map(|bytes| bytes.len())
            .sum();
        if written > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(written > 0, "the download never wrote anything");
    assert_eq!(
        read(&suite, &suite.listener, id).await["can_remove_download"],
        true
    );
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );

    // The gate stays shut. Without the download being stopped, this one
    // would wait behind it for as long as the host holds its answer.
    let next = uuid_of(episode(&channel, "A page, not audio"));
    ask(&suite, &suite.listener, next).await;
    settled(&suite.state, suite.listener_id, next).await;
    assert_eq!(
        asked_by(&suite, id).await,
        ("new".to_owned(), None, None, None)
    );
    assert_eq!(files(&suite), 0);
}

/// Decisions 2 and 10: an attempt given back while it waits for its turn
/// keeps its place in line and, when the turn comes, makes no request.
#[tokio::test]
async fn an_attempt_given_back_while_it_waits_reaches_nobody() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let running = uuid_of(episode(&channel, "Through a redirect"));
    point_at(&suite, running, "/gated-audio.mp3").await;
    let waiting = uuid_of(episode(&channel, "Too large"));
    point_at(&suite, waiting, "/audio.mp3").await;
    let after = uuid_of(episode(&channel, "A page, not audio"));
    let (other_id, other) = another_listener(&suite, "dl-wait").await;

    ask(&suite, &suite.listener, running).await;
    asked_for(&suite, "/gated-audio.mp3", 1).await;
    let (status, _) = ask(&suite, &suite.listener, waiting).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(asked_by(&suite, waiting).await.0, "downloading");
    assert_eq!(
        give_back(&suite, &suite.listener, waiting).await,
        StatusCode::NO_CONTENT
    );
    // Behind it in the listeners' line: when this one has ended, the
    // abandoned attempt has had its turn.
    let (status, _) = ask(&suite, &other, after).await;
    assert_eq!(status, StatusCode::ACCEPTED);

    suite.feeds.gate_open.store(true, Ordering::SeqCst);
    settled(&suite.state, other_id, after).await;
    assert_eq!(suite.feeds.count("/audio.mp3"), 0);
    assert_eq!(
        asked_by(&suite, waiting).await,
        ("new".to_owned(), None, None, None)
    );
    assert_eq!(
        settled(&suite.state, suite.listener_id, running).await["status"],
        "completed"
    );
    assert_eq!(files(&suite), 1);
}

/// Decision 3: the count of waiting episodes is read inside the write that
/// queues. Of two requests sent at once by an account that has one episode
/// waiting, one is queued and the other refused.
#[tokio::test]
async fn two_requests_at_once_do_not_both_pass_the_count_of_waiting_episodes() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let channel_id = channel["id"].as_str().unwrap();
    let mine = Some(("listener", Some(suite.listener_id)));
    seed_episode(&suite, channel_id, "downloading", mine, None, "/x").await;
    // Held at the host: a download that ended between the two requests
    // would leave the count and let the second one pass for another reason.
    let first = seed_episode(&suite, channel_id, "new", None, None, "/gated-audio.mp3").await;
    let second = seed_episode(&suite, channel_id, "new", None, None, "/gated-audio.mp3").await;

    let (one, other) = tokio::join!(
        ask(&suite, &suite.listener, first),
        ask(&suite, &suite.listener, second)
    );
    let mut statuses = [one.0, other.0];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::ACCEPTED, StatusCode::TOO_MANY_REQUESTS],
        "{one:?} {other:?}"
    );
    let refused = if one.0 == StatusCode::ACCEPTED {
        other
    } else {
        one
    };
    assert_eq!(refused.1["code"], "podcast_downloads_busy");
}

/// Decisions 2 and 5: what an account was when it asked is written once. An
/// administrator demoted since cannot give back what it asked for as a
/// manager, though it did ask; and what a listener asked for stays a
/// listener's after a promotion, and after its account is gone, where only a
/// manager can remove it.
#[tokio::test]
async fn a_change_of_role_or_a_deleted_account_moves_no_episode() {
    let size = audio().len() as u64;
    // Room for exactly one episode in the listeners' share.
    let suite = suite(
        |config| config.podcasts.listeners_quota_bytes = size,
        Limits::default(),
    )
    .await;
    let channel = followed(&suite, &suite.listener).await;
    let channel_id = channel["id"].as_str().unwrap();
    let by_manager = uuid_of(episode(&channel, "Through a redirect"));
    let by_listener = seed_episode(&suite, channel_id, "new", None, None, "/audio.mp3").await;
    let wanted = seed_episode(&suite, channel_id, "new", None, None, "/audio.mp3").await;
    let admin = admin_id(&suite).await;
    let set_role = |account: Uuid, role: &'static str| {
        let pool = suite.state.db.pool().clone();
        async move {
            sqlx::query("UPDATE account SET role=? WHERE id=?")
                .bind(role)
                .bind(account.to_string())
                .execute(&pool)
                .await
                .unwrap();
        }
    };

    ask(&suite, &suite.admin, by_manager).await;
    settled(&suite.state, admin, by_manager).await;
    ask(&suite, &suite.listener, by_listener).await;
    assert_eq!(
        settled(&suite.state, suite.listener_id, by_listener).await["status"],
        "completed"
    );

    // Demoted: it asked, and may no longer give back.
    set_role(admin, "user").await;
    let seen = read(&suite, &suite.admin, by_manager).await;
    assert_eq!(seen["requested_by_me"], true, "{seen}");
    assert_eq!(seen["can_remove_download"], false);
    assert_eq!(
        give_back(&suite, &suite.admin, by_manager).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(asked_by(&suite, by_manager).await.0, "completed");
    // And what it stored as a manager is in no listener's share, its own
    // included: the listeners' share holds the listener's episode alone.
    let (_, overview) = get(&suite, &suite.admin, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], 0);
    set_role(admin, "admin").await;

    // Promoted: its episode is still a listener's, and fills their share.
    set_role(suite.listener_id, "admin").await;
    assert_eq!(
        asked_by(&suite, by_listener).await.2.as_deref(),
        Some("listener")
    );
    let (_, other) = another_listener(&suite, "dl-role").await;
    let (status, body) = ask(&suite, &other, wanted).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "podcast_downloads_share_full");

    // Gone: the episode is nobody's, still counted, and a manager's to remove.
    sqlx::query("DELETE FROM account WHERE id=?")
        .bind(suite.listener_id.to_string())
        .execute(suite.state.db.pool())
        .await
        .unwrap();
    let (status, by, role, _) = asked_by(&suite, by_listener).await;
    assert_eq!((status.as_str(), by), ("completed", None));
    assert_eq!(role.as_deref(), Some("listener"));
    let (status, body) = ask(&suite, &other, wanted).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "podcast_downloads_share_full");
    assert_eq!(
        give_back(&suite, &other, by_listener).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        give_back(&suite, &suite.admin, by_listener).await,
        StatusCode::NO_CONTENT
    );
    // The room is back.
    let (status, body) = ask(&suite, &other, wanted).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
}

/// Decisions 2 and 5: at boot a download the last process left running is
/// asked for by nobody, and the folder is held to the database — a staging
/// file and a file no stored episode names are removed, a file set aside by
/// a write that never committed is put back, and a stored episode's file and
/// a file that is not this server's are not touched. The database is never
/// held to the folder: a stored episode whose file is not there stays
/// stored, since a folder missing for one start must lose no episode.
#[tokio::test]
async fn a_restart_clears_what_was_running_and_what_the_database_forgot() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let channel_id = channel["id"].as_str().unwrap();
    let kept = uuid_of(episode(&channel, "Through a redirect"));
    ask(&suite, &suite.listener, kept).await;
    settled(&suite.state, suite.listener_id, kept).await;
    let mine = Some(("listener", Some(suite.listener_id)));
    let running = seed_episode(&suite, channel_id, "downloading", mine, None, "/x").await;
    // Stored in the database, and no file for it: every episode looks so
    // when the folder's disk is not mounted.
    let fileless = seed_episode(&suite, channel_id, "completed", mine, Some(4096), "/x").await;
    let interrupted = seed_episode(&suite, channel_id, "completed", mine, Some(9), "/x").await;
    let given_back = seed_episode(&suite, channel_id, "new", None, None, "/x").await;

    let dir = suite.podcast_dir();
    let named = |id: Uuid, tail: &str| dir.join(format!("{}.mp3{tail}", id.simple()));
    let stored = named(kept, "");
    let bytes = std::fs::read(&stored).unwrap();
    // The file of an episode that is not stored, and of no episode at all:
    // a publication the last process did not live to record, a channel
    // removed whose file would not go.
    let unrecorded = named(running, "");
    let forgotten = named(Uuid::new_v4(), "");
    let staging = dir.join(format!("{}.part", Uuid::new_v4().simple()));
    let foreign = dir.join("notes.txt");
    // Set aside by a give-back or a deletion the last process did not live
    // to commit: the row still says stored, and nothing is at its name.
    let set_aside = named(interrupted, ".aside");
    // Set aside by one that did commit, and never removed: its episode is
    // not stored any more.
    let settled_aside = named(given_back, ".aside");
    // A copy set aside by an earlier run, beside an episode that has its
    // file: it must not be written over that file.
    let older_aside = named(kept, ".aside");
    for path in [
        &unrecorded,
        &forgotten,
        &staging,
        &foreign,
        &settled_aside,
        &older_aside,
    ] {
        std::fs::write(path, b"bytes").unwrap();
    }
    std::fs::write(&set_aside, b"set aside").unwrap();

    suite.state.services.reconcile_podcasts().await.unwrap();

    assert_eq!(
        asked_by(&suite, running).await,
        ("new".to_owned(), None, None, None)
    );
    assert_eq!(asked_by(&suite, kept).await.0, "completed");
    assert_eq!(asked_by(&suite, fileless).await.0, "completed");
    assert_eq!(
        std::fs::read(&stored).unwrap(),
        bytes,
        "a stored file is kept"
    );
    assert!(!unrecorded.exists(), "a file no stored episode names goes");
    assert!(!forgotten.exists());
    assert!(!staging.exists());
    assert!(foreign.exists(), "not this server's to touch");
    assert_eq!(std::fs::read(named(interrupted, "")).unwrap(), b"set aside");
    assert!(!set_aside.exists());
    assert!(!settled_aside.exists(), "what was to be removed is removed");
    assert!(!named(given_back, "").exists());
    assert!(!older_aside.exists());
}

/// Decision 5: the bytes are given back only if the file is gone. A copy
/// whose file cannot be removed is not given back: the episode stays stored
/// and counted against the account that asked, and the same request works
/// once the file can go. A manager's deletion is held to the same.
#[tokio::test]
async fn a_copy_whose_file_would_not_go_is_not_given_back() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    ask(&suite, &suite.listener, id).await;
    settled(&suite.state, suite.listener_id, id).await;
    let file = suite.podcast_dir().join(format!("{}.mp3", id.simple()));
    let bytes = std::fs::read(&file).unwrap();
    // A directory that is not empty, where the file was: nothing unlinks it.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    std::fs::write(file.join("held"), b"held").unwrap();

    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let deletion = send_json(
        &suite.router,
        "DELETE",
        &format!("/api/v2/podcast-episodes/{id}"),
        &suite.admin,
        None,
    )
    .await;
    assert_eq!(deletion.status(), StatusCode::SERVICE_UNAVAILABLE);
    let (status, by, _, _) = asked_by(&suite, id).await;
    assert_eq!(status, "completed");
    assert_eq!(by, Some(suite.listener_id.to_string()));
    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], bytes.len());

    std::fs::remove_dir_all(&file).unwrap();
    std::fs::write(&file, &bytes).unwrap();
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(asked_by(&suite, id).await.0, "new");
    assert_eq!(files(&suite), 0);
}

/// Decision 5: the database is not held to the folder. An episode the row
/// says is stored answers `202` and is not fetched again, whether or not its
/// file is there: a folder missing for a while must not have rows give up
/// their files. One whose file is really gone is given back by the account
/// that asked for it, or by a manager, and can then be asked for again.
#[tokio::test]
async fn a_stored_episode_is_not_fetched_again_because_its_file_is_missing() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    ask(&suite, &suite.listener, id).await;
    settled(&suite.state, suite.listener_id, id).await;
    let file = suite.podcast_dir().join(format!("{}.mp3", id.simple()));
    let fetched = suite.feeds.count("/audio.mp3");
    let (_, other) = another_listener(&suite, "dl-fileless").await;

    std::fs::remove_file(&file).unwrap();
    for token in [&suite.listener, &other, &suite.admin] {
        let (status, _) = ask(&suite, token, id).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(read(&suite, token, id).await["can_download"], false);
    }
    assert_eq!(suite.feeds.count("/audio.mp3"), fetched);
    let (status, by, _, _) = asked_by(&suite, id).await;
    assert_eq!(status, "completed");
    assert_eq!(by, Some(suite.listener_id.to_string()));

    // The way back: the copy is given back, though there is no file to
    // remove, and the episode is asked for again.
    assert_eq!(
        read(&suite, &suite.listener, id).await["can_remove_download"],
        true
    );
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );
    let (status, body) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let ended = settled(&suite.state, suite.listener_id, id).await;
    assert_eq!(ended["status"], "completed", "{ended}");
    assert_eq!(suite.feeds.count("/audio.mp3"), fetched + 1);
    assert_eq!(std::fs::read(&file).unwrap(), audio());
}

/// A write that failed to commit and then could not put the file back
/// leaves it set aside, under a row that still says stored. The give-back
/// that follows takes that file with it, rather than leave it on disk, named
/// by no row, until the next start; and one that cannot go refuses the
/// give-back as the file itself would.
#[tokio::test]
async fn a_copy_given_back_takes_its_file_set_aside_with_it() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    ask(&suite, &suite.listener, id).await;
    settled(&suite.state, suite.listener_id, id).await;
    let file = suite.podcast_dir().join(format!("{}.mp3", id.simple()));
    let aside = suite
        .podcast_dir()
        .join(format!("{}.mp3.aside", id.simple()));
    let bytes = std::fs::read(&file).unwrap();

    // Nothing unlinks a directory that is not empty.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&aside).unwrap();
    std::fs::write(aside.join("held"), b"held").unwrap();
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(asked_by(&suite, id).await.0, "completed");

    std::fs::remove_dir_all(&aside).unwrap();
    std::fs::write(&aside, &bytes).unwrap();
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(asked_by(&suite, id).await.0, "new");
    assert!(!aside.exists(), "the file set aside went with the copy");
    assert_eq!(files(&suite), 0);
}
