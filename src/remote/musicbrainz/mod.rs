//! The MusicBrainz client this server enriches its libraries with (RFC-032
//! decision 3).
//!
//! **The core's client, built by this server.** The search, the lookups, the
//! pacing and the retries are `waveflow-core`'s `MusicBrainzClient`, so the
//! engine that decides (RFC-032 decision 1) calls the same code the desktop
//! does. What this module chooses is how it is built:
//!
//! - **This server's name.** The core's own agent names the desktop; the
//!   server says `WaveFlowServer/<version>` with its repository, the shape the
//!   radio directory already sends, so it never claims to be the desktop.
//! - **The server's outbound client** (`remote::outbound`): no proxy read from
//!   the environment, no redirect followed. MusicBrainz's API does not
//!   redirect; the Cover Art Archive does, and its covers are fetched another
//!   way (RFC-032 decision 7).
//! - **One pacer for the process.** [`MIN_INTERVAL`] between two requests,
//!   whoever sends them: every library, every pass and every review action
//!   share the one [`MusicBrainz`] built at boot, and the Cover Art Archive
//!   client will share its pacer, so twenty libraries are enriched at the
//!   pace of one.
//! - **One request's deadline, not the call's.** A call paces and may retry
//!   up to four times after the service's `Retry-After`; a deadline around it
//!   would count those waits. Each request is bounded by
//!   `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS` on its own.
//!
//! **Off unless an operator sets `WAVEFLOW_MUSICBRAINZ`**: disabled, every
//! call returns [`MusicBrainzError::Off`] having sent nothing. Nothing about a
//! request is logged: its query is a library's titles.

use std::{sync::Arc, time::Duration};

use waveflow_core::metadata::musicbrainz::{
    ArtistSummary, MusicBrainzClient, Pacer, Release, ReleaseSummary,
};
use waveflow_core::metadata::LookupError;

use crate::config::MusicBrainzSettings;
use crate::remote::portrait::{AddressPolicy, Portrait};

mod cover;

pub use cover::{CoverUnanswered, COVER_ART_URL};

pub use waveflow_core::metadata::musicbrainz::MIN_INTERVAL;

/// The web service's address. A constant: [`MusicBrainz::with_base`] is the
/// test suite's seam, and nothing else names another.
pub const BASE_URL: &str = "https://musicbrainz.org/ws/2";

/// What MusicBrainz asks a client to send: the application, its version, and
/// a way to reach whoever runs it.
pub const USER_AGENT: &str = concat!(
    "WaveFlowServer/",
    env!("CARGO_PKG_VERSION"),
    " ( https://github.com/InstaZDLL/waveflow-server )"
);

/// The first wait after a throttled answer that names no `Retry-After`; it
/// doubles on each attempt. The core's own default.
const RETRY_FLOOR: Duration = Duration::from_secs(2);

/// Why MusicBrainz gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MusicBrainzError {
    /// `WAVEFLOW_MUSICBRAINZ` is off.
    #[error("the MusicBrainz enrichment is off")]
    Off,
    /// The service refused what was asked, and asking again will not change
    /// it: a query it calls malformed (`400`, `413`, `414`, `422`) or an
    /// answer past the size ceiling. It belongs to the album that was asked
    /// about, which is recorded as having no match.
    #[error("MusicBrainz refused the request")]
    Refused,
    /// The service could not answer: unreachable, throttled past every retry,
    /// another error status, or an answer that is not the JSON expected. The
    /// same for every album — a block, a change of format, an outage — so it
    /// never marks one unmatched; five in a row end a pass.
    #[error("MusicBrainz could not be reached")]
    Unreached,
}

impl From<LookupError> for MusicBrainzError {
    fn from(error: LookupError) -> Self {
        if is_refusal(&error) {
            Self::Refused
        } else {
            Self::Unreached
        }
    }
}

/// Whether a failure belongs to what was asked rather than to the service:
/// the desktop's rule, deliberately narrow. A `403`, a `401` or an answer that
/// no longer parses is the same for every album, and reading it as "this
/// album has no match" would mark a whole library unmatched for a month.
pub fn is_refusal(error: &LookupError) -> bool {
    match error {
        LookupError::TooLarge { .. } => true,
        LookupError::Status { status } => matches!(status, 400 | 413 | 414 | 422),
        LookupError::Decode(_) | LookupError::Refused { .. } | LookupError::Http(_) => false,
    }
}

/// The client, or nothing when the enrichment is off. Cheap to clone:
/// everything is behind one `Arc`, the pacer included.
#[derive(Clone, Default)]
pub struct MusicBrainz {
    engine: Option<Arc<Engine>>,
}

struct Engine {
    client: MusicBrainzClient,
    pacer: Arc<Pacer>,
    covers: cover::CoverArt,
}

impl MusicBrainz {
    /// The enrichment switched off.
    pub fn disabled() -> Self {
        Self { engine: None }
    }

    /// The client `settings` describe, for the public service.
    pub fn new(settings: &MusicBrainzSettings) -> anyhow::Result<Self> {
        Self::build(
            settings,
            BASE_URL,
            (COVER_ART_URL, AddressPolicy::Public),
            MIN_INTERVAL,
            RETRY_FLOOR,
        )
    }

    /// [`Self::new`], sent to `base_url` and paced at `interval`, retrying
    /// after `retry_floor` when a throttled answer names no wait: the test
    /// suite's own listener, which is the only reason this exists. The covers
    /// of the Cover Art Archive are asked of the same listener.
    pub fn with_base(
        settings: &MusicBrainzSettings,
        base_url: &str,
        interval: Duration,
        retry_floor: Duration,
    ) -> anyhow::Result<Self> {
        // The same listener for the covers, which is why loopback is let in.
        Self::build(
            settings,
            base_url,
            (base_url, AddressPolicy::AllowLoopback),
            interval,
            retry_floor,
        )
    }

    fn build(
        settings: &MusicBrainzSettings,
        base_url: &str,
        covers: (&str, AddressPolicy),
        interval: Duration,
        retry_floor: Duration,
    ) -> anyhow::Result<Self> {
        if !settings.enabled {
            return Ok(Self::disabled());
        }
        settings.validate()?;
        let http = crate::remote::outbound::builder(settings.request_timeout)
            .timeout(settings.request_timeout)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|_| anyhow::anyhow!("the outbound client could not be built"))?;
        let pacer = Arc::new(Pacer::new(interval));
        Ok(Self {
            engine: Some(Arc::new(Engine {
                client: MusicBrainzClient::with_http(http, base_url, pacer.clone(), retry_floor),
                covers: cover::CoverArt::new(
                    covers.0,
                    covers.1,
                    settings.request_timeout,
                    pacer.clone(),
                )?,
                pacer,
            })),
        })
    }

    /// The front cover of a release, or of its release group when the
    /// pressing has none, from the Cover Art Archive (RFC-032 decision 7).
    /// `Ok(None)` when the archive has none this server can keep.
    pub async fn front_cover(
        &self,
        release: &str,
        group: Option<&str>,
    ) -> Result<Option<Portrait>, MusicBrainzError> {
        self.engine()?
            .covers
            .front(release, group)
            .await
            .map_err(|CoverUnanswered| MusicBrainzError::Unreached)
    }

    pub fn is_enabled(&self) -> bool {
        self.engine.is_some()
    }

    fn engine(&self) -> Result<&Arc<Engine>, MusicBrainzError> {
        self.engine.as_ref().ok_or(MusicBrainzError::Off)
    }

    /// The core's client, for the parts of its engine that take one
    /// (`enrichment::resolve`). Its errors are the core's; [`MusicBrainzError`]
    /// reads them.
    pub fn client(&self) -> Result<&MusicBrainzClient, MusicBrainzError> {
        Ok(&self.engine()?.client)
    }

    /// The pacer every request of this process waits on, for a client of the
    /// Cover Art Archive to share (RFC-032 decision 3).
    pub fn pacer(&self) -> Result<Arc<Pacer>, MusicBrainzError> {
        Ok(self.engine()?.pacer.clone())
    }

    /// One release with its tracklist, credits and release group. `Ok(None)`
    /// when the service does not know it, or `mbid` is not an identifier at
    /// all, in which case nothing is sent.
    pub async fn release(&self, mbid: &str) -> Result<Option<Release>, MusicBrainzError> {
        Ok(self.client()?.get_release(mbid).await?)
    }

    /// Releases named like `title` by `artist`, in the service's relevance
    /// order: a phrase search, then the same words as loose terms when the
    /// phrase finds nothing.
    pub async fn search_releases(
        &self,
        title: &str,
        artist: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ReleaseSummary>, MusicBrainzError> {
        Ok(self.client()?.search_releases(title, artist, limit).await?)
    }

    /// Artists named like `name`, in the service's relevance order.
    pub async fn search_artists(
        &self,
        name: &str,
        limit: u32,
    ) -> Result<Vec<ArtistSummary>, MusicBrainzError> {
        Ok(self.client()?.search_artists(name, limit).await?)
    }

    /// One artist with its genres. `Ok(None)` as [`Self::release`].
    pub async fn artist(&self, mbid: &str) -> Result<Option<ArtistSummary>, MusicBrainzError> {
        Ok(self.client()?.get_artist(mbid).await?)
    }
}

#[cfg(test)]
mod tests;
