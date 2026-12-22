//! A fake MusicBrainz and libraries to compare with it, for the album pass
//! (`album_pass`) and its routes (`album_routes`). The fake knows the releases
//! a test gives it, holds a request when told to, and keeps what it was asked.
//!
//! The catalogue rows are applied as a scan applies them; no audio file is
//! written, since nothing here reads one.

use super::*;

use axum::response::Response;
use tokio::sync::Semaphore;
use uuid::Uuid;
use waveflow_server::auth::authentication::now_ms;
use waveflow_server::config::MusicBrainzSettings;
use waveflow_server::remote::musicbrainz::MusicBrainz;
use waveflow_server::services::{BrowsePage, EnrichmentAlbum, EnrichmentPass, TrackMetadataPatch};
use waveflow_server::storage::database::LibraryVisibility;

pub(super) const LENGTH: i64 = 120_000;

/// The releases the fake knows, and what it was asked.
#[derive(Clone)]
pub(super) struct Catalogue {
    releases: Arc<Mutex<Vec<serde_json::Value>>>,
    /// Answered to every request whose path or query holds the text.
    pub(super) failing: Arc<Mutex<Vec<(String, u16)>>>,
    asked: Arc<Mutex<Vec<String>>>,
    /// One permit per request let through; wide open unless a test closes it.
    pub(super) gate: Arc<Semaphore>,
    /// The covers the fake Cover Art Archive has, by release or release
    /// group, and what it was asked for them: kept apart from `asked`, which
    /// is MusicBrainz's.
    covers: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    covers_asked: Arc<Mutex<Vec<String>>>,
    /// The User-Agent of each of those requests.
    cover_agents: Arc<Mutex<Vec<String>>>,
    /// The host a cover's redirect names, when it is not the archive's own.
    cover_host: Arc<Mutex<Option<String>>>,
    /// The artists the fake knows, and what it was asked of them: a record's
    /// path, or the query of a search. Kept apart from `asked`, which is the
    /// albums'.
    artists: Arc<Mutex<Vec<serde_json::Value>>>,
    artists_asked: Arc<Mutex<Vec<String>>>,
}

impl Catalogue {
    pub(super) fn knows(&self, release: serde_json::Value) {
        self.releases.lock().unwrap().push(release);
    }

    pub(super) fn forget(&self) {
        self.releases.lock().unwrap().clear();
    }

    /// MusicBrainz has this artist, found by its identifier or by its name.
    pub(super) fn knows_artist(&self, artist: serde_json::Value) {
        self.artists.lock().unwrap().push(artist);
    }

    pub(super) async fn wait_until_an_artist_is_asked(&self) {
        for _ in 0..500 {
            if !self.artists_asked.lock().unwrap().is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no artist was asked about");
    }

    /// What was asked about artists since the last look.
    pub(super) fn artists_asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.artists_asked.lock().unwrap())
    }

    /// The archive has this front cover for the release or release group.
    pub(super) fn covers(&self, id: &str, image: Vec<u8>) {
        self.covers.lock().unwrap().insert(id.into(), image);
    }

    /// The archive sends whoever asks for a cover to `host` for its file.
    pub(super) fn sends_covers_to(&self, host: &str) {
        *self.cover_host.lock().unwrap() = Some(host.into());
    }

    /// The name each request to the archive was made under.
    pub(super) fn cover_agents(&self) -> Vec<String> {
        self.cover_agents.lock().unwrap().clone()
    }

    /// The paths the archive was asked since the last look.
    pub(super) fn covers_asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.covers_asked.lock().unwrap())
    }

    pub(super) fn fail(&self, text: &str, status: u16) {
        self.failing.lock().unwrap().push((text.into(), status));
    }

    /// Answers again what it had been told to fail.
    pub(super) fn mend(&self) {
        self.failing.lock().unwrap().clear();
    }

    pub(super) fn close(&self) {
        let open = self.gate.available_permits() as u32;
        self.gate.try_acquire_many(open).unwrap().forget();
    }

    pub(super) fn open(&self) {
        self.gate.add_permits(10_000);
    }

    /// What was asked since the last look: a release's path, or a query.
    pub(super) fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }

    pub(super) async fn wait_until_asked(&self) {
        for _ in 0..500 {
            if !self.asked.lock().unwrap().is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("nothing was asked");
    }
}

async fn serve(
    State(catalogue): State<Catalogue>,
    uri: axum::http::Uri,
    headers: axum::http::HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let wanted = match query.get("query") {
        Some(query) => query.clone(),
        None => uri.path().to_owned(),
    };
    // The Cover Art Archive, at the same address: a cover is a redirect to
    // the file, as the real one answers.
    let cover = wanted.ends_with("/front-500") || wanted.starts_with("/files/");
    if cover {
        catalogue.covers_asked.lock().unwrap().push(wanted.clone());
        let agent = headers
            .get(header::USER_AGENT)
            .and_then(|agent| agent.to_str().ok())
            .unwrap_or_default();
        catalogue
            .cover_agents
            .lock()
            .unwrap()
            .push(agent.to_owned());
        let failing = catalogue.failing.lock().unwrap().clone();
        if let Some((_, status)) = failing.iter().find(|(text, _)| wanted.contains(text)) {
            return StatusCode::from_u16(*status).unwrap().into_response();
        }
        let covers = catalogue.covers.lock().unwrap().clone();
        let Some((id, image)) = covers.iter().find(|(id, _)| wanted.contains(id.as_str())) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if wanted.starts_with("/files/") {
            return ([(header::CONTENT_TYPE, "image/jpeg")], image.clone()).into_response();
        }
        let file = match catalogue.cover_host.lock().unwrap().as_deref() {
            Some(host) => format!("http://{host}/files/{id}.jpg"),
            None => format!("/files/{id}.jpg"),
        };
        return (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, file)]).into_response();
    }
    // The artists: a record by its identifier, or a search by name, which
    // answers every artist whose name the query holds.
    if uri.path().ends_with("/artist") || uri.path().contains("/artist/") {
        catalogue.artists_asked.lock().unwrap().push(wanted.clone());
        catalogue.gate.acquire().await.unwrap().forget();
        let failing = catalogue.failing.lock().unwrap().clone();
        if let Some((_, status)) = failing.iter().find(|(text, _)| wanted.contains(text)) {
            return StatusCode::from_u16(*status).unwrap().into_response();
        }
        let artists = catalogue.artists.lock().unwrap().clone();
        if query.contains_key("query") {
            let found: Vec<_> = artists
                .iter()
                .filter(|artist| wanted.contains(artist["name"].as_str().unwrap()))
                .cloned()
                .collect();
            return axum::Json(serde_json::json!({ "artists": found })).into_response();
        }
        return match artists
            .iter()
            .find(|artist| wanted.ends_with(artist["id"].as_str().unwrap()))
        {
            Some(artist) => axum::Json(artist.clone()).into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    catalogue.asked.lock().unwrap().push(wanted.clone());
    catalogue.gate.acquire().await.unwrap().forget();
    let failing = catalogue.failing.lock().unwrap().clone();
    if let Some((_, status)) = failing.iter().find(|(text, _)| wanted.contains(text)) {
        return StatusCode::from_u16(*status).unwrap().into_response();
    }
    let releases = catalogue.releases.lock().unwrap().clone();
    if query.contains_key("query") {
        let found: Vec<_> = releases
            .iter()
            .filter(|release| wanted.contains(release["title"].as_str().unwrap()))
            .map(|release| {
                let mut hit = release.clone();
                hit.as_object_mut().unwrap().remove("media");
                hit["track-count"] =
                    serde_json::json!(release["media"][0]["tracks"].as_array().unwrap().len());
                hit
            })
            .collect();
        return axum::Json(serde_json::json!({ "releases": found })).into_response();
    }
    match releases.iter().find(|release| {
        [&release["id"], &release["answers-to"]]
            .iter()
            .filter_map(|id| id.as_str())
            .any(|id| wanted.ends_with(id))
    }) {
        Some(release) => axum::Json(release.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// An artist as MusicBrainz answers one: a group from Aberdeen, 1987 to 1994.
/// `n` is the identifier a release of [`release`] numbered `n - 900` credits.
pub(super) fn artist(n: u32, name: &str, disambiguation: &str) -> serde_json::Value {
    serde_json::json!({
        "id": mbid(n),
        "score": 100,
        "name": name,
        "disambiguation": disambiguation,
        "type": "Group",
        "country": "US",
        "area": {"name": "Aberdeen"},
        "life-span": {"begin": "1987", "end": "1994-04-05"},
        "genres": [{"name": "grunge", "count": 9}, {"name": "alternative rock", "count": 5}],
    })
}

pub(super) fn mbid(n: u32) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// A release as MusicBrainz answers one: a 2011 edition of a 1991 record.
pub(super) fn release(n: u32, title: &str, artist: &str, titles: &[&str]) -> serde_json::Value {
    let tracks: Vec<_> = titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            serde_json::json!({
                "id": mbid(n * 1000 + index as u32),
                "position": index + 1,
                "title": title,
                "length": LENGTH,
                "recording": {"id": mbid(n * 1000 + 500 + index as u32), "title": title},
            })
        })
        .collect();
    serde_json::json!({
        "id": mbid(n),
        "title": title,
        "date": "2011-09-27",
        "country": "DE",
        "artist-credit": [{"name": artist, "artist": {"id": mbid(n + 900), "name": artist}}],
        "release-group": {
            "id": mbid(n + 800),
            "title": title,
            "first-release-date": "1991-09-24",
            "genres": [{"name": "grunge", "count": 9}, {"name": "alternative rock", "count": 5}],
        },
        "media": [{"position": 1, "tracks": tracks}],
    })
}

pub(super) struct Shelf {
    pub(super) state: waveflow_server::AppState,
    pub(super) owner: Uuid,
    pub(super) token: String,
    pub(super) catalogue: Catalogue,
    pub(super) config: waveflow_server::Config,
    /// Where the fake MusicBrainz listens.
    pub(super) base: String,
    rows: std::cell::Cell<usize>,
    moments: std::cell::Cell<i64>,
    _temp: tempfile::TempDir,
}

/// One album of a test library.
pub(super) struct Record<'a> {
    pub(super) title: &'a str,
    pub(super) artist: &'a str,
    /// The release its files name.
    pub(super) tagged: Option<String>,
    pub(super) titles: &'a [&'a str],
}

/// An instance whose operator set `WAVEFLOW_MUSICBRAINZ` to `enrichment` and
/// `WAVEFLOW_WORKERS` to `workers`, on the fake MusicBrainz.
pub(super) async fn instance(enrichment: bool, workers: bool) -> Shelf {
    instance_set(|config| {
        config.musicbrainz.enabled = enrichment;
        config.workers.enabled = workers;
    })
    .await
}

/// The same with the settings `set` writes.
pub(super) async fn instance_set(set: impl FnOnce(&mut waveflow_server::Config)) -> Shelf {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    set(&mut config);
    let state = waveflow_server::initialize(&config).await.unwrap();
    let catalogue = Catalogue {
        releases: Arc::default(),
        failing: Arc::default(),
        asked: Arc::default(),
        gate: Arc::new(Semaphore::new(10_000)),
        covers: Arc::default(),
        covers_asked: Arc::default(),
        cover_agents: Arc::default(),
        cover_host: Arc::default(),
        artists: Arc::default(),
        artists_asked: Arc::default(),
    };
    let router = Router::new()
        .fallback(get(serve))
        .with_state(catalogue.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    ask_at(&state, &base);
    let (owner, token) = support::admin_with_api_token(&state, "mb-owner").await;
    Shelf {
        state,
        owner,
        token,
        catalogue,
        config,
        base,
        rows: std::cell::Cell::new(0),
        moments: std::cell::Cell::new(now_ms()),
        _temp: temp,
    }
}

/// Points the server at the fake MusicBrainz listening at `base`.
fn ask_at(state: &waveflow_server::AppState, base: &str) {
    state.services.use_musicbrainz(
        MusicBrainz::with_base(
            &MusicBrainzSettings {
                enabled: true,
                ..MusicBrainzSettings::off()
            },
            base,
            Duration::ZERO,
            Duration::from_millis(1),
        )
        .unwrap(),
    );
}

impl Shelf {
    /// Starts the server again on the same data, with the settings `set` writes.
    pub(super) async fn restart(&mut self, set: impl FnOnce(&mut waveflow_server::Config)) {
        set(&mut self.config);
        self.state = waveflow_server::initialize(&self.config).await.unwrap();
        ask_at(&self.state, &self.base);
    }

    pub(super) async fn library(&self, name: &str, records: &[Record<'_>]) -> Uuid {
        let root = self.config.data_dir.join(name);
        std::fs::create_dir_all(&root).unwrap();
        let library = self
            .state
            .db
            .create_library(
                self.owner,
                name,
                &std::fs::canonicalize(&root).unwrap(),
                LibraryVisibility::Private,
                // One after the other, whatever the clock's grain: the pass
                // takes libraries, and their albums, in the order they came.
                self.next_moment(),
            )
            .await
            .unwrap();
        for record in records {
            for (index, title) in record.titles.iter().enumerate() {
                self.add(library, record, title, index as i64 + 1).await;
            }
            sqlx::query("UPDATE album SET created_at = ? WHERE library_id = ? AND title = ?")
                .bind(self.next_moment())
                .bind(library.to_string())
                .bind(record.title)
                .execute(self.state.db.pool())
                .await
                .unwrap();
        }
        library
    }

    fn next_moment(&self) -> i64 {
        self.moments.replace(self.moments.get() + 1)
    }

    /// One more track of `record`, as a scan finding its file would add it.
    pub(super) async fn add(&self, library: Uuid, record: &Record<'_>, title: &str, number: i64) {
        self.add_as(library, record, title, number, |_| {}).await;
    }

    /// The same, with what `set` says of the file.
    pub(super) async fn add_as(
        &self,
        library: Uuid,
        record: &Record<'_>,
        title: &str,
        number: i64,
        set: impl FnOnce(&mut waveflow_server::storage::catalog::CatalogTrackInput),
    ) {
        let row = self.rows.replace(self.rows.get() + 1);
        let db = &self.state.db;
        let scan = db
            .create_scan_job(library, Some(self.owner), "manual")
            .await
            .unwrap();
        db.start_scan_job(scan, 1, false).await.unwrap();
        let mut input = support::browse_input(
            row,
            title,
            record.title,
            record.artist,
            Some(number),
            Some(1),
        );
        input.musicbrainz_release_id = record.tagged.clone();
        input.year = None;
        input.genre = None;
        set(&mut input);
        db.apply_catalog_track(library, scan, &input, None, false)
            .await
            .unwrap();
        db.consolidate_catalog_derivations(library).await.unwrap();
        db.finish_scan_job(scan, 0).await.unwrap();
    }

    pub(super) async fn enrol(&self, library: Uuid) {
        self.state
            .services
            .set_library_enrichment(self.owner, library, true)
            .await
            .unwrap();
    }

    pub(super) async fn pass(&self) -> EnrichmentPass {
        self.state.services.enrich_due_albums().await.unwrap()
    }

    pub(super) async fn decisions(&self, library: Uuid) -> Vec<EnrichmentAlbum> {
        self.state
            .services
            .enrichment_albums(self.owner, library, None, BrowsePage::default())
            .await
            .unwrap()
    }

    pub(super) async fn decision(&self, library: Uuid, title: &str) -> EnrichmentAlbum {
        let decisions = self.decisions(library).await;
        decisions
            .into_iter()
            .find(|album| album.title == title)
            .unwrap_or_else(|| panic!("no decision on {title}"))
    }

    pub(super) async fn track(&self, title: &str) -> Uuid {
        let id: String = sqlx::query_scalar("SELECT id FROM track WHERE title = ?")
            .bind(title)
            .fetch_one(self.state.db.pool())
            .await
            .unwrap();
        id.parse().unwrap()
    }

    pub(super) async fn retitle(&self, track: Uuid, title: &str) {
        self.state
            .services
            .set_track_metadata(
                self.owner,
                track,
                TrackMetadataPatch {
                    title: Some(Some(title.into())),
                    ..TrackMetadataPatch::default()
                },
                None,
            )
            .await
            .unwrap();
    }
}

pub(super) fn nevermind() -> Record<'static> {
    Record {
        title: "Nevermind",
        artist: "Nirvana",
        tagged: None,
        titles: &["In Bloom", "Lithium", "Polly"],
    }
}
