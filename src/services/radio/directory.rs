//! Stations found in the radio-browser.info directory rather than typed.
//!
//! The directory is reached through [`crate::remote::radio_browser`]; what it
//! answers is held here to the rules a typed station is held to — the name and
//! the addresses [`validated_name`] and [`validated_url`] accept — before any
//! of it is listed, so a result that is shown can be added. Adding one makes
//! the same `radio_station` row a typed station is, through
//! [`DomainServices::create_radio_station`]: the same ceiling, and the image
//! fetched once on the same terms.

use crate::remote::radio_browser::{
    self, DirectoryError, Order, RadioDirectory, StationQuery, MAX_OFFSET, MAX_TERM_CHARS,
    PAGE_SIZE,
};

use super::*;

/// The most genre tags a directory station is listed with.
const MAX_STATION_TAGS: usize = 5;

/// How many questions one account may have sent to the directory in an hour.
///
/// A search or a page the server already holds costs nothing; every other one
/// is a question to radio-browser, a community service, from this server's
/// address — up to three hosts, each answer up to a mebibyte. Without a bound,
/// one account varying its search in a loop would have the server relay every
/// one. A person browsing changes a filter or loads a page some tens of times
/// in a sitting; two hundred an hour leaves them room and caps a script.
pub const DIRECTORY_ASKS_PER_HOUR: u32 = 200;

/// The longest tag or codec name kept, in characters. Longer is not a genre.
const MAX_LABEL_CHARS: usize = 40;

/// What a reader asked the directory for, as it arrived.
#[derive(Debug, Clone, Copy, Default)]
pub struct DirectoryRequest<'a> {
    /// `popular` (the default) or `trending`.
    pub order: Option<&'a str>,
    pub tag: Option<&'a str>,
    /// ISO 3166-1 alpha-2, either case.
    pub country: Option<&'a str>,
    /// Text searched for in station names.
    pub search: Option<&'a str>,
    pub offset: Option<u32>,
}

impl DomainServices {
    /// Places the radio directory every directory read goes through.
    pub fn use_radio_directory(&self, directory: RadioDirectory) {
        *self
            .radio_directory
            .write()
            .unwrap_or_else(|poison| poison.into_inner()) = directory;
    }

    fn radio_directory(&self) -> RadioDirectory {
        self.radio_directory
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    /// Whether the directory is on. Asks nothing of it.
    pub fn radio_directory_status(&self) -> RadioDirectoryStatus {
        RadioDirectoryStatus {
            enabled: self.radio_directory().is_enabled(),
        }
    }

    /// One page of directory stations, most played first or trending, under
    /// the filters asked for. `Invalid` for a filter the directory would not
    /// understand, `Unavailable` when it is off or did not answer, `Busy` when
    /// the page is not held here and `user_id` has spent its
    /// [`DIRECTORY_ASKS_PER_HOUR`].
    pub async fn radio_directory_stations(
        &self,
        user_id: Uuid,
        request: DirectoryRequest<'_>,
    ) -> Result<DirectoryStationPage, ServiceError> {
        let query = directory_query(request)?;
        let directory = self.radio_directory();
        let page = match directory.kept_page(&query).map_err(directory_error)? {
            Some(page) => page,
            None => {
                self.spend_directory_ask(user_id)?;
                directory.stations(&query).await.map_err(directory_error)?
            }
        };
        // Each station listed is remembered as it was shown, every time it is
        // shown — a page read from the cache included — so an add finds the
        // version its reader saw. A row that could not be listed is never
        // remembered, and so never takes the place of one that could.
        let mut stations = Vec::with_capacity(page.stations.len());
        for raw in &page.stations {
            if let Some(station) = directory_station(raw) {
                directory.remember(station.id, raw);
                stations.push(station);
            }
        }
        Ok(DirectoryStationPage {
            stations,
            has_more: page.full && query.offset + PAGE_SIZE <= MAX_OFFSET,
        })
    }

    /// The directory's genre tags most stations carry, most first. When they
    /// are not held here, asking for them is one of `user_id`'s questions.
    pub async fn radio_directory_tags(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<DirectoryTagItem>, ServiceError> {
        let directory = self.radio_directory();
        let tags = match directory.kept_tags().map_err(directory_error)? {
            Some(tags) => tags,
            None => {
                self.spend_directory_ask(user_id)?;
                directory.tags().await.map_err(directory_error)?
            }
        };
        Ok(tags
            .iter()
            .filter_map(|tag| {
                let name = tag.name.trim();
                (!name.is_empty()
                    && tag.station_count > 0
                    && name.chars().count() <= MAX_TERM_CHARS
                    && !name.chars().any(char::is_control))
                .then(|| DirectoryTagItem {
                    name: name.to_owned(),
                    station_count: tag.station_count,
                })
            })
            .collect())
    }

    /// Every country with stations in the directory, most stations first.
    /// When they are not held here, asking for them is one of `user_id`'s
    /// questions.
    pub async fn radio_directory_countries(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<DirectoryCountryItem>, ServiceError> {
        let directory = self.radio_directory();
        let countries = match directory.kept_countries().map_err(directory_error)? {
            Some(countries) => countries,
            None => {
                self.spend_directory_ask(user_id)?;
                directory.countries().await.map_err(directory_error)?
            }
        };
        Ok(countries
            .iter()
            .filter_map(|country| {
                let code = country_code(&country.code)?;
                let name = country.name.trim();
                (!name.is_empty() && country.station_count > 0).then(|| DirectoryCountryItem {
                    code,
                    name: name.to_owned(),
                    station_count: country.station_count,
                })
            })
            .collect())
    }

    /// Adds the directory's station `station_id` to the account's list, as a
    /// typed station would be: within its ceiling, with its image fetched once.
    ///
    /// `expected_stream` is the address the caller was shown, when it says:
    /// the station is added only with that address, and
    /// [`DirectoryAdd::Changed`] answers when the directory now gives another —
    /// a client checks an address before offering it, and must not have a
    /// different one saved in its place. The station is looked for in what
    /// this server holds first, the directory asked only when that has no
    /// version to add.
    ///
    /// `NotFound` when the directory has no such station, or none this server
    /// could list.
    pub async fn add_radio_station_from_directory(
        &self,
        user_id: Uuid,
        station_id: Uuid,
        expected_stream: Option<&str>,
    ) -> Result<DirectoryAdd, ServiceError> {
        let expected = expected_stream.map(str::trim);
        let wanted = |station: &DirectoryStationItem| {
            expected.is_none_or(|expected| station.stream_url == expected)
        };
        let directory = self.radio_directory();
        let kept = directory
            .kept_stations(station_id)
            .map_err(directory_error)?
            .into_iter()
            .find_map(|raw| {
                directory_station(&raw)
                    .filter(&wanted)
                    .map(|item| (raw, item))
            });
        let (raw, station) = match kept {
            Some((raw, station)) => ((*raw).clone(), station),
            None => {
                self.spend_directory_ask(user_id)?;
                let raw = directory
                    .look_up(station_id)
                    .await
                    .map_err(directory_error)?
                    .ok_or(ServiceError::NotFound)?;
                let station = directory_station(&raw).ok_or(ServiceError::NotFound)?;
                if station.id != station_id {
                    return Err(ServiceError::NotFound);
                }
                if !wanted(&station) {
                    return Ok(DirectoryAdd::Changed);
                }
                (raw, station)
            }
        };
        directory.remember(station.id, &raw);
        let added = self
            .create_radio_station(
                user_id,
                &station.name,
                &station.stream_url,
                station.homepage_url.as_deref(),
                station.image_url.as_deref(),
            )
            .await?;
        Ok(DirectoryAdd::Added(added))
    }
}

impl DomainServices {
    /// Counts one question to the directory against `user_id`'s hour, or
    /// refuses it with `Busy` once the hour's are spent.
    fn spend_directory_ask(&self, user_id: Uuid) -> Result<(), ServiceError> {
        if self.directory_asks.take(user_id, now_ms()) {
            Ok(())
        } else {
            Err(ServiceError::Busy)
        }
    }
}

/// What adding a directory station came to.
#[derive(Debug)]
pub enum DirectoryAdd {
    /// The station, now in the account's list.
    Added(RadioStationItem),
    /// The directory gives the station another address than the one the
    /// caller was shown; nothing was added.
    Changed,
}

/// The directory off and the directory unreached are both "not now" to a
/// caller: neither is the request's fault.
fn directory_error(error: DirectoryError) -> ServiceError {
    match error {
        DirectoryError::Off | DirectoryError::Unreached => ServiceError::Unavailable,
    }
}

/// The query a request names, or `Invalid`.
pub(super) fn directory_query(request: DirectoryRequest<'_>) -> Result<StationQuery, ServiceError> {
    let order = match request.order.map(str::trim) {
        None | Some("") | Some("popular") => Order::Popular,
        Some("trending") => Order::Trending,
        Some(_) => return Err(ServiceError::Invalid),
    };
    let country = match request
        .country
        .map(str::trim)
        .filter(|code| !code.is_empty())
    {
        None => None,
        Some(code) => Some(country_code(code).ok_or(ServiceError::Invalid)?),
    };
    let offset = request.offset.unwrap_or(0);
    if offset > MAX_OFFSET {
        return Err(ServiceError::Invalid);
    }
    Ok(StationQuery {
        order,
        tag: directory_term(request.tag)?,
        country,
        name: directory_term(request.search)?,
        offset,
    })
}

/// A tag or a search, trimmed; blank means none.
fn directory_term(value: Option<&str>) -> Result<Option<String>, ServiceError> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > MAX_TERM_CHARS || value.chars().any(char::is_control) {
        return Err(ServiceError::Invalid);
    }
    Ok(Some(value.to_owned()))
}

/// Two ASCII letters, upper-cased.
fn country_code(value: &str) -> Option<String> {
    let value = value.trim();
    (value.len() == 2 && value.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .then(|| value.to_ascii_uppercase())
}

/// A directory station as it is listed, or `None` when a station could not be
/// saved with what it carries.
///
/// A name past the station ceiling is shortened rather than the station left
/// out, and a control character in it becomes a space: both are the
/// directory's spelling, not the station's fault. An address is never
/// rewritten — one the rules refuse leaves the station out, or, for its page
/// and its image, leaves that field empty.
pub(super) fn directory_station(station: &radio_browser::Station) -> Option<DirectoryStationItem> {
    let id = radio_browser::station_id(station)?;
    let name: String = station
        .name
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_RADIO_NAME_CHARS)
        .collect();
    let name = validated_name(&name).ok()?;
    let stream = if station.url_resolved.trim().is_empty() {
        &station.url
    } else {
        &station.url_resolved
    };
    let stream_url = validated_url(stream).ok()?;
    let optional_url = |value: &str| validated_homepage(Some(value)).ok().flatten();
    let hls = station.hls == 1
        || url::Url::parse(&stream_url)
            .is_ok_and(|url| url.path().to_ascii_lowercase().ends_with(".m3u8"));
    let label = |value: &str| {
        let value = value.trim();
        (!value.is_empty()
            && value.chars().count() <= MAX_LABEL_CHARS
            && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
    };
    Some(DirectoryStationItem {
        id,
        name,
        stream_url,
        homepage_url: optional_url(&station.homepage),
        image_url: optional_url(&station.favicon),
        country_code: country_code(&station.countrycode),
        tags: station
            .tags
            .split(',')
            .filter_map(label)
            .take(MAX_STATION_TAGS)
            .collect(),
        codec: label(&station.codec).filter(|codec| !codec.eq_ignore_ascii_case("unknown")),
        bitrate: (station.bitrate > 0).then_some(station.bitrate),
        hls,
    })
}
