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

fn named(remembered: &Remembered, id: u64) -> Option<String> {
    remembered.picture(id).map(|named| named.address)
}

/// The moment every address [`keep`] fetches from was said at.
static SAID: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn said(address: &str, at: Instant) -> Named {
    Named {
        address: address.to_owned(),
        sure: true,
        at,
    }
}

/// [`Pictures::put`], from an address said at the one moment.
fn keep(
    pictures: &mut Pictures,
    id: u64,
    source: &str,
    named: Option<&str>,
    picture: Option<Arc<Picture>>,
    bounds: PictureBounds,
) -> Option<Arc<Picture>> {
    pictures.put(id, &said(source, *SAID), named, picture, bounds)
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

const SOURCE: &str = "https://is1-ssl.mzstatic.com/image/thumb/a/300x300bb.jpg";

fn bounds(bytes: usize, entries: usize) -> PictureBounds {
    PictureBounds {
        absence: Duration::from_secs(60),
        bytes,
        entries,
    }
}

#[test]
fn a_show_listed_again_without_a_feed_keeps_the_feed_it_had() {
    let mut remembered = Remembered::default();
    let now = Instant::now();
    remembered.put(
        &show(7, Some("https://feeds.example/7"), None),
        now,
        now,
        10,
    );
    // A chart lists it next, and a chart names no feed.
    remembered.put(
        &show(7, None, Some("https://is1-ssl.mzstatic.com/7.jpg")),
        now,
        now,
        10,
    );
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/7")
    );
    assert_eq!(
        named(&remembered, 7).as_deref(),
        Some("https://is1-ssl.mzstatic.com/7.jpg")
    );
}

#[test]
fn an_older_answer_read_again_does_not_take_a_shows_feed_back() {
    let mut remembered = Remembered::default();
    let earlier = Instant::now();
    let later = earlier + Duration::from_secs(60);
    let old = show(
        7,
        Some("https://feeds.example/old"),
        Some("https://is1-ssl.mzstatic.com/old.jpg"),
    );
    let new = show(
        7,
        Some("https://feeds.example/new"),
        Some("https://is1-ssl.mzstatic.com/new.jpg"),
    );
    remembered.put(&old, earlier, earlier, 10);
    remembered.put(&new, later, later, 10);
    // The chart that said the old feed is still kept, and is read again.
    remembered.put(&old, earlier, earlier, 10);
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/new")
    );
    assert_eq!(
        named(&remembered, 7).as_deref(),
        Some("https://is1-ssl.mzstatic.com/new.jpg")
    );
    // A chart's lookup, later still, gives its feed; its picture is the
    // one the chart named before either, and takes nothing back.
    let latest = later + Duration::from_secs(60);
    remembered.put(&old, latest, earlier, 10);
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/old")
    );
    assert_eq!(
        named(&remembered, 7).as_deref(),
        Some("https://is1-ssl.mzstatic.com/new.jpg")
    );
    remembered.put(&new, latest, latest, 10);
    // An answer as late as the one held does replace it.
    remembered.put(&old, latest, latest, 10);
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/old")
    );
}

#[test]
fn a_picture_a_charts_lookup_gave_is_dated_from_the_lookup() {
    let chart = Instant::now();
    let lookup = chart + Duration::from_secs(120);
    let found = show(
        7,
        Some("https://feeds.example/7"),
        Some("https://is1-ssl.mzstatic.com/lookup.jpg"),
    );
    // The chart named no picture: the lookup's is said when the lookup is.
    let listed = detailed(show(7, None, None), chart, Some(&found), lookup);
    assert!(listed.detailed);
    assert_eq!(listed.drawn, lookup);
    assert_eq!(listed.show.artwork_url, found.artwork_url);
    assert_eq!(listed.show.feed_url, found.feed_url);
    // The chart named one: it stays, and stays dated from the chart.
    let named = show(7, None, Some("https://is1-ssl.mzstatic.com/chart.jpg"));
    let listed = detailed(named.clone(), chart, Some(&found), lookup);
    assert_eq!(listed.drawn, chart);
    assert_eq!(listed.show.artwork_url, named.artwork_url);
    // No lookup: nothing is added, and nothing is dated again.
    let listed = detailed(named, chart, None, lookup);
    assert!(!listed.detailed);
    assert_eq!(listed.drawn, chart);
    assert!(listed.show.feed_url.is_none());
}

#[test]
fn an_answer_older_than_a_feed_that_left_gives_a_show_no_feed() {
    let mut remembered = Remembered::default();
    let chart = Instant::now();
    let search = chart + Duration::from_secs(60);
    let old = show(7, Some("https://feeds.example/old"), None);
    remembered.put(&old, chart, chart, 2);
    remembered.put(
        &show(7, Some("https://feeds.example/new"), None),
        search,
        search,
        2,
    );
    // Two more shows are listed, and 7 leaves with the date of its feed.
    remembered.put(&show(8, None, None), search, search, 2);
    remembered.put(&show(9, None, None), search, search, 2);
    // The chart is read again: it may be older than the feed 7 had.
    remembered.put(&old, chart, chart, 2);
    assert!(remembered.feed(7).is_none());
    // And again, now that 7 is remembered without one.
    remembered.put(&old, chart, chart, 2);
    assert!(remembered.feed(7).is_none());
    // An answer no older than what left is believed.
    remembered.put(&old, search, search, 2);
    assert_eq!(
        remembered.feed(7).as_deref(),
        Some("https://feeds.example/old")
    );
}

#[test]
fn a_picture_named_before_one_that_left_drops_nothing_and_is_still_fetched() {
    let mut remembered = Remembered::default();
    let mut pictures = Pictures::default();
    let chart = Instant::now();
    let search = chart + Duration::from_secs(60);
    let old = show(7, None, Some("https://is1-ssl.mzstatic.com/old.jpg"));
    let new = "https://is1-ssl.mzstatic.com/new.jpg";
    remembered.put(&old, chart, chart, 1);
    remembered.put(&show(7, None, Some(new)), search, search, 1);
    let sure = remembered.picture(7);
    assert_eq!(judged(sure.as_ref()), Some(new));
    keep(
        &mut pictures,
        7,
        new,
        judged(sure.as_ref()),
        picture(40),
        bounds(100, 10),
    );
    // Another show is listed, and 7 leaves with the date of its picture.
    remembered.put(&show(8, None, None), search, search, 1);
    // The chart is read again: it may be older than the picture 7 had. It
    // still names one, to fetch when none is held, and drops none that is.
    remembered.put(&old, chart, chart, 1);
    let unsure = remembered.picture(7);
    assert_eq!(
        unsure.as_ref().map(|named| named.address.as_str()),
        Some("https://is1-ssl.mzstatic.com/old.jpg")
    );
    assert_eq!(judged(unsure.as_ref()), None);
    let absence = Duration::from_secs(60);
    let held = pictures.get(7, judged(unsure.as_ref()), absence).flatten();
    assert_eq!(held.map(|held| held.bytes.len()), Some(40));
    // Read once more, it is no surer for being held already.
    remembered.put(&old, chart, chart, 1);
    assert_eq!(judged(remembered.picture(7).as_ref()), None);
    // An answer no older than what left is believed, and the picture
    // fetched from another address goes.
    remembered.put(&old, search, search, 1);
    let sure = remembered.picture(7);
    assert_eq!(
        judged(sure.as_ref()),
        Some("https://is1-ssl.mzstatic.com/old.jpg")
    );
    assert!(pictures.get(7, judged(sure.as_ref()), absence).is_none());
}

#[test]
fn of_two_fetches_the_record_is_not_sure_of_the_address_said_last_is_kept() {
    let chart = Instant::now();
    let search = chart + Duration::from_secs(60);
    let old = said(SOURCE, chart);
    let new = said("https://is1-ssl.mzstatic.com/new.jpg", search);
    // Two fetches ran at once, from the address a chart named and from
    // the one a search named later, and their show left the record, or was
    // listed again by the chart, before either ended. The later one first:
    let mut pictures = Pictures::default();
    pictures.put(7, &new, None, picture(40), bounds(100, 10));
    let held = pictures.put(7, &old, None, picture(30), bounds(100, 10));
    assert_eq!(held.map(|held| held.bytes.len()), Some(40));
    // Nor does the earlier one's failure take the picture away.
    let held = pictures.put(7, &old, None, None, bounds(100, 10));
    assert_eq!(held.map(|held| held.bytes.len()), Some(40));
    assert_eq!(pictures.bytes, 40);
    // The earlier one first: the later takes its place.
    let mut pictures = Pictures::default();
    pictures.put(7, &old, None, picture(30), bounds(100, 10));
    let held = pictures.put(7, &new, None, picture(40), bounds(100, 10));
    assert_eq!(held.map(|held| held.bytes.len()), Some(40));
    assert_eq!(pictures.bytes, 40);
    // The same address fetched again is kept as ever.
    let held = pictures.put(7, &new, None, picture(20), bounds(100, 10));
    assert_eq!(held.map(|held| held.bytes.len()), Some(20));
    assert_eq!(pictures.bytes, 20);
}

#[test]
fn a_fetch_that_ends_after_its_show_was_named_another_picture_keeps_nothing() {
    let mut pictures = Pictures::default();
    let other = "https://is1-ssl.mzstatic.com/b.jpg";
    keep(
        &mut pictures,
        1,
        other,
        Some(other),
        picture(40),
        bounds(100, 10),
    );
    // A fetch from the address the show had ends now.
    let held = keep(
        &mut pictures,
        1,
        SOURCE,
        Some(other),
        picture(30),
        bounds(100, 10),
    );
    assert_eq!(held.map(|held| held.bytes.len()), Some(40));
    assert_eq!(pictures.bytes, 40);
    // With nothing held for the show's picture, it answers nothing.
    let held = keep(
        &mut pictures,
        2,
        SOURCE,
        Some(other),
        picture(30),
        bounds(100, 10),
    );
    assert!(held.is_none());
    assert_eq!(pictures.len(), 1);
}

#[test]
fn the_least_recently_listed_show_leaves_first() {
    let mut remembered = Remembered::default();
    let now = Instant::now();
    remembered.put(&show(1, Some("https://feeds.example/1"), None), now, now, 2);
    remembered.put(&show(2, Some("https://feeds.example/2"), None), now, now, 2);
    // 1 is listed again, so 2 is now the oldest.
    remembered.put(&show(1, None, None), now, now, 2);
    remembered.put(&show(3, Some("https://feeds.example/3"), None), now, now, 2);
    assert!(remembered.feed(1).is_some());
    assert!(remembered.feed(2).is_none());
    assert!(remembered.feed(3).is_some());
}

#[test]
fn pictures_leave_by_weight_and_the_one_just_shown_stays() {
    let mut pictures = Pictures::default();
    let absence = Duration::from_secs(60);
    keep(&mut pictures, 1, SOURCE, None, picture(40), bounds(100, 10));
    keep(&mut pictures, 2, SOURCE, None, picture(40), bounds(100, 10));
    // 1 is shown again; 3 does not fit beside both.
    assert!(pictures.get(1, None, absence).is_some());
    keep(&mut pictures, 3, SOURCE, None, picture(40), bounds(100, 10));
    assert!(pictures.get(1, None, absence).is_some());
    assert!(pictures.get(2, None, absence).is_none());
    assert!(pictures.get(3, None, absence).is_some());
    assert_eq!(pictures.bytes, 80);
}

#[test]
fn an_absent_picture_is_remembered_absent_only_for_a_while() {
    let mut pictures = Pictures::default();
    keep(&mut pictures, 1, SOURCE, None, None, bounds(100, 10));
    assert!(matches!(
        pictures.get(1, None, Duration::from_secs(60)),
        Some(None)
    ));
    // Its while is over: nothing is held, so it is fetched again.
    assert!(pictures.get(1, None, Duration::ZERO).is_none());
}

#[test]
fn absences_nobody_asks_for_again_leave_when_another_picture_is_kept() {
    let mut pictures = Pictures::default();
    let expired = PictureBounds {
        absence: Duration::ZERO,
        ..bounds(100, 10)
    };
    for id in 1..=5 {
        keep(&mut pictures, id, SOURCE, None, None, bounds(100, 10));
    }
    assert_eq!(pictures.len(), 5);
    // None of the five is asked for again; their while is over.
    keep(&mut pictures, 6, SOURCE, None, picture(10), expired);
    assert_eq!(pictures.len(), 1);
    assert!(pictures.get(6, None, Duration::from_secs(60)).is_some());
}

#[test]
fn absences_still_in_their_while_are_bounded_in_number() {
    let mut pictures = Pictures::default();
    for id in 1..=8 {
        keep(&mut pictures, id, SOURCE, None, None, bounds(100, 3));
    }
    assert_eq!(pictures.len(), 3);
    // The last three, the oldest having left first.
    assert!(pictures.get(5, None, Duration::from_secs(60)).is_none());
    assert!(pictures.get(6, None, Duration::from_secs(60)).is_some());
    assert!(pictures.get(8, None, Duration::from_secs(60)).is_some());
}

#[test]
fn a_fetch_that_failed_last_leaves_the_picture_another_brought() {
    let mut pictures = Pictures::default();
    keep(&mut pictures, 1, SOURCE, None, picture(40), bounds(100, 10));
    // A second fetch of the same picture ends after it, having failed.
    let held = keep(&mut pictures, 1, SOURCE, None, None, bounds(100, 10));
    assert!(held.is_some());
    assert!(matches!(
        pictures.get(1, Some(SOURCE), Duration::from_secs(60)),
        Some(Some(_))
    ));
    assert_eq!(pictures.bytes, 40);
    // A failure for the address the show is known to have now is its
    // picture now.
    let other = "https://is1-ssl.mzstatic.com/b.jpg";
    let held = keep(&mut pictures, 1, other, Some(other), None, bounds(100, 10));
    assert!(held.is_none());
    assert_eq!(pictures.bytes, 0);
}

#[test]
fn a_picture_fetched_from_an_address_the_show_left_is_not_served() {
    let mut pictures = Pictures::default();
    let absence = Duration::from_secs(60);
    keep(&mut pictures, 1, SOURCE, None, picture(40), bounds(100, 10));
    // The show is no longer remembered: what is held is served.
    assert!(pictures.get(1, None, absence).is_some());
    assert!(pictures.get(1, Some(SOURCE), absence).is_some());
    // A later listing names another cover.
    assert!(pictures
        .get(1, Some("https://is1-ssl.mzstatic.com/b.jpg"), absence)
        .is_none());
    assert_eq!(pictures.bytes, 0);
    assert_eq!(pictures.len(), 0);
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
