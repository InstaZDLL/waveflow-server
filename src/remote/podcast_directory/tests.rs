use super::*;

fn show(id: u64, feed: Option<&str>, picture: Option<&str>) -> DirectoryShow {
    DirectoryShow {
        id,
        title: format!("Show {id}"),
        author: None,
        genre_id: None,
        artwork_url: picture.map(str::to_owned),
        feed_url: feed.map(str::to_owned),
        episode_count: None,
        explicit: false,
    }
}

fn picture(bytes: usize) -> Option<Arc<Picture>> {
    Some(Arc::new(Picture {
        bytes: vec![0; bytes],
        format: "jpg",
    }))
}

#[tokio::test]
async fn a_slot_past_the_budget_waits_for_the_window_and_gives_up_past_its_wait() {
    let slots = Slots::new(2, Duration::from_millis(200));
    assert!(slots.take(Duration::ZERO).await);
    assert!(slots.take(Duration::ZERO).await);
    // The third has no slot, and a wait shorter than the window gets none.
    assert!(!slots.take(Duration::from_millis(20)).await);
    // A refusal took nothing: one long enough gets the first that frees.
    let before = Instant::now();
    assert!(slots.take(Duration::from_secs(2)).await);
    assert!(before.elapsed() >= Duration::from_millis(100));
}

#[test]
fn a_show_listed_again_without_a_feed_keeps_the_feed_it_had() {
    let mut remembered = Remembered::default();
    remembered.put(&show(7, Some("https://feeds.example/7"), None), 10);
    // A chart lists it next, and a chart names no feed.
    remembered.put(
        &show(7, None, Some("https://is1-ssl.mzstatic.com/7.jpg")),
        10,
    );
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/7")
    );
    assert_eq!(
        remembered.picture(7).as_deref(),
        Some("https://is1-ssl.mzstatic.com/7.jpg")
    );
}

#[test]
fn the_least_recently_listed_show_leaves_first() {
    let mut remembered = Remembered::default();
    remembered.put(&show(1, Some("https://feeds.example/1"), None), 2);
    remembered.put(&show(2, Some("https://feeds.example/2"), None), 2);
    // 1 is listed again, so 2 is now the oldest.
    remembered.put(&show(1, None, None), 2);
    remembered.put(&show(3, Some("https://feeds.example/3"), None), 2);
    assert!(remembered.feed(1).is_some());
    assert!(remembered.feed(2).is_none());
    assert!(remembered.feed(3).is_some());
}

#[test]
fn pictures_leave_by_weight_and_the_one_just_shown_stays() {
    let mut pictures = Pictures::default();
    pictures.put(1, picture(40), 100);
    pictures.put(2, picture(40), 100);
    // 1 is shown again; 3 does not fit beside both.
    assert!(pictures.get(1, Duration::from_secs(60)).is_some());
    pictures.put(3, picture(40), 100);
    assert!(pictures.get(1, Duration::from_secs(60)).is_some());
    assert!(pictures.get(2, Duration::from_secs(60)).is_none());
    assert!(pictures.get(3, Duration::from_secs(60)).is_some());
    assert_eq!(pictures.bytes, 80);
}

#[test]
fn an_absent_picture_is_remembered_absent_only_for_a_while() {
    let mut pictures = Pictures::default();
    pictures.put(1, None, 100);
    assert!(matches!(
        pictures.get(1, Duration::from_secs(60)),
        Some(None)
    ));
    // Its while is over: nothing is held, so it is fetched again.
    assert!(pictures.get(1, Duration::ZERO).is_none());
}

#[test]
fn only_the_directorys_image_host_over_https_is_one() {
    assert!(on_image_host(
        "https://is1-ssl.mzstatic.com/image/thumb/a/300x300bb.jpg"
    ));
    assert!(on_image_host("https://IS5-SSL.MZSTATIC.COM/a.jpg"));
    // The suffix, not a name that ends like it.
    assert!(!on_image_host("https://evilmzstatic.com/a.jpg"));
    assert!(!on_image_host("https://mzstatic.com.example.org/a.jpg"));
    assert!(!on_image_host("http://is1-ssl.mzstatic.com/a.jpg"));
    assert!(!on_image_host("https://images.example.org/a.jpg"));
}

#[test]
fn a_test_listener_takes_the_host_and_keeps_the_path_and_the_query() {
    let host = url::Url::parse("http://127.0.0.1:4000").unwrap();
    let asked = search_url("history of rome", "fr");
    let moved = moved_to(&host, &asked).unwrap();
    assert_eq!(moved.host_str(), Some("127.0.0.1"));
    assert_eq!(moved.port(), Some(4000));
    assert_eq!(moved.path(), "/search");
    assert_eq!(moved.query(), asked.query());
}
