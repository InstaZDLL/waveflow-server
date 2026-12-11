use super::*;

fn query(order: Order) -> StationQuery {
    StationQuery {
        order,
        tag: None,
        country: None,
        name: None,
        offset: 0,
    }
}

#[test]
fn a_page_of_stations_asks_for_working_streams_most_played_first() {
    assert_eq!(
        query(Order::Popular).path(),
        "/json/stations/search?limit=50&offset=0&hidebroken=true&order=clickcount&reverse=true"
    );
    assert_eq!(
        query(Order::Trending).path(),
        "/json/stations/search?limit=50&offset=0&hidebroken=true&order=clicktrend&reverse=true"
    );
}

#[test]
fn every_filter_is_encoded_and_matched_exactly() {
    let path = StationQuery {
        order: Order::Popular,
        tag: Some("hip hop".to_owned()),
        country: Some("FR".to_owned()),
        name: Some("fip & co/?".to_owned()),
        offset: 100,
    }
    .path();
    assert_eq!(
        path,
        "/json/stations/search?limit=50&offset=100&hidebroken=true&order=clickcount&reverse=true\
         &tag=hip+hop&tagExact=true&countrycode=FR&countrycodeExact=true&name=fip+%26+co%2F%3F"
    );
}

#[test]
fn only_a_mirror_of_the_directory_is_taken_from_its_list() {
    let body = br#"[
        {"ip": "1.2.3.4", "name": "de1.api.radio-browser.info"},
        {"ip": "::1", "name": "DE1.api.radio-browser.info"},
        {"ip": "5.6.7.8", "name": "nl2.api.radio-browser.info"},
        {"ip": "9.9.9.9", "name": "all.api.radio-browser.info"},
        {"ip": "6.6.6.6", "name": "evil.example.org"},
        {"ip": "6.6.6.7", "name": "x.evil.example.org/.api.radio-browser.info"},
        {"ip": "6.6.6.8", "name": "a.b.api.radio-browser.info"},
        {"ip": "6.6.6.9", "name": ".api.radio-browser.info"},
        {"ip": "6.6.6.6", "name": 42},
        {"ip": "6.6.6.6"}
    ]"#;
    assert_eq!(
        mirror_names(body),
        ["de1.api.radio-browser.info", "nl2.api.radio-browser.info"]
    );
    assert!(mirror_names(b"not json").is_empty());
    assert!(mirror_names(br#"{"name": "de1.api.radio-browser.info"}"#).is_empty());
}

#[test]
fn a_cached_answer_lasts_its_time_and_the_cache_stays_bounded() {
    let cache: Cache<u32> = Cache::new(Duration::from_secs(60));
    cache.put("a".to_owned(), Arc::new(1));
    assert_eq!(cache.get("a").as_deref(), Some(&1));
    assert_eq!(cache.get("b"), None);

    for index in 0..(CACHE_ENTRIES as u32 + 10) {
        cache.put(format!("key {index}"), Arc::new(index));
    }
    let held = cache
        .entries
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    assert_eq!(held, CACHE_ENTRIES);
    // The newest is kept; the oldest went first.
    let newest = format!("key {}", CACHE_ENTRIES as u32 + 9);
    assert!(cache.get(&newest).is_some());
    assert_eq!(cache.get("a"), None);

    let expired: Cache<u32> = Cache::new(Duration::ZERO);
    expired.put("a".to_owned(), Arc::new(1));
    assert_eq!(expired.get("a"), None);
}

#[tokio::test]
async fn off_it_asks_nothing() {
    let directory = RadioDirectory::new(&RadioDirectorySettings::off()).unwrap();
    assert!(!directory.is_enabled());
    assert_eq!(
        directory
            .stations(&query(Order::Popular))
            .await
            .unwrap_err(),
        DirectoryError::Off
    );
    assert_eq!(directory.tags().await.unwrap_err(), DirectoryError::Off);
    assert_eq!(
        directory.countries().await.unwrap_err(),
        DirectoryError::Off
    );
    assert_eq!(
        directory.look_up(uuid::Uuid::nil()).await.unwrap_err(),
        DirectoryError::Off
    );
    assert_eq!(
        directory.kept_stations(uuid::Uuid::nil()).unwrap_err(),
        DirectoryError::Off
    );
}

/// A host that takes `wait` to send its headers and as long again to send its
/// body, an empty list of tags.
async fn slow_host(wait: Duration) -> String {
    let router = axum::Router::new().route(
        "/json/tags",
        axum::routing::get(move || async move {
            tokio::time::sleep(wait).await;
            let body = async_stream::stream! {
                tokio::time::sleep(wait).await;
                yield Ok::<_, std::convert::Infallible>(bytes::Bytes::from_static(b"[]"));
            };
            axum::response::Response::new(axum::body::Body::from_stream(body))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{address}")
}

fn settings(request_timeout: Duration) -> RadioDirectorySettings {
    RadioDirectorySettings {
        enabled: true,
        request_timeout,
        ..RadioDirectorySettings::off()
    }
}

#[tokio::test]
async fn one_clock_runs_over_the_headers_and_the_body() {
    // Each half fits in the time a request has; both together do not, and the
    // answer is the request's, not each half's.
    let host = slow_host(Duration::from_millis(600)).await;
    let slow = RadioDirectory::with_host(&settings(Duration::from_secs(1)), host.clone()).unwrap();
    assert_eq!(slow.tags().await.unwrap_err(), DirectoryError::Unreached);
    // Given the time for both, the same host answers.
    let patient = RadioDirectory::with_host(&settings(Duration::from_secs(3)), host).unwrap();
    assert_eq!(patient.tags().await.unwrap().len(), 0);
}

#[test]
fn only_the_first_rows_of_an_answer_are_built_and_every_row_is_counted() {
    let (rows, sent) = first_rows(br#"[{"a":1},{},2,"x",[]]"#, 2).unwrap();
    assert_eq!(rows, [serde_json::json!({"a": 1}), serde_json::json!({})]);
    assert_eq!(sent, 5);
    let (rows, sent) = first_rows(b"[1]", 50).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(sent, 1);
    // Not an array, or not all of one: the host is asked no further.
    assert!(first_rows(b"<html>", 50).is_err());
    assert!(first_rows(br#"{"stations":[]}"#, 50).is_err());
    assert!(first_rows(b"[1,2", 50).is_err());
    assert!(first_rows(b"[1] trailing", 50).is_err());
}

#[test]
fn an_id_is_read_whatever_its_case_or_the_space_around_it() {
    let id = uuid::Uuid::parse_str("96062a7b-0601-11e8-ae97-52543be04c81").unwrap();
    for spelled in [
        "96062a7b-0601-11e8-ae97-52543be04c81",
        "96062A7B-0601-11E8-AE97-52543BE04C81",
        " 96062a7b-0601-11e8-ae97-52543be04c81 ",
    ] {
        let station = Station {
            id: spelled.to_owned(),
            ..Station::default()
        };
        assert_eq!(station_id(&station), Some(id), "{spelled:?}");
    }
    assert_eq!(station_id(&Station::default()), None);
}

#[test]
fn a_request_timeout_the_clock_cannot_add_is_refused() {
    let too_long = RadioDirectorySettings {
        enabled: true,
        request_timeout: RadioDirectorySettings::MAX_REQUEST_TIMEOUT + Duration::from_secs(1),
        ..RadioDirectorySettings::off()
    };
    assert!(too_long.validate().is_err());
    assert!(RadioDirectory::new(&too_long).is_err());
    let zero = RadioDirectorySettings {
        request_timeout: Duration::ZERO,
        ..too_long
    };
    assert!(RadioDirectory::new(&zero).is_err());
    let longest = RadioDirectorySettings {
        request_timeout: RadioDirectorySettings::MAX_REQUEST_TIMEOUT,
        ..too_long
    };
    assert!(RadioDirectory::new(&longest).unwrap().is_enabled());
}
