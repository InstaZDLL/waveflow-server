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
    let full = query
        .as_deref()
        .is_some_and(|query| query.contains("tag=full"));
    fake.record("/json/stations/search", query)?;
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
    fake.record("/json/stations/byuuid", query)?;
    Ok(Json(serde_json::json!([])))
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

/// An account and its API token. The directory asks for no role: any
/// account that may read may browse it, and any that may write may add.
async fn member(state: &waveflow_server::AppState, username: &str) -> String {
    admin_with_api_token(state, username).await.1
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
    let (fake, host) = fake_directory().await;
    let settings = RadioDirectorySettings {
        enabled: true,
        ..RadioDirectorySettings::off()
    };
    state
        .services
        .use_radio_directory(RadioDirectory::with_host(&settings, host).unwrap());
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
    assert_eq!(fake.asked().len(), 3);

    // A filter the directory would not understand is refused here.
    for refused in [
        "/api/v2/radio/directory/stations?order=newest",
        "/api/v2/radio/directory/stations?country=FRA",
        "/api/v2/radio/directory/stations?offset=1001",
    ] {
        let (status, _) = call(&router, "GET", refused, &token).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    }
    assert_eq!(fake.asked().len(), 3);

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
    // One listed whose stream no station could be saved with is a 404 too,
    // without asking again.
    let asked = fake.asked().len();
    let (status, _) = call(
        &router,
        "POST",
        &format!("/api/v2/radio/directory/stations/{UNLISTED}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(fake.asked().len(), asked);
    let (_, listed) = call(&router, "GET", "/api/v2/radio-stations", &token).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // A directory that fails is 503, and nothing it failed is kept.
    *fake.failing.lock().unwrap() = true;
    let (status, _) = call(
        &router,
        "GET",
        "/api/v2/radio/directory/stations?order=popular",
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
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
