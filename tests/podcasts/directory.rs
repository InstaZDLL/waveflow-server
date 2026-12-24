//! The podcast directory (RFC-034), against a directory of the suite's own on
//! loopback: what every account may browse and subscribe to, what stays out
//! of a listing, and the bounds an account that is not a manager is held to.

use super::*;

use std::time::Duration;

use dashmap::DashMap;
use waveflow_server::remote::podcast_directory::{Limits, PodcastDirectory};

/// The suite's directory: a search, a chart, a lookup, and the image host.
#[derive(Clone)]
pub(super) struct FakeDirectory {
    pub(super) base: Arc<String>,
    /// Where the shows' feeds are: the suite's feed host.
    pub(super) feeds: Arc<String>,
    pub(super) hits: Arc<DashMap<String, usize>>,
    pub(super) searches_failing: Arc<AtomicBool>,
    pub(super) lookups_failing: Arc<AtomicBool>,
    /// Every show's feed is at another address from now on.
    pub(super) feeds_moved: Arc<AtomicBool>,
    /// The slow feed answers when [`Self::release_feeds`] says so, and not
    /// after a while.
    pub(super) feeds_held: Arc<AtomicBool>,
    feed_gate: Arc<tokio::sync::Semaphore>,
}

impl FakeDirectory {
    pub(super) fn count(&self, path: &str) -> usize {
        self.hits.get(path).map_or(0, |hits| *hits)
    }

    pub(super) fn release_feeds(&self) {
        self.feeds_held.store(false, Ordering::SeqCst);
        self.feed_gate.add_permits(64);
    }

    /// Every request the directory itself got, pictures apart.
    pub(super) fn asked(&self) -> usize {
        self.hits
            .iter()
            .filter(|entry| !entry.key().starts_with("/image/") && entry.key() != "/slow-feed.xml")
            .map(|entry| *entry.value())
            .sum()
    }
}

pub(super) const CHART: &str = "/us/rss/toppodcasts/limit=200/json";

/// A show as a search or a lookup gives it. 103's picture is on a host that
/// is not the directory's, 105's feed answers 404, 106's is on a private
/// network, and 107's and 108's take their time, on the directory's own
/// listener.
fn show(directory: &FakeDirectory, id: u64) -> serde_json::Value {
    let feeds = directory.feeds.as_str();
    let moved = if directory.feeds_moved.load(Ordering::SeqCst) {
        "&moved=1"
    } else {
        ""
    };
    let feed = match id {
        105 => format!("{feeds}/missing.xml"),
        // Over https, so that the address is what refuses it and not the
        // scheme.
        106 => "https://10.255.255.1/feed.xml".to_owned(),
        107 | 108 => format!("{}/slow-feed.xml?show={id}{moved}", directory.base),
        _ => format!("{feeds}/feed.xml?show={id}{moved}"),
    };
    let artwork = match id {
        103 => "https://images.example.org/103/100x100bb.jpg".to_owned(),
        _ => format!("https://is1-ssl.mzstatic.com/image/thumb/{id}/100x100bb.jpg"),
    };
    json!({
        "kind": "podcast",
        "collectionId": id,
        "collectionName": format!("Show {id}"),
        "artistName": "The Suite",
        "feedUrl": feed,
        "artworkUrl100": artwork,
        "trackCount": 4,
        "collectionExplicitness": if id == 101 { "explicit" } else { "notExplicit" },
        "genreIds": ["1310", "26"],
    })
}

async fn serve_directory(
    State(directory): State<FakeDirectory>,
    request: Request<Body>,
) -> Response {
    let path = request.uri().path().to_owned();
    let query = request.uri().query().unwrap_or("").to_owned();
    *directory.hits.entry(path.clone()).or_insert(0) += 1;
    let answer = |value: serde_json::Value| {
        (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            value.to_string(),
        )
            .into_response()
    };
    if path.starts_with("/image/thumb/") {
        return ([(header::CONTENT_TYPE, "image/jpeg")], jpeg(9)).into_response();
    }
    match path.as_str() {
        // Slow enough that two subscriptions sent together are both past
        // their checks, feed in hand, before either writes.
        "/slow-feed.xml" => {
            if directory.feeds_held.load(Ordering::SeqCst) {
                let _released = directory.feed_gate.acquire().await;
            } else {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            (
                [(header::CONTENT_TYPE, "application/rss+xml")],
                feed(&directory.feeds, "/cover.jpg"),
            )
                .into_response()
        }
        "/search" if directory.searches_failing.load(Ordering::SeqCst) => {
            StatusCode::FORBIDDEN.into_response()
        }
        "/search" => {
            // One term takes its time, so that two requests for it overlap.
            if query.contains("term=slow") {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            let results: Vec<serde_json::Value> = [101u64, 102, 103, 105, 106, 107, 108]
                .iter()
                .map(|id| show(&directory, *id))
                .collect();
            answer(json!({ "results": results }))
        }
        "/lookup" if directory.lookups_failing.load(Ordering::SeqCst) => {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        "/lookup" => {
            let ids: Vec<u64> = query
                .split('&')
                .find_map(|pair| pair.strip_prefix("id="))
                .unwrap_or("")
                .split([',', '%'])
                .filter_map(|id| id.trim_start_matches("2C").parse().ok())
                .collect();
            answer(json!({
                "results": ids
                    .into_iter()
                    .filter(|id| (101..=108).contains(id))
                    .map(|id| show(&directory, id))
                    .collect::<Vec<_>>(),
            }))
        }
        CHART => {
            let entries: Vec<serde_json::Value> = [101u64, 104]
                .iter()
                .map(|id| {
                    let picture =
                        format!("https://is1-ssl.mzstatic.com/image/thumb/{id}/170x170bb.png");
                    json!({
                        "id": { "attributes": { "im:id": id.to_string() } },
                        "im:name": { "label": format!("Show {id}") },
                        "im:artist": { "label": "The Suite" },
                        "im:image": [{ "label": picture }],
                    })
                })
                .collect();
            answer(json!({ "feed": { "entry": entries } }))
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn fake_directory(feeds: &Host) -> FakeDirectory {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let directory = FakeDirectory {
        base: Arc::new(format!("http://127.0.0.1:{port}")),
        feeds: feeds.base.clone(),
        hits: Arc::default(),
        searches_failing: Arc::default(),
        lookups_failing: Arc::default(),
        feeds_moved: Arc::default(),
        feeds_held: Arc::default(),
        feed_gate: Arc::new(tokio::sync::Semaphore::new(0)),
    };
    let router = Router::new()
        .fallback(serve_directory)
        .with_state(directory.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    directory
}

pub(super) struct Suite {
    _temp: tempfile::TempDir,
    pub(super) state: waveflow_server::AppState,
    pub(super) router: Router,
    pub(super) feeds: Host,
    pub(super) directory: FakeDirectory,
    pub(super) admin: String,
    pub(super) listener: String,
    pub(super) listener_id: Uuid,
}

impl Suite {
    /// Where the server under test stores its episodes.
    pub(super) fn podcast_dir(&self) -> std::path::PathBuf {
        self._temp.path().join("data").join("podcasts")
    }
}

/// A server with podcasts on, its directory aimed at the suite's, an
/// administrator and an account that is not one.
pub(super) async fn suite(
    adjust: impl FnOnce(&mut waveflow_server::Config),
    limits: Limits,
) -> Suite {
    let feeds = fake_host().await;
    let directory = fake_directory(&feeds).await;
    let (temp, config, state) = podcast_app(adjust).await;
    state.services.use_podcast_directory(
        PodcastDirectory::with_host(
            "us",
            limits,
            state.services.podcast_directory_picture_rules(),
            &directory.base,
        )
        .unwrap(),
    );
    let (_, admin_password, _) = account(&state, "dir-admin", AccountRole::Admin).await;
    let (listener_id, listener_password, _) =
        account(&state, "dir-listener", AccountRole::User).await;
    let router = waveflow_server::app(&config, state.clone());
    let admin = login_token(&router, "dir-admin", &admin_password).await;
    let listener = login_token(&router, "dir-listener", &listener_password).await;
    Suite {
        _temp: temp,
        state,
        router,
        feeds,
        directory,
        admin,
        listener,
        listener_id,
    }
}

pub(super) async fn get(suite: &Suite, token: &str, path: &str) -> (StatusCode, serde_json::Value) {
    let response = send_json(&suite.router, "GET", path, token, None).await;
    let status = response.status();
    (status, json_body(response).await)
}

pub(super) async fn follow(
    suite: &Suite,
    token: &str,
    show: u64,
) -> (StatusCode, serde_json::Value) {
    let response = send_json(
        &suite.router,
        "POST",
        &format!("/api/v2/podcasts/directory/shows/{show}/subscription"),
        token,
        None,
    )
    .await;
    let status = response.status();
    (status, json_body(response).await)
}

pub(super) fn listed(list: &serde_json::Value, id: u64) -> &serde_json::Value {
    list["shows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|show| show["id"] == id)
        .unwrap_or_else(|| panic!("show {id} is not listed in {list}"))
}

/// `count` channels as if they had been subscribed already, by a manager or
/// by accounts that are not.
pub(super) async fn seed_channels(
    suite: &Suite,
    count: usize,
    added_by: &str,
    created_by: Option<Uuid>,
    created_at: i64,
) {
    let mut tx = suite.state.db.pool().begin().await.unwrap();
    for _ in 0..count {
        sqlx::query(
            "INSERT INTO podcast_channel (id, feed_url, title, status, created_by, created_at, \
               updated_at, added_by) VALUES (?, ?, 'Seeded', 'completed', ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(format!("https://seeded.example/{}.xml", Uuid::new_v4()))
        .bind(created_by.map(|id| id.to_string()))
        .bind(created_at)
        .bind(created_at)
        .bind(added_by)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
}

pub(super) async fn forget_channels(suite: &Suite) {
    sqlx::query("DELETE FROM podcast_channel")
        .execute(suite.state.db.pool())
        .await
        .unwrap();
}

/// Decision 3 and Greptile's first finding on the RFC: with podcasts off the
/// status route still answers, and says so; every other route refuses, and
/// the directory is not contacted.
#[tokio::test]
async fn while_podcasts_are_off_the_status_says_so_and_nothing_else_answers() {
    let suite = suite(|config| config.podcasts.enabled = false, Limits::default()).await;

    let (status, body) = get(&suite, &suite.listener, "/api/v2/podcasts/directory").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["available"], false);

    for path in [
        "/api/v2/podcasts/directory/search?term=night",
        "/api/v2/podcasts/directory/chart",
        "/api/v2/podcasts/directory/shows/101/artwork",
    ] {
        for token in [&suite.listener, &suite.admin] {
            let (status, _) = get(&suite, token, path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        }
    }
    let (status, _) = follow(&suite, &suite.admin, 101).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(suite.directory.asked(), 0);
    assert_eq!(suite.feeds.count("/feed.xml"), 0);
}

/// Decisions 4, 5 and 8: the status names the country, a search is every
/// account's, no listing carries a feed address, and the same search is
/// answered from memory.
#[tokio::test]
async fn a_search_lists_shows_without_their_feeds_and_is_asked_once() {
    let suite = suite(|_| {}, Limits::default()).await;

    let (status, body) = get(&suite, &suite.listener, "/api/v2/podcasts/directory").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["available"], true);
    assert_eq!(body["country"], "us");
    assert_eq!(body["genres"].as_array().unwrap().len(), 19);

    let (status, list) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["shows"].as_array().unwrap().len(), 7);
    let first = listed(&list, 101);
    assert_eq!(first["title"], "Show 101");
    assert_eq!(first["author"], "The Suite");
    assert_eq!(first["genre_id"], 1310);
    assert_eq!(first["episode_count"], 4);
    assert_eq!(first["explicit"], true);
    assert_eq!(listed(&list, 102)["explicit"], false);
    assert_eq!(first["has_artwork"], true);
    assert!(first["channel_id"].is_null());
    // A picture that is not on the directory's image host is no picture.
    assert_eq!(listed(&list, 103)["has_artwork"], false);
    // Nothing of a feed, under any name: not its address, not its host.
    let text = list.to_string();
    assert!(!text.contains("feed"), "{text}");
    assert!(!text.contains(suite.feeds.base.as_str()), "{text}");
    assert!(!text.contains("10.255.255.1"), "{text}");

    // The same term again, by another account: from memory.
    let (status, again) = get(
        &suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["shows"].as_array().unwrap().len(), 7);
    assert_eq!(suite.directory.count("/search"), 1);

    // Nothing to search for is the request's fault, and asks nobody.
    for path in [
        "/api/v2/podcasts/directory/search",
        "/api/v2/podcasts/directory/search?term=%20%20",
    ] {
        let (status, _) = get(&suite, &suite.listener, path).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
    }
    assert_eq!(suite.directory.count("/search"), 1);
}

/// Decision 5: a chart whose lookup failed is still a chart, says `null` for
/// what only a lookup tells, is not asked again at once, and its shows are
/// subscribed by their id all the same.
#[tokio::test]
async fn a_chart_whose_lookup_failed_is_answered_with_what_it_knows() {
    let suite = suite(|_| {}, Limits::default()).await;
    suite
        .directory
        .lookups_failing
        .store(true, Ordering::SeqCst);

    let (status, chart) = get(&suite, &suite.listener, "/api/v2/podcasts/directory/chart").await;
    assert_eq!(status, StatusCode::OK, "{chart}");
    assert_eq!(chart["shows"].as_array().unwrap().len(), 2);
    let show = listed(&chart, 104);
    assert_eq!(show["title"], "Show 104");
    // Unknown, not `false`: nobody read whether it is explicit.
    assert!(show["explicit"].is_null(), "{show}");
    assert!(show["episode_count"].is_null(), "{show}");
    assert_eq!(show["has_artwork"], true);
    assert_eq!(suite.directory.count(CHART), 1);
    assert_eq!(suite.directory.count("/lookup"), 1);

    // Read again at once: the chart is kept and its lookup is not due.
    let (status, _) = get(&suite, &suite.admin, "/api/v2/podcasts/directory/chart").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(suite.directory.count(CHART), 1);
    assert_eq!(suite.directory.count("/lookup"), 1);

    // The chart named no feed; subscribing looks the show up.
    suite
        .directory
        .lookups_failing
        .store(false, Ordering::SeqCst);
    let (status, channel) = follow(&suite, &suite.listener, 104).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    assert_eq!(suite.directory.count("/lookup"), 2);

    // A genre that is not one of the directory's is refused unasked.
    let (status, _) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/chart?genre=7",
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // One that is no number at all is this API's 422 too, not the
    // extractor's refusal.
    for genre in ["abc", "-1", "99999999999999999999"] {
        let (status, body) = get(
            &suite,
            &suite.listener,
            &format!("/api/v2/podcasts/directory/chart?genre={genre}"),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{genre}: {body}");
    }
    assert_eq!(suite.directory.count(CHART), 1);
}

/// The other half of decision 5: when the lookup answers, the chart says what
/// a search says, and marks the show the instance follows.
#[tokio::test]
async fn a_chart_is_completed_by_its_lookup() {
    let suite = suite(|_| {}, Limits::default()).await;

    let (status, chart) = get(&suite, &suite.listener, "/api/v2/podcasts/directory/chart").await;
    assert_eq!(status, StatusCode::OK, "{chart}");
    let show = listed(&chart, 101);
    assert_eq!(show["explicit"], true);
    assert_eq!(show["episode_count"], 4);
    assert_eq!(show["genre_id"], 1310);
    assert_eq!(listed(&chart, 104)["explicit"], false);
    assert!(!chart.to_string().contains("feed"));

    // The lookup gave the feed: subscribing asks the directory nothing more.
    let asked = suite.directory.asked();
    let (status, channel) = follow(&suite, &suite.listener, 104).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    assert_eq!(suite.directory.asked(), asked);

    // Whether a show is followed is read for each answer, not kept with the
    // chart: the same chart, from memory, now says so.
    let (_, chart) = get(&suite, &suite.admin, "/api/v2/podcasts/directory/chart").await;
    assert_eq!(listed(&chart, 104)["channel_id"], channel["id"]);
    assert!(listed(&chart, 101)["channel_id"].is_null());
    assert_eq!(suite.directory.count(CHART), 1);
}

/// Decisions 6 and 7: an account that is not a manager subscribes, everybody
/// sees the channel, a second subscription answers it, and what stays the
/// managers' stays theirs.
#[tokio::test]
async fn an_account_that_is_no_manager_subscribes_for_everybody() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    let asked = suite.directory.asked();

    let (status, channel) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::CREATED, "{channel}");
    assert_eq!(channel["title"], "Night Shift");
    assert_eq!(channel["episode_count"], 4);
    // The account that subscribed is shown no feed address either.
    assert!(channel["url"].is_null(), "{channel}");
    // The feed came from the search: no lookup.
    assert_eq!(suite.directory.asked(), asked);
    assert_eq!(suite.feeds.count("/feed.xml"), 1);

    let (added_by, directory_id): (String, Option<i64>) =
        sqlx::query_as("SELECT added_by, directory_id FROM podcast_channel WHERE id=?")
            .bind(channel["id"].as_str().unwrap())
            .fetch_one(suite.state.db.pool())
            .await
            .unwrap();
    assert_eq!(added_by, "account");
    assert_eq!(directory_id, Some(101));

    // Again, by the same account and by another: the channel, not an error,
    // and no feed fetched twice.
    for token in [&suite.listener, &suite.admin] {
        let (status, again) = follow(&suite, token, 101).await;
        assert_eq!(status, StatusCode::OK, "{again}");
        assert_eq!(again["id"], channel["id"]);
    }
    assert_eq!(suite.feeds.count("/feed.xml"), 1);

    // Everybody's list has it, and the search says it is followed.
    let (_, overview) = get(&suite, &suite.admin, "/api/v2/podcasts").await;
    assert_eq!(overview["channels"][0]["id"], channel["id"]);
    let (_, list) = get(
        &suite,
        &suite.admin,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    assert_eq!(listed(&list, 101)["channel_id"], channel["id"]);
    assert!(listed(&list, 102)["channel_id"].is_null());

    // What RFC-025 gave managers is still theirs: a pasted feed, deleting an
    // episode, a removal. Having an episode downloaded is every account's
    // since RFC-035, and `downloads` holds it.
    let (status, _) = subscribe(
        &suite.router,
        &suite.listener,
        &format!("{}/feed.xml?pasted", suite.feeds.base),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let episode = uuid_of(&channel["episodes"][0]);
    let deletion = send_json(
        &suite.router,
        "DELETE",
        &format!("/api/v2/podcast-episodes/{episode}"),
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(deletion.status(), StatusCode::NOT_FOUND);
    let removal = send_json(
        &suite.router,
        "DELETE",
        &format!("/api/v2/podcasts/{}", channel["id"].as_str().unwrap()),
        &suite.listener,
        None,
    )
    .await;
    assert_eq!(removal.status(), StatusCode::NOT_FOUND);
}

/// Decision 7, the race the external review asked a test for: two accounts
/// subscribe to the same show at once, one channel is stored, and neither is
/// answered an error.
#[tokio::test]
async fn two_accounts_subscribing_at_once_are_answered_the_same_channel() {
    let suite = suite(|_| {}, Limits::default()).await;
    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;

    let ((first_status, first), (second_status, second)) = tokio::join!(
        follow(&suite, &suite.listener, 107),
        follow(&suite, &suite.admin, 107),
    );
    // Both fetched the feed: neither found the other's channel before it
    // wrote, so it is the write that told the second.
    assert_eq!(suite.directory.count("/slow-feed.xml"), 2);
    let mut statuses = [first_status, second_status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::OK, StatusCode::CREATED],
        "{first} {second}"
    );
    assert_eq!(first["id"], second["id"]);
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stored, 1);
}

/// Decision 7: a channel a manager pasted is recognised by its feed, learns
/// the id it has in the directory, and stays a manager's.
#[tokio::test]
async fn a_pasted_channel_is_recognised_and_learns_its_directory_id() {
    let suite = suite(|_| {}, Limits::default()).await;
    let (status, pasted) = subscribe(
        &suite.router,
        &suite.admin,
        &format!("{}/feed.xml?show=101", suite.feeds.base),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{pasted}");

    // Recognised in a listing by its feed, before it carries any id.
    let (_, list) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    assert_eq!(listed(&list, 101)["channel_id"], pasted["id"]);

    let (status, channel) = follow(&suite, &suite.listener, 101).await;
    assert_eq!(status, StatusCode::OK, "{channel}");
    assert_eq!(channel["id"], pasted["id"]);
    assert_eq!(suite.feeds.count("/feed.xml"), 1);
    let (added_by, directory_id): (String, Option<i64>) =
        sqlx::query_as("SELECT added_by, directory_id FROM podcast_channel")
            .fetch_one(suite.state.db.pool())
            .await
            .unwrap();
    assert_eq!(added_by, "manager");
    assert_eq!(directory_id, Some(101));

    // The managers' own route still refuses a feed already followed.
    let (status, _) = subscribe(
        &suite.router,
        &suite.admin,
        &format!("{}/feed.xml?show=101", suite.feeds.base),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

/// Decision 5: a directory that fails is said as such, and is not asked again
/// by the next request for the same thing.
#[tokio::test]
async fn a_failure_of_the_directory_is_a_502_kept_for_a_while() {
    let suite = suite(|_| {}, Limits::default()).await;
    suite
        .directory
        .searches_failing
        .store(true, Ordering::SeqCst);
    for token in [&suite.listener, &suite.admin] {
        let (status, body) = get(
            &suite,
            token,
            "/api/v2/podcasts/directory/search?term=night",
        )
        .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
        assert_eq!(body["code"], "podcast_directory_unreached");
    }
    assert_eq!(suite.directory.count("/search"), 1);
}

/// Decision 7: a show the directory does not know is a 404, and a feed on a
/// private network or one that cannot be read is refused as a pasted one is.
#[tokio::test]
async fn a_show_that_cannot_be_subscribed_is_refused_and_stores_nothing() {
    let suite = suite(|_| {}, Limits::default()).await;

    // Never listed and unknown to the directory: one lookup, then 404.
    let (status, _) = follow(&suite, &suite.listener, 999).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(suite.directory.count("/lookup"), 1);
    // Not an id the directory gives: refused unasked.
    for show in ["0", "9007199254740992", "abc", "-4", "99999999999999999999"] {
        let response = send_json(
            &suite.router,
            "POST",
            &format!("/api/v2/podcasts/directory/shows/{show}/subscription"),
            &suite.listener,
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{show}");
        assert_eq!(json_body(response).await["code"], "not_found", "{show}");
    }
    assert_eq!(suite.directory.count("/lookup"), 1);

    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    // The directory names a feed inside the operator's network.
    let (status, body) = follow(&suite, &suite.listener, 106).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "feed_rejected");
    assert_eq!(body["reason"], "address_refused", "{body}");
    let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(suite.state.db.pool())
        .await
        .unwrap();
    assert_eq!(stored, 0);
}

/// Decision 9: a listed show's picture comes through the server, once, from
/// the directory's image host and no other; an id that was not listed has
/// none; and remote artwork off turns them all off.
#[tokio::test]
async fn a_listed_shows_picture_is_fetched_once_and_no_other_address_is() {
    let suite = suite(|_| {}, Limits::default()).await;
    let artwork = |show: u64| format!("/api/v2/podcasts/directory/shows/{show}/artwork");

    // Not listed yet: the route has nothing to be aimed at.
    let (status, _) = get(&suite, &suite.listener, &artwork(101)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    for _ in 0..2 {
        let response = send_json(&suite.router, "GET", &artwork(101), &suite.listener, None).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, max-age=86400"
        );
        assert_eq!(body_bytes(response).await, jpeg(9));
    }
    // Asked at the size the core asks for, and once.
    assert_eq!(suite.directory.count("/image/thumb/101/300x300bb.jpg"), 1);

    // 103's picture is on another host: the listener that stands in for the
    // image host gets no request at all for it, whatever its path.
    let requests = |directory: &FakeDirectory| -> usize {
        directory.hits.iter().map(|entry| *entry.value()).sum()
    };
    let before = requests(&suite.directory);
    let (status, _) = get(&suite, &suite.listener, &artwork(103)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(&suite, &suite.listener, &artwork(424242)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(requests(&suite.directory), before);

    // Without a session, nothing.
    let response = send_json(&suite.router, "GET", &artwork(101), "not-a-token", None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn remote_artwork_off_leaves_every_show_without_a_picture() {
    let suite = suite(
        |config| config.remote_artwork.enabled = false,
        Limits::default(),
    )
    .await;
    let (_, list) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/search?term=night",
    )
    .await;
    assert_eq!(listed(&list, 101)["has_artwork"], false);
    let (status, _) = get(
        &suite,
        &suite.listener,
        "/api/v2/podcasts/directory/shows/101/artwork",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(suite.directory.count("/image/thumb/101/300x300bb.jpg"), 0);
}
