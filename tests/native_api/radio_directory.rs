//! The radio-browser.info directory on the native API, against a fake of it:
//! what is asked, what is listed, what is cached, and what an added station
//! becomes.

use std::sync::{Arc, Mutex};

use axum::{
    extract::{RawQuery, State},
    routing::get,
    Json, Router,
};
use waveflow_server::config::RadioDirectorySettings;
use waveflow_server::remote::radio_browser::RadioDirectory;

use super::*;

const LISTED: &str = "96062a7b-0601-11e8-ae97-52543be04c81";
const UNLISTED: &str = "960c9e2f-0601-11e8-ae97-52543be04c81";
const NEVER_LISTED: &str = "9617a958-0601-11e8-ae97-52543be04c81";
const FIP_STREAM: &str = "https://icecast.radiofrance.fr/fip-hifi.aac";
/// Where the directory moves `LISTED` under some filters, and for good.
const MOVED_STREAM: &str = "https://moved.example.org/fip";

/// The fake directory: what it was asked, and whether it answers at all.
#[derive(Clone, Default)]
struct Fake {
    asked: Arc<Mutex<Vec<String>>>,
    failing: Arc<Mutex<bool>>,
}

impl Fake {
    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn record(&self, path: &str, query: Option<String>) -> Result<(), StatusCode> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("{path}?{}", query.unwrap_or_default()));
        if *self.failing.lock().unwrap() {
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        } else {
            Ok(())
        }
    }
}

fn station(id: &str, name: &str, url: &str) -> serde_json::Value {
    serde_json::json!({
        "stationuuid": id,
        "name": name,
        "url": url,
        "url_resolved": "",
        "homepage": "https://radio.example.org/",
        "favicon": "",
        "countrycode": "FR",
        "tags": "jazz,eclectic",
        "codec": "MP3",
        "bitrate": 128,
        "hls": 0,
        "votes": 12
    })
}

async fn search(
    State(fake): State<Fake>,
    RawQuery(query): RawQuery,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let filter = |tag: &str| {
        query
            .as_deref()
            .is_some_and(|query| query.split('&').any(|pair| pair == format!("tag={tag}")))
    };
    let (full, long, bad, moved) = (
        filter("full"),
        filter("long"),
        filter("bad"),
        filter("moved"),
    );
    fake.record("/json/stations/search", query)?;
    if long {
        // Seventy stations where fifty were asked for.
        let rows: Vec<serde_json::Value> = (1..=70)
            .map(|n| {
                station(
                    &format!("{n:08x}-0000-4000-8000-000000000001"),
                    &format!("Long {n}"),
                    "https://radio.example.org/s",
                )
            })
            .collect();
        return Ok(Json(serde_json::Value::Array(rows)));
    }
    if bad || moved {
        // The station listed under every other filter, with an address no
        // station could be saved with, or with another one.
        let stream = if bad {
            "mms://radio.example.org/s"
        } else {
            MOVED_STREAM
        };
        return Ok(Json(serde_json::json!([station(LISTED, "FIP", stream)])));
    }
    if full {
        // A full page of fifty, one of which is not a station at all.
        let mut rows: Vec<serde_json::Value> = (1..50)
            .map(|n| {
                station(
                    &format!("{n:08x}-0000-4000-8000-000000000000"),
                    &format!("Station {n}"),
                    "https://radio.example.org/s",
                )
            })
            .collect();
        rows.push(serde_json::json!({ "stationuuid": 42 }));
        return Ok(Json(serde_json::Value::Array(rows)));
    }
    Ok(Json(serde_json::json!([
        station(LISTED, "FIP", "https://icecast.radiofrance.fr/fip-hifi.aac"),
        // Left out: an address no station could be saved with.
        station(UNLISTED, "Nowhere", "mms://radio.example.org/s"),
        // Left out as well: not a station at all.
        { "stationuuid": 42 },
    ])))
}

async fn by_uuid(
    State(fake): State<Fake>,
    RawQuery(query): RawQuery,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let listed = query.as_deref().is_some_and(|query| query.contains(LISTED));
    fake.record("/json/stations/byuuid", query)?;
    // The directory itself now gives `LISTED` its moved address.
    Ok(Json(if listed {
        serde_json::json!([station(LISTED, "FIP", MOVED_STREAM)])
    } else {
        serde_json::json!([])
    }))
}

async fn tags(
    State(fake): State<Fake>,
    RawQuery(query): RawQuery,
) -> Result<Json<serde_json::Value>, StatusCode> {
    fake.record("/json/tags", query)?;
    Ok(Json(serde_json::json!([
        { "name": "pop", "stationcount": 900 },
        { "name": "jazz", "stationcount": 400 },
        { "name": "", "stationcount": 10 },
        { "name": "dead", "stationcount": 0 },
    ])))
}

async fn countries(
    State(fake): State<Fake>,
    RawQuery(query): RawQuery,
) -> Result<Json<serde_json::Value>, StatusCode> {
    fake.record("/json/countries", query)?;
    Ok(Json(serde_json::json!([
        { "name": "France", "iso_3166_1": "FR", "stationcount": 300 },
        { "name": "Nowhere", "iso_3166_1": "XXX", "stationcount": 3 },
    ])))
}

async fn fake_directory() -> (Fake, String) {
    let fake = Fake::default();
    let router = Router::new()
        .route("/json/stations/search", get(search))
        .route("/json/stations/byuuid", get(by_uuid))
        .route("/json/tags", get(tags))
        .route("/json/countries", get(countries))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (fake, format!("http://{address}"))
}

/// An ordinary account and its API token, unrestricted. The directory asks
/// for no role: any account that may read may browse it, and any that may
/// write may add.
async fn member(state: &waveflow_server::AppState, username: &str) -> String {
    member_token(state, username, &[]).await
}

/// A token for the ordinary account `username`, made the first time it is
/// asked for, carrying `scopes`.
async fn member_token(
    state: &waveflow_server::AppState,
    username: &str,
    scopes: &[&str],
) -> String {
    let operator = format!("operator-{}", uuid::Uuid::new_v4().simple());
    let (admin, _) = admin_with_api_token(state, &operator).await;
    let now = now_ms();
    sqlx::query(
        "INSERT OR IGNORE INTO account \
         (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-never-authenticates', 'user', 0, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(username)
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await
    .unwrap();
    let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
    state
        .services
        .create_api_token(
            admin,
            waveflow_server::services::MintingCredential::OPERATOR,
            username,
            "test fixture",
            &scopes,
        )
        .await
        .unwrap()
        .1
}

/// The directory behind the fake, switched on.
async fn with_directory(state: &waveflow_server::AppState) -> Fake {
    let (fake, host) = fake_directory().await;
    let settings = RadioDirectorySettings {
        enabled: true,
        ..RadioDirectorySettings::off()
    };
    state
        .services
        .use_radio_directory(RadioDirectory::with_host(&settings, host).unwrap());
    fake
}

async fn call(
    router: &axum::Router,
    method: &str,
    uri: &str,
    token: &str,
) -> (StatusCode, serde_json::Value) {
    let response = send_json(router, method, uri, token, None).await;
    let status = response.status();
    (status, json_body(response).await)
}

#[tokio::test]
async fn off_the_directory_says_so_and_asks_nothing() {
    let (_temp, config, state) = test_app().await;
    let router = waveflow_server::app(&config, state.clone());
    let token = member(&state, "directory-off").await;

    let (status, body) = call(&router, "GET", "/api/v2/radio/directory", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({ "enabled": false }));
    for uri in [
        "/api/v2/radio/directory/stations",
        "/api/v2/radio/directory/tags",
        "/api/v2/radio/directory/countries",
    ] {
        let (status, _) = call(&router, "GET", uri, &token).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}");
    }
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{LISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    // And nobody may ask without signing in.
    let response = router
        .clone()
        .oneshot(
            Request::get("/api/v2/radio/directory")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_directory_is_browsed_once_and_a_result_becomes_a_station() {
    let (_temp, config, state) = test_app().await;
    let fake = with_directory(&state).await;
    let router = waveflow_server::app(&config, state.clone());
    let token = member(&state, "directory-member").await;

    let (status, body) = call(&router, "GET", "/api/v2/radio/directory", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["enabled"], true);

    // Every filter reaches the directory, normalised; a station that could not
    // be saved is not listed.
    let page_uri =
        "/api/v2/radio/directory/stations?order=trending&tag=jazz&country=fr&q=fip%20club&offset=50";
    let (status, page) = call(&router, "GET", page_uri, &token).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(
        fake.asked(),
        [
            "/json/stations/search?limit=50&offset=50&hidebroken=true&order=clicktrend\
          &reverse=true&tag=jazz&tagExact=true&countrycode=FR&countrycodeExact=true&name=fip+club"
        ]
    );
    assert_eq!(page["has_more"], false);
    let stations = page["stations"].as_array().unwrap();
    assert_eq!(stations.len(), 1, "{page}");
    assert_eq!(stations[0]["id"], LISTED);
    assert_eq!(stations[0]["name"], "FIP");
    assert_eq!(
        stations[0]["stream_url"],
        "https://icecast.radiofrance.fr/fip-hifi.aac"
    );
    assert_eq!(stations[0]["country_code"], "FR");
    assert_eq!(stations[0]["tags"], serde_json::json!(["jazz", "eclectic"]));
    assert_eq!(stations[0]["hls"], false);

    // The same page again asks nothing.
    let (status, again) = call(&router, "GET", page_uri, &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again, page);
    assert_eq!(fake.asked().len(), 1);

    // A full page says another may follow, even with a row in it that is not
    // a station: the rows are counted as the directory sent them.
    let (status, full) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?tag=full",
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{full}");
    assert_eq!(full["stations"].as_array().unwrap().len(), 49);
    assert_eq!(full["has_more"], true);
    // And the last page the directory may be asked for says none does.
    let (_, last) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?tag=full&offset=1000",
        &token,
    )
    .await;
    assert_eq!(last["has_more"], false);
    // More rows than a page holds are not a longer page.
    let (_, long) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?tag=long",
        &token,
    )
    .await;
    assert_eq!(long["stations"].as_array().unwrap().len(), 50);
    assert_eq!(long["stations"][49]["name"], "Long 50");
    assert_eq!(long["has_more"], true);
    assert_eq!(fake.asked().len(), 4);

    // A filter the directory would not understand is refused here.
    for refused in [
        "/api/v2/radio/directory/stations?order=newest",
        "/api/v2/radio/directory/stations?country=FRA",
        "/api/v2/radio/directory/stations?offset=1001",
    ] {
        let (status, _) = call(&router, "GET", refused, &token).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    }
    assert_eq!(fake.asked().len(), 4);

    let (status, tags) = call(&router, "GET", "/api/v2/radio/directory/tags", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        tags,
        serde_json::json!([
            { "name": "pop", "station_count": 900 },
            { "name": "jazz", "station_count": 400 },
        ])
    );
    let (status, countries) =
        call(&router, "GET", "/api/v2/radio/directory/countries", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        countries,
        serde_json::json!([{ "code": "FR", "name": "France", "station_count": 300 }])
    );

    // Adding a station just listed asks nothing more, and makes the same
    // station a typed one is.
    let asked = fake.asked().len();
    let (status, added) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{LISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(fake.asked().len(), asked);
    assert_eq!(added["name"], "FIP");
    assert_eq!(
        added["stream_url"],
        "https://icecast.radiofrance.fr/fip-hifi.aac"
    );
    assert_eq!(added["homepage_url"], "https://radio.example.org/");
    let (status, listed) = call(&router, "GET", "/api/v2/radio-stations", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["id"], added["id"]);

    // A station never listed is looked up, and one the directory does not
    // have is a 404 that stores nothing.
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{NEVER_LISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        fake.asked().last().unwrap(),
        &format!("/json/stations/byuuid?uuids={NEVER_LISTED}")
    );
    // One listed whose stream no station could be saved with is looked up
    // as well, since the page holds no version that could be added; the
    // directory has none either, and that is a 404 too.
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{UNLISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        fake.asked().last().unwrap(),
        &format!("/json/stations/byuuid?uuids={UNLISTED}")
    );
    let (_, listed) = call(&router, "GET", "/api/v2/radio-stations", &token).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // A directory that fails is 503, said as the directory's, and nothing it
    // failed is kept.
    *fake.failing.lock().unwrap() = true;
    let (status, refusal) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?order=popular",
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refusal["code"], "radio_directory_unavailable");
    *fake.failing.lock().unwrap() = false;
    let (status, _) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?order=popular",
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn an_add_saves_the_address_its_reader_was_shown_and_no_other() {
    let (_temp, config, state) = test_app().await;
    let fake = with_directory(&state).await;
    let router = waveflow_server::app(&config, state.clone());
    let token = member(&state, "directory-reader").await;
    let add = |stream: Option<&str>| {
        let router = router.clone();
        let token = token.clone();
        let body = stream.map(|stream| serde_json::json!({ "stream_url": stream }));
        async move {
            let response = send_json(
                &router,
                "POST",
                &format!("/api/v2/radio/directory/stations/{LISTED}"),
                &token,
                body,
            )
            .await;
            let status = response.status();
            (status, json_body(response).await)
        }
    };

    // Shown with its address, then under another filter with one no station
    // could be saved with: the second takes nothing from the first.
    let (status, _) = call(&router, "GET", "/api/v2/radio/directory/stations", &token).await;
    assert_eq!(status, StatusCode::OK);
    let (_, bad) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?tag=bad",
        &token,
    )
    .await;
    assert_eq!(bad["stations"], serde_json::json!([]));
    let asked = fake.asked().len();
    let (status, added) = add(None).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["stream_url"], FIP_STREAM);

    // Shown since with another address: each reader adds what they saw,
    // from what this server holds, and the directory is asked nothing.
    let (_, moved) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?tag=moved",
        &token,
    )
    .await;
    assert_eq!(moved["stations"][0]["stream_url"], MOVED_STREAM);
    let asked = asked + 1;
    let (status, added) = add(Some(FIP_STREAM)).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["stream_url"], FIP_STREAM);
    let (status, added) = add(Some(MOVED_STREAM)).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    assert_eq!(added["stream_url"], MOVED_STREAM);
    assert_eq!(fake.asked().len(), asked);

    // An address this server never showed is checked with the directory,
    // and refused when the directory gives another: nothing is added.
    let (status, refusal) = add(Some("https://elsewhere.example.org/fip")).await;
    assert_eq!(status, StatusCode::PRECONDITION_FAILED, "{refusal}");
    assert_eq!(refusal["code"], "radio_directory_station_changed");
    assert_eq!(
        fake.asked().last().unwrap(),
        &format!("/json/stations/byuuid?uuids={LISTED}")
    );
    let (_, kept) = call(&router, "GET", "/api/v2/radio-stations", &token).await;
    assert_eq!(kept.as_array().unwrap().len(), 3);

    // And with the directory down, a station a kept page shows is still
    // added from it.
    *fake.failing.lock().unwrap() = true;
    let (status, added) = add(Some(FIP_STREAM)).await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
}

#[tokio::test]
async fn a_member_browses_and_adds_and_a_read_only_token_only_browses() {
    let (_temp, config, state) = test_app().await;
    let fake = with_directory(&state).await;
    let router = waveflow_server::app(&config, state.clone());
    let reader = member_token(&state, "directory-listener", &["catalog:read"]).await;

    let (status, page) = call(&router, "GET", "/api/v2/radio/directory/stations", &reader).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let asked = fake.asked().len();
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{NEVER_LISTED}"),
        &reader,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(fake.asked().len(), asked);
    let (_, kept) = call(&router, "GET", "/api/v2/radio-stations", &reader).await;
    assert_eq!(kept, serde_json::json!([]));

    // The same ordinary account, on a token that may write, adds.
    let writer = member_token(&state, "directory-listener", &[]).await;
    let (status, added) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{LISTED}"),
        &writer,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
}

#[tokio::test]
async fn an_account_asks_the_directory_so_many_times_an_hour() {
    use waveflow_server::services::DIRECTORY_ASKS_PER_HOUR;

    let (_temp, config, state) = test_app().await;
    let fake = with_directory(&state).await;
    let router = waveflow_server::app(&config, state.clone());
    let token = member(&state, "directory-script").await;
    let search = |n: u32| format!("/api/v2/radio/directory/stations?q=s{n}");

    for n in 0..DIRECTORY_ASKS_PER_HOUR {
        let (status, _) = call(&router, "GET", &search(n), &token).await;
        assert_eq!(status, StatusCode::OK, "search {n}");
    }
    assert_eq!(fake.asked().len(), DIRECTORY_ASKS_PER_HOUR as usize);

    // One more question is refused unasked, a search or an add alike.
    let (status, refusal) = call(&router, "GET", &search(DIRECTORY_ASKS_PER_HOUR), &token).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refusal["code"], "radio_directory_budget_spent");
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{NEVER_LISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    for lists in [
        "/api/v2/radio/directory/tags",
        "/api/v2/radio/directory/countries",
    ] {
        let (status, _) = call(&router, "GET", lists, &token).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{lists}");
    }
    assert_eq!(fake.asked().len(), DIRECTORY_ASKS_PER_HOUR as usize);

    // What this server holds costs nothing: a page shown, and an add from it.
    let (status, _) = call(&router, "GET", &search(0), &token).await;
    assert_eq!(status, StatusCode::OK);
    let (status, added) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{LISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");

    // And another account's hour is its own; the lists it had read are
    // then held, and cost the first account nothing.
    let other = member(&state, "directory-neighbour").await;
    for asked in [
        search(DIRECTORY_ASKS_PER_HOUR),
        "/api/v2/radio/directory/tags".to_owned(),
        "/api/v2/radio/directory/countries".to_owned(),
    ] {
        let (status, _) = call(&router, "GET", &asked, &other).await;
        assert_eq!(status, StatusCode::OK, "{asked}");
    }
    assert_eq!(fake.asked().len(), DIRECTORY_ASKS_PER_HOUR as usize + 3);
    for lists in [
        "/api/v2/radio/directory/tags",
        "/api/v2/radio/directory/countries",
    ] {
        let (status, _) = call(&router, "GET", lists, &token).await;
        assert_eq!(status, StatusCode::OK, "{lists}");
    }
    assert_eq!(fake.asked().len(), DIRECTORY_ASKS_PER_HOUR as usize + 3);
}
