//! The cover a matched release gives an album that has none (RFC-032
//! decision 7), against a fake Cover Art Archive that answers a cover with a
//! redirect to its file, as the real one does.

use super::album_fixtures::{instance_set, mbid, nevermind, release, Shelf};
use super::*;

use uuid::Uuid;
use waveflow_server::config::MusicBrainzFields;
use waveflow_server::storage::catalog::ArtworkInput;

/// The release the album is matched with, and its release group.
const RELEASE: u32 = 1;
const GROUP: u32 = RELEASE + 800;

/// An image as the store takes one: a JPEG by its first bytes.
fn jpeg(mark: u8) -> Vec<u8> {
    vec![
        0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, b'J', b'F', b'I', b'F', mark,
    ]
}

fn hash(image: &[u8]) -> String {
    blake3::hash(image).to_hex().to_string()
}

/// What a member, and the tables, hold of the album's cover.
#[derive(Debug, PartialEq, Eq)]
struct Cover {
    /// The cover the album shows.
    shown: Option<String>,
    /// The one kept as a fill, and whether it is the one shown.
    kept: Option<(Option<String>, bool)>,
    /// What the archive is recorded to have answered.
    answer: Option<String>,
}

async fn cover(shelf: &Shelf) -> Cover {
    let pool = shelf.state.db.pool();
    let (shown, answer): (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT al.artwork_hash, d.cover_state FROM album al \
         LEFT JOIN musicbrainz_album_decision d ON d.album_id = al.id WHERE al.title = 'Nevermind'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let kept = sqlx::query_as(
        "SELECT f.artwork_hash, f.artwork_in_catalog FROM musicbrainz_album_fill f \
         JOIN album al ON al.id = f.album_id WHERE al.title = 'Nevermind'",
    )
    .fetch_optional(pool)
    .await
    .unwrap();
    Cover {
        shown,
        kept,
        answer,
    }
}

/// A library holding the album, with no cover, matched on its own.
async fn held(fields: MusicBrainzFields) -> (Shelf, Uuid) {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.fields = fields;
        config.musicbrainz.auto_apply = true;
    })
    .await;
    let record = nevermind();
    let library = shelf.library("covers", &[nevermind()]).await;
    shelf
        .catalogue
        .knows(release(RELEASE, record.title, record.artist, record.titles));
    shelf.enrol(library).await;
    (shelf, library)
}

/// The cover each song of the album shows, as a member reads them.
async fn song_covers(shelf: &Shelf, library: Uuid) -> Vec<Option<String>> {
    let album = shelf.decision(library, "Nevermind").await.album_id;
    let detail = shelf
        .state
        .services
        .album(shelf.owner, album)
        .await
        .unwrap();
    detail
        .songs
        .into_iter()
        .map(|song| song.artwork_hash)
        .collect()
}

async fn track_events(shelf: &Shelf) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event WHERE entity_type = 'track' AND action = 'upsert'",
    )
    .fetch_one(shelf.state.db.pool())
    .await
    .unwrap()
}

/// One more library, `name`, of the records numbered in `numbers`: two songs
/// each, every one known to MusicBrainz, and the library enrolled.
async fn records(shelf: &Shelf, name: &str, numbers: std::ops::RangeInclusive<u32>) {
    let titles: Vec<(u32, String)> = numbers.map(|n| (n, format!("Record {n}"))).collect();
    let songs: Vec<[String; 2]> = titles
        .iter()
        .map(|(n, _)| [format!("First of {n}"), format!("Second of {n}")])
        .collect();
    let tracks: Vec<Vec<&str>> = songs
        .iter()
        .map(|pair| pair.iter().map(String::as_str).collect())
        .collect();
    let mut held = Vec::new();
    for (index, (n, title)) in titles.iter().enumerate() {
        shelf
            .catalogue
            .knows(release(*n, title, "Nirvana", &tracks[index]));
        held.push(super::album_fixtures::Record {
            title,
            artist: "Nirvana",
            tagged: None,
            titles: &tracks[index],
        });
    }
    let library = shelf.library(name, &held).await;
    shelf.enrol(library).await;
}

/// A library of `count` such records, applied on their own, on an instance
/// whose archive has none of their covers unless a test says so.
async fn many(count: u32) -> Shelf {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
    })
    .await;
    records(&shelf, "many", 1..=count).await;
    shelf
}

async fn album_events(shelf: &Shelf) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event WHERE entity_type = 'album' AND action = 'upsert'",
    )
    .fetch_one(shelf.state.db.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn an_applied_album_with_no_cover_is_given_its_releases() {
    let (shelf, library) = held(MusicBrainzFields::ALL).await;
    let image = jpeg(1);
    shelf.catalogue.covers(&mbid(RELEASE), image.clone());

    let pass = shelf.pass().await;

    assert_eq!((pass.applied, pass.covered, pass.failed), (1, 1, 0));
    assert_eq!(
        cover(&shelf).await,
        Cover {
            shown: Some(hash(&image)),
            kept: Some((Some(hash(&image)), true)),
            answer: Some("fetched".into()),
        }
    );
    // Through the redirect, to the file, and nowhere else.
    assert_eq!(
        shelf.catalogue.covers_asked(),
        [
            format!("/release/{}/front-500", mbid(RELEASE)),
            format!("/files/{}.jpg", mbid(RELEASE)),
        ]
    );
    let (format, source, size): (String, String, i64) =
        sqlx::query_as("SELECT format, source, byte_size FROM artwork WHERE hash = ?")
            .bind(hash(&image))
            .fetch_one(shelf.state.db.pool())
            .await
            .unwrap();
    assert_eq!(
        (format.as_str(), source.as_str(), size),
        ("jpg", "coverartarchive", image.len() as i64)
    );
    // On its songs too, which have no cover of their own: what a player
    // shows is the song's.
    assert_eq!(
        song_covers(&shelf, library).await,
        vec![Some(hash(&image)); 3]
    );
    // And by a song's identifier, which some clients ask a cover by.
    let song = shelf.track("Polly").await.to_string();
    let by_song = shelf
        .state
        .services
        .artwork_for_user(shelf.owner, &song)
        .await
        .unwrap();
    assert_eq!(by_song.map(|(found, _)| found), Some(hash(&image)));
    // Asked under the name MusicBrainz is asked under, with a way to reach
    // whoever runs this server, on the redirect as on the first request.
    let agents = shelf.catalogue.cover_agents();
    assert_eq!(agents.len(), 2);
    for agent in agents {
        assert!(
            agent.contains("https://github.com/InstaZDLL/waveflow-server"),
            "{agent}"
        );
    }
    let stored = shelf
        .config
        .artwork_dir
        .join(format!("{}.jpg", hash(&image)));
    assert_eq!(std::fs::read(stored).unwrap(), image);

    // Answered: a later pass asks for nothing.
    let events = album_events(&shelf).await;
    let again = shelf.pass().await;
    assert_eq!((again.covered, again.failed), (0, 0));
    assert!(shelf.catalogue.covers_asked().is_empty());
    assert_eq!(album_events(&shelf).await, events);
}

#[tokio::test]
async fn a_cover_fetched_is_announced_on_the_librarys_feed() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    // Applied first, with nothing at the archive, to tell the cover's event
    // from the one the fill makes.
    shelf.pass().await;
    let before = album_events(&shelf).await;
    let tracks_before = track_events(&shelf).await;
    sqlx::query("UPDATE musicbrainz_album_decision SET cover_state = NULL")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf.catalogue.covers(&mbid(RELEASE), jpeg(2));

    assert_eq!(shelf.pass().await.covered, 1);

    assert_eq!(album_events(&shelf).await, before + 1);
    // Its three songs read differently too.
    assert_eq!(track_events(&shelf).await, tracks_before + 3);
}

#[tokio::test]
async fn the_release_groups_cover_stands_in_for_a_pressing_with_none() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    let image = jpeg(3);
    shelf.catalogue.covers(&mbid(GROUP), image.clone());

    assert_eq!(shelf.pass().await.covered, 1);

    assert_eq!(cover(&shelf).await.shown, Some(hash(&image)));
    assert_eq!(
        shelf.catalogue.covers_asked(),
        [
            format!("/release/{}/front-500", mbid(RELEASE)),
            format!("/release-group/{}/front-500", mbid(GROUP)),
            format!("/files/{}.jpg", mbid(GROUP)),
        ]
    );
}

#[tokio::test]
async fn a_release_with_no_cover_anywhere_is_not_asked_again() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;

    let pass = shelf.pass().await;

    assert_eq!((pass.applied, pass.covered, pass.failed), (1, 0, 0));
    assert_eq!(
        cover(&shelf).await,
        Cover {
            shown: None,
            // The dates the match filled, and no cover beside them.
            kept: Some((None, false)),
            answer: Some("none".into()),
        }
    );
    assert_eq!(shelf.catalogue.covers_asked().len(), 2);
    shelf.pass().await;
    assert!(shelf.catalogue.covers_asked().is_empty());
}

#[tokio::test]
async fn a_cover_the_archive_did_not_give_is_asked_for_again() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    let image = jpeg(4);
    shelf.catalogue.covers(&mbid(RELEASE), image.clone());
    shelf.catalogue.fail("front-500", 503);

    let pass = shelf.pass().await;

    // Applied all the same: the cover is one more thing, asked for apart.
    assert_eq!((pass.applied, pass.covered, pass.failed), (1, 0, 1));
    assert!(!pass.unreachable, "the archive is not MusicBrainz");
    let owed = cover(&shelf).await;
    assert_eq!((owed.shown, owed.answer), (None, Some("wanted".into())));

    shelf.catalogue.mend();
    assert_eq!(shelf.pass().await.covered, 1);
    assert_eq!(cover(&shelf).await.shown, Some(hash(&image)));
}

/// The archive's redirect names a host that is not its own, and that host
/// answers: a listener of this test, on another loopback address, serving an
/// image to whoever asks. The allowlist is all that keeps the server from it.
#[tokio::test]
async fn a_cover_is_not_followed_off_the_archives_hosts() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    shelf.catalogue.covers(&mbid(RELEASE), jpeg(5));
    let reached = Arc::new(AtomicUsize::new(0));
    let hits = reached.clone();
    let elsewhere = Router::new().fallback(get(move || {
        hits.fetch_add(1, Ordering::SeqCst);
        async { ([(header::CONTENT_TYPE, "image/jpeg")], jpeg(5)) }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.2:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, elsewhere).await.unwrap() });
    shelf.catalogue.sends_covers_to(&host);

    let pass = shelf.pass().await;

    assert_eq!((pass.covered, pass.failed), (0, 1));
    assert_eq!(cover(&shelf).await.shown, None);
    assert_eq!(
        reached.load(Ordering::SeqCst),
        0,
        "the other host was asked"
    );
}

/// MusicBrainz answers and the archive does not. One library's albums are
/// owed their covers, another's have never been compared, and the pass takes
/// them in turn: the fifth cover the archive fails ends the asking for
/// covers, and the albums left to compare are compared after it.
#[tokio::test]
async fn an_archive_that_is_down_stops_being_asked_and_ends_nothing() {
    let mut shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    records(&shelf, "owed", 1..=7).await;
    assert_eq!(shelf.pass().await.applied, 7);
    shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    records(&shelf, "new", 8..=14).await;
    shelf.catalogue.fail("front-500", 503);

    let pass = shelf.pass().await;

    // Some of the new ones were compared by the fifth failure; the others
    // are what a pass ended there would have left.
    assert_eq!(
        pass.applied, 7,
        "the archive's failures ended the comparing"
    );
    assert_eq!(pass.failed, 5, "the archive was asked past five failures");
    assert!(!pass.unreachable);
    assert_eq!(shelf.catalogue.covers_asked().len(), 5);
}

/// An archive that stays down, over a library with more albums than one pass
/// asks about. An album passed over because the asking had stopped keeps what
/// it failed before: forgotten, the albums that failed first would be first
/// again at every other pass, and the last one would never be asked.
#[tokio::test]
async fn an_album_passed_over_is_asked_before_those_that_failed() {
    let shelf = many(11).await;
    shelf.catalogue.fail("front-500", 503);
    // The first five fail and the asking stops; then the next five, with the
    // first five passed over; the eleventh has never been asked.
    shelf.pass().await;
    shelf.pass().await;
    let last = format!("/release/{}/front-500", mbid(11));
    shelf.catalogue.covers_asked();

    shelf.pass().await;

    let asked = shelf.catalogue.covers_asked();
    assert_eq!(asked.first(), Some(&last), "{asked:?}");
}

#[tokio::test]
async fn what_the_archive_answers_that_is_no_image_is_no_cover() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    shelf
        .catalogue
        .covers(&mbid(RELEASE), b"<html>not found</html>".to_vec());

    let pass = shelf.pass().await;

    assert_eq!((pass.covered, pass.failed), (0, 0));
    let none = cover(&shelf).await;
    assert_eq!((none.shown, none.answer), (None, Some("none".into())));
}

#[tokio::test]
async fn an_album_with_a_cover_of_its_own_is_asked_for_none() {
    let (shelf, library) = held(MusicBrainzFields::ALL).await;
    let own = jpeg(6);
    // A fourth file of the album, which carries a cover.
    shelf
        .add_as(library, &nevermind(), "Breed", 4, |input| {
            input.artwork = Some(ArtworkInput {
                hash: hash(&own),
                format: "jpg".into(),
                source: "embedded".into(),
                byte_size: own.len() as i64,
            });
        })
        .await;
    shelf.catalogue.forget();
    shelf.catalogue.knows(release(
        RELEASE,
        "Nevermind",
        "Nirvana",
        &["In Bloom", "Lithium", "Polly", "Breed"],
    ));
    shelf.catalogue.covers(&mbid(RELEASE), jpeg(7));

    let pass = shelf.pass().await;

    assert_eq!((pass.applied, pass.covered), (1, 0));
    assert!(shelf.catalogue.covers_asked().is_empty());
    assert_eq!(cover(&shelf).await.shown, Some(hash(&own)));
}

#[tokio::test]
async fn a_field_left_out_asks_for_no_cover() {
    let fields = MusicBrainzFields {
        covers: false,
        ..MusicBrainzFields::ALL
    };
    let (shelf, _) = held(fields).await;
    shelf.catalogue.covers(&mbid(RELEASE), jpeg(8));

    let pass = shelf.pass().await;

    assert_eq!((pass.applied, pass.covered), (1, 0));
    assert!(shelf.catalogue.covers_asked().is_empty());
    assert_eq!(cover(&shelf).await.shown, None);
}

#[tokio::test]
async fn undoing_takes_the_cover_back() {
    let (shelf, library) = held(MusicBrainzFields::ALL).await;
    shelf.catalogue.covers(&mbid(RELEASE), jpeg(9));
    shelf.pass().await;
    let album = shelf.decision(library, "Nevermind").await;
    assert!(album.artwork_hash.is_some());

    shelf
        .state
        .services
        .undo_enrichment_album(shelf.owner, library, album.album_id, &mbid(RELEASE))
        .await
        .unwrap();

    let undone = cover(&shelf).await;
    assert_eq!((undone.shown, undone.kept), (None, None));
    assert_eq!(song_covers(&shelf, library).await, vec![None; 3]);
    // Refused from then on: no pass fetches it again.
    shelf.pass().await;
    assert_eq!(cover(&shelf).await.shown, None);
}

/// Decision 6's rule, for the cover: the one a file brings takes the album,
/// the fill is kept but is no longer what shows, and undoing leaves the
/// file's alone.
#[tokio::test]
async fn a_cover_found_in_the_files_wins_and_outlives_an_undo() {
    let (shelf, library) = held(MusicBrainzFields::ALL).await;
    let fetched = jpeg(10);
    shelf.catalogue.covers(&mbid(RELEASE), fetched.clone());
    shelf.pass().await;
    let own = jpeg(11);
    let events = track_events(&shelf).await;

    shelf
        .add_as(library, &nevermind(), "Breed", 4, |input| {
            input.artwork = Some(ArtworkInput {
                hash: hash(&own),
                format: "jpg".into(),
                source: "embedded".into(),
                byte_size: own.len() as i64,
            });
        })
        .await;

    assert_eq!(
        cover(&shelf).await,
        Cover {
            shown: Some(hash(&own)),
            kept: Some((Some(hash(&fetched)), false)),
            answer: Some("fetched".into()),
        }
    );
    // The songs with no cover of their own showed the fetched one, and no
    // longer do: each is announced, the scan having named only its file.
    assert_eq!(
        song_covers(&shelf, library).await,
        [None, None, None, Some(hash(&own))]
    );
    assert_eq!(track_events(&shelf).await, events + 4);
    let album = shelf.decision(library, "Nevermind").await;
    shelf
        .state
        .services
        .undo_enrichment_album(shelf.owner, library, album.album_id, &mbid(RELEASE))
        .await
        .unwrap();
    assert_eq!(cover(&shelf).await.shown, Some(hash(&own)));
}

/// The sweep removes an image nothing names. A fill that is not what shows is
/// named by its fill alone, and is what comes back if the file's cover goes.
#[tokio::test]
async fn a_cover_kept_as_a_fill_is_not_swept() {
    let (shelf, library) = held(MusicBrainzFields::ALL).await;
    let fetched = jpeg(12);
    shelf.catalogue.covers(&mbid(RELEASE), fetched.clone());
    shelf.pass().await;
    let own = jpeg(13);
    shelf
        .add_as(library, &nevermind(), "Breed", 4, |input| {
            input.artwork = Some(ArtworkInput {
                hash: hash(&own),
                format: "jpg".into(),
                source: "embedded".into(),
                byte_size: own.len() as i64,
            });
        })
        .await;

    shelf.state.services.sweep_artwork_store().await.unwrap();

    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM artwork WHERE hash = ?")
        .bind(hash(&fetched))
        .fetch_one(shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(kept, 1, "the fill's image was swept");
}

/// A row can outlive its file: the sweep removes a file nothing names, and
/// may have judged this one just before a cover turn took it up again. The
/// next sweep finds the row with no file and has the cover asked for again,
/// instead of `fetched` standing for good over an image nobody can read.
#[tokio::test]
async fn a_fetched_cover_whose_file_is_gone_is_fetched_again() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    let image = jpeg(14);
    shelf.catalogue.covers(&mbid(RELEASE), image.clone());
    shelf.pass().await;
    let file = shelf
        .config
        .artwork_dir
        .join(format!("{}.jpg", hash(&image)));
    std::fs::remove_file(&file).unwrap();
    shelf.catalogue.covers_asked();

    let swept = shelf.state.services.sweep_artwork_store().await.unwrap();

    assert_eq!(swept.dead_links, 1);
    assert_eq!(cover(&shelf).await.answer, None);
    assert_eq!(shelf.pass().await.covered, 1);
    assert_eq!(std::fs::read(&file).unwrap(), image);
    assert_eq!(cover(&shelf).await.answer, Some("fetched".into()));
}

/// The same when the whole store is gone, which a sweep reads as a store
/// that holds nothing.
#[tokio::test]
async fn a_fetched_cover_is_fetched_again_when_the_store_is_gone() {
    let (shelf, _) = held(MusicBrainzFields::ALL).await;
    let image = jpeg(15);
    shelf.catalogue.covers(&mbid(RELEASE), image.clone());
    shelf.pass().await;
    std::fs::remove_dir_all(&shelf.config.artwork_dir).unwrap();

    shelf.state.services.sweep_artwork_store().await.unwrap();

    assert_eq!(cover(&shelf).await.answer, None);
    assert_eq!(shelf.pass().await.covered, 1);
    let file = shelf
        .config
        .artwork_dir
        .join(format!("{}.jpg", hash(&image)));
    assert_eq!(std::fs::read(file).unwrap(), image);
}
