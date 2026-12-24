//! Episodes downloaded for an account that is not a manager (RFC-035): who
//! may ask and for what, each bound with its own answer, and giving a copy
//! back. What two attempts on one episode do to each other is in
//! `download_attempts`.

use super::directory::*;
use super::*;

use waveflow_server::remote::podcast_directory::Limits;

/// The channel of show 101, followed from the directory by the listener,
/// with its episodes as `token` reads them.
pub(super) async fn followed(suite: &Suite, token: &str) -> serde_json::Value {
    get(
        suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    let (status, channel) = follow(suite, &suite.listener, 101).await;
    assert!(status.is_success(), "{channel}");
    channel_of(suite, token, channel["id"].as_str().unwrap()).await
}

pub(super) async fn channel_of(suite: &Suite, token: &str, id: &str) -> serde_json::Value {
    let (status, channel) = get(suite, token, &format!("/api/v2/podcasts/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{channel}");
    channel
}

pub(super) async fn ask(suite: &Suite, token: &str, id: Uuid) -> (StatusCode, serde_json::Value) {
    let response = send_json(
        &suite.router,
        "POST",
        &format!("/api/v2/podcast-episodes/{id}/download"),
        token,
        None,
    )
    .await;
    let status = response.status();
    if status == StatusCode::ACCEPTED {
        return (status, serde_json::Value::Null);
    }
    (status, json_body(response).await)
}

pub(super) async fn give_back(suite: &Suite, token: &str, id: Uuid) -> StatusCode {
    send_json(
        &suite.router,
        "DELETE",
        &format!("/api/v2/podcast-episodes/{id}/download"),
        token,
        None,
    )
    .await
    .status()
}

/// One episode, as `token` reads it.
pub(super) async fn read(suite: &Suite, token: &str, id: Uuid) -> serde_json::Value {
    let (status, episode) = get(suite, token, &format!("/api/v2/podcast-episodes/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{episode}");
    episode
}

/// Another account that is not a manager, signed in.
pub(super) async fn another_listener(suite: &Suite, name: &str) -> (Uuid, String) {
    let (id, password, _) = account(&suite.state, name, AccountRole::User).await;
    (id, login_token(&suite.router, name, &password).await)
}

pub(super) async fn admin_id(suite: &Suite) -> Uuid {
    let id: String = sqlx::query_scalar("SELECT id FROM account WHERE username='dir-admin'")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    id.parse().unwrap()
}

/// Who an episode says asked for it, as what, and under which attempt.
pub(super) async fn asked_by(
    suite: &Suite,
    id: Uuid,
) -> (String, Option<String>, Option<String>, Option<String>) {
    sqlx::query_as(
        "SELECT status, requested_by, requested_as, download_id FROM podcast_episode WHERE id=?",
    )
    .bind(id.to_string())
    .fetch_one(suite.state.db.pool())
    .await
    .unwrap()
}

/// An episode written straight into a channel: `new` with an enclosure on the
/// suite's host, or in the state a test needs without a download.
pub(super) async fn seed_episode(
    suite: &Suite,
    channel: &str,
    status: &str,
    requested: Option<(&str, Option<Uuid>)>,
    size: Option<i64>,
    enclosure: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    let stored = status == "completed";
    sqlx::query(
        "INSERT INTO podcast_episode (id, channel_id, guid, title, enclosure_url, status, \
           file_name, file_size, content_hash, suffix, requested_by, requested_as, download_id, \
           created_at, updated_at) VALUES (?, ?, ?, 'Seeded', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id.to_string())
    .bind(channel)
    .bind(id.to_string())
    .bind(format!("{}{enclosure}", suite.feeds.base))
    .bind(status)
    .bind(stored.then(|| format!("{}.mp3", id.simple())))
    .bind(stored.then_some(size.unwrap_or(0)))
    .bind(stored.then(|| "0".repeat(64)))
    .bind(stored.then_some("mp3"))
    .bind(requested.and_then(|(_, by)| by).map(|by| by.to_string()))
    .bind(requested.map(|(role, _)| role))
    .bind((status == "downloading").then(|| Uuid::new_v4().to_string()))
    .bind(now_ms())
    .bind(now_ms())
    .execute(suite.state.db.pool())
    .await
    .unwrap();
    id
}

/// How many files the podcast folder holds.
pub(super) fn files(suite: &Suite) -> usize {
    std::fs::read_dir(suite.podcast_dir())
        .map(|entries| entries.count())
        .unwrap_or(0)
}

/// Decisions 1, 2 and 8: an account that is not a manager has an episode of a
/// show of the directory downloaded, the episode remembers it asked and as
/// what, each account is told what it may do with it and never who asked,
/// and the overview carries the account's share.
#[tokio::test]
async fn a_listener_has_an_episode_of_the_directory_downloaded() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let listed = episode(&channel, "Through a redirect");
    assert_eq!(listed["can_download"], true, "{listed}");
    assert_eq!(listed["can_remove_download"], false);
    assert_eq!(listed["requested_by_me"], false);
    let id = uuid_of(listed);

    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["can_manage"], false);
    assert_eq!(overview["downloads"]["allowed"], true, "{overview}");
    assert_eq!(overview["downloads"]["used_bytes"], 0);
    assert_eq!(overview["downloads"]["limit_bytes"], 1024 * 1024);
    // No share holds a manager, and none is reported for one.
    let (_, managers) = get(&suite, &suite.admin, "/api/v2/podcasts").await;
    assert_eq!(managers["downloads"]["allowed"], true);
    assert!(
        managers["downloads"].get("used_bytes").is_none(),
        "{managers}"
    );
    assert!(managers["downloads"].get("limit_bytes").is_none());

    let (status, body) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let ended = settled(&suite.state, suite.listener_id, id).await;
    assert_eq!(ended["status"], "completed", "{ended}");
    let (_, by, role, attempt) = asked_by(&suite, id).await;
    assert_eq!(by, Some(suite.listener_id.to_string()));
    assert_eq!(role.as_deref(), Some("listener"));
    assert!(attempt.is_some());

    // The asker may give it back; so may a manager; another listener may
    // not, and is not told who asked.
    let mine = read(&suite, &suite.listener, id).await;
    assert_eq!(mine["requested_by_me"], true, "{mine}");
    assert_eq!(mine["can_remove_download"], true);
    assert_eq!(mine["can_download"], false);
    let managers = read(&suite, &suite.admin, id).await;
    assert_eq!(managers["requested_by_me"], false);
    assert_eq!(managers["can_remove_download"], true);
    let (_, other) = another_listener(&suite, "dl-other").await;
    let others = read(&suite, &other, id).await;
    assert_eq!(others["requested_by_me"], false);
    assert_eq!(others["can_remove_download"], false);
    assert!(others.get("requested_by").is_none(), "{others}");
    assert!(others.get("requested_as").is_none());

    // The share is what was stored for this account, and nobody else's.
    let size = ended["size"].as_i64().unwrap();
    assert_eq!(size, audio().len() as i64);
    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], size);
    let (_, overview) = get(&suite, &other, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], 0);

    // Stored: asking again answers 202, whoever asks, and fetches nothing.
    let fetched = suite.feeds.count("/audio.mp3");
    for token in [&suite.listener, &other, &suite.admin] {
        let (status, _) = ask(&suite, token, id).await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }
    assert_eq!(suite.feeds.count("/audio.mp3"), fetched);
    let (_, by, _, _) = asked_by(&suite, id).await;
    assert_eq!(by, Some(suite.listener_id.to_string()), "the asker stays");
}

/// Decision 1: a feed a manager pasted may be a private one, and its episodes
/// stay the manager's to choose. A listener is refused them as it is today,
/// until the directory knows the channel.
#[tokio::test]
async fn a_pasted_channel_refuses_a_listener_until_the_directory_knows_it() {
    let suite = suite(|_| {}, Limits::default()).await;
    let (status, pasted) = subscribe(
        &suite.router,
        &suite.admin,
        &format!("{}/feed.xml?show=101", suite.feeds.base),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{pasted}");
    let channel = channel_of(&suite, &suite.listener, pasted["id"].as_str().unwrap()).await;
    let listed = episode(&channel, "Through a redirect");
    assert_eq!(listed["can_download"], false, "{listed}");
    let id = uuid_of(listed);

    let (status, body) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(asked_by(&suite, id).await.0, "new");
    assert_eq!(suite.feeds.count("/redirect-audio"), 0);
    // Its manager is told it may, and may.
    assert_eq!(read(&suite, &suite.admin, id).await["can_download"], true);

    // Somebody follows the same show from the directory: the channel learns
    // its id (RFC-034 decision 7) and is a public show from then on.
    let channel = followed(&suite, &suite.listener).await;
    assert_eq!(channel["id"], pasted["id"]);
    assert_eq!(
        episode(&channel, "Through a redirect")["can_download"],
        true
    );
    let (status, body) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(
        settled(&suite.state, suite.listener_id, id).await["status"],
        "completed"
    );
}

/// Decisions 1 and 5: what a manager deleted is deleted for everybody and for
/// good. A listener can neither ask for it again nor bring it back by giving
/// it back, though it was the one who had asked; only a manager's own
/// request does.
#[tokio::test]
async fn what_a_manager_deleted_does_not_come_back_through_a_listener() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    ask(&suite, &suite.listener, id).await;
    settled(&suite.state, suite.listener_id, id).await;
    assert_eq!(files(&suite), 1);

    let response = send_json(
        &suite.router,
        "DELETE",
        &format!("/api/v2/podcast-episodes/{id}"),
        &suite.admin,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    // It belongs to nobody any more, and holds no share.
    assert_eq!(
        asked_by(&suite, id).await,
        ("deleted".to_owned(), None, None, None)
    );
    assert_eq!(files(&suite), 0);
    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], 0);

    let fetched = suite.feeds.count("/audio.mp3");
    let (status, _) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        give_back(&suite, &suite.listener, id).await,
        StatusCode::NOT_FOUND
    );
    // Nor through a manager's give-back: `deleted` leaves only by a download.
    assert_eq!(
        give_back(&suite, &suite.admin, id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(asked_by(&suite, id).await.0, "deleted");
    assert_eq!(suite.feeds.count("/audio.mp3"), fetched);
    let seen = read(&suite, &suite.listener, id).await;
    assert_eq!(seen["can_download"], false, "{seen}");
    assert_eq!(seen["can_remove_download"], false);

    // The one way back RFC-025 gave: a manager asks for it again.
    let (status, _) = ask(&suite, &suite.admin, id).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let admin = admin_id(&suite).await;
    assert_eq!(
        settled(&suite.state, admin, id).await["status"],
        "completed"
    );
    assert_eq!(asked_by(&suite, id).await.2.as_deref(), Some("manager"));
}

/// Decision 3: the two shares refuse with a `409` before anything is queued,
/// the counts of waiting episodes and the hour with a `429` that says when
/// to ask again, and none of them holds a manager.
#[tokio::test]
async fn each_bound_of_a_listener_refuses_with_its_own_answer() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let channel_id = channel["id"].as_str().unwrap();
    let wanted = seed_episode(&suite, channel_id, "new", None, None, "/page.html").await;
    let refused = |code: &'static str, status: StatusCode| {
        let suite = &suite;
        async move {
            let response = send_json(
                &suite.router,
                "POST",
                &format!("/api/v2/podcast-episodes/{wanted}/download"),
                &suite.listener,
                None,
            )
            .await;
            assert_eq!(response.status(), status, "{code}");
            let retry = response.headers().get(header::RETRY_AFTER).cloned();
            assert_eq!(json_body(response).await["code"], code);
            assert_eq!(asked_by(suite, wanted).await.0, "new", "{code}");
            retry
        }
    };
    let mine = Some(("listener", Some(suite.listener_id)));
    let nobodys = Some(("listener", None));

    // The account's share: what it had stored while it was not a manager.
    seed_episode(
        &suite,
        channel_id,
        "completed",
        mine,
        Some(1024 * 1024),
        "/x",
    )
    .await;
    let retry = refused("podcast_download_share_full", StatusCode::CONFLICT).await;
    assert!(retry.is_none(), "only giving a copy back makes room");
    forget_seeded_but(&suite, wanted).await;
    // What it had stored as a manager, before a demotion, is not in it.
    let as_manager = Some(("manager", Some(suite.listener_id)));
    seed_episode(
        &suite,
        channel_id,
        "completed",
        as_manager,
        Some(1024 * 1024),
        "/x",
    )
    .await;
    seed_episode(
        &suite,
        channel_id,
        "completed",
        nobodys,
        Some(1024 * 1024),
        "/x",
    )
    .await;
    seed_episode(
        &suite,
        channel_id,
        "completed",
        nobodys,
        Some(1024 * 1024),
        "/x",
    )
    .await;
    // The listeners' share: episodes whose account is gone are still in it.
    refused("podcast_downloads_share_full", StatusCode::CONFLICT).await;
    forget_seeded_but(&suite, wanted).await;

    // Two of its own waiting, or ten of all listeners'.
    seed_episode(&suite, channel_id, "downloading", mine, None, "/x").await;
    seed_episode(&suite, channel_id, "downloading", mine, None, "/x").await;
    let retry = refused("podcast_downloads_busy", StatusCode::TOO_MANY_REQUESTS).await;
    assert_eq!(retry.unwrap(), "60");
    forget_seeded_but(&suite, wanted).await;
    for _ in 0..10 {
        seed_episode(&suite, channel_id, "downloading", nobodys, None, "/x").await;
    }
    refused("podcast_downloads_busy", StatusCode::TOO_MANY_REQUESTS).await;
    // A manager's waiting episodes are in neither count.
    forget_seeded_but(&suite, wanted).await;
    for _ in 0..12 {
        let managers = Some(("manager", Some(suite.listener_id)));
        seed_episode(&suite, channel_id, "downloading", managers, None, "/x").await;
    }

    // The hour: ten downloads queued, whatever became of them, and the
    // eleventh is refused. Every one of these fails, as a page of HTML.
    for index in 0..10 {
        let id = seed_episode(&suite, channel_id, "new", None, None, "/page.html").await;
        let (status, body) = ask(&suite, &suite.listener, id).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{index}: {body}");
        let ended = settled(&suite.state, suite.listener_id, id).await;
        assert_eq!(ended["error"], "not_audio", "{index}");
    }
    let retry = refused(
        "podcast_downloads_hour_spent",
        StatusCode::TOO_MANY_REQUESTS,
    )
    .await;
    assert_eq!(retry.unwrap(), "3600");
    // A refusal spent nothing, and an episode somebody already had stored
    // still answers 202 to an account whose hour is spent.
    let stored = seed_episode(&suite, channel_id, "completed", nobodys, Some(10), "/x").await;
    std::fs::write(
        suite.podcast_dir().join(format!("{}.mp3", stored.simple())),
        b"0123456789",
    )
    .unwrap();
    let (status, _) = ask(&suite, &suite.listener, stored).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    // Another account has its own hour, and a manager none.
    let (other_id, other) = another_listener(&suite, "dl-hour").await;
    let (status, body) = ask(&suite, &other, wanted).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    settled(&suite.state, other_id, wanted).await;
    let (status, _) = ask(&suite, &suite.admin, wanted).await;
    assert_eq!(status, StatusCode::ACCEPTED);
}

/// Every seeded episode but one, which the test goes on asking for.
async fn forget_seeded_but(suite: &Suite, kept: Uuid) {
    sqlx::query("DELETE FROM podcast_episode WHERE title='Seeded' AND id<>?")
        .bind(kept.to_string())
        .execute(suite.state.db.pool())
        .await
        .unwrap();
}

/// Decision 3: an episode's size is not known before it is fetched, so the
/// share is applied on the bytes as they arrive. A download it stops fails as
/// `share_exceeded` and leaves nothing on disk; the same episode fits a
/// manager, whom no share holds.
#[tokio::test]
async fn a_download_a_share_stops_fails_as_such_and_keeps_nothing() {
    let suite = suite(
        |config| config.podcasts.account_quota_bytes = 32 * 1024,
        Limits::default(),
    )
    .await;
    let channel = followed(&suite, &suite.listener).await;
    // One that declares no length first: the share is met while reading, and
    // what was written goes.
    let streamed = seed_episode(
        &suite,
        channel["id"].as_str().unwrap(),
        "new",
        None,
        None,
        "/streamed-audio.mp3",
    )
    .await;
    ask(&suite, &suite.listener, streamed).await;
    let ended = settled(&suite.state, suite.listener_id, streamed).await;
    assert_eq!(ended["error"], "share_exceeded", "{ended}");
    assert_eq!(suite.feeds.count("/streamed-audio.mp3"), 1);
    assert_eq!(files(&suite), 0);

    let id = uuid_of(episode(&channel, "Through a redirect"));
    let (status, _) = ask(&suite, &suite.listener, id).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let ended = settled(&suite.state, suite.listener_id, id).await;
    assert_eq!(ended["status"], "error", "{ended}");
    assert_eq!(ended["error"], "share_exceeded");
    assert_eq!(files(&suite), 0);
    // It failed for the listener, who may clear it; and a manager who asks
    // again takes the episode over.
    assert_eq!(ended["can_remove_download"], true);
    let (status, _) = ask(&suite, &suite.admin, id).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let admin = admin_id(&suite).await;
    assert_eq!(
        settled(&suite.state, admin, id).await["status"],
        "completed"
    );
    let (_, by, role, _) = asked_by(&suite, id).await;
    assert_eq!(by, Some(admin.to_string()));
    assert_eq!(role.as_deref(), Some("manager"));
    assert_eq!(
        read(&suite, &suite.listener, id).await["can_remove_download"],
        false
    );
}

/// Decision 3: either share at zero closes RFC-035. A listener is answered
/// `404` for an episode that is stored as for any other, which is what it was
/// answered before; what it already had stored stays and can be given back.
#[tokio::test]
async fn a_share_at_zero_closes_downloads_to_listeners() {
    for closed_by in ["account", "listeners"] {
        let suite = suite(
            |config| match closed_by {
                "account" => config.podcasts.account_quota_bytes = 0,
                _ => config.podcasts.listeners_quota_bytes = 0,
            },
            Limits::default(),
        )
        .await;
        let channel = followed(&suite, &suite.listener).await;
        let channel_id = channel["id"].as_str().unwrap();
        let listed = episode(&channel, "Through a redirect");
        assert_eq!(listed["can_download"], false, "{closed_by}: {listed}");
        let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
        assert_eq!(overview["downloads"]["allowed"], false, "{closed_by}");

        let (status, _) = ask(&suite, &suite.listener, uuid_of(listed)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{closed_by}");
        let mine = Some(("listener", Some(suite.listener_id)));
        let stored = seed_episode(&suite, channel_id, "completed", mine, Some(10), "/x").await;
        let (status, _) = ask(&suite, &suite.listener, stored).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{closed_by}");
        assert_eq!(suite.feeds.count("/redirect-audio"), 0);

        // A manager is as before.
        let (status, _) = ask(&suite, &suite.admin, uuid_of(listed)).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{closed_by}");
        // And the copy the listener had is still its own to give back.
        assert_eq!(
            read(&suite, &suite.listener, stored).await["can_remove_download"],
            true
        );
        assert_eq!(
            give_back(&suite, &suite.listener, stored).await,
            StatusCode::NO_CONTENT,
            "{closed_by}"
        );
    }
}

/// Decision 5: giving a copy back is not deleting the episode. It answers by
/// where the episode is: nothing to give back for a `new` one, the file gone
/// and the episode `new` again for a stored one, the error cleared for a
/// failed one — for the listener who asked and for a manager, and for nobody
/// else.
#[tokio::test]
async fn giving_a_copy_back_follows_where_the_episode_is() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let stored = uuid_of(episode(&channel, "Through a redirect"));
    let failed = uuid_of(episode(&channel, "A page, not audio"));
    let (_, other) = another_listener(&suite, "dl-back").await;

    // `new`: nothing to give back, for a manager either.
    for token in [&suite.listener, &suite.admin] {
        assert_eq!(
            give_back(&suite, token, stored).await,
            StatusCode::NOT_FOUND
        );
    }

    for id in [stored, failed] {
        ask(&suite, &suite.listener, id).await;
        settled(&suite.state, suite.listener_id, id).await;
    }
    assert_eq!(asked_by(&suite, stored).await.0, "completed");
    assert_eq!(asked_by(&suite, failed).await.0, "error");
    assert_eq!(files(&suite), 1);

    // Another listener did not ask for either, and is answered as for an
    // episode that does not exist.
    for id in [stored, failed] {
        assert_eq!(give_back(&suite, &other, id).await, StatusCode::NOT_FOUND);
    }
    assert_eq!(asked_by(&suite, stored).await.0, "completed");
    assert_eq!(files(&suite), 1);

    // The asker: the file goes, the episode stays in the list as `new`,
    // asked for by nobody.
    assert_eq!(
        give_back(&suite, &suite.listener, stored).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        asked_by(&suite, stored).await,
        ("new".to_owned(), None, None, None)
    );
    assert_eq!(files(&suite), 0);
    let again = read(&suite, &suite.listener, stored).await;
    assert_eq!(again["status"], "new");
    assert!(again["size"].is_null(), "{again}");
    assert_eq!(again["can_download"], true);
    assert_eq!(again["requested_by_me"], false);
    let (_, overview) = get(&suite, &suite.listener, "/api/v2/podcasts").await;
    assert_eq!(overview["downloads"]["used_bytes"], 0);
    let listed = channel_of(&suite, &other, channel["id"].as_str().unwrap()).await;
    assert_eq!(episode(&listed, "Through a redirect")["status"], "new");

    // A manager, for an episode a listener asked for: the error is cleared.
    assert_eq!(
        give_back(&suite, &suite.admin, failed).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        asked_by(&suite, failed).await,
        ("new".to_owned(), None, None, None)
    );
    assert!(read(&suite, &suite.admin, failed).await["error"].is_null());
    // Given back already: nothing left to give.
    assert_eq!(
        give_back(&suite, &suite.listener, stored).await,
        StatusCode::NOT_FOUND
    );
}

/// Decision 6: the Subsonic contract is frozen. `downloadPodcastEpisode` and
/// `deletePodcastEpisode` stay held to `podcastRole`, though the service the
/// first one calls is now every account's natively; an episode a listener had
/// downloaded is listed there as any other.
#[tokio::test]
async fn subsonic_still_refuses_a_listener_what_the_native_route_gives_it() {
    let suite = suite(|_| {}, Limits::default()).await;
    let channel = followed(&suite, &suite.listener).await;
    let id = uuid_of(episode(&channel, "Through a redirect"));
    assert_eq!(
        episode(&channel, "Through a redirect")["can_download"],
        true
    );
    let (reader_id, reader_password, reader_key) =
        account(&suite.state, "dl-subsonic", AccountRole::User).await;
    let rest = |method: &'static str, id: Uuid| {
        let router = suite.router.clone();
        let key = reader_key.clone();
        async move {
            let response = router
                .oneshot(
                    Request::builder()
                        .uri(format!(
                            "/rest/{method}.view?apiKey={key}&v=1.16.1&c=golden&f=json&id={id}"
                        ))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            json_body(response).await["subsonic-response"].clone()
        }
    };

    for method in ["downloadPodcastEpisode", "deletePodcastEpisode"] {
        let answer = rest(method, id).await;
        assert_eq!(answer["status"], "failed", "{method}: {answer}");
        assert_eq!(answer["error"]["code"], 50, "{method}");
    }
    assert_eq!(asked_by(&suite, id).await.0, "new");
    assert_eq!(suite.feeds.count("/redirect-audio"), 0);

    // The same account, natively, may; and Subsonic lists what came of it.
    let reader = login_token(&suite.router, "dl-subsonic", &reader_password).await;
    let (status, body) = ask(&suite, &reader, id).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    settled(&suite.state, reader_id, id).await;
    let listed = rest(
        "getPodcasts",
        channel["id"].as_str().unwrap().parse().unwrap(),
    )
    .await;
    let listed = listed.to_string();
    assert!(listed.contains(r#""status":"completed""#), "{listed}");
    // Deleting it is still not a listener's, there or natively.
    assert_eq!(rest("deletePodcastEpisode", id).await["error"]["code"], 50);
    assert_eq!(asked_by(&suite, id).await.0, "completed");
}
