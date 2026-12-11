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
        directory.station(uuid::Uuid::nil()).await.unwrap_err(),
        DirectoryError::Off
    );
}
