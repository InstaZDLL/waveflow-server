//! The MusicBrainz client (RFC-032 decision 3) and the tables it will fill
//! (decisions 2 and 8), against a fake service on a loopback listener.
//!
//! Nothing here reaches musicbrainz.org: the client is built through its test
//! seam, paced and retried on short clocks so the suite stays quick, and the
//! fake records every request it is sent.

use super::*;

use std::collections::VecDeque;
use std::time::Instant;

use waveflow_server::config::MusicBrainzSettings;
use waveflow_server::remote::musicbrainz::{MusicBrainz, MusicBrainzError, USER_AGENT};

const RELEASE: &str = "0f4b3b8e-8a3e-4b8c-9d7a-1a2b3c4d5e6f";

/// What the fake answers to the next request; past the script, a release.
#[derive(Clone, Copy)]
enum Reply {
    Release,
    NotFound,
    Status(u16),
    /// A `302` to `/followed`, which would answer a release.
    Redirect,
    /// A release, after this long.
    Slow(Duration),
}

/// One request the fake was sent.
#[derive(Clone, Debug)]
struct Seen {
    path: String,
    query: HashMap<String, String>,
    user_agent: String,
    at: Instant,
}

#[derive(Clone, Default)]
struct Service {
    script: Arc<Mutex<VecDeque<Reply>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Service {
    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

async fn answer(
    State(service): State<Service>,
    uri: axum::http::Uri,
    Query(query): Query<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
) -> Response {
    service.seen.lock().unwrap().push(Seen {
        path: uri.path().to_owned(),
        query,
        user_agent: headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned(),
        at: Instant::now(),
    });
    let reply = service
        .script
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or(Reply::Release);
    let release = || {
        axum::Json(serde_json::json!({
            "id": RELEASE,
            "title": "Nevermind",
            "date": "1991-09-24",
            "release-group": {"id": "1b022e01-4da6-387b-8658-8678046e4cef", "title": "Nevermind"},
            "media": [{"position": 1, "tracks": [
                {"id": "b3ba2d0c-5a5a-4c4e-8a9e-2d3c1f0e9a11", "position": 1,
                 "title": "Smells Like Teen Spirit", "length": 301_000,
                 "recording": {"id": "5fb524f1-8cc8-4c04-a921-e34c0a911ea7", "title": "Smells Like Teen Spirit"}}
            ]}]
        }))
        .into_response()
    };
    match reply {
        Reply::Release => release(),
        Reply::NotFound => StatusCode::NOT_FOUND.into_response(),
        Reply::Status(code) => StatusCode::from_u16(code).unwrap().into_response(),
        Reply::Redirect => (StatusCode::FOUND, [(header::LOCATION, "/followed")]).into_response(),
        Reply::Slow(delay) => {
            tokio::time::sleep(delay).await;
            release()
        }
    }
}

async fn fake_service(script: &[Reply]) -> (Service, String) {
    let service = Service::default();
    service
        .script
        .lock()
        .unwrap()
        .extend(script.iter().copied());
    let router = Router::new()
        .fallback(get(answer))
        .with_state(service.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (service, format!("http://{address}"))
}

fn on() -> MusicBrainzSettings {
    MusicBrainzSettings {
        enabled: true,
        ..MusicBrainzSettings::off()
    }
}

/// The client over `base`, paced at `interval` and retrying after 20 ms.
fn client(settings: &MusicBrainzSettings, base: &str, interval: Duration) -> MusicBrainz {
    MusicBrainz::with_base(settings, base, interval, Duration::from_millis(20)).unwrap()
}

#[tokio::test]
async fn off_the_client_sends_nothing() {
    let (service, base) = fake_service(&[]).await;
    let off = client(&MusicBrainzSettings::off(), &base, Duration::ZERO);
    assert!(!off.is_enabled());
    assert_eq!(
        off.release(RELEASE).await.unwrap_err(),
        MusicBrainzError::Off
    );
    assert_eq!(
        off.search_releases("Nevermind", Some("Nirvana"), 3)
            .await
            .unwrap_err(),
        MusicBrainzError::Off
    );
    assert_eq!(
        off.search_artists("Nirvana", 3).await.unwrap_err(),
        MusicBrainzError::Off
    );
    assert_eq!(
        off.artist(RELEASE).await.unwrap_err(),
        MusicBrainzError::Off
    );
    assert!(off.client().is_err() && off.pacer().is_err());
    assert!(service.seen().is_empty());
    // And the server's own, built from production defaults, is off too.
    let (_temp, _config, state) = support::test_app().await;
    assert!(!state.services.musicbrainz().is_enabled());
}

#[tokio::test]
async fn a_release_is_asked_for_under_this_servers_name() {
    let (service, base) = fake_service(&[]).await;
    let release = client(&on(), &base, Duration::ZERO)
        .release(RELEASE)
        .await
        .unwrap()
        .expect("the fake knows the release");
    assert_eq!(release.title, "Nevermind");
    assert_eq!(release.track_count(), 1);
    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, format!("/release/{RELEASE}"));
    assert_eq!(seen[0].query["fmt"], "json");
    assert!(seen[0].query["inc"].contains("recordings"));
    assert_eq!(seen[0].user_agent, USER_AGENT);
    assert!(USER_AGENT.starts_with("WaveFlowServer/"), "{USER_AGENT}");
    assert!(
        USER_AGENT.contains("https://github.com/InstaZDLL/waveflow-server"),
        "{USER_AGENT}"
    );
}

#[tokio::test]
async fn what_the_service_does_not_know_is_none_and_a_bad_id_is_never_sent() {
    let (service, base) = fake_service(&[Reply::NotFound]).await;
    let client = client(&on(), &base, Duration::ZERO);
    assert!(client.release(RELEASE).await.unwrap().is_none());
    // A tag can hold anything: what is not an identifier asks nothing.
    assert!(client.release("../artist/x").await.unwrap().is_none());
    assert!(client.artist("not-an-mbid").await.unwrap().is_none());
    assert_eq!(service.seen().len(), 1);
}

#[tokio::test]
async fn every_request_waits_its_turn_on_the_one_pacer() {
    let interval = Duration::from_millis(250);
    let (service, base) = fake_service(&[]).await;
    let client = client(&on(), &base, interval);
    let started = Instant::now();
    // Two callers at once, sharing the client as every pass and review will.
    let second = client.clone();
    let (first, other) = tokio::join!(client.release(RELEASE), second.release(RELEASE));
    first.unwrap();
    other.unwrap();
    client.search_artists("Nirvana", 1).await.unwrap();
    let seen = service.seen();
    assert_eq!(seen.len(), 3);
    // Counted from the start, not from one arrival to the next: a request the
    // machine was slow to deliver arrives late, which brings the following one
    // closer to it, while none can arrive before its own turn.
    for (turn, request) in (0u32..).zip(&seen) {
        let waited = request.at.duration_since(started);
        assert!(waited >= interval * turn, "request {turn} after {waited:?}");
    }
}

#[tokio::test]
async fn a_throttled_answer_is_asked_again() {
    let (service, base) = fake_service(&[Reply::Status(503), Reply::Status(429)]).await;
    let release = client(&on(), &base, Duration::ZERO)
        .release(RELEASE)
        .await
        .unwrap();
    assert!(release.is_some());
    assert_eq!(service.seen().len(), 3);
}

#[tokio::test]
async fn a_service_that_stays_throttled_is_unreached_after_four_tries() {
    let (service, base) = fake_service(&[Reply::Status(503); 6]).await;
    let error = client(&on(), &base, Duration::ZERO)
        .release(RELEASE)
        .await
        .unwrap_err();
    assert_eq!(error, MusicBrainzError::Unreached);
    assert_eq!(service.seen().len(), 4);
}

/// Decision 3: a refusal that belongs to the album is recorded as no match;
/// any other status stays a failure rather than marking the library
/// unmatched.
#[tokio::test]
async fn only_a_refusal_of_the_query_belongs_to_the_album() {
    for (status, expected) in [
        (400, MusicBrainzError::Refused),
        (413, MusicBrainzError::Refused),
        (414, MusicBrainzError::Refused),
        (422, MusicBrainzError::Refused),
        (401, MusicBrainzError::Unreached),
        (403, MusicBrainzError::Unreached),
        (500, MusicBrainzError::Unreached),
    ] {
        let (service, base) = fake_service(&[Reply::Status(status)]).await;
        let error = client(&on(), &base, Duration::ZERO)
            .search_releases("Nevermind", Some("Nirvana"), 3)
            .await
            .unwrap_err();
        assert_eq!(error, expected, "{status}");
        assert_eq!(service.seen().len(), 1, "{status} was retried");
    }
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let (service, base) = fake_service(&[Reply::Redirect]).await;
    let error = client(&on(), &base, Duration::ZERO)
        .release(RELEASE)
        .await
        .unwrap_err();
    assert_eq!(error, MusicBrainzError::Unreached);
    let seen = service.seen();
    assert_eq!(seen.len(), 1);
    assert!(seen.iter().all(|request| request.path != "/followed"));
}

#[tokio::test]
async fn one_request_is_bounded_by_the_timeout() {
    let (_service, base) = fake_service(&[Reply::Slow(Duration::from_secs(5))]).await;
    let settings = MusicBrainzSettings {
        request_timeout: Duration::from_millis(300),
        ..on()
    };
    let started = Instant::now();
    let error = client(&settings, &base, Duration::ZERO)
        .release(RELEASE)
        .await
        .unwrap_err();
    assert_eq!(error, MusicBrainzError::Unreached);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
}

/// Decisions 2 and 8: no library is enrolled by the migration, a decision
/// cannot claim a library its album is not in, and every row goes with the
/// album or track it is about.
#[tokio::test]
async fn the_tables_start_empty_hold_their_library_and_go_with_their_subject() {
    let (_temp, config, state) = support::test_app().await;
    let (account, _) = support::admin_with_api_token(&state, "mb-owner").await;
    let (library, tracks) =
        support::seed_titles(&state, &config, account, "mb-lib", 0, &["One", "Two"]).await;
    let (other, other_tracks) =
        support::seed_titles(&state, &config, account, "mb-other", 10, &["Three"]).await;
    let pool = state.db.pool();
    let enrolled: i64 = sqlx::query_scalar("SELECT enrich FROM library WHERE id = ?")
        .bind(library.to_string())
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(enrolled, 0);
    let album: String = sqlx::query_scalar("SELECT album_id FROM track WHERE id = ?")
        .bind(tracks[0].to_string())
        .fetch_one(pool)
        .await
        .unwrap();
    let decide = |library: uuid::Uuid| {
        sqlx::query(
            "INSERT INTO musicbrainz_album_decision \
             (album_id, library_id, state, signature, release_id, compared_at, updated_at) \
             VALUES (?, ?, 'pending', ?, ?, 1, 1)",
        )
        .bind(album.clone())
        .bind(library.to_string())
        .bind("a".repeat(64))
        .bind(RELEASE)
    };
    assert!(
        decide(other).execute(pool).await.is_err(),
        "a decision crossed libraries"
    );
    decide(library).execute(pool).await.unwrap();
    // A pending decision names its release; a no-match names none.
    assert!(sqlx::query(
        "UPDATE musicbrainz_album_decision SET release_id = NULL WHERE album_id = ?"
    )
    .bind(&album)
    .execute(pool)
    .await
    .is_err());
    for track in &tracks {
        sqlx::query(
            "INSERT INTO musicbrainz_track_match \
             (track_id, library_id, album_id, recording_id, score) VALUES (?, ?, ?, ?, 0.95)",
        )
        .bind(track.to_string())
        .bind(library.to_string())
        .bind(&album)
        .bind(RELEASE)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO musicbrainz_track_fill \
             (track_id, library_id, genres_json, genres_in_catalog, updated_at) \
             VALUES (?, ?, '[\"Grunge\"]', 1, 1)",
        )
        .bind(track.to_string())
        .bind(library.to_string())
        .execute(pool)
        .await
        .unwrap();
    }
    // A track's match is held to its library, as the decision is.
    assert!(
        sqlx::query(
            "INSERT INTO musicbrainz_track_match \
             (track_id, library_id, album_id, recording_id, score) VALUES (?, ?, ?, ?, 0.95)",
        )
        .bind(other_tracks[0].to_string())
        .bind(other.to_string())
        .bind(&album)
        .bind(RELEASE)
        .execute(pool)
        .await
        .is_err(),
        "a match crossed libraries"
    );
    // A cover the sweep removes takes its mark with it rather than failing.
    let cover = "c".repeat(64);
    sqlx::query(
        "INSERT INTO artwork (hash, format, source, byte_size, created_at) \
         VALUES (?, 'jpeg', 'coverartarchive', 1, 1)",
    )
    .bind(&cover)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO musicbrainz_album_fill \
         (album_id, library_id, artwork_hash, artwork_in_catalog, updated_at) VALUES (?, ?, ?, 1, 1)",
    )
    .bind(&album)
    .bind(library.to_string())
    .bind(&cover)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM artwork WHERE hash = ?")
        .bind(&cover)
        .execute(pool)
        .await
        .unwrap();
    let (hash, mark): (Option<String>, i64) = sqlx::query_as(
        "SELECT artwork_hash, artwork_in_catalog FROM musicbrainz_album_fill WHERE album_id = ?",
    )
    .bind(&album)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!((hash, mark), (None, 0));
    sqlx::query("DELETE FROM musicbrainz_album_fill")
        .execute(pool)
        .await
        .unwrap();
    // A mark is never set without its value.
    assert!(sqlx::query(
        "INSERT INTO musicbrainz_album_fill (album_id, library_id, year_in_catalog, updated_at) \
         VALUES (?, ?, 1, 1)"
    )
    .bind(&album)
    .bind(library.to_string())
    .execute(pool)
    .await
    .is_err());
    // Deleting the library takes its tracks, then its albums, and every row
    // about them goes too.
    sqlx::query("DELETE FROM track WHERE library_id = ?")
        .bind(library.to_string())
        .execute(pool)
        .await
        .unwrap();
    for count in [
        "SELECT COUNT(*) FROM musicbrainz_track_match",
        "SELECT COUNT(*) FROM musicbrainz_track_fill",
    ] {
        let left: i64 = sqlx::query_scalar(count).fetch_one(pool).await.unwrap();
        assert_eq!(left, 0, "{count}");
    }
    for statement in [
        "DELETE FROM album_participant WHERE library_id = ?",
        "DELETE FROM album WHERE library_id = ?",
    ] {
        sqlx::query(statement)
            .bind(library.to_string())
            .execute(pool)
            .await
            .unwrap();
    }
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM musicbrainz_album_decision")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
