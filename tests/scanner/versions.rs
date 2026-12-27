//! Which tracks are one track in another form, which of them stands for it,
//! and what each listing shows of them (RFC-036 decisions 4 to 6).

use super::*;
use waveflow_server::services::{BrowsePage, SongListQuery};

/// A library whose files are not measured behind the test's back: the order
/// of decision 5 reads the measurements, and a test of it writes its own.
async fn quiet_library(
    name: &str,
    files: impl FnOnce(&std::path::Path),
) -> (
    tempfile::TempDir,
    waveflow_server::AppState,
    uuid::Uuid,
    LibraryRecord,
    std::path::PathBuf,
) {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.quality_parallelism = 0;
    let state = waveflow_server::initialize(&config).await.unwrap();
    let owner = insert_account(&state, name, "admin").await;
    let music = config.data_dir.join(name);
    std::fs::create_dir_all(&music).unwrap();
    files(&music);
    let root = std::fs::canonicalize(&music).unwrap();
    let library_id = state
        .db
        .create_library(owner, name, &root, LibraryVisibility::Private, now_ms())
        .await
        .unwrap();
    let library = LibraryRecord {
        id: library_id,
        name: name.into(),
        root_path: root.clone(),
    };
    scan_once(&state, owner, library.clone()).await;
    (temp, state, owner, library, root)
}

/// One more file of the same track: the same title on the same album, other
/// bytes.
fn version(root: &std::path::Path, path: &str, frequency: usize) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    write_tagged_flac(&path, "Same Song", "Same Album", frequency);
}

/// Each available track's path, the path of the track that stands for it
/// (empty when it stands for itself) and the size of its group.
async fn versions(state: &waveflow_server::AppState) -> Vec<(String, String, i64)> {
    sqlx::query_as(
        "SELECT t.relative_path, COALESCE(p.relative_path, ''), t.version_count \
         FROM track t LEFT JOIN track p ON p.id = t.version_of \
         WHERE t.is_available = 1 ORDER BY t.relative_path",
    )
    .fetch_all(state.db.pool())
    .await
    .unwrap()
}

fn drawn(rows: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
    rows.iter()
        .map(|(path, of, count)| ((*path).to_owned(), (*of).to_owned(), *count))
        .collect()
}

async fn set(state: &waveflow_server::AppState, path: &str, assignment: &'static str) {
    let changed = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE track SET {assignment} WHERE relative_path = ?"
    )))
    .bind(path)
    .execute(state.db.pool())
    .await
    .unwrap()
    .rows_affected();
    assert_eq!(changed, 1, "{path}");
}

/// A measurement of the file at `path`, with its wall at `cutoff_hz`.
async fn measure(state: &waveflow_server::AppState, path: &str, cutoff_hz: f64) {
    sqlx::query(
        "INSERT INTO track_quality (track_id, full_hash, version, decoder, outcome, cutoff_hz, \
           wall_db, spectrum, analyzed_at) \
         SELECT id, full_hash, 1, ?, 'measured', ?, 60.0, zeroblob(256), 1 \
         FROM track WHERE relative_path = ? \
         ON CONFLICT (track_id) DO UPDATE SET cutoff_hz = excluded.cutoff_hz",
    )
    .bind("0".repeat(64))
    .bind(cutoff_hz)
    .bind(path)
    .execute(state.db.pool())
    .await
    .unwrap();
}

async fn uuid_of(state: &waveflow_server::AppState, path: &str) -> uuid::Uuid {
    track_id(state, path).await.parse().unwrap()
}

fn everything() -> BrowsePage {
    BrowsePage::new(None, None).unwrap()
}

/// Two files with the same tags are one row wherever tracks are browsed, and
/// each still answers by its id and in the lists a person made.
#[tokio::test]
async fn two_files_of_one_track_are_one_row_and_both_answer() {
    let (_temp, state, owner, library, _root) = quiet_library("one-row", |music| {
        version(music, "Disc/a.flac", 300);
        version(music, "Disc/b.flac", 410);
    })
    .await;
    // The older file stands for both; made at the same instant, the lower
    // id does, so the test names one.
    set(&state, "Disc/a.flac", "created_at = 1000").await;
    set(&state, "Disc/b.flac", "created_at = 2000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[("Disc/a.flac", "", 2), ("Disc/b.flac", "Disc/a.flac", 2)])
    );
    let (preferred, other) = (
        uuid_of(&state, "Disc/a.flac").await,
        uuid_of(&state, "Disc/b.flac").await,
    );

    let album_id: String = sqlx::query_scalar("SELECT album_id FROM track LIMIT 1")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    let album = state
        .services
        .album(owner, album_id.parse().unwrap())
        .await
        .unwrap();
    assert_eq!(
        album.songs.iter().map(|song| song.id).collect::<Vec<_>>(),
        [preferred]
    );
    assert_eq!(album.songs[0].version_count, 2);
    assert_eq!(album.songs[0].version_of, None);
    assert_eq!(album.album.song_count, 1);
    assert_eq!(album.album.duration_ms, album.songs[0].duration_ms);

    let songs = state
        .services
        .list_songs(owner, &SongListQuery::default())
        .await
        .unwrap();
    assert_eq!(
        songs.iter().map(|song| song.id).collect::<Vec<_>>(),
        [preferred]
    );
    let found = state
        .services
        .search(owner, "Same", &[], everything(), everything(), everything())
        .await
        .unwrap();
    assert_eq!(
        found.songs.iter().map(|song| song.id).collect::<Vec<_>>(),
        [preferred]
    );

    // The filed folder the scan mirrored holds both and shows one; the disk
    // listing is of files, and shows both.
    let tree = state.services.filed_tree(owner, library.id).await.unwrap();
    assert_eq!(tree.folders.len(), 1);
    assert_eq!(tree.folders[0].track_count, 1);
    let filed = state
        .services
        .folder_tracks(owner, library.id, Some(tree.folders[0].id), everything())
        .await
        .unwrap();
    assert_eq!(
        filed.iter().map(|song| song.id).collect::<Vec<_>>(),
        [preferred]
    );
    let disk = state
        .services
        .disk_tree(owner, library.id, "Disc", everything())
        .await
        .unwrap();
    assert_eq!(disk.track_total, 2);

    // By id, each answers; and the group is listed from either.
    let by_id = state.services.songs_by_ids(owner, &[other]).await.unwrap();
    assert_eq!(by_id[0].version_of, Some(preferred));
    for asked in [preferred, other] {
        let group = state.services.track_versions(owner, asked).await.unwrap();
        assert_eq!(
            group.iter().map(|one| one.song.id).collect::<Vec<_>>(),
            [preferred, other]
        );
        assert!(group.iter().all(|one| !one.received));
        assert_eq!(group[1].relative_path, "Disc/b.flac");
    }

    // The snapshot a mirror reads leaves nothing out, with or without `q`.
    for listed in [
        state
            .db
            .list_tracks_for_user(owner, library.id)
            .await
            .unwrap(),
        state
            .db
            .search_tracks_for_user(owner, library.id, "Same")
            .await
            .unwrap(),
    ] {
        let mut fields: Vec<_> = listed
            .iter()
            .map(|track| (track.id, track.version_of, track.version_count))
            .collect();
        fields.sort_by_key(|(id, ..)| *id != preferred);
        assert_eq!(fields, [(preferred, None, 2), (other, Some(preferred), 2)]);
    }

    // A favourite set on the version that is not shown is in the favourites,
    // and still not in the album.
    state
        .services
        .set_star(owner, "track", other, true)
        .await
        .unwrap();
    let starred = state.services.starred(owner, &[]).await.unwrap();
    assert_eq!(
        starred.songs.iter().map(|song| song.id).collect::<Vec<_>>(),
        [other]
    );
    let album = state
        .services
        .album(owner, album_id.parse().unwrap())
        .await
        .unwrap();
    assert_eq!(album.songs.len(), 1);
    assert_eq!(album.songs[0].starred_at, None);
}

/// Decision 4: groups are drawn by duration inside a set, whatever order the
/// files came in, and an arrival can redraw them.
#[tokio::test]
async fn durations_draw_the_groups_whatever_the_order_of_arrival() {
    let (_temp, state, owner, library, root) = quiet_library("durations", |music| {
        // Scanned in the order of their names, which is not that of their
        // durations.
        version(music, "a.flac", 300);
        version(music, "b.flac", 410);
        version(music, "c.flac", 520);
    })
    .await;
    for (path, created) in [("a.flac", 3), ("b.flac", 2), ("c.flac", 1)] {
        set(&state, path, "duration_ms = 0").await;
        sqlx::query("UPDATE track SET created_at = ? WHERE relative_path = ?")
            .bind(created)
            .bind(path)
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    set(&state, "a.flac", "duration_ms = 184000").await;
    set(&state, "b.flac", "duration_ms = 180000").await;
    set(&state, "c.flac", "duration_ms = 182000").await;
    scan_once(&state, owner, library.clone()).await;
    // 180 and 182 are a group, whose older file is c; 184 is a track alone.
    assert_eq!(
        versions(&state).await,
        drawn(&[
            ("a.flac", "", 1),
            ("b.flac", "c.flac", 2),
            ("c.flac", "", 2)
        ])
    );

    // A fourth of 178 seconds: 178 and 180, then 182 and 184.
    version(&root, "d.flac", 630);
    scan_once(&state, owner, library.clone()).await;
    set(&state, "d.flac", "duration_ms = 178000, created_at = 9").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[
            ("a.flac", "c.flac", 2),
            ("b.flac", "", 2),
            ("c.flac", "", 2),
            ("d.flac", "b.flac", 2),
        ])
    );

    // Ten seconds apart, the same tags are two tracks.
    set(&state, "a.flac", "duration_ms = 192000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[
            ("a.flac", "", 1),
            ("b.flac", "", 2),
            ("c.flac", "", 1),
            ("d.flac", "b.flac", 2),
        ])
    );
}

/// The album is in the rule: one recording on its album and on another is a
/// row in each, and a track with no album is a version of nothing.
#[tokio::test]
async fn nothing_is_grouped_across_albums_or_without_one() {
    let (_temp, state, _owner, _library, _root) = quiet_library("albums", |music| {
        write_tagged_flac(&music.join("album.flac"), "Same Song", "Its Album", 300);
        write_tagged_flac(&music.join("other.flac"), "Same Song", "A Compilation", 410);
        write_tagged_flac(&music.join("loose-a.flac"), "Loose Song", "", 520);
        write_tagged_flac(&music.join("loose-b.flac"), "Loose Song", "", 630);
    })
    .await;
    assert_eq!(
        count(
            &state,
            "SELECT COUNT(*) FROM track WHERE relative_path LIKE 'loose-%' AND album_id IS NULL"
        )
        .await,
        2
    );
    assert_eq!(
        versions(&state).await,
        drawn(&[
            ("album.flac", "", 1),
            ("loose-a.flac", "", 1),
            ("loose-b.flac", "", 1),
            ("other.flac", "", 1),
        ])
    );
}

/// Decision 5, each rule with those above it held equal, the last first.
#[tokio::test]
async fn the_preferred_version_is_chosen_by_the_first_rule_that_differs() {
    let (_temp, state, owner, library, _root) = quiet_library("order", |music| {
        version(music, "a.flac", 300);
        version(music, "b.flac", 410);
    })
    .await;
    let preferred = |state: waveflow_server::AppState| async move {
        sqlx::query_scalar::<_, String>(
            "SELECT relative_path FROM track WHERE version_of IS NULL AND version_count = 2",
        )
        .fetch_one(state.db.pool())
        .await
        .unwrap()
    };
    for path in ["a.flac", "b.flac"] {
        set(
            &state,
            path,
            "codec = 'FLAC', sample_rate = 44100, bit_depth = 16, bitrate = 700",
        )
        .await;
        // A wall at Nyquist: a lossless file that carries what it says.
        measure(&state, path, 22050.0).await;
    }

    // The older file, all else equal: an arrival of equal quality does not
    // take the place of the track people already play.
    set(&state, "a.flac", "created_at = 1000").await;
    set(&state, "b.flac", "created_at = 2000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(preferred(state.clone()).await, "a.flac");

    // The higher sample rate, then the deeper samples, over the older file.
    set(&state, "b.flac", "sample_rate = 96000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(preferred(state.clone()).await, "b.flac");
    // Now the younger of the two, so that only its samples can speak for it.
    set(
        &state,
        "a.flac",
        "sample_rate = 96000, bit_depth = 24, created_at = 3000",
    )
    .await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(preferred(state.clone()).await, "a.flac");

    // Lossless over lossy, whatever the bitrate says.
    set(
        &state,
        "a.flac",
        "codec = 'MP3', bit_depth = NULL, bitrate = 500000",
    )
    .await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(preferred(state.clone()).await, "b.flac");

    // A lossless file measured as carrying a lossy signal counts as lossy:
    // the two are then told apart by their bitrate.
    measure(&state, "b.flac", 16000.0).await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(preferred(state.clone()).await, "a.flac");

    // Clearing the library's measurements gives the place back, in the
    // request that clears them, and says so to a mirror.
    let before = count(&state, "SELECT COALESCE(MAX(cursor), 0) FROM library_event").await;
    state
        .services
        .request_quality_analysis(owner, library.id)
        .await
        .unwrap();
    assert_eq!(preferred(state.clone()).await, "b.flac");
    let announced: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event \
         WHERE cursor > ? AND entity_type = 'track' AND action = 'upsert'",
    )
    .bind(before)
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(announced, 2);
}

/// A set that changes announces each track whose fields moved and no other,
/// and a version that goes missing gives its place to the next.
#[tokio::test]
async fn a_set_that_changes_says_so_for_its_own_tracks() {
    let (_temp, state, owner, library, root) = quiet_library("events", |music| {
        version(music, "a.flac", 300);
        write_tagged_flac(&music.join("alone.flac"), "Another Song", "Same Album", 520);
    })
    .await;
    set(&state, "a.flac", "created_at = 1000").await;
    assert_eq!(
        versions(&state).await,
        drawn(&[("a.flac", "", 1), ("alone.flac", "", 1)])
    );
    let upserts_since = |state: waveflow_server::AppState, since: i64| async move {
        sqlx::query_as::<_, (String, i64)>(
            "SELECT t.relative_path, COUNT(*) FROM library_event e \
             JOIN track t ON t.id = e.entity_id \
             WHERE e.cursor > ? AND e.entity_type = 'track' AND e.action = 'upsert' \
             GROUP BY t.relative_path ORDER BY t.relative_path",
        )
        .bind(since)
        .fetch_all(state.db.pool())
        .await
        .unwrap()
    };
    let mark = |state: waveflow_server::AppState| async move {
        count(&state, "SELECT COALESCE(MAX(cursor), 0) FROM library_event").await
    };

    let before = mark(state.clone()).await;
    version(&root, "b.flac", 410);
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[
            ("a.flac", "", 2),
            ("alone.flac", "", 1),
            ("b.flac", "a.flac", 2),
        ])
    );
    let announced = upserts_since(state.clone(), before).await;
    // The file that was already there is announced for its group alone; the
    // new one for itself and for its group; the track of another set, not.
    assert_eq!(
        announced,
        [("a.flac".to_owned(), 1), ("b.flac".to_owned(), 2)]
    );

    // A scan that finds nothing new draws the same groups and says nothing.
    let before = mark(state.clone()).await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(upserts_since(state.clone(), before).await, []);

    // The one that stood for both goes missing: the other stands alone.
    let before = mark(state.clone()).await;
    std::fs::remove_file(root.join("a.flac")).unwrap();
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[("alone.flac", "", 1), ("b.flac", "", 1)])
    );
    // Twice: where the sweep let it go, and where the draw counted it
    // alone.
    assert_eq!(
        upserts_since(state.clone(), before).await,
        [("b.flac".to_owned(), 2)]
    );
    // And carries nothing while it is away.
    assert_eq!(
        count(
            &state,
            "SELECT COUNT(*) FROM track WHERE is_available = 0 \
             AND (version_of IS NOT NULL OR version_count <> 1)"
        )
        .await,
        0
    );
}

/// The columns are filled by the boot, which is what an upgraded server's
/// first start is: a database that has the files and not the fields yet is
/// drawn before anything is served.
#[tokio::test]
async fn a_boot_draws_what_the_database_does_not_say_yet() {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.quality_parallelism = 0;
    {
        let state = waveflow_server::initialize(&config).await.unwrap();
        let owner = insert_account(&state, "upgraded", "admin").await;
        let music = config.data_dir.join("upgraded");
        std::fs::create_dir_all(&music).unwrap();
        version(&music, "a.flac", 300);
        version(&music, "b.flac", 410);
        let root = std::fs::canonicalize(&music).unwrap();
        let library_id = state
            .db
            .create_library(
                owner,
                "upgraded",
                &root,
                LibraryVisibility::Private,
                now_ms(),
            )
            .await
            .unwrap();
        let library = LibraryRecord {
            id: library_id,
            name: "upgraded".into(),
            root_path: root,
        };
        scan_once(&state, owner, library).await;
        set(&state, "a.flac", "created_at = 1000").await;
        set(&state, "b.flac", "created_at = 2000").await;
        // As the migration leaves a library that was there before it.
        sqlx::query("UPDATE track SET version_of = NULL, version_count = 1")
            .execute(state.db.pool())
            .await
            .unwrap();
        state.db.pool().close().await;
    }
    let state = waveflow_server::initialize(&config).await.unwrap();
    assert_eq!(
        versions(&state).await,
        drawn(&[("a.flac", "", 2), ("b.flac", "a.flac", 2)])
    );
}

/// One file of a recording, named by its MusicBrainz identifier: two of them
/// on one album are versions whatever their titles say.
fn recording(root: &std::path::Path, path: &str, title: &str, frequency: usize) {
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
        ])
        .arg(format!("sine=frequency={frequency}:duration=0.1"))
        .args(["-metadata", &format!("title={title}")])
        .args(["-metadata", "album=Same Album"])
        .args(["-metadata", "artist=Lifecycle Artist"])
        .args([
            "-metadata",
            "MUSICBRAINZ_TRACKID=9f3c1a52-6d0b-4a55-8f0e-3d1b7c2a4e61",
        ])
        .args(["-c:a", "flac"])
        .arg(root.join(path))
        .output()
        .expect("FFmpeg is required for tagged fixtures");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A group is found by what any of its files says and answered once: a
/// search on the title only the other file carries, and a rule on a star
/// only the other file holds.
#[tokio::test]
async fn a_group_is_found_by_any_of_its_files_and_answered_once() {
    let (_temp, state, owner, library, _root) = quiet_library("found", |music| {
        recording(music, "a.flac", "Daybreak", 300);
        recording(music, "b.flac", "Nightfall", 410);
    })
    .await;
    set(&state, "a.flac", "created_at = 1000").await;
    set(&state, "b.flac", "created_at = 2000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[("a.flac", "", 2), ("b.flac", "a.flac", 2)])
    );
    let (preferred, other) = (
        uuid_of(&state, "a.flac").await,
        uuid_of(&state, "b.flac").await,
    );

    for typed in ["Daybreak", "Nightfall"] {
        let found = state
            .services
            .search(owner, typed, &[], everything(), everything(), everything())
            .await
            .unwrap();
        assert_eq!(
            found.songs.iter().map(|song| song.id).collect::<Vec<_>>(),
            [preferred],
            "{typed}"
        );
    }

    let starred = waveflow_server::services::SmartRules::parse(&serde_json::json!({
        "conditions": [{"field": "starred", "operator": "is", "value": true}],
    }))
    .unwrap();
    let everything_else = waveflow_server::services::SmartRules::parse(&serde_json::json!({
        "conditions": [{"field": "starred", "operator": "is", "value": false}],
    }))
    .unwrap();
    let listed = |rules: waveflow_server::services::SmartRules| {
        let state = state.clone();
        async move {
            state
                .services
                .preview_smart_playlist(owner, &rules)
                .await
                .unwrap()
                .songs
                .iter()
                .map(|song| song.id)
                .collect::<Vec<_>>()
        }
    };
    // Nothing starred: the group is one row, the track that stands for it.
    assert!(listed(starred.clone()).await.is_empty());
    assert_eq!(listed(everything_else.clone()).await, [preferred]);
    // The star is on the file that is not shown: the list of starred tracks
    // keeps it, and names the group once in either list.
    state
        .services
        .set_star(owner, "track", other, true)
        .await
        .unwrap();
    assert_eq!(listed(starred).await, [other]);
    assert_eq!(listed(everything_else).await, [preferred]);
}

/// A track that stood for its versions lets go of them where it is marked
/// gone, and not only where the groups are drawn again: were that second
/// step to fail, the file that is left would be in no listing.
#[tokio::test]
async fn a_version_is_shown_as_soon_as_the_one_that_stood_for_it_is_gone() {
    let (_temp, state, owner, library, _root) = quiet_library("let-go", |music| {
        version(music, "a.flac", 300);
        version(music, "b.flac", 410);
    })
    .await;
    set(&state, "a.flac", "created_at = 1000").await;
    set(&state, "b.flac", "created_at = 2000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(
        versions(&state).await,
        drawn(&[("a.flac", "", 2), ("b.flac", "a.flac", 2)])
    );

    let before = count(&state, "SELECT COALESCE(MAX(cursor), 0) FROM library_event").await;
    // The sweep alone, as a scan runs it before it draws the groups: the
    // file that stood for both was last seen by the scan before this one.
    let scans: Vec<String> = sqlx::query_scalar("SELECT id FROM scan_job ORDER BY created_at, id")
        .fetch_all(state.db.pool())
        .await
        .unwrap();
    let (earlier, this) = (&scans[0], &scans[scans.len() - 1]);
    assert_ne!(earlier, this);
    sqlx::query("UPDATE track SET last_seen_scan_id = ? WHERE relative_path = 'a.flac'")
        .bind(earlier)
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE track SET last_seen_scan_id = ? WHERE relative_path = 'b.flac'")
        .bind(this)
        .execute(state.db.pool())
        .await
        .unwrap();
    let gone = state
        .db
        .mark_unseen_unavailable_within(library.id, this.parse().unwrap(), None)
        .await
        .unwrap();
    assert_eq!(gone, 1);
    let pointing: Option<String> =
        sqlx::query_scalar("SELECT version_of FROM track WHERE relative_path = 'b.flac'")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    assert_eq!(pointing, None);
    // And a mirror is told, by the sweep itself.
    let told: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event e JOIN track t ON t.id = e.entity_id \
         WHERE t.relative_path = 'b.flac' AND e.action = 'upsert' AND e.cursor > ?",
    )
    .bind(before)
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(told, 1);
    let songs = state
        .services
        .list_songs(owner, &SongListQuery::default())
        .await
        .unwrap();
    assert_eq!(songs.len(), 1);
}

async fn standing(state: &waveflow_server::AppState) -> String {
    sqlx::query_scalar(
        "SELECT relative_path FROM track \
         WHERE is_available = 1 AND version_of IS NULL AND version_count > 1",
    )
    .fetch_one(state.db.pool())
    .await
    .unwrap()
}

/// Decision 8: a pin is the first rule, of two the one made last, held by
/// the track through a redraw and while it is away, and a manager's to set.
#[tokio::test]
async fn a_pin_comes_first_and_stays_on_its_track() {
    let (_temp, state, owner, library, root) = quiet_library("pins", |music| {
        version(music, "a.flac", 300);
        version(music, "b.flac", 410);
        version(music, "c.flac", 520);
    })
    .await;
    set(&state, "a.flac", "created_at = 1000").await;
    set(&state, "b.flac", "created_at = 2000").await;
    set(&state, "c.flac", "created_at = 3000").await;
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(standing(&state).await, "a.flac");
    let (a, b) = (
        uuid_of(&state, "a.flac").await,
        uuid_of(&state, "b.flac").await,
    );

    // Somebody who only listens sets no pin, and is told nothing more than
    // for a track that is not there.
    let listener = insert_account(&state, "pins-listener", "user").await;
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) \
         VALUES (?, ?, 'listener', ?)",
    )
    .bind(library.id.to_string())
    .bind(listener.to_string())
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();
    assert!(matches!(
        state.services.set_version_pin(listener, b, true).await,
        Err(waveflow_server::services::ServiceError::Forbidden)
    ));
    assert_eq!(standing(&state).await, "a.flac");

    let group = state
        .services
        .set_version_pin(owner, b, true)
        .await
        .unwrap();
    // The pinned one first, and it alone pinned.
    assert_eq!(group.len(), 3);
    assert_eq!((group[0].song.id, group[0].pinned), (b, true));
    assert!(group[1..].iter().all(|one| !one.pinned));
    assert!(group[1..].iter().any(|one| one.song.id == a));
    assert_eq!(standing(&state).await, "b.flac");
    // A scan draws the same group: the pin is not a moment's choice.
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(standing(&state).await, "b.flac");

    // Two pins in one group: the one made last, in the order they were
    // made and not by the clock. The first is dated past anything the clock
    // will say, as it would be had the clock since gone back.
    set(&state, "b.flac", "version_pinned_at = 9000000000000").await;
    // On the youngest of the three, which no other rule would choose.
    let c = uuid_of(&state, "c.flac").await;
    state
        .services
        .set_version_pin(owner, c, true)
        .await
        .unwrap();
    assert_eq!(standing(&state).await, "c.flac");
    // Pinning again a track that is pinned is no new decision: the request
    // sent twice does not pass over the pin made in between.
    state
        .services
        .set_version_pin(owner, b, true)
        .await
        .unwrap();
    assert_eq!(standing(&state).await, "c.flac");
    // Taken off, the other pin speaks again; taken off too, the rules do.
    state
        .services
        .set_version_pin(owner, c, false)
        .await
        .unwrap();
    assert_eq!(standing(&state).await, "b.flac");

    // A pinned track that goes missing pins nothing, and pins again when it
    // is back. No file arrives meanwhile: one that did, with the same tags,
    // would be read as this track moved, and carry its pin.
    let kept = std::fs::read(root.join("b.flac")).unwrap();
    std::fs::remove_file(root.join("b.flac")).unwrap();
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(standing(&state).await, "a.flac");
    assert!(matches!(
        state.services.set_version_pin(owner, b, true).await,
        Err(waveflow_server::services::ServiceError::NotFound)
    ));
    std::fs::write(root.join("b.flac"), kept).unwrap();
    scan_once(&state, owner, library.clone()).await;
    assert_eq!(standing(&state).await, "b.flac");
    state
        .services
        .set_version_pin(owner, b, false)
        .await
        .unwrap();
    assert_eq!(standing(&state).await, "a.flac");
}

/// Decision 8: the page lists a library's groups and no track alone, marks
/// the same bytes at two paths, and is for those who manage the library.
#[tokio::test]
async fn the_duplicates_page_lists_groups_and_marks_the_same_bytes() {
    let (_temp, state, owner, library, root) = quiet_library("page", |music| {
        version(music, "a.flac", 300);
        version(music, "b.flac", 410);
        write_tagged_flac(&music.join("alone.flac"), "Another Song", "Same Album", 520);
        write_tagged_flac(&music.join("twice.flac"), "Twice", "Same Album", 630);
    })
    .await;
    std::fs::copy(root.join("twice.flac"), root.join("twice-again.flac")).unwrap();
    scan_once(&state, owner, library.clone()).await;

    let page = state
        .services
        .library_duplicates(owner, library.id, everything())
        .await
        .unwrap();
    assert_eq!(page.total, 2);
    let listed: Vec<(bool, Vec<String>)> = page
        .groups
        .iter()
        .map(|group| {
            let mut paths: Vec<String> = group
                .versions
                .iter()
                .map(|one| one.relative_path.clone())
                .collect();
            paths.sort();
            (group.exact, paths)
        })
        .collect();
    // In the order of the sleeve: by title, the numbers being absent.
    assert_eq!(
        listed,
        [
            (false, vec!["a.flac".to_owned(), "b.flac".to_owned()]),
            (
                true,
                vec!["twice-again.flac".to_owned(), "twice.flac".to_owned()]
            ),
        ]
    );
    // Each group opens on the version that stands for it.
    assert!(page
        .groups
        .iter()
        .all(|group| group.versions[0].song.version_of.is_none()));

    let second = state
        .services
        .library_duplicates(
            owner,
            library.id,
            BrowsePage::new(Some(1), Some(1)).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second.total, 2);
    assert_eq!(second.groups.len(), 1);
    assert!(second.groups[0].exact);

    let listener = insert_account(&state, "page-listener", "user").await;
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) \
         VALUES (?, ?, 'listener', ?)",
    )
    .bind(library.id.to_string())
    .bind(listener.to_string())
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();
    assert!(matches!(
        state
            .services
            .library_duplicates(listener, library.id, everything())
            .await,
        Err(waveflow_server::services::ServiceError::Forbidden)
    ));
}
