//! The podcast directory's bounds (RFC-034 decisions 5 and 6): what an
//! account that is not a manager may add, how often anybody may ask, and that
//! each is counted where two requests sent together cannot both pass.

use super::directory::*;
use super::*;

use std::time::Duration;

use waveflow_server::remote::podcast_directory::Limits;

/// Decision 6: what an account that is not a manager may add is bounded per
/// account, for such accounts together, by the hour and by the list; a
/// manager is held to the list alone; and a show already followed answers its
/// channel whatever is full.
#[tokio::test]
async fn the_bounds_of_an_opened_subscription_each_refuse_with_their_own_answer() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    let long_ago = now_ms() - 3 * 60 * 60 * 1000;

    // The account's fifty: counted on the channels it added while it was not
    // a manager, and no feed is fetched to learn it.
    seed_channels(&suite, 50, "account", Some(suite.listener_id), long_ago).await;
    let (status, body) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "podcast_account_full");
    assert_eq!(suite.feeds.count("/feed.xml"), 0);
    // Channels a manager added in its name do not count against it.
    forget_channels(&suite).await;
    seed_channels(&suite, 50, "manager", Some(suite.listener_id), long_ago).await;
    let (status, body) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");

    // The accounts' half: channels whose account is gone still count in it,
    // and a manager is not held to it.
    forget_channels(&suite).await;
    seed_channels(&suite, 250, "account", None, long_ago).await;
    let (status, body) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "podcast_accounts_share_full");
    let (status, channel) = follow(&suite, &suite.admin, 101).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    let added_by: String =
        sqlx::query_scalar("SELECT added_by FROM podcast_channel WHERE directory_id=101")
            .fetch_one(suite.state.db.pool())
            .await
            .unwrap();
    assert_eq!(added_by, "manager");
    // Already followed: its channel, though the accounts' half is still full.
    let (status, again) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(again["id"], channel["id"]);

    // The instance's hour: what time gives back, and it says how long.
    forget_channels(&suite).await;
    seed_channels(&suite, 60, "account", None, now_ms()).await;
    let response = send_json(
        &suite.router,
        "POST",
        "/api/v2/podcasts/directory/shows/101/subscription",
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[header::RETRY_AFTER], "3600");
    assert_eq!(
        json_body(response).await["code"],
        "podcast_subscriptions_hour_spent"
    );

    // The list itself, which holds a manager too.
    forget_channels(&suite).await;
    seed_channels(&suite, 500, "manager", None, long_ago).await;
    let fetched = suite.feeds.count("/feed.xml");
    for token in [&suite.listener, &suite.admin] {
        let (status, body) = follow(&suite, token, 102).await;
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["code"], "podcast_list_full");
    }
    assert_eq!(suite.feeds.count("/feed.xml"), fetched);
}

/// Decisions 5 and 6: an account's minute of questions and its hour of
/// subscriptions each run out with a `429` that says when to ask again, and
/// what was refused contacted nobody.
#[tokio::test]
async fn an_accounts_questions_and_subscriptions_run_out() {
    let suite = suite(|_| {}, Limits::default()).await;

    // Six questions reach the directory in a minute; the seventh does not.
    for index in 0..6 {
        let (status, _) = get(
            &suite,
            &suite.listener,
            &format!("/api/v2/podcasts/directory/search?term=term{index}"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let response = send_json(
        &suite.router,
        "GET",
        "/api/v2/podcasts/directory/search?term=one-more",
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[header::RETRY_AFTER], "60");
    assert_eq!(
        json_body(response).await["code"],
        "podcast_directory_budget_spent"
    );
    assert_eq!(suite.directory.count("/search"), 6);
    // One it already asked costs nothing, and another account has its own.
    let (status, _) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=term0",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = get(
        &suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=one-more",
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Twenty subscriptions an hour that contact anybody, failed ones
    // included: 105's feed answers 404 every time.
    for _ in 0..20 {
        let (status, body) = follow(&suite, &suite.listener, 105).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["code"], "feed_rejected");
    }
    assert_eq!(suite.feeds.count("/missing.xml"), 20);
    let response = send_json(
        &suite.router,
        "POST",
        "/api/v2/podcasts/directory/shows/105/subscription",
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[header::RETRY_AFTER], "3600");
    assert_eq!(
        json_body(response).await["code"],
        "podcast_subscriptions_spent"
    );
    assert_eq!(suite.feeds.count("/missing.xml"), 20);
    // A manager's are not counted.
    let (status, _) = follow(&suite, &suite.admin, 105).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Decision 5: the instance has one budget whoever asks, and a question that
/// finds no slot in time is refused without contacting the directory.
#[tokio::test]
async fn the_instances_budget_refuses_past_its_slots() {
    let limits = Limits {
        requests_per_minute: 2,
        slot_wait: Duration::from_millis(50),
        ..Limits::default()
    };
    let suite = suite(|_| {}, limits).await;
    for (token, term) in [(&suite.listener, "one"), (&suite.admin, "two")] {
        let (status, _) = get(
            &suite,
            token,
            &format!("/api/v2/podcasts/directory/search?term={term}"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let response = send_json(
        &suite.router,
        "GET",
        "/api/v2/podcasts/directory/search?term=three",
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[header::RETRY_AFTER], "60");
    assert_eq!(json_body(response).await["code"], "podcast_directory_busy");
    assert_eq!(suite.directory.count("/search"), 2);
}

/// Decision 6: the counts are made again inside the write. Two subscriptions
/// by one account, sent together with one place left of its fifty, both pass
/// the count made before either fetched its feed; only one is stored.
#[tokio::test]
async fn two_subscriptions_sent_together_do_not_both_take_the_last_place() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    let long_ago = now_ms() - 3 * 60 * 60 * 1000;
    seed_channels(&suite, 49, "account", Some(suite.listener_id), long_ago).await;

    let ((first_status, first), (second_status, second)) = tokio::join!(
        follow(&suite, &suite.listener, 107),
        follow(&suite, &suite.listener, 108),
    );
    // Both fetched their feed: both were past the first count.
    assert_eq!(suite.directory.count("/slow-feed.xml"), 2);
    let mut statuses = [first_status, second_status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::CREATED, StatusCode::CONFLICT],
        "{first} {second}"
    );
    let refused = if first_status == StatusCode::CONFLICT {
        &first
    } else {
        &second
    };
    assert_eq!(refused["code"], "podcast_account_full");
    let stored: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel WHERE added_by='account'")
            .fetch_one(suite.state.db.pool())
            .await
            .unwrap();
    assert_eq!(stored, 50);
}

/// Waits until the slow feed, held back, has been asked for: what follows
/// happens while a subscription waits for its feed, which
/// `release_feeds` then lets it have.
async fn feed_in_flight(suite: &Suite) {
    assert!(suite.directory.feeds_held.load(Ordering::SeqCst));
    for _ in 0..2000 {
        if suite.directory.count("/slow-feed.xml") > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the feed was never asked for");
}

/// Decision 6: the account is read again inside the write. One disabled
/// while its feed was fetched adds nothing.
#[tokio::test]
async fn an_account_disabled_while_its_feed_is_fetched_adds_nothing() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    suite.directory.feeds_held.store(true, Ordering::SeqCst);
    let ((status, body), ()) = tokio::join!(follow(&suite, &suite.listener, 107), async {
        feed_in_flight(&suite).await;
        sqlx::query("UPDATE account SET disabled=1 WHERE id=?")
            .bind(suite.listener_id.to_string())
            .execute(suite.state.db.pool())
            .await
            .unwrap();
        suite.directory.release_feeds();
    });
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stored, 0);
}

/// And one that stopped being an administrator meanwhile is held to the
/// bounds, and recorded, as the account it now is.
#[tokio::test]
async fn an_administrator_demoted_while_its_feed_is_fetched_adds_as_an_account() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    // The accounts' half is full: only a manager may still add.
    let long_ago = now_ms() - 3 * 60 * 60 * 1000;
    seed_channels(&suite, 250, "account", None, long_ago).await;
    suite.directory.feeds_held.store(true, Ordering::SeqCst);
    let ((status, body), ()) = tokio::join!(follow(&suite, &suite.admin, 107), async {
        feed_in_flight(&suite).await;
        sqlx::query("UPDATE account SET role='user' WHERE username='dir-admin'")
            .execute(suite.state.db.pool())
            .await
            .unwrap();
        suite.directory.release_feeds();
    });
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "podcast_accounts_share_full");
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stored, 250);
}

/// A feed the directory said the show left while it was fetched is not
/// stored: the refusal stores nothing, and asking again follows the feed
/// the show has.
#[tokio::test]
async fn a_feed_its_show_left_while_it_was_fetched_is_not_stored() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    suite.directory.feeds_held.store(true, Ordering::SeqCst);
    let ((status, body), ()) = tokio::join!(follow(&suite, &suite.listener, 107), async {
        feed_in_flight(&suite).await;
        suite.directory.feeds_moved.store(true, Ordering::SeqCst);
        let (status, _) = get(
            &suite,
            &suite.admin,
            "/api/v2/podcasts/directory/search?term=later",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        suite.directory.release_feeds();
    });
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "conflict");
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stored, 0);
    let (status, body) = follow(&suite, &suite.listener, 107).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let feed: String = sqlx::query_scalar("SELECT feed_url FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert!(feed.ends_with("show=107&moved=1"), "{feed}");
}

/// Follows 107 as the listener, and does `during` while its feed is held.
async fn follow_while(
    suite: &Suite,
    during: impl std::future::Future<Output = ()>,
) -> (StatusCode, serde_json::Value) {
    get(
        suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    suite.directory.feeds_held.store(true, Ordering::SeqCst);
    let (answer, ()) = tokio::join!(follow(suite, &suite.listener, 107), async {
        feed_in_flight(suite).await;
        during.await;
        suite.directory.release_feeds();
    });
    answer
}

async fn search_later(suite: &Suite) {
    let (status, _) = get(
        suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=later",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

async fn seed_channel(suite: &Suite, feed: &str, show: Option<i64>) -> String {
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO podcast_channel (id, feed_url, title, status, created_at, updated_at, \
           added_by, directory_id) VALUES (?, ?, 'Pasted', 'completed', 0, 0, 'manager', ?)",
    )
    .bind(&id)
    .bind(feed)
    .bind(show)
    .execute(suite.state.db.pool())
    .await
    .unwrap();
    id
}

/// A channel that follows the feed the show left does not learn the show's
/// id for it.
#[tokio::test]
async fn a_channel_following_a_feed_its_show_left_does_not_learn_the_shows_id() {
    let suite = suite(|_| {}, Limits::default()).await;
    let left = format!("{}/slow-feed.xml?show=107", suite.directory.base);
    let (status, body) = follow_while(&suite, async {
        seed_channel(&suite, &left, None).await;
        suite.directory.feeds_moved.store(true, Ordering::SeqCst);
        search_later(&suite).await;
    })
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let learned: Option<i64> = sqlx::query_scalar("SELECT directory_id FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(learned, None);
}

/// Of a channel that carries the show's id and one that follows its feed
/// under another id, the first is the show's.
#[tokio::test]
async fn the_channel_carrying_the_shows_id_comes_before_one_following_its_feed() {
    let suite = suite(|_| {}, Limits::default()).await;
    let feed = format!("{}/slow-feed.xml?show=107", suite.directory.base);
    let mut carrying = String::new();
    let (status, body) = follow_while(&suite, async {
        seed_channel(&suite, &feed, Some(999)).await;
        carrying = seed_channel(&suite, "https://seeded.example/107.xml", Some(107)).await;
    })
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["id"], carrying.as_str(), "{body}");
}

/// A listing kept since before a show's feed moved says the show is
/// followed by the feed a subscription would store, not by the one it
/// named then.
#[tokio::test]
async fn a_kept_listing_names_the_channel_of_the_feed_a_show_has_now() {
    let suite = suite(|_| {}, Limits::default()).await;
    let night = "/api/v2/podcasts/directory/search?term=night";
    let channel_of = |body: &serde_json::Value| {
        body["shows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|show| show["id"] == 102)
            .unwrap()["channel_id"]
            .clone()
    };
    get(&suite, &suite.listener, night).await;
    // A manager pasted the feed the show has for now.
    sqlx::query(
        "INSERT INTO podcast_channel (id, feed_url, title, status, created_at, updated_at, \
           added_by) VALUES (?, ?, 'Pasted', 'completed', 0, 0, 'manager')",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(format!("{}/feed.xml?show=102", suite.feeds.base))
    .execute(suite.state.db.pool())
    .await
    .unwrap();
    let (_, body) = get(&suite, &suite.listener, night).await;
    assert!(channel_of(&body).is_string(), "{body}");
    suite.directory.feeds_moved.store(true, Ordering::SeqCst);
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=later",
    )
    .await;
    let asked = suite.directory.asked();
    let (_, body) = get(&suite, &suite.listener, night).await;
    assert_eq!(suite.directory.asked(), asked, "read from memory");
    assert!(channel_of(&body).is_null(), "{body}");
}

/// Decision 5: the same question asked twice at once is asked once, and a
/// question refused for want of a slot is not counted against the account.
#[tokio::test]
async fn the_same_question_asked_twice_at_once_is_asked_once() {
    let suite = suite(|_| {}, Limits::default()).await;
    let ((first, _), (second, _)) = tokio::join!(
        get(
            &suite,
            &suite.listener,
            "/api/v2/podcasts/directory/search?term=slow"
        ),
        get(
            &suite,
            &suite.admin,
            "/api/v2/podcasts/directory/search?term=slow"
        ),
    );
    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::OK);
    assert_eq!(suite.directory.count("/search"), 1);
}

#[tokio::test]
async fn a_question_refused_for_want_of_a_slot_is_not_counted_against_the_account() {
    let limits = Limits {
        requests_per_minute: 1,
        slot_wait: Duration::from_millis(20),
        ..Limits::default()
    };
    let suite = suite(|_| {}, limits).await;
    let (status, _) = get(
        &suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=first",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // The instance's one slot is taken. Were each refusal counted, the
    // listener's seventh would be refused in its own name.
    for index in 0..8 {
        let (status, body) = get(
            &suite,
            &suite.listener,
            &format!("/api/v2/podcasts/directory/search?term=more{index}"),
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["code"], "podcast_directory_busy", "{index}");
    }
    assert_eq!(suite.directory.count("/search"), 1);
}

/// Decision 5: the shows of a listing answered from memory stay remembered
/// while it is answered. With room for seven shows and seven listed since,
/// the chart's own are there again when it is read again, pictures included.
///
/// Not the feed of the one that left, though: a show that leaves takes the
/// date of its feed with it, and the chart, older than the search that
/// pushed it out, may be older than a feed that left. Subscribing to it asks
/// the directory once, rather than store a feed the show may have moved from.
#[tokio::test]
async fn a_chart_read_from_memory_keeps_its_shows_remembered() {
    let limits = Limits {
        shows_remembered: 7,
        ..Limits::default()
    };
    let suite = suite(|_| {}, limits).await;
    get(&suite, &suite.listener, "/api/v2/podcasts/directory/chart").await;
    // Seven shows, 101 among them: 104, the chart's other, is the oldest
    // remembered and leaves.
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    // The chart again, from memory.
    get(&suite, &suite.listener, "/api/v2/podcasts/directory/chart").await;
    assert_eq!(suite.directory.count(CHART), 1);
    let lookups = suite.directory.count("/lookup");

    let (status, channel) = follow(&suite, &suite.listener, 104).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    assert_eq!(suite.directory.count("/lookup"), lookups + 1);
    // 101 never left, and the search named its feed: no lookup for it.
    let (status, channel) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    assert_eq!(suite.directory.count("/lookup"), lookups + 1);
    let response = send_json(
        &suite.router,
        "GET",
        "/api/v2/podcasts/directory/shows/104/artwork",
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}
