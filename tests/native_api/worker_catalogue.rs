//! A fake MusicBrainz for the worker tests: approving a release job reads its
//! edition from MusicBrainz (RFC-033, step 3), so the jobs fixture points the
//! server's client at this listener instead of musicbrainz.org.
//!
//! By default, release `0x2000 + n` is an edition of group `0x1000 + n` with
//! two tracks, and any other identifier is unknown. A test sets its own answer
//! for a release with [`Catalogue::set`].

use super::*;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use waveflow_server::config::MusicBrainzSettings;
use waveflow_server::remote::musicbrainz::MusicBrainz;

/// What the fake answers for one release.
#[derive(Clone)]
pub(super) enum Reply {
    Release(serde_json::Value),
    Status(u16),
}

#[derive(Clone, Default)]
pub(super) struct Catalogue {
    replies: Arc<Mutex<HashMap<uuid::Uuid, Reply>>>,
    asked: Arc<AtomicUsize>,
}

impl Catalogue {
    /// Starts the fake and gives the server a client sent to it.
    pub async fn start(state: &waveflow_server::AppState) -> Self {
        let catalogue = Self::default();
        let router = axum::Router::new()
            .fallback(axum::routing::get(answer))
            .with_state(catalogue.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let settings = MusicBrainzSettings {
            enabled: true,
            ..MusicBrainzSettings::off()
        };
        state.services.use_musicbrainz(
            MusicBrainz::with_base(
                &settings,
                &format!("http://{address}"),
                std::time::Duration::ZERO,
                std::time::Duration::from_millis(20),
            )
            .unwrap(),
        );
        catalogue
    }

    /// What the fake answers for `release` from now on.
    pub fn set(&self, release: uuid::Uuid, reply: Reply) {
        self.replies.lock().unwrap().insert(release, reply);
    }

    /// How many requests the fake has been sent.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

/// The MusicBrainz track identifier of the default editions' track `n`.
pub(super) fn track(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(0x4000 + n)
}

/// A release as MusicBrainz answers it, in `group`, with one medium of the
/// tracks given as (track identifier, recording identifier, title).
pub(super) fn release_json(
    release: uuid::Uuid,
    group: uuid::Uuid,
    tracks: &[(uuid::Uuid, uuid::Uuid, String)],
) -> serde_json::Value {
    let tracks: Vec<_> = tracks
        .iter()
        .enumerate()
        .map(|(index, (id, recording, title))| {
            serde_json::json!({
                "id": id,
                "position": index + 1,
                "title": title,
                "length": 200_000,
                "recording": {"id": recording, "title": title},
            })
        })
        .collect();
    serde_json::json!({
        "id": release,
        "title": "Fixture Album",
        "artist-credit": [
            {"name": "Fixture Artist", "joinphrase": " & ", "artist": {"id": uuid::Uuid::from_u128(0x6001), "name": "Fixture Artist"}},
            {"name": "Guest", "artist": {"id": uuid::Uuid::from_u128(0x6002), "name": "Guest"}},
        ],
        "release-group": {"id": group, "title": "Fixture Album"},
        "media": [{"position": 1, "tracks": tracks}],
    })
}

/// The default answer for `release`, when it is one of the fixture's.
fn default_release(release: uuid::Uuid) -> Option<serde_json::Value> {
    let n = release
        .as_u128()
        .checked_sub(0x2000)
        .filter(|n| *n < 0x1000)?;
    Some(release_json(
        release,
        uuid::Uuid::from_u128(0x1000 + n),
        &[
            (track(1), uuid::Uuid::from_u128(0x3001), "One".into()),
            (track(2), uuid::Uuid::from_u128(0x3002), "Two".into()),
        ],
    ))
}

async fn answer(
    axum::extract::State(catalogue): axum::extract::State<Catalogue>,
    uri: axum::http::Uri,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    catalogue.asked.fetch_add(1, Ordering::SeqCst);
    let Some(release) = uri
        .path()
        .rsplit('/')
        .next()
        .and_then(|id| id.parse::<uuid::Uuid>().ok())
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let reply = catalogue.replies.lock().unwrap().get(&release).cloned();
    match reply.or_else(|| default_release(release).map(Reply::Release)) {
        Some(Reply::Release(body)) => axum::Json(body).into_response(),
        Some(Reply::Status(code)) => StatusCode::from_u16(code).unwrap().into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
