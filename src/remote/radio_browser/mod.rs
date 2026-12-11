//! The radio-browser.info directory: stations found rather than typed.
//!
//! **Off unless an operator sets `WAVEFLOW_RADIO_DIRECTORY`**; disabled, every
//! call returns [`DirectoryError::Off`] having sent nothing.
//!
//! **The server asks, never the browser.** The directory sees this server's
//! address and what a member searched for, and nothing of the listener; the
//! web client's `connect-src` stays `'self'`.
//!
//! **A mirror is picked, not hard-coded.** radio-browser asks clients to read
//! its list of servers from `all.api.radio-browser.info` and spread their
//! requests over it, because its mirrors come and go — the desktop's plugin
//! learned that from names that stopped resolving. The list is read once and
//! kept for [`MIRRORS_TTL`]; a request tries two of its mirrors, then
//! `all.api.radio-browser.info` itself. Only a name under
//! `.api.radio-browser.info` is taken from that list, so an answer naming any
//! other host sends nothing there.
//!
//! **Bounded, cached and few at a time.** An answer is read under
//! [`MAX_ANSWER_BYTES`] before it is parsed; what was parsed is kept for the
//! configured time, so a list scrolled back and forth asks nothing again; and
//! at most [`MAX_IN_FLIGHT`] requests run at once. A caller past them waits
//! for a turn within its question's own deadline — twice one request's
//! timeout, twenty seconds by default — not within one request's.
//!
//! **Nothing about a request is logged but a verdict.** The query string holds
//! what a member searched for; it is never written to a log, and neither is an
//! answer.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::{de::DeserializeSeed, Deserialize};
use uuid::Uuid;

use crate::config::RadioDirectorySettings;

/// The directory's own round-robin name: where the list of mirrors is read,
/// and the last host every request tries.
pub const DIRECTORY_HOST: &str = "https://all.api.radio-browser.info";

/// What every mirror's name ends with. A name from the list of servers that
/// does not is ignored.
const MIRROR_SUFFIX: &str = ".api.radio-browser.info";

/// What radio-browser asks a client to send: a name and a version, and a link.
const USER_AGENT: &str = concat!(
    "WaveFlowServer/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/InstaZDLL/waveflow-server)"
);

/// The most an answer may weigh before it is refused unread. A page of
/// stations is some fifty kilobytes and the list of countries less; the
/// ceiling is twenty times what a genuine answer needs.
pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;

/// Stations in one page of results.
pub const PAGE_SIZE: u32 = 50;

/// How far into one list a reader may page: twenty pages. Past it a search is
/// the better tool, and the directory is not walked whole through this server.
pub const MAX_OFFSET: u32 = 1_000;

/// The most genre tags listed, by how many stations carry them.
pub const TAG_LIMIT: u32 = 100;

/// The most countries read. There are some 250; past this an answer is not
/// the list asked for.
const COUNTRY_LIMIT: usize = 300;

/// The most rows read from a lookup by id, which names one station.
const LOOKUP_ROWS: usize = 10;

/// Longest text searched or tag asked for, in characters.
pub const MAX_TERM_CHARS: usize = 100;

/// How many requests to the directory may run at once, whoever asked.
pub const MAX_IN_FLIGHT: usize = 2;

/// How long the list of mirrors is kept before it is read again.
pub const MIRRORS_TTL: Duration = Duration::from_secs(6 * 60 * 60);

/// How many mirrors from the list a request tries before the round-robin name.
const MIRRORS_TRIED: usize = 2;

/// How many answers each cache holds. Past it, the expired go first and then
/// the oldest.
const CACHE_ENTRIES: usize = 256;

/// Why the directory gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DirectoryError {
    /// `WAVEFLOW_RADIO_DIRECTORY` is off.
    #[error("the radio directory is off")]
    Off,
    /// No host answered with something readable in time: unreachable, an
    /// error status, too large, not the JSON expected, or every slot taken.
    #[error("the radio directory could not be reached")]
    Unreached,
}

/// How a list of stations is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Order {
    /// The most played: radio-browser's click count.
    Popular,
    /// The most played lately: its click trend.
    Trending,
}

/// One page of stations, as a reader filters it. Every filter is optional and
/// they combine; none at all lists the whole directory in `order`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationQuery {
    pub order: Order,
    /// A genre tag, matched exactly.
    pub tag: Option<String>,
    /// An ISO 3166-1 alpha-2 code, upper case.
    pub country: Option<String>,
    /// Text searched for in station names.
    pub name: Option<String>,
    /// How many stations of the list to skip, a multiple of [`PAGE_SIZE`] or
    /// not.
    pub offset: u32,
}

impl StationQuery {
    /// The request path, relative to whichever host answers.
    fn path(&self) -> String {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query
            .append_pair("limit", &PAGE_SIZE.to_string())
            .append_pair("offset", &self.offset.to_string())
            .append_pair("hidebroken", "true")
            .append_pair(
                "order",
                match self.order {
                    Order::Popular => "clickcount",
                    Order::Trending => "clicktrend",
                },
            )
            .append_pair("reverse", "true");
        if let Some(tag) = &self.tag {
            query
                .append_pair("tag", tag)
                .append_pair("tagExact", "true");
        }
        if let Some(country) = &self.country {
            query
                .append_pair("countrycode", country)
                .append_pair("countrycodeExact", "true");
        }
        if let Some(name) = &self.name {
            query.append_pair("name", name);
        }
        format!("/json/stations/search?{}", query.finish())
    }
}

/// A station as the directory describes it, every field a string or a number
/// as it came. Nothing here is checked: the service holds these to the rules a
/// typed station is held to before anything leaves the server.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Station {
    /// The directory's id for the station, a UUID.
    #[serde(rename = "stationuuid")]
    pub id: String,
    pub name: String,
    /// The address its owner submitted.
    pub url: String,
    /// The address the directory's checker reached, playlists unfolded; empty
    /// when it reached nothing.
    pub url_resolved: String,
    pub homepage: String,
    pub favicon: String,
    pub countrycode: String,
    /// Comma-separated.
    pub tags: String,
    pub codec: String,
    pub bitrate: u32,
    /// `1` when the stream is HLS.
    pub hls: u8,
}

/// A genre tag and how many stations carry it.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Tag {
    pub name: String,
    #[serde(rename = "stationcount")]
    pub station_count: u32,
}

/// A country and how many stations it has.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Country {
    pub name: String,
    #[serde(rename = "iso_3166_1")]
    pub code: String,
    #[serde(rename = "stationcount")]
    pub station_count: u32,
}

/// One page of stations as the directory answered it.
#[derive(Debug, Default)]
pub struct StationPage {
    /// The rows that read as stations.
    pub stations: Vec<Station>,
    /// Whether the directory sent a full page, counted before an unreadable
    /// row is dropped: a full page says another may follow.
    pub full: bool,
}

/// The directory, or nothing when it is off. Cheap to clone: everything is
/// behind one `Arc`.
#[derive(Clone, Default)]
pub struct RadioDirectory {
    engine: Option<Arc<Engine>>,
}

struct Engine {
    http: reqwest::Client,
    request_timeout: Duration,
    /// See [`RadioDirectorySettings::ask_budget`].
    ask_budget: Duration,
    /// The one host asked, for the test suite's listener; `None` in
    /// production, where hosts come from the list of mirrors.
    fixed_host: Option<String>,
    /// The mirrors read last, and when.
    mirrors: Mutex<Option<(Instant, Arc<Vec<String>>)>>,
    permits: tokio::sync::Semaphore,
    stations: Cache<StationPage>,
    by_id: Cache<Station>,
    tags: Cache<Vec<Tag>>,
    countries: Cache<Vec<Country>>,
}

impl RadioDirectory {
    /// The directory switched off.
    pub fn disabled() -> Self {
        Self { engine: None }
    }

    /// The directory `settings` describe, reached through radio-browser's
    /// mirrors.
    pub fn new(settings: &RadioDirectorySettings) -> anyhow::Result<Self> {
        Self::build(settings, None)
    }

    /// [`Self::new`], with every request sent to `host` alone and no list of
    /// mirrors read: the test suite's own listener, which is the only reason
    /// this exists.
    pub fn with_host(settings: &RadioDirectorySettings, host: String) -> anyhow::Result<Self> {
        Self::build(settings, Some(host.trim_end_matches('/').to_owned()))
    }

    fn build(
        settings: &RadioDirectorySettings,
        fixed_host: Option<String>,
    ) -> anyhow::Result<Self> {
        if !settings.enabled {
            return Ok(Self::disabled());
        }
        settings.validate()?;
        let http = crate::remote::outbound::builder(settings.request_timeout)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|_| anyhow::anyhow!("the outbound client could not be built"))?;
        Ok(Self {
            engine: Some(Arc::new(Engine {
                http,
                request_timeout: settings.request_timeout,
                ask_budget: settings.ask_budget(),
                fixed_host,
                mirrors: Mutex::new(None),
                permits: tokio::sync::Semaphore::new(MAX_IN_FLIGHT),
                stations: Cache::new(settings.cache_ttl),
                by_id: Cache::new(settings.cache_ttl),
                tags: Cache::new(settings.cache_ttl),
                countries: Cache::new(settings.cache_ttl),
            })),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.engine.is_some()
    }

    fn engine(&self) -> Result<&Arc<Engine>, DirectoryError> {
        self.engine.as_ref().ok_or(DirectoryError::Off)
    }

    /// One page of stations, at most [`PAGE_SIZE`] of them however many the
    /// directory sent.
    pub async fn stations(&self, query: &StationQuery) -> Result<Arc<StationPage>, DirectoryError> {
        let engine = self.engine()?;
        let path = query.path();
        if let Some(hit) = engine.stations.get(&path) {
            return Ok(hit);
        }
        let (stations, sent) = engine.list::<Station>(&path, PAGE_SIZE as usize).await?;
        let page = StationPage {
            stations,
            full: sent >= PAGE_SIZE as usize,
        };
        Ok(engine.stations.put(path, Arc::new(page)))
    }

    /// The page `query` names, when this server still holds it: reading it
    /// asks the directory nothing.
    pub fn kept_page(
        &self,
        query: &StationQuery,
    ) -> Result<Option<Arc<StationPage>>, DirectoryError> {
        Ok(self.engine()?.stations.get(&query.path()))
    }

    /// Keeps `station` as the directory's station `id`, for an add that
    /// follows. The caller remembers only a station it could list, so a row
    /// that could not be saved never takes the place of one that could.
    pub fn remember(&self, id: Uuid, station: &Station) {
        if let Ok(engine) = self.engine() {
            engine.by_id.put(id.to_string(), Arc::new(station.clone()));
        }
    }

    /// What this server holds for the station `id` without asking: the
    /// station last remembered for it first, then every row of a page still
    /// kept that names it.
    pub fn kept_stations(&self, id: Uuid) -> Result<Vec<Arc<Station>>, DirectoryError> {
        let engine = self.engine()?;
        let mut kept: Vec<Arc<Station>> = engine.by_id.get(&id.to_string()).into_iter().collect();
        for page in engine.stations.live() {
            kept.extend(
                page.stations
                    .iter()
                    .filter(|station| station_id(station) == Some(id))
                    .map(|station| Arc::new(station.clone())),
            );
        }
        Ok(kept)
    }

    /// The station `id` as the directory holds it now; `None` when it has no
    /// such station. Asked every time: what to keep of the answer is the
    /// caller's to say, through [`Self::remember`].
    pub async fn look_up(&self, id: Uuid) -> Result<Option<Station>, DirectoryError> {
        let engine = self.engine()?;
        let (stations, _) = engine
            .list::<Station>(&format!("/json/stations/byuuid?uuids={id}"), LOOKUP_ROWS)
            .await?;
        Ok(stations
            .into_iter()
            .find(|station| station_id(station) == Some(id)))
    }

    /// The genre tags, when this server still holds them: reading them asks
    /// the directory nothing.
    pub fn kept_tags(&self) -> Result<Option<Arc<Vec<Tag>>>, DirectoryError> {
        Ok(self.engine()?.tags.get(&tags_path()))
    }

    /// The genre tags most stations carry, most first.
    pub async fn tags(&self) -> Result<Arc<Vec<Tag>>, DirectoryError> {
        let engine = self.engine()?;
        let path = tags_path();
        if let Some(hit) = engine.tags.get(&path) {
            return Ok(hit);
        }
        let (tags, _) = engine.list::<Tag>(&path, TAG_LIMIT as usize).await?;
        Ok(engine.tags.put(path, Arc::new(tags)))
    }

    /// The countries, when this server still holds them: reading them asks
    /// the directory nothing.
    pub fn kept_countries(&self) -> Result<Option<Arc<Vec<Country>>>, DirectoryError> {
        Ok(self.engine()?.countries.get(COUNTRIES_PATH))
    }

    /// Every country with stations, most stations first.
    pub async fn countries(&self) -> Result<Arc<Vec<Country>>, DirectoryError> {
        let engine = self.engine()?;
        if let Some(hit) = engine.countries.get(COUNTRIES_PATH) {
            return Ok(hit);
        }
        let (countries, _) = engine
            .list::<Country>(COUNTRIES_PATH, COUNTRY_LIMIT)
            .await?;
        Ok(engine
            .countries
            .put(COUNTRIES_PATH.to_owned(), Arc::new(countries)))
    }
}

impl Engine {
    /// The first `max_rows` rows of the JSON array at `path`, from the first
    /// host that answers, and how many rows it held. A row that does not read
    /// as `T` is dropped rather than failing the rest; the count is taken
    /// before, since a page that was full says another may follow whatever it
    /// held.
    async fn list<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        max_rows: usize,
    ) -> Result<(Vec<T>, usize), DirectoryError> {
        let (rows, sent) = self.fetch(path, max_rows).await?;
        let read = rows
            .into_iter()
            .filter_map(|row| serde_json::from_value(row).ok())
            .collect();
        Ok((read, sent))
    }

    /// The JSON array at `path`, from the first host that answers one.
    ///
    /// A transport failure, a 5xx, a 429 or a success that is not a JSON array
    /// — a proxy's error page, a truncated body — is that host's state, so the
    /// next one is asked; any other status is the request's, and every host
    /// would answer it the same.
    ///
    /// The whole question, the wait for a turn and every host included, ends
    /// at one deadline, [`Engine::ask_budget`] away.
    async fn fetch(
        &self,
        path: &str,
        max_rows: usize,
    ) -> Result<(Vec<serde_json::Value>, usize), DirectoryError> {
        let deadline = tokio::time::Instant::now() + self.ask_budget;
        let _permit = tokio::time::timeout_at(deadline, self.permits.acquire())
            .await
            .map_err(|_| DirectoryError::Unreached)?
            .map_err(|_| DirectoryError::Unreached)?;
        for host in self.hosts(deadline).await {
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            match self.get(&format!("{host}{path}"), deadline).await {
                Ok(body) => match first_rows(&body, max_rows) {
                    Ok(rows) => return Ok(rows),
                    Err(_) => {
                        tracing::warn!(subject = "radio directory", "unreadable answer");
                    }
                },
                Err(Retry::Next) => continue,
                Err(Retry::Stop) => break,
            }
        }
        tracing::warn!(subject = "radio directory", "no host answered");
        Err(DirectoryError::Unreached)
    }

    /// The body at `url`, within [`Engine::request_timeout`] and never past
    /// `deadline`. One clock runs over the headers and the body both, so a
    /// host slow at each does not get its time twice.
    async fn get(&self, url: &str, deadline: tokio::time::Instant) -> Result<Vec<u8>, Retry> {
        let deadline = deadline.min(tokio::time::Instant::now() + self.request_timeout);
        tokio::time::timeout_at(deadline, self.ask(url))
            .await
            .unwrap_or(Err(Retry::Next))
    }

    async fn ask(&self, url: &str) -> Result<Vec<u8>, Retry> {
        let response = self
            .http
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| Retry::Next)?;
        let status = response.status();
        if !status.is_success() {
            tracing::warn!(
                subject = "radio directory",
                status = status.as_u16(),
                "refused"
            );
            return Err(
                if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    Retry::Next
                } else {
                    Retry::Stop
                },
            );
        }
        crate::remote::outbound::read_bounded_body(response, MAX_ANSWER_BYTES)
            .await
            .map_err(|_| Retry::Next)
    }

    /// The hosts a request tries, in order.
    async fn hosts(&self, deadline: tokio::time::Instant) -> Vec<String> {
        if let Some(host) = &self.fixed_host {
            return vec![host.clone()];
        }
        let mirrors = self.mirrors(deadline).await;
        let mut hosts: Vec<String> = Vec::with_capacity(MIRRORS_TRIED + 1);
        if !mirrors.is_empty() {
            // A different starting point each time spreads requests over the
            // mirrors without a source of randomness to carry around.
            let start = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.subsec_nanos() as usize)
                .unwrap_or(0)
                % mirrors.len();
            hosts.extend(
                mirrors
                    .iter()
                    .cycle()
                    .skip(start)
                    .take(MIRRORS_TRIED.min(mirrors.len()))
                    .map(|name| format!("https://{name}")),
            );
        }
        hosts.push(DIRECTORY_HOST.to_owned());
        hosts
    }

    /// The mirrors, read again once [`MIRRORS_TTL`] has passed. A failed read
    /// keeps what was read before, and is tried again on the next request
    /// rather than after another six hours.
    async fn mirrors(&self, deadline: tokio::time::Instant) -> Arc<Vec<String>> {
        let kept = self
            .mirrors
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        if let Some((read_at, mirrors)) = &kept {
            if read_at.elapsed() < MIRRORS_TTL {
                return mirrors.clone();
            }
        }
        let read = match self
            .get(&format!("{DIRECTORY_HOST}/json/servers"), deadline)
            .await
        {
            Ok(body) => mirror_names(&body),
            Err(_) => Vec::new(),
        };
        if read.is_empty() {
            return kept.map(|(_, mirrors)| mirrors).unwrap_or_default();
        }
        let read = Arc::new(read);
        *self
            .mirrors
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some((Instant::now(), read.clone()));
        read
    }
}

enum Retry {
    /// Another host may do better.
    Next,
    /// Every host would answer the same.
    Stop,
}

/// The mirror names in an answer from `/json/servers`, each once, in the order
/// given, and only those under [`MIRROR_SUFFIX`] spelled as a host name.
pub(crate) fn mirror_names(body: &[u8]) -> Vec<String> {
    #[derive(Deserialize)]
    struct Server {
        #[serde(default)]
        name: String,
    }
    let Ok(rows) = serde_json::from_slice::<Vec<serde_json::Value>>(body) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for row in rows {
        let Ok(server) = serde_json::from_value::<Server>(row) else {
            continue;
        };
        let name = server.name.trim().to_ascii_lowercase();
        let Some(label) = name.strip_suffix(MIRROR_SUFFIX) else {
            continue;
        };
        let is_host_label = !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if is_host_label && label != "all" && seen.insert(name.clone()) {
            names.push(name);
        }
    }
    names
}

/// Where the genre tags are read.
fn tags_path() -> String {
    format!("/json/tags?order=stationcount&reverse=true&hidebroken=true&limit={TAG_LIMIT}")
}

/// Where the countries are read.
const COUNTRIES_PATH: &str = "/json/countries?order=stationcount&reverse=true&hidebroken=true";

/// The directory's id of `station`, read as a UUID whatever its case or the
/// space around it.
pub fn station_id(station: &Station) -> Option<Uuid> {
    Uuid::parse_str(station.id.trim()).ok()
}

/// The first `max_rows` elements of the JSON array `body`, and how many it
/// held. The rest are counted and skipped as they are read, never built, so
/// an answer padded to the byte ceiling costs no more than a page.
pub(crate) fn first_rows(
    body: &[u8],
    max_rows: usize,
) -> serde_json::Result<(Vec<serde_json::Value>, usize)> {
    let mut reader = serde_json::Deserializer::from_slice(body);
    let rows = FirstRows(max_rows).deserialize(&mut reader)?;
    reader.end()?;
    Ok(rows)
}

struct FirstRows(usize);

impl<'de> DeserializeSeed<'de> for FirstRows {
    type Value = (Vec<serde_json::Value>, usize);

    fn deserialize<D: serde::Deserializer<'de>>(self, reader: D) -> Result<Self::Value, D::Error> {
        reader.deserialize_seq(self)
    }
}

impl<'de> serde::de::Visitor<'de> for FirstRows {
    type Value = (Vec<serde_json::Value>, usize);

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a JSON array")
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut kept = Vec::with_capacity(self.0.min(64));
        while kept.len() < self.0 {
            match seq.next_element::<serde_json::Value>()? {
                Some(row) => kept.push(row),
                None => {
                    let sent = kept.len();
                    return Ok((kept, sent));
                }
            }
        }
        let mut sent = kept.len();
        while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
            sent += 1;
        }
        Ok((kept, sent))
    }
}

/// Answers kept for a while, by request.
struct Cache<T> {
    ttl: Duration,
    entries: Mutex<HashMap<String, (Instant, Arc<T>)>>,
}

impl<T> Cache<T> {
    fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    fn get(&self, key: &str) -> Option<Arc<T>> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        match entries.get(key) {
            Some((stored, value)) if stored.elapsed() < self.ttl => Some(value.clone()),
            Some(_) => {
                entries.remove(key);
                None
            }
            None => None,
        }
    }

    /// Every value still current.
    fn live(&self) -> Vec<Arc<T>> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        entries
            .values()
            .filter(|(stored, _)| stored.elapsed() < self.ttl)
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// Keeps `value`, and hands it back.
    fn put(&self, key: String, value: Arc<T>) -> Arc<T> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if entries.len() >= CACHE_ENTRIES && !entries.contains_key(&key) {
            let ttl = self.ttl;
            entries.retain(|_, (stored, _)| stored.elapsed() < ttl);
            if entries.len() >= CACHE_ENTRIES {
                if let Some(oldest) = entries
                    .iter()
                    .min_by_key(|(_, (stored, _))| *stored)
                    .map(|(key, _)| key.clone())
                {
                    entries.remove(&oldest);
                }
            }
        }
        entries.insert(key, (Instant::now(), value.clone()));
        value
    }
}

#[cfg(test)]
mod tests;
