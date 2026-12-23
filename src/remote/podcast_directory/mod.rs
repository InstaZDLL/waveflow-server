//! The podcast directory: shows found by name or on a chart rather than by a
//! feed address somebody pasted (RFC-034).
//!
//! The directory is iTunes', and the addresses asked and the reading of their
//! answers are `waveflow_core::podcast::directory`'s: nothing of either is
//! written again here. What this module holds is what a server adds to them.
//!
//! - **One host, and no redirect.** Every question goes to
//!   [`DIRECTORY_HOST`] through the outbound client, which follows none, so an
//!   answer that points elsewhere is a failure.
//! - **One budget for the process.** The directory counts requests by the
//!   address they come from, and the server has one: [`Slots`] lets
//!   [`Limits::requests_per_minute`] through in any minute, and a question
//!   waits [`Limits::slot_wait`] for its turn before it gives up without
//!   having contacted anybody.
//! - **A short memory, and nothing on disk.** A chart, a search, a failure,
//!   the shows that were listed and their pictures are kept for a while in
//!   this process; a restart forgets all of it.
//! - **A question outlives who asked it.** A search or a chart runs in a task
//!   of its own, which the requests wait on: a request that goes away cancels
//!   nothing, since the slot is spent either way, and two requests for the
//!   same thing wait on the same task.
//!
//! Who may ask, and how often each account may, is not decided here: see
//! `src/services/podcasts/directory.rs`.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use futures_util::future::{BoxFuture, FutureExt, Shared};
use tokio::time::Instant;
use waveflow_core::podcast::directory::{
    chart_url, lookup_url, parse_chart, parse_search, search_url, DirectoryShow,
    MAX_DIRECTORY_BYTES,
};

use crate::remote::podcast::FetchPolicy;

/// The directory's host. The addresses the core builds are on it.
pub const DIRECTORY_HOST: &str = "https://itunes.apple.com";

/// The directory's image host is any name under this one. The core keeps any
/// https address a listing names for a picture; the server fetches this
/// family's and no other, so a listing cannot name a third party for the
/// server to call.
pub const IMAGE_HOST_SUFFIX: &str = ".mzstatic.com";

/// What the image host is told is asking, as the outbound client says it.
const AGENT: &str = concat!("WaveFlowServer/", env!("CARGO_PKG_VERSION"));

/// The bounds the directory is asked and remembered under (RFC-034 decisions
/// 2, 5 and 9). The figures are [`Limits::default`]'s; they are fields so
/// that a test can shorten a wait or narrow a budget, not settings.
#[derive(Debug, Clone)]
pub struct Limits {
    /// How many requests reach the directory in any [`Limits::slot_window`].
    pub requests_per_minute: usize,
    /// The minute of [`Limits::requests_per_minute`].
    pub slot_window: Duration,
    /// How long a request waits for a slot before it gives up.
    pub slot_wait: Duration,
    /// One request to the directory, headers and body.
    pub request_timeout: Duration,
    pub chart_ttl: Duration,
    pub search_ttl: Duration,
    /// How long a failure is remembered, and how long a chart's lookup that
    /// failed is left alone before it is tried again.
    pub failure_ttl: Duration,
    /// How many searches are kept, the oldest leaving first.
    pub searches_kept: usize,
    /// How many shows are remembered apart from the answers that listed
    /// them; and how many pictures are held, absences included.
    pub shows_remembered: usize,
    /// How many pictures are fetched at once.
    pub pictures_at_once: usize,
    /// The largest picture kept, and how much they may weigh together.
    pub picture_bytes: usize,
    pub pictures_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            requests_per_minute: 15,
            slot_window: Duration::from_secs(60),
            slot_wait: Duration::from_secs(5),
            request_timeout: Duration::from_secs(10),
            chart_ttl: Duration::from_secs(6 * 60 * 60),
            search_ttl: Duration::from_secs(10 * 60),
            failure_ttl: Duration::from_secs(60),
            searches_kept: 64,
            shows_remembered: 2_000,
            pictures_at_once: 4,
            picture_bytes: 1024 * 1024,
            pictures_bytes: 32 * 1024 * 1024,
        }
    }
}

/// Why the directory gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryError {
    /// Podcasts are off: nobody was contacted.
    Off,
    /// No slot came free in time: nobody was contacted.
    Busy,
    /// The directory did not answer, refused, or answered something that
    /// could not be read.
    Unreached,
}

/// One show of an answer.
#[derive(Debug, Clone)]
pub struct Listed {
    pub show: DirectoryShow,
    /// Whether a search or a lookup answered for it. A chart alone says
    /// neither whether a show is explicit nor how many episodes it has, and
    /// the core reads both as `false` and none: without this, a chart whose
    /// lookup failed would call every show clean.
    pub detailed: bool,
    /// When the directory said its picture: for a chart's show, when the
    /// chart was fetched, or when a later lookup gave the one it lacked.
    drawn: Instant,
}

/// A search's or a chart's shows, in the directory's order.
#[derive(Debug, Clone)]
pub struct Listing {
    pub shows: Vec<Listed>,
    /// When the directory said it: what a show is remembered by is never
    /// taken from an answer older than the one that last described it.
    learned: Instant,
}

/// Whether pictures are fetched, and under which rules: the remote artwork
/// settings, since a show's picture is one more image from another host.
#[derive(Debug, Clone, Copy)]
pub struct PictureRules {
    pub enabled: bool,
    pub policy: FetchPolicy,
}

/// A show's picture, as it is served.
#[derive(Debug)]
pub struct Picture {
    pub bytes: Vec<u8>,
    /// `jpg`, `png` or `webp`, from the bytes.
    pub format: &'static str,
}

/// Why a picture was not served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    /// The show is not one this server remembers, names no picture on the
    /// directory's image host, or its picture could not be fetched.
    Missing,
    /// Four are being fetched already and none finished in time.
    Busy,
}

/// The directory, or nothing while podcasts are off. Cheap to clone.
#[derive(Clone, Default)]
pub struct PodcastDirectory {
    engine: Option<Arc<Engine>>,
}

type Flight = Shared<BoxFuture<'static, Result<Arc<Listing>, DirectoryError>>>;

struct Engine {
    http: reqwest::Client,
    country: String,
    /// The test suite's listener, asked in place of [`DIRECTORY_HOST`] and of
    /// the image host; `None` in production.
    host: Option<url::Url>,
    limits: Limits,
    pictures: PictureRules,
    slots: Slots,
    charts: Mutex<HashMap<String, Chart>>,
    searches: Mutex<HashMap<String, (Instant, Arc<Listing>)>>,
    failures: Mutex<HashMap<String, Instant>>,
    flights: Mutex<HashMap<String, Flight>>,
    shows: Mutex<Remembered>,
    kept_pictures: Mutex<Pictures>,
    picture_permits: tokio::sync::Semaphore,
}

/// A chart as it is kept: for its six hours whether or not its lookup
/// answered, with the lookup alone tried again.
#[derive(Clone)]
struct Chart {
    stored: Instant,
    listing: Arc<Listing>,
    /// Whether the lookup answered.
    complete: bool,
    lookup_at: Instant,
}

impl PodcastDirectory {
    /// The directory while podcasts are off.
    pub fn disabled() -> Self {
        Self { engine: None }
    }

    /// The directory of `country`'s storefront.
    pub fn new(country: &str, limits: Limits, pictures: PictureRules) -> anyhow::Result<Self> {
        Self::build(country, limits, pictures, None)
    }

    /// [`Self::new`], with every request sent to `host`: the test suite's own
    /// listener, which is the only reason this exists.
    pub fn with_host(
        country: &str,
        limits: Limits,
        pictures: PictureRules,
        host: &str,
    ) -> anyhow::Result<Self> {
        let host = url::Url::parse(host).map_err(|_| anyhow::anyhow!("not an address"))?;
        Self::build(country, limits, pictures, Some(host))
    }

    fn build(
        country: &str,
        limits: Limits,
        pictures: PictureRules,
        host: Option<url::Url>,
    ) -> anyhow::Result<Self> {
        let http = crate::remote::outbound::client(limits.request_timeout)
            .map_err(|_| anyhow::anyhow!("the outbound client could not be built"))?;
        Ok(Self {
            engine: Some(Arc::new(Engine {
                http,
                country: country.to_owned(),
                host,
                slots: Slots::new(limits.requests_per_minute, limits.slot_window),
                picture_permits: tokio::sync::Semaphore::new(limits.pictures_at_once),
                limits,
                pictures,
                charts: Mutex::default(),
                searches: Mutex::default(),
                failures: Mutex::default(),
                flights: Mutex::default(),
                shows: Mutex::default(),
                kept_pictures: Mutex::default(),
            })),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.engine.is_some()
    }

    fn engine(&self) -> Result<&Arc<Engine>, DirectoryError> {
        self.engine.as_ref().ok_or(DirectoryError::Off)
    }

    /// What this server holds for `term` without asking: the search, or the
    /// failure it met less than a minute ago. `None` when answering means
    /// asking the directory.
    pub fn kept_search(&self, term: &str) -> Option<Result<Arc<Listing>, DirectoryError>> {
        let engine = match self.engine() {
            Ok(engine) => engine,
            Err(error) => return Some(Err(error)),
        };
        if let Some(listing) = engine.kept_search(term) {
            engine.remember_listing(&listing);
            return Some(Ok(listing));
        }
        engine
            .failed(&search_key(term))
            .then_some(Err(DirectoryError::Unreached))
    }

    /// The shows `term` finds. `term` is one the core's `search_term` made.
    pub async fn search(&self, term: &str) -> Result<Arc<Listing>, DirectoryError> {
        if let Some(kept) = self.kept_search(term) {
            return kept;
        }
        let engine = self.engine()?;
        let term = term.to_owned();
        let work = Arc::clone(engine);
        engine
            .fly(search_key(&term), async move { work.search(&term).await })
            .await
    }

    /// What this server holds for the chart without asking; see
    /// [`Self::kept_search`]. A chart whose lookup failed is held only while
    /// the lookup is not due again.
    pub fn kept_chart(&self, genre: Option<u32>) -> Option<Result<Arc<Listing>, DirectoryError>> {
        let engine = match self.engine() {
            Ok(engine) => engine,
            Err(error) => return Some(Err(error)),
        };
        let key = chart_key(genre);
        match engine.live_chart(&key) {
            Some(chart) if chart.settled(&engine.limits) => {
                engine.remember_listing(&chart.listing);
                Some(Ok(chart.listing))
            }
            Some(_) => None,
            None => engine
                .failed(&key)
                .then_some(Err(DirectoryError::Unreached)),
        }
    }

    /// The country's chart, or one genre's. `genre` is one of the core's.
    pub async fn chart(&self, genre: Option<u32>) -> Result<Arc<Listing>, DirectoryError> {
        if let Some(kept) = self.kept_chart(genre) {
            return kept;
        }
        let engine = self.engine()?;
        let work = Arc::clone(engine);
        engine
            .fly(chart_key(genre), async move { work.chart(genre).await })
            .await
    }

    /// The feed this server remembers for the show `id`, from a search or a
    /// lookup that listed it.
    pub fn remembered_feed(&self, id: u64) -> Option<String> {
        let engine = self.engine.as_ref()?;
        lock(&engine.shows).feed(id)
    }

    /// The show `id` as the directory holds it now; `None` when it has no
    /// such show. Asked every time, and remembered.
    pub async fn look_up(&self, id: u64) -> Result<Option<DirectoryShow>, DirectoryError> {
        let engine = self.engine()?;
        let bytes = engine.ask(lookup_url(&[id], &engine.country)).await?;
        let shows = parse_search(&bytes).map_err(|_| DirectoryError::Unreached)?;
        let show = shows.into_iter().find(|show| show.id == id);
        if let Some(show) = &show {
            let now = Instant::now();
            engine.remember(std::slice::from_ref(show), now, now);
        }
        Ok(show)
    }

    /// Whether [`Self::picture`] has something to try for `show`.
    pub fn pictured(&self, show: &DirectoryShow) -> bool {
        self.engine.as_ref().is_some_and(|engine| {
            engine.pictures.enabled && show.artwork_url.as_deref().is_some_and(on_image_host)
        })
    }

    /// The picture of the show `id`, which this server must remember having
    /// listed: the route that serves it cannot be aimed at an address.
    pub async fn picture(&self, id: u64) -> Result<Arc<Picture>, PictureError> {
        let engine = self.engine.as_ref().ok_or(PictureError::Missing)?;
        engine.picture(id).await
    }
}

impl Chart {
    /// Whether nothing is left to ask for this chart for now.
    fn settled(&self, limits: &Limits) -> bool {
        self.complete || self.lookup_at.elapsed() < limits.failure_ttl
    }
}

impl Engine {
    /// The task every request for `key` waits on: the one already running, or
    /// a new one doing `work`. The task is detached, so it ends whoever is
    /// still waiting, and what it found is kept by `work` itself.
    fn fly(
        self: &Arc<Self>,
        key: String,
        work: impl std::future::Future<Output = Result<Arc<Listing>, DirectoryError>> + Send + 'static,
    ) -> Flight {
        // Held from the look to the insert, and the task takes it to remove
        // its entry: a task cannot finish before its flight is listed.
        let mut flights = lock(&self.flights);
        if let Some(flight) = flights.get(&key) {
            return flight.clone();
        }
        let engine = Arc::clone(self);
        let landed = key.clone();
        let task = tokio::spawn(async move {
            let result = work.await;
            if matches!(result, Err(DirectoryError::Unreached)) {
                engine.fail(landed.clone());
            }
            lock(&engine.flights).remove(&landed);
            result
        });
        let engine = Arc::clone(self);
        let aborted = key.clone();
        let flight = async move {
            match task.await {
                Ok(result) => result,
                // The task ended without landing: its entry is still listed,
                // and would answer every later request with this failure.
                Err(_) => {
                    lock(&engine.flights).remove(&aborted);
                    engine.fail(aborted);
                    Err(DirectoryError::Unreached)
                }
            }
        }
        .boxed()
        .shared();
        flights.insert(key, flight.clone());
        flight
    }

    /// Remembers that `key` failed, and forgets the failures whose minute is
    /// over: a directory that is down while accounts search for different
    /// things would otherwise leave one entry a term for good.
    fn fail(&self, key: String) {
        let mut failures = lock(&self.failures);
        let ttl = self.limits.failure_ttl;
        failures.retain(|_, at| at.elapsed() < ttl);
        failures.insert(key, Instant::now());
    }

    /// Keeps the shows of a listing answered from memory remembered for as
    /// long as it is answered: a chart is kept six hours, and its shows must
    /// not leave the record while it is still being read. They are
    /// remembered as of the moment the listing was given, so reading an old
    /// one again takes nothing from what a later answer said.
    fn remember_listing(&self, listing: &Listing) {
        let mut remembered = lock(&self.shows);
        for listed in &listing.shows {
            remembered.put(
                &listed.show,
                listing.learned,
                listed.drawn,
                self.limits.shows_remembered,
            );
        }
    }

    /// Whether `key` failed less than [`Limits::failure_ttl`] ago.
    fn failed(&self, key: &str) -> bool {
        let mut failures = lock(&self.failures);
        match failures.get(key) {
            Some(at) if at.elapsed() < self.limits.failure_ttl => true,
            Some(_) => {
                failures.remove(key);
                false
            }
            None => false,
        }
    }

    fn kept_search(&self, term: &str) -> Option<Arc<Listing>> {
        let mut searches = lock(&self.searches);
        match searches.get(term) {
            Some((stored, listing)) if stored.elapsed() < self.limits.search_ttl => {
                Some(Arc::clone(listing))
            }
            Some(_) => {
                searches.remove(term);
                None
            }
            None => None,
        }
    }

    async fn search(&self, term: &str) -> Result<Arc<Listing>, DirectoryError> {
        // A flight that landed between a caller's look and its own start has
        // already stored the answer.
        if let Some(kept) = self.kept_search(term) {
            return Ok(kept);
        }
        let bytes = self.ask(search_url(term, &self.country)).await?;
        let shows = parse_search(&bytes).map_err(|_| unreadable("search"))?;
        let learned = Instant::now();
        self.remember(&shows, learned, learned);
        let listing = Arc::new(Listing {
            learned,
            shows: shows
                .into_iter()
                .map(|show| Listed {
                    show,
                    detailed: true,
                    drawn: learned,
                })
                .collect(),
        });
        let mut searches = lock(&self.searches);
        let ttl = self.limits.search_ttl;
        searches.retain(|_, (stored, _)| stored.elapsed() < ttl);
        while searches.len() >= self.limits.searches_kept.max(1) {
            let Some(oldest) = searches
                .iter()
                .min_by_key(|(_, (stored, _))| *stored)
                .map(|(term, _)| term.clone())
            else {
                break;
            };
            searches.remove(&oldest);
        }
        searches.insert(term.to_owned(), (Instant::now(), Arc::clone(&listing)));
        Ok(listing)
    }

    fn live_chart(&self, key: &str) -> Option<Chart> {
        let mut charts = lock(&self.charts);
        match charts.get(key) {
            Some(chart) if chart.stored.elapsed() < self.limits.chart_ttl => Some(chart.clone()),
            Some(_) => {
                charts.remove(key);
                None
            }
            None => None,
        }
    }

    /// The chart and, when the directory answers it, the lookup that says
    /// what a chart does not: each show's feed, whether it is explicit, how
    /// many episodes it has. A chart whose lookup failed is a chart all the
    /// same, kept as long, and only its lookup is asked again.
    async fn chart(&self, genre: Option<u32>) -> Result<Arc<Listing>, DirectoryError> {
        let key = chart_key(genre);
        let kept = self.live_chart(&key);
        if let Some(chart) = kept.as_ref().filter(|chart| chart.settled(&self.limits)) {
            return Ok(Arc::clone(&chart.listing));
        }
        // A lookup tried again keeps the moment each picture was said.
        let drawn: HashMap<u64, Instant> = kept
            .iter()
            .flat_map(|chart| &chart.listing.shows)
            .map(|listed| (listed.show.id, listed.drawn))
            .collect();
        let (stored, mut shows) = match kept {
            Some(chart) => (
                chart.stored,
                chart
                    .listing
                    .shows
                    .iter()
                    .map(|listed| listed.show.clone())
                    .collect::<Vec<_>>(),
            ),
            None => {
                let bytes = self.ask(chart_url(&self.country, genre)).await?;
                (
                    Instant::now(),
                    parse_chart(&bytes).map_err(|_| unreadable("chart"))?,
                )
            }
        };
        let ids: Vec<u64> = shows.iter().map(|show| show.id).collect();
        let found: Option<HashMap<u64, DirectoryShow>> = if ids.is_empty() {
            Some(HashMap::new())
        } else {
            match self.ask(lookup_url(&ids, &self.country)).await {
                Ok(bytes) => match parse_search(&bytes) {
                    Ok(found) => Some(found.into_iter().map(|show| (show.id, show)).collect()),
                    Err(_) => {
                        let _ = unreadable("lookup");
                        None
                    }
                },
                Err(_) => None,
            }
        };
        let complete = found.is_some();
        let found = found.unwrap_or_default();
        let listed: Vec<Listed> = shows
            .drain(..)
            .map(|show| {
                let drawn = drawn.get(&show.id).copied().unwrap_or(stored);
                let looked_up = found.get(&show.id);
                detailed(show, drawn, looked_up, Instant::now())
            })
            .collect();
        // The feeds a lookup gave were said now; each picture when the
        // chart, or the lookup that gave it, did.
        let learned = if complete { Instant::now() } else { stored };
        let listing = Arc::new(Listing {
            shows: listed,
            learned,
        });
        self.remember_listing(&listing);
        lock(&self.charts).insert(
            key,
            Chart {
                stored,
                listing: Arc::clone(&listing),
                complete,
                lookup_at: Instant::now(),
            },
        );
        Ok(listing)
    }

    /// The body at `url`, one of the core's addresses, once a slot is free.
    async fn ask(&self, url: url::Url) -> Result<Vec<u8>, DirectoryError> {
        if !self.slots.take(self.limits.slot_wait).await {
            return Err(DirectoryError::Busy);
        }
        let target = match &self.host {
            None => url,
            Some(host) => moved_to(host, &url).ok_or(DirectoryError::Unreached)?,
        };
        let request = async {
            let response = self
                .http
                .get(target)
                .header(reqwest::header::ACCEPT, "application/json")
                .send()
                .await
                .map_err(|_| DirectoryError::Unreached)?;
            let status = response.status();
            if !status.is_success() {
                tracing::warn!(
                    subject = "podcast directory",
                    status = status.as_u16(),
                    "refused"
                );
                return Err(DirectoryError::Unreached);
            }
            crate::remote::outbound::read_bounded_body(response, MAX_DIRECTORY_BYTES)
                .await
                .map_err(|_| DirectoryError::Unreached)
        };
        tokio::time::timeout(self.limits.request_timeout, request)
            .await
            .unwrap_or(Err(DirectoryError::Unreached))
    }

    /// Remembers each show's feed and picture, apart from the answer that
    /// listed it: a list still on screen after its search left the memory
    /// keeps its pictures, and subscribing from it costs no lookup.
    fn remember(&self, shows: &[DirectoryShow], learned: Instant, drawn: Instant) {
        let mut remembered = lock(&self.shows);
        for show in shows {
            remembered.put(show, learned, drawn, self.limits.shows_remembered);
        }
    }

    fn picture_bounds(&self) -> PictureBounds {
        PictureBounds {
            absence: self.limits.failure_ttl,
            bytes: self.limits.pictures_bytes,
            entries: self.limits.shows_remembered,
        }
    }

    async fn picture(&self, id: u64) -> Result<Arc<Picture>, PictureError> {
        if !self.pictures.enabled {
            return Err(PictureError::Missing);
        }
        // The picture first: one already held is served whether or not the
        // show that named it is still remembered, unless the show now names
        // another.
        let named = lock(&self.shows).picture(id);
        let absence = self.limits.failure_ttl;
        if let Some(kept) = lock(&self.kept_pictures).get(id, named.as_deref(), absence) {
            return kept.ok_or(PictureError::Missing);
        }
        // Judged on the address the listing named, before any test listener
        // takes its place, and before a permit is waited for.
        if !named.as_deref().is_some_and(on_image_host) {
            return Err(PictureError::Missing);
        }
        let _permit = tokio::time::timeout(self.limits.slot_wait, self.picture_permits.acquire())
            .await
            .map_err(|_| PictureError::Busy)?
            .map_err(|_| PictureError::Busy)?;
        // Read again: while this one waited, another request may have
        // fetched it, and a listing may have named the show another picture,
        // which is then the one to fetch and the one to judge.
        let source = lock(&self.shows).picture(id).or(named);
        if let Some(kept) = lock(&self.kept_pictures).get(id, source.as_deref(), absence) {
            return kept.ok_or(PictureError::Missing);
        }
        let source = source
            .filter(|source| on_image_host(source))
            .ok_or(PictureError::Missing)?;
        let named = url::Url::parse(&source).map_err(|_| PictureError::Missing)?;
        let target = match &self.host {
            None => named,
            Some(host) => moved_to(host, &named).ok_or(PictureError::Missing)?,
        };
        let listener = self
            .host
            .as_ref()
            .and_then(|host| host.host_str().map(str::to_owned));
        let admits = move |host: &str| {
            on_image_host_name(host) || listener.as_deref().is_some_and(|name| name == host)
        };
        let fetched =
            crate::remote::portrait::fetch_among(&target, self.pictures.policy, &admits, AGENT)
                .await;
        let picture = match fetched {
            Ok(image) if image.bytes.len() <= self.limits.picture_bytes => {
                Some(Arc::new(Picture {
                    bytes: image.bytes,
                    format: image.format,
                }))
            }
            Ok(_) => {
                tracing::warn!(subject = "podcast directory", "picture over the ceiling");
                None
            }
            Err(refusal) => {
                tracing::warn!(subject = "podcast directory", reason = %refusal, "picture not fetched");
                None
            }
        };
        // What is held afterwards, which a fetch that failed beside one that
        // did not leaves as it was.
        lock(&self.kept_pictures)
            .put(id, &source, picture, self.picture_bounds())
            .ok_or(PictureError::Missing)
    }
}

/// A chart's show with what a lookup said `now` of it, when it said anything.
/// `drawn` is when the chart named its picture.
fn detailed(
    mut show: DirectoryShow,
    mut drawn: Instant,
    looked_up: Option<&DirectoryShow>,
    now: Instant,
) -> Listed {
    let Some(looked_up) = looked_up else {
        return Listed {
            show,
            detailed: false,
            drawn,
        };
    };
    show.feed_url.clone_from(&looked_up.feed_url);
    show.episode_count = looked_up.episode_count;
    show.explicit = looked_up.explicit;
    // A chart names a sub-genre; a lookup its parent too.
    if show.genre_id.is_none() {
        show.genre_id = looked_up.genre_id;
    }
    if show.artwork_url.is_none() && looked_up.artwork_url.is_some() {
        show.artwork_url.clone_from(&looked_up.artwork_url);
        // This one the lookup said, and said now: dated from the chart, it
        // would give way to a picture a search named in between.
        drawn = now;
    }
    Listed {
        show,
        detailed: true,
        drawn,
    }
}

/// Logs an answer that could not be read, and names the failure.
fn unreadable(what: &'static str) -> DirectoryError {
    tracing::warn!(subject = "podcast directory", what, "unreadable answer");
    DirectoryError::Unreached
}

fn search_key(term: &str) -> String {
    format!("search:{term}")
}

fn chart_key(genre: Option<u32>) -> String {
    match genre {
        Some(genre) => format!("chart:{genre}"),
        None => "chart".to_owned(),
    }
}

/// `url`'s path and query on `host`: how the test suite's listener stands in
/// for the directory and for its image host.
fn moved_to(host: &url::Url, url: &url::Url) -> Option<url::Url> {
    let mut moved = host.clone();
    moved.set_path(url.path());
    moved.set_query(url.query());
    Some(moved)
}

/// Whether `address` is on the directory's image host.
fn on_image_host(address: &str) -> bool {
    url::Url::parse(address)
        .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some_and(on_image_host_name))
}

fn on_image_host_name(host: &str) -> bool {
    host.to_ascii_lowercase().ends_with(IMAGE_HOST_SUFFIX)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

mod memory;
use memory::{PictureBounds, Pictures, Remembered, Slots};

#[cfg(test)]
mod tests;
