//! Fixtures shared by every integration target.
//!
//! A module rather than a target of its own: anything directly under
//! `tests/` is compiled as its own test binary, and this is not one.

use axum::body::Body;
use axum::http::Request;
use axum::http::StatusCode;
use http_body_util::BodyExt;
use tempfile::TempDir;
use tower::ServiceExt;
use waveflow_server::storage::catalog::CatalogTrackInput;
use waveflow_server::storage::catalog::LibraryRecord;
use waveflow_server::Config;

pub async fn test_app() -> (TempDir, Config, waveflow_server::AppState) {
    let temp = tempfile::tempdir().unwrap();
    let config = Config::for_data_dir(temp.path().join("data"));
    let state = waveflow_server::initialize(&config).await.unwrap();
    (temp, config, state)
}

/// A [`CatalogTrackInput`] the fixtures below build on.
///
/// They differ from each other on purpose — a browse test must not
/// accidentally match a catalogue test's rows — so this holds only what they
/// had in common and nothing that depends on their arguments; the rest sits at
/// rest here and is overridden by both, so no fixture ever reads these values.
/// What each one still sets is the whole of what makes it that fixture, and a
/// new field on the struct is filled in one place instead of two.
fn blank_input() -> CatalogTrackInput {
    CatalogTrackInput {
        artists: Vec::new(),
        album_artists: Vec::new(),
        roles: Vec::new(),
        performer_pairs: Vec::new(),
        channels: Some(2),
        codec: Some("FLAC".into()),
        musical_key: None,
        tag_rating: None,
        musicbrainz_recording_id: None,
        musicbrainz_release_id: None,
        musicbrainz_artist_id: None,
        replay_gain_track_gain: None,
        replay_gain_track_peak: None,
        replay_gain_album_gain: None,
        replay_gain_album_peak: None,
        bpm: None,
        sort_title: None,
        sort_album: None,
        sort_album_artist: None,
        sort_artist: None,
        comment: None,
        isrc: None,
        moods: None,
        explicit_status: None,
        original_release_date: None,
        release_date: None,
        release_types: None,
        record_labels: None,
        disc_subtitle: None,
        artwork: None,
        lyrics_hash: blake3::hash(b"").to_hex().to_string(),
        lyrics: Vec::new(),
        relative_path: String::new(),
        file_size: 0,
        modified_at: 0,
        quick_hash: String::new(),
        full_hash: String::new(),
        title: String::new(),
        artist: None,
        album: None,
        album_artist: None,
        is_compilation: false,
        genre: None,
        year: None,
        track_number: None,
        disc_number: None,
        duration_ms: 0,
        bitrate: None,
        sample_rate: None,
        bit_depth: None,
    }
}

pub fn catalog_input(index: usize, artist: &str) -> CatalogTrackInput {
    CatalogTrackInput {
        relative_path: format!("track-{index}.flac"),
        file_size: 1024 + index as i64,
        modified_at: 1_700_000_000_000 + index as i64,
        quick_hash: format!("{:064x}", index + 1),
        full_hash: format!("{:064x}", index + 101),
        title: format!("Compilation track {index}"),
        artist: Some(artist.into()),
        album: Some("Shared compilation".into()),
        album_artist: None,
        is_compilation: true,
        genre: Some("Rock; Pop".into()),
        year: Some(2026),
        track_number: Some(index as i64 + 1),
        disc_number: Some(1),
        duration_ms: 180_000,
        bitrate: Some(1_000),
        sample_rate: Some(48_000),
        bit_depth: Some(24),
        ..blank_input()
    }
}

pub async fn run_scan(
    state: &waveflow_server::AppState,
    owner: uuid::Uuid,
    library: LibraryRecord,
) {
    scan_once(state, owner, library).await;
}

/// Queues a scan and waits for it, answering the job it queued.
///
/// [`run_scan`] is this without the identifier, which is all most callers want.
/// A test that has to read the job back — to assert what a scan skipped, or
/// that a second one ran at all — needs the id, and had been carrying its own
/// copy of this loop to get it.
pub async fn scan_once(
    state: &waveflow_server::AppState,
    owner: uuid::Uuid,
    library: LibraryRecord,
) -> uuid::Uuid {
    let library_id = library.id;
    let id = state
        .scanner
        .trigger(library, Some(owner), "manual")
        .await
        .unwrap();
    // Twenty seconds, and not the two a scan of three small files takes: a
    // loaded runner has taken longer than two with nothing wrong, and the
    // loop leaves as soon as the scan is over.
    for _ in 0..2000 {
        let job = state
            .db
            .scan_job_for_user(owner, id)
            .await
            .unwrap()
            .unwrap();
        // Completed in the database is not yet done: the job writes its
        // verdict while it still holds the library's lock, and lets go of it
        // a moment later. A test that takes that lock next — a purge, a move —
        // would find it held, so the scan is over once the library is no
        // longer counted as scanning.
        if job.status == "completed" && !state.scanner.is_scanning(library_id) {
            return id;
        }
        if job.status == "failed" {
            panic!("scan failed: {:?}", job.message);
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("scan timed out");
}

pub fn write_test_wav(path: &std::path::Path) {
    write_test_wav_of_len(path, 800);
}

/// The same file at another length, which is what a re-encode looks like from
/// the outside: different bytes, same tags.
pub fn write_test_wav_of_len(path: &std::path::Path, sample_count: usize) {
    let sample_rate = 8_000u32;
    let samples = vec![0i16; sample_count];
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap();
}

/// A FLAC file tagged with a title, an album and an artist, its tone chosen by
/// `frequency` so no two fixtures share their bytes.
///
/// What [`write_test_wav_of_len`] cannot give: a WAV carries no tags, so its
/// track belongs to no album, and a test about an album needs this instead.
pub fn write_tagged_flac(path: &std::path::Path, title: &str, album: &str, frequency: usize) {
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency={frequency}:duration=0.1"),
            "-metadata",
            &format!("title={title}"),
            "-metadata",
            &format!("album={album}"),
            "-metadata",
            "artist=Lifecycle Artist",
            "-c:a",
            "flac",
        ])
        .arg(path)
        .output()
        .expect("FFmpeg is required for tagged fixtures");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn write_test_dsf(path: &std::path::Path) {
    let samples_per_channel = 32_768u64;
    let channels = 2u32;
    let rate = 2_822_400u32;
    let payload_bytes = (samples_per_channel / 8) * channels as u64;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"DSD ");
    bytes.extend_from_slice(&28u64.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&52u64.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&samples_per_channel.to_le_bytes());
    bytes.extend_from_slice(&4096u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(payload_bytes + 12).to_le_bytes());
    bytes.extend(std::iter::repeat_n(0xAA, payload_bytes as usize));
    std::fs::write(path, bytes).unwrap();
}

pub fn write_test_png(path: &std::path::Path) {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4m8AAAAASUVORK5CYII=")
        .unwrap();
    std::fs::write(path, bytes).unwrap();
}

pub async fn wait_for_cache_file(dir: &std::path::Path, extension: &str) -> std::path::PathBuf {
    for _ in 0..100 {
        if let Some(path) = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().and_then(std::ffi::OsStr::to_str) == Some(extension))
        {
            return path;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("transcode cache file was not committed")
}

pub fn generate_audio_fixture(path: &std::path::Path, codec: &str, extension: &str) {
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.15",
            "-metadata",
            &format!("title=Matrix {extension}"),
            "-metadata",
            "artist=Alpha; Beta",
            "-metadata",
            "album=WaveFlow format matrix",
            "-metadata",
            "album_artist=Matrix Artist",
            "-metadata",
            "genre=Electronic; Test",
            // A credit that is not the track's artist, so a test can show that
            // correcting the artist leaves the other twelve roles alone.
            "-metadata",
            "composer=Session Composer",
            "-c:a",
            codec,
        ])
        .arg(path)
        .output()
        .unwrap_or_else(|error| panic!("FFmpeg is required for the format matrix: {error}"));
    assert!(
        output.status.success(),
        "FFmpeg failed for {extension}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn json_request(uri: &str, body: serde_json::Value) -> Request<Body> {
    Request::post(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

pub async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

pub async fn body_text(response: axum::response::Response) -> String {
    String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap()
}

/// Whether a JSON object omits a key outright.
///
/// `value[key].is_null()` cannot tell an absent key from one explicitly set to
/// `null`, and under the OpenSubsonic presence rule the two say different
/// things: absent means the server does not support the field at all, where a
/// null would be a value it chose to send. The server emits no explicit nulls
/// today, which is exactly why the assertion has to name which one it means.
pub fn omits(value: &serde_json::Value, key: &str) -> bool {
    value.as_object().expect("a JSON object").get(key).is_none()
}

pub async fn subsonic_json(
    router: &axum::Router,
    method: &str,
    api_key: &str,
    extra: &str,
) -> serde_json::Value {
    let response = router
        .clone()
        .oneshot(
            Request::get(format!(
                "/rest/{method}.view?apiKey={api_key}&v=1.16.1&c=golden&f=json{extra}"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = json_body(response).await;
    assert!(status.is_success(), "{method} returned {status}: {body}");
    body
}

/// The same request as `subsonic_json`, answered in XML.
///
/// Worth asserting separately wherever a shape is decided: an element that is
/// present but empty renders as `<playQueue/>` in XML and as `{}` in JSON,
/// and the JSON array table can rename or reshape a container on one surface
/// alone.
pub async fn subsonic_xml(router: &axum::Router, method: &str, api_key: &str) -> String {
    let response = router
        .clone()
        .oneshot(
            Request::get(format!(
                "/rest/{method}.view?apiKey={api_key}&v=1.16.1&c=golden"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = body_text(response).await;
    assert!(status.is_success(), "{method} returned {status}: {body}");
    body
}

pub async fn login_token(router: &axum::Router, username: &str, password: &str) -> String {
    login_session(router, username, password).await.0
}

/// The access token and the device the login registered.
///
/// A caller that has to name its device on a mutation needs both, and the
/// device id is only ever handed out here.
pub async fn login_session(
    router: &axum::Router,
    username: &str,
    password: &str,
) -> (String, String) {
    let response = router
        .clone()
        .oneshot(json_request(
            "/api/v2/auth/login",
            serde_json::json!({
                "username": username,
                "password": password,
                "device_name": "Route test"
            }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    (
        body["access_token"].as_str().unwrap().to_owned(),
        body["device_id"].as_str().unwrap().to_owned(),
    )
}

/// Catalogue fixture for the native browse endpoints. Unlike [`catalog_input`]
/// it is not a compilation, so `album_artist_id` is populated and the artist
/// drill-down has something to resolve.
#[allow(clippy::too_many_arguments)]
pub fn browse_input(
    index: usize,
    title: &str,
    album: &str,
    artist: &str,
    track_number: Option<i64>,
    disc_number: Option<i64>,
) -> CatalogTrackInput {
    CatalogTrackInput {
        relative_path: format!("browse-{index}.flac"),
        file_size: 2048 + index as i64,
        modified_at: 1_700_000_000_000 + index as i64,
        quick_hash: format!("{:064x}", index + 500),
        full_hash: format!("{:064x}", index + 900),
        title: title.into(),
        artist: Some(artist.into()),
        album: Some(album.into()),
        album_artist: Some(artist.into()),
        is_compilation: false,
        genre: Some("Ambient".into()),
        year: Some(2024),
        track_number,
        disc_number,
        duration_ms: 120_000,
        bitrate: Some(900),
        sample_rate: Some(44_100),
        bit_depth: Some(16),
        ..blank_input()
    }
}

/// A library of `account`'s holding one catalogue row per title, and the ids of
/// those rows in the order the titles were given.
///
/// No file is written: what this serves is tests about who may see a track and
/// where it sits in a list, not about its bytes. `first_index` keeps the paths
/// and hashes of two libraries in one test apart.
pub async fn seed_titles(
    state: &waveflow_server::AppState,
    config: &waveflow_server::Config,
    account: uuid::Uuid,
    name: &str,
    first_index: usize,
    titles: &[&str],
) -> (uuid::Uuid, Vec<uuid::Uuid>) {
    let root = config.data_dir.join(name);
    std::fs::create_dir_all(&root).unwrap();
    let library = state
        .db
        .create_library(
            account,
            name,
            &std::fs::canonicalize(&root).unwrap(),
            waveflow_server::storage::database::LibraryVisibility::Private,
            waveflow_server::auth::authentication::now_ms(),
        )
        .await
        .unwrap();
    let scan = state
        .db
        .create_scan_job(library, Some(account), "manual")
        .await
        .unwrap();
    state
        .db
        .start_scan_job(scan, titles.len() as i64, false)
        .await
        .unwrap();
    for (offset, title) in titles.iter().enumerate() {
        let input = browse_input(
            first_index + offset,
            title,
            &format!("{name} album"),
            &format!("{name} artist"),
            Some(offset as i64 + 1),
            Some(1),
        );
        state
            .db
            .apply_catalog_track(library, scan, &input, None, false)
            .await
            .unwrap();
    }
    state
        .db
        .consolidate_catalog_derivations(library)
        .await
        .unwrap();
    state.db.finish_scan_job(scan, 0).await.unwrap();
    let mut ids = Vec::with_capacity(titles.len());
    for title in titles {
        let id: String = sqlx::query_scalar("SELECT id FROM track WHERE library_id=? AND title=?")
            .bind(library.to_string())
            .bind(*title)
            .fetch_one(state.db.pool())
            .await
            .unwrap();
        ids.push(id.parse().unwrap());
    }
    (library, ids)
}

/// A library of `account`'s holding one catalogue row per `(title, album,
/// artist)`, derived as a scan leaves it, so that the artist index is built.
///
/// [`seed_titles`] names every row after the library; this is for a test in
/// which the names themselves are the subject.
pub async fn seed_records(
    state: &waveflow_server::AppState,
    config: &waveflow_server::Config,
    account: uuid::Uuid,
    name: &str,
    records: &[(&str, &str, &str)],
) -> uuid::Uuid {
    let root = config.data_dir.join(name);
    std::fs::create_dir_all(&root).unwrap();
    let library = state
        .db
        .create_library(
            account,
            name,
            &std::fs::canonicalize(&root).unwrap(),
            waveflow_server::storage::database::LibraryVisibility::Private,
            waveflow_server::auth::authentication::now_ms(),
        )
        .await
        .unwrap();
    let scan = state
        .db
        .create_scan_job(library, Some(account), "manual")
        .await
        .unwrap();
    state
        .db
        .start_scan_job(scan, records.len() as i64, false)
        .await
        .unwrap();
    for (index, (title, album, artist)) in records.iter().enumerate() {
        let input = browse_input(index, title, album, artist, Some(index as i64 + 1), Some(1));
        state
            .db
            .apply_catalog_track(library, scan, &input, None, false)
            .await
            .unwrap();
    }
    state
        .db
        .consolidate_catalog_derivations(library)
        .await
        .unwrap();
    state.db.finish_scan_job(scan, 0).await.unwrap();
    library
}

/// One request to the router, with a bearer and an optional JSON body.
pub async fn send_json(
    router: &axum::Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Option<serde_json::Value>,
) -> axum::response::Response {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"));
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => request.body(Body::empty()).unwrap(),
    };
    router.clone().oneshot(request).await.unwrap()
}

/// The ids of a JSON list of songs, in order.
pub fn song_ids(songs: &serde_json::Value) -> Vec<String> {
    songs
        .as_array()
        .expect("a list of songs")
        .iter()
        .map(|song| song["id"].as_str().expect("a song id").to_owned())
        .collect()
}

/// An administrator inserted as a row, and an API token that reaches every
/// route as it.
///
/// No password exists anywhere: the row's hash verifies nothing, and the
/// token is minted by the server itself. A test that needs an account behind
/// HTTP but is not about signing in needs nothing more.
pub async fn admin_with_api_token(
    state: &waveflow_server::AppState,
    username: &str,
) -> (uuid::Uuid, String) {
    let id = uuid::Uuid::new_v4();
    let now = waveflow_server::auth::authentication::now_ms();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-never-authenticates', 'admin', 0, ?, ?)",
    )
    .bind(id.to_string())
    .bind(username)
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await
    .unwrap();
    let (_record, secret) = state
        .services
        .create_api_token(
            id,
            waveflow_server::services::MintingCredential::OPERATOR,
            username,
            "test fixture",
            &[],
        )
        .await
        .unwrap();
    (id, secret)
}

/// Disables or re-enables an account, as the admin route does, without one.
///
/// A single statement with nothing else running, so the writer gate the
/// server's own mutations take has nothing to order it against.
pub async fn set_disabled(state: &waveflow_server::AppState, account: uuid::Uuid, disabled: bool) {
    sqlx::query("UPDATE account SET disabled=? WHERE id=?")
        .bind(i64::from(disabled))
        .bind(account.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
}
