//! Names with no letter or digit in them, and a file the catalogue refuses
//! (issue #583): neither ends the scan of a library.

use super::*;
use waveflow_server::services::BrowsePage;
use waveflow_server::storage::catalog::CatalogApply;

fn apply_of(input: waveflow_server::storage::catalog::CatalogTrackInput) -> CatalogApply {
    CatalogApply {
        input,
        existing_id: None,
        moved: false,
        origin_device_id: None,
    }
}

/// A library with a scan job open on it, for applying inputs by hand.
async fn open_scan(
    name: &str,
) -> (
    tempfile::TempDir,
    waveflow_server::AppState,
    uuid::Uuid,
    LibraryRecord,
    uuid::Uuid,
) {
    let (temp, state, owner, library, _root) = incremental_library(name, |_| {}).await;
    let scan = state
        .db
        .create_scan_job(library.id, Some(owner), "manual")
        .await
        .unwrap();
    state.db.start_scan_job(scan, 3, false).await.unwrap();
    (temp, state, owner, library, scan)
}

#[tokio::test]
async fn a_scan_indexes_albums_named_in_symbols_and_keeps_them_apart() {
    let (_temp, state, owner, library, _root) = incremental_library("symbols", |music| {
        for (index, album) in ["Words", "░█░█░░█░█░█░", "░█░█░░█░█░█░", "░ ▒ ▓ █", "Last"]
            .into_iter()
            .enumerate()
        {
            write_tagged_flac(
                &music.join(format!("{index}.flac")),
                &format!("Track {index}"),
                album,
                300 + index * 110,
            );
        }
    })
    .await;

    let scan = scan_once(&state, owner, library).await;

    let record = job(&state, owner, scan).await;
    assert_eq!(record.status, "completed");
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM track WHERE is_available = 1").await,
        5,
        "every file is indexed, those after the symbol albums included"
    );
    assert_eq!(count(&state, "SELECT COUNT(*) FROM scan_error").await, 0);
    let albums: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT a.title, a.canonical_title, COUNT(t.id) FROM album a \
         JOIN track t ON t.album_id = a.id GROUP BY a.id ORDER BY a.title",
    )
    .fetch_all(state.db.pool())
    .await
    .unwrap();
    assert_eq!(
        albums,
        vec![
            ("Last".into(), "last".into(), 1),
            ("Words".into(), "words".into(), 1),
            ("░ ▒ ▓ █".into(), "░ ▒ ▓ █".into(), 1),
            ("░█░█░░█░█░█░".into(), "░█░█░░█░█░█░".into(), 2),
        ]
    );
}

#[tokio::test]
async fn an_artist_and_a_genre_named_in_symbols_are_written_and_found_again() {
    let (_temp, state, owner, library, scan) = open_scan("symbol-credits").await;
    let mut input = catalog_input(0, "!?!");
    input.genre = Some("♥; ★".into());

    let outcome = state
        .db
        .apply_catalog_track(library.id, scan, &input, None, false)
        .await
        .unwrap();
    assert_eq!(outcome, ApplyOutcome::Added);

    let artist: String = sqlx::query_scalar("SELECT canonical_name FROM artist WHERE name = '!?!'")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(artist, "!?!");
    // Two genres of symbols are two genres: the fold alone made them one key.
    let genres = state.services.list_genres(owner, &[]).await.unwrap();
    let mut names: Vec<&str> = genres.iter().map(|genre| genre.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["★", "♥"]);
    // And the row a listing answers is one a request finds again.
    let page = BrowsePage::new(None, None).unwrap();
    let songs = state
        .services
        .songs_by_genre(owner, &[], " ♥ ", page)
        .await
        .unwrap();
    assert_eq!(songs.len(), 1);
}

#[tokio::test]
async fn a_file_the_catalogue_refuses_is_left_out_and_the_batch_goes_on() {
    let (_temp, state, _owner, library, scan) = open_scan("refused").await;
    let mut refused = catalog_input(1, "Refused");
    // No tag makes this; it stands for whatever constraint a file meets next.
    refused.duration_ms = -1;
    let applies = [
        apply_of(catalog_input(0, "Before")),
        apply_of(refused),
        apply_of(catalog_input(2, "After")),
    ];

    let outcomes = state
        .db
        .apply_catalog_tracks(library.id, scan, &applies)
        .await
        .unwrap();

    assert_eq!(
        outcomes,
        [
            ApplyOutcome::Added,
            ApplyOutcome::Refused,
            ApplyOutcome::Added
        ]
    );
    assert_eq!(
        available_paths(&state).await,
        ["track-0.flac", "track-2.flac"]
    );
    // Nothing of the refused file stays: its artist was written before the
    // track was refused, and went with it.
    assert_eq!(
        count(&state, "SELECT COUNT(*) FROM artist WHERE name = 'Refused'").await,
        0
    );
}

#[tokio::test]
async fn a_track_whose_new_tags_are_refused_stays_as_it_was_and_is_not_called_missing() {
    let (_temp, state, owner, library, scan) = open_scan("refused-again").await;
    let input = catalog_input(0, "Kept");
    state
        .db
        .apply_catalog_track(library.id, scan, &input, None, false)
        .await
        .unwrap();
    let id: String = track_id(&state, "track-0.flac").await;
    let later = state
        .db
        .create_scan_job(library.id, Some(owner), "manual")
        .await
        .unwrap();
    state.db.start_scan_job(later, 1, false).await.unwrap();
    // Gone at the scan before, and on its way out: the file coming back
    // takes that back, whatever its tags have become.
    sqlx::query("UPDATE track SET is_available = 0, purged_at = 1 WHERE id = ?")
        .bind(&id)
        .execute(state.db.pool())
        .await
        .unwrap();
    let mut changed = input.clone();
    changed.title = "Renamed".into();
    changed.duration_ms = -1;
    let applies = [CatalogApply {
        existing_id: Some(id.parse().unwrap()),
        ..apply_of(changed)
    }];

    let outcomes = state
        .db
        .apply_catalog_tracks(library.id, later, &applies)
        .await
        .unwrap();

    assert_eq!(outcomes, [ApplyOutcome::Refused]);
    let (title, seen, available, purged): (String, String, bool, Option<i64>) = sqlx::query_as(
        "SELECT title, last_seen_scan_id, is_available, purged_at FROM track WHERE id = ?",
    )
    .bind(&id)
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(title, "Compilation track 0");
    assert_eq!(seen, later.to_string());
    assert!(available);
    assert_eq!(purged, None);
}
