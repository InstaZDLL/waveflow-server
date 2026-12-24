//! Shows found in the podcast directory rather than by a pasted feed
//! (RFC-034).
//!
//! The directory is reached through [`crate::remote::podcast_directory`]; who
//! may ask it, how often each account may, and what an account that is not a
//! manager may add to the instance's list are decided here.
//!
//! **Browsing and subscribing are every enabled account's.** That amends
//! RFC-025 decision 8 for this one way in: a channel subscribed from the
//! directory joins the instance's one list, as one a manager pasted does.
//! Pasting a feed, removing a channel, refreshing and downloading stay the
//! managers', and so does everything Subsonic offers.
//!
//! **A listing never carries a feed address.** The server holds it; a listing
//! that gave it out would hand every account what RFC-025 shows to managers.
//!
//! **Whether a show is followed is read for each answer**, never kept with a
//! listing: one from memory must not go on offering a show somebody followed
//! since.

use std::time::Duration;

use waveflow_core::podcast::directory as core_directory;

use super::channels::upsert_episodes;
use super::*;
use crate::remote::podcast_directory::{
    DirectoryError, Listing, Picture, PictureError, PictureRules,
};

/// How many questions one account may have the server send to the directory
/// in a minute. One answered from memory costs nothing, and a chart counts
/// once though it is two requests.
pub const DIRECTORY_ASKS_PER_MINUTE: u32 = 6;

/// How many subscriptions from the directory one account that is not a
/// manager may have had the server contact anybody for in an hour, whether or
/// not a channel came of it.
pub const DIRECTORY_ATTEMPTS_PER_HOUR: u32 = 20;

/// How many channels may stand that one account added while it was not a
/// manager: it can add, and only a manager removes.
const MAX_ACCOUNT_CHANNELS: i64 = 50;

/// How many channels may stand that such accounts added, together: half the
/// list, so that they cannot between them leave a manager no room.
const MAX_ACCOUNTS_CHANNELS: i64 = 250;

/// How many channels such accounts may add in an hour, together.
const MAX_ACCOUNTS_CHANNELS_PER_HOUR: i64 = 60;

/// How many feeds are fetched at once for accounts that are not managers.
pub(super) const FEEDS_AT_ONCE: usize = 2;

/// How long such a subscription waits for one of [`FEEDS_AT_ONCE`].
const FEED_SLOT_WAIT: Duration = Duration::from_secs(5);

/// What a directory route may wait for beyond an ordinary request, the feed's
/// own timeout apart: a chart's two requests, each after its wait for a slot.
/// A subscription's slot, lookup and feed slot are shorter than that. It
/// leans on no other setting: an ordinary request and a feed may each be
/// given a second, and a chart whose lookup fails must still be answered.
pub const DIRECTORY_ROUTE_BUDGET: Duration = Duration::from_secs(5 + 10 + 5 + 10);

const HOUR_MS: i64 = 60 * 60 * 1000;

/// The largest id the directory gives a show, as the core reads one.
const MAX_SHOW_ID: u64 = (1 << 53) - 1;

/// Whether the directory can be browsed here, and what it is asked about.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PodcastDirectoryStatus {
    /// Whether podcasts are on. The other directory routes refuse while this
    /// is `false`.
    pub available: bool,
    /// The storefront every chart and search is about, two letters. The
    /// instance's; no request names another.
    pub country: String,
    /// The genres a chart may be narrowed to, as the directory numbers them.
    pub genres: Vec<u32>,
}

/// One show of the directory.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DirectoryShowItem {
    /// The directory's own id: what the artwork and subscription routes take.
    pub id: u64,
    pub title: String,
    pub author: Option<String>,
    pub genre_id: Option<u32>,
    /// `None` when the directory did not say: a chart whose lookup failed.
    pub episode_count: Option<u32>,
    /// `None` when the directory did not say, never a `false` nobody read.
    pub explicit: Option<bool>,
    /// Whether `GET …/shows/{id}/artwork` has a picture to try.
    pub has_artwork: bool,
    /// The channel, when the instance already follows this show.
    pub channel_id: Option<Uuid>,
}

/// A search's or a chart's shows, in the directory's order.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DirectoryShowList {
    pub shows: Vec<DirectoryShowItem>,
}

/// What time gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryRate {
    /// No slot of the instance's budget came free in time.
    Budget,
    /// The account spent its share of this minute's questions.
    AccountAsks,
    /// The account spent its hour's subscriptions.
    Attempts,
    /// Accounts that are not managers added as many channels as an hour allows.
    InstanceHour,
    /// Two feeds are being fetched for such accounts and neither finished.
    FeedSlot,
    /// Four pictures are being fetched and none finished.
    Pictures,
}

/// What only a removal gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryFull {
    /// The instance holds as many channels as it may.
    List,
    /// Accounts that are not managers hold their half of the list.
    Accounts,
    /// This account holds as many as one may.
    Account,
}

/// Why a directory route did not answer what was asked.
#[derive(Debug)]
pub enum DirectoryFailure {
    Service(ServiceError),
    /// The directory did not answer, or answered something unreadable.
    Unreached,
    Rate(DirectoryRate),
    Full(DirectoryFull),
    /// The show's feed could not be fetched or read, or its address is one
    /// the policy refuses: the word a pasted feed is refused with.
    Feed(String),
}

impl From<ServiceError> for DirectoryFailure {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl From<sqlx::Error> for DirectoryFailure {
    fn from(error: sqlx::Error) -> Self {
        Self::Service(ServiceError::Database(error))
    }
}

impl From<DirectoryError> for DirectoryFailure {
    fn from(error: DirectoryError) -> Self {
        match error {
            DirectoryError::Off => Self::Service(ServiceError::Forbidden),
            DirectoryError::Busy => Self::Rate(DirectoryRate::Budget),
            DirectoryError::Unreached => Self::Unreached,
        }
    }
}

/// The rules a show's picture is fetched under: remote artwork's, over https
/// only whatever a feed may be.
pub(super) fn picture_rules(artwork: crate::config::RemoteArtworkSettings) -> PictureRules {
    PictureRules {
        enabled: artwork.enabled,
        policy: FetchPolicy {
            addresses: artwork.addresses,
            allow_http: false,
            timeout: artwork.timeout,
        },
    }
}

impl DomainServices {
    /// Places the podcast directory every directory read goes through: the
    /// test suite's, aimed at its own listener.
    pub fn use_podcast_directory(&self, directory: PodcastDirectory) {
        *self
            .podcasts
            .directory
            .write()
            .unwrap_or_else(|poison| poison.into_inner()) = directory;
    }

    /// The rules [`Self::use_podcast_directory`]'s directory should be built
    /// with to fetch pictures as this instance does.
    pub fn podcast_directory_picture_rules(&self) -> PictureRules {
        picture_rules(self.remote_artwork)
    }

    fn podcast_directory(&self) -> PodcastDirectory {
        self.podcasts
            .directory
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    /// Whether the directory is on, and its country. Asks nothing of it, and
    /// answers while podcasts are off: it is how a client learns that without
    /// reading an error.
    pub fn podcast_directory_status(&self) -> PodcastDirectoryStatus {
        PodcastDirectoryStatus {
            available: self.podcasts.settings.enabled && self.podcast_directory().is_enabled(),
            country: self.podcasts.settings.directory_country.clone(),
            genres: core_directory::GENRES.to_vec(),
        }
    }

    /// Whether `user_id` may use the directory, and whether it is a manager.
    /// `Forbidden`, which every surface blurs, while podcasts are off or for
    /// an account that is disabled.
    async fn directory_caller(&self, user_id: Uuid) -> Result<bool, ServiceError> {
        if !self.podcasts.settings.enabled {
            return Err(ServiceError::Forbidden);
        }
        let account = self
            .db
            .account_by_id(user_id)
            .await?
            .filter(|account| !account.disabled)
            .ok_or(ServiceError::Forbidden)?;
        Ok(account.role == AccountRole::Admin)
    }

    /// Counts one question to the directory against `user_id`'s minute, and
    /// answers the moment it was counted at, which is what gives it back.
    fn spend_podcast_directory_ask(&self, user_id: Uuid) -> Result<i64, DirectoryFailure> {
        let at = now_ms();
        if self.podcasts.directory_asks.take(user_id, at) {
            Ok(at)
        } else {
            Err(DirectoryFailure::Rate(DirectoryRate::AccountAsks))
        }
    }

    /// The answer to the question `user_id` was counted for at `at`. One
    /// refused for want of a slot contacted nobody, so it is given back: an
    /// account's minute counts what reached the directory.
    fn asked<T>(
        &self,
        user_id: Uuid,
        at: i64,
        answer: Result<T, DirectoryError>,
    ) -> Result<T, DirectoryError> {
        if matches!(answer, Err(DirectoryError::Busy)) {
            self.podcasts.directory_asks.give_back(user_id, at);
        }
        answer
    }

    /// The shows `term` finds in the instance's storefront.
    pub async fn podcast_directory_search(
        &self,
        user_id: Uuid,
        term: &str,
    ) -> Result<DirectoryShowList, DirectoryFailure> {
        self.directory_caller(user_id).await?;
        let term = core_directory::search_term(term).ok_or(ServiceError::Invalid)?;
        let directory = self.podcast_directory();
        let listing = match directory.kept_search(&term) {
            Some(kept) => kept?,
            None => {
                let at = self.spend_podcast_directory_ask(user_id)?;
                self.asked(user_id, at, directory.search(&term).await)?
            }
        };
        self.directory_list(&directory, &listing).await
    }

    /// The country's chart, or the chart of one of the directory's genres.
    pub async fn podcast_directory_chart(
        &self,
        user_id: Uuid,
        genre: Option<&str>,
    ) -> Result<DirectoryShowList, DirectoryFailure> {
        self.directory_caller(user_id).await?;
        let genre = match genre.map(str::trim).filter(|genre| !genre.is_empty()) {
            None => None,
            Some(genre) => Some(
                genre
                    .parse::<u32>()
                    .ok()
                    .filter(|genre| core_directory::GENRES.contains(genre))
                    .ok_or(ServiceError::Invalid)?,
            ),
        };
        let directory = self.podcast_directory();
        let listing = match directory.kept_chart(genre) {
            Some(kept) => kept?,
            None => {
                let at = self.spend_podcast_directory_ask(user_id)?;
                self.asked(user_id, at, directory.chart(genre).await)?
            }
        };
        self.directory_list(&directory, &listing).await
    }

    /// The picture of a show this server listed. `NotFound` for any other id,
    /// so the route cannot be aimed at an address.
    pub async fn podcast_directory_picture(
        &self,
        user_id: Uuid,
        show_id: u64,
    ) -> Result<Arc<Picture>, DirectoryFailure> {
        self.directory_caller(user_id).await?;
        match self.podcast_directory().picture(show_id).await {
            Ok(picture) => Ok(picture),
            Err(PictureError::Missing) => Err(ServiceError::NotFound.into()),
            Err(PictureError::Busy) => Err(DirectoryFailure::Rate(DirectoryRate::Pictures)),
        }
    }

    /// A listing as it is answered: no feed address, and each show's channel
    /// read now.
    async fn directory_list(
        &self,
        directory: &PodcastDirectory,
        listing: &Listing,
    ) -> Result<DirectoryShowList, DirectoryFailure> {
        let rows: Vec<(String, Option<i64>, String)> =
            sqlx::query_as("SELECT id, directory_id, feed_url FROM podcast_channel")
                .fetch_all(self.db.pool())
                .await?;
        let mut by_show: HashMap<u64, Uuid> = HashMap::new();
        let mut by_feed: HashMap<String, Uuid> = HashMap::new();
        for (id, directory_id, feed_url) in rows {
            let id = parse_uuid(id)?;
            if let Some(show) = directory_id.and_then(|show| u64::try_from(show).ok()) {
                by_show.insert(show, id);
            }
            by_feed.insert(feed_url, id);
        }
        let shows = listing
            .shows
            .iter()
            .map(|listed| {
                let show = &listed.show;
                // By the feed a subscription would store: the one remembered
                // now, which an answer kept since before may not name. With
                // none remembered a subscription asks the directory, and
                // the listing's own feed says nothing of what it would get.
                let channel_id = by_show.get(&show.id).copied().or_else(|| {
                    directory
                        .remembered_feed(show.id)
                        .and_then(|feed| self.stored_feed(&feed))
                        .and_then(|feed| by_feed.get(feed.as_str()).copied())
                });
                DirectoryShowItem {
                    id: show.id,
                    title: show.title.clone(),
                    author: show.author.clone(),
                    genre_id: show.genre_id,
                    episode_count: show.episode_count.filter(|_| listed.detailed),
                    explicit: listed.detailed.then_some(show.explicit),
                    has_artwork: directory.pictured(show),
                    channel_id,
                }
            })
            .collect();
        Ok(DirectoryShowList { shows })
    }

    /// A feed address in the form a channel is stored in, or `None` when it
    /// is not one a feed may be subscribed at. Both sides of every comparison
    /// go through here, so the same feed written two ways is one channel.
    fn stored_feed(&self, feed: &str) -> Option<url::Url> {
        podcast::validate_feed_url(
            feed,
            self.podcasts.settings.allow_http,
            self.podcasts.settings.addresses,
        )
    }

    /// Subscribes to the directory's show `show_id`: the channel, and whether
    /// this call made it. A show the instance already follows answers its
    /// channel, never an error.
    ///
    /// Runs in a task of its own, from its lookup to its write, and this only
    /// awaits it: a caller that goes away, or a deadline that fires, cancels
    /// nothing, and asking again answers the channel that was stored.
    pub async fn subscribe_from_directory(
        &self,
        user_id: Uuid,
        show_id: u64,
    ) -> Result<(PodcastChannelItem, bool), DirectoryFailure> {
        let this = self.clone();
        tokio::spawn(async move { this.subscribe_from_directory_now(user_id, show_id).await })
            .await
            .map_err(|_| ServiceError::Unavailable)?
    }

    async fn subscribe_from_directory_now(
        &self,
        user_id: Uuid,
        show_id: u64,
    ) -> Result<(PodcastChannelItem, bool), DirectoryFailure> {
        let manager = self.directory_caller(user_id).await?;
        // The directory's ids are positive and fit a JSON number, as the core
        // reads them: any other names no show, and is not worth a lookup.
        if !(1..=MAX_SHOW_ID).contains(&show_id) {
            return Err(ServiceError::NotFound.into());
        }
        let stored_show = i64::try_from(show_id).map_err(|_| ServiceError::NotFound)?;
        // Before anything is counted: a show followed from the directory
        // answers its channel even when the list is full or the hour spent.
        if let Some(channel) = self.channel_of_show(stored_show).await? {
            return Ok((self.podcast_channel(user_id, channel).await?, false));
        }
        let directory = self.podcast_directory();
        let mut attempted = None;
        let feed = match directory.remembered_feed(show_id) {
            Some(feed) => feed,
            None => {
                let asked_at = self.spend_podcast_directory_ask(user_id)?;
                if let Err(refusal) = self.spend_directory_attempt(user_id, manager, &mut attempted)
                {
                    self.podcasts.directory_asks.give_back(user_id, asked_at);
                    return Err(refusal);
                }
                let looked_up = directory.look_up(show_id).await;
                if matches!(looked_up, Err(DirectoryError::Busy)) {
                    // No slot: nobody was contacted, so neither is counted.
                    if let Some(at) = attempted.take() {
                        self.podcasts.directory_attempts.give_back(user_id, at);
                    }
                }
                self.asked(user_id, asked_at, looked_up)?
                    .and_then(|show| show.feed_url)
                    .ok_or(ServiceError::NotFound)?
            }
        };
        let url = self
            .stored_feed(&feed)
            .ok_or_else(|| DirectoryFailure::Feed("destination_refused".to_owned()))?;
        // A channel a manager pasted is recognised by its feed, and learns
        // the id it has in the directory.
        if let Some(channel) = self
            .adopt_channel_of_feed(url.as_str(), stored_show)
            .await?
        {
            return Ok((self.podcast_channel(user_id, channel).await?, false));
        }
        // Asked before the feed is fetched as well as under the gate below,
        // so a full list contacts nobody; the answer that counts is the one
        // the insert is made under.
        let room = {
            let mut connection = self.db.pool().acquire().await?;
            directory_room(&mut connection, user_id, manager, now_ms()).await
        };
        if let Err(refusal) = room {
            // The channel that filled the list may be this very show's,
            // stored by a request that ran beside this one since the two
            // looks above: it is answered, as it would have been a moment
            // later, and never refused for the room it took itself.
            if let Some(channel) = self.channel_of_show(stored_show).await? {
                return Ok((self.podcast_channel(user_id, channel).await?, false));
            }
            if let Some(channel) = self
                .adopt_channel_of_feed(url.as_str(), stored_show)
                .await?
            {
                return Ok((self.podcast_channel(user_id, channel).await?, false));
            }
            return Err(refusal);
        }
        // The slot first, the attempt after: a subscription told to come back
        // in five seconds for want of a slot contacted nobody, and must not
        // spend the account's hour by coming back.
        let _feed_slot = if manager {
            None
        } else {
            Some(
                tokio::time::timeout(FEED_SLOT_WAIT, self.podcasts.directory_feeds.acquire())
                    .await
                    .map_err(|_| DirectoryFailure::Rate(DirectoryRate::FeedSlot))?
                    .map_err(|_| DirectoryFailure::Rate(DirectoryRate::FeedSlot))?,
            )
        };
        self.spend_directory_attempt(user_id, manager, &mut attempted)?;
        let feed = self
            .fetch_feed(&url)
            .await
            .map_err(DirectoryFailure::Feed)?;
        let id = Uuid::new_v4();
        let now = now_ms();
        {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // The account is read again, where it is written for: the feed
            // took its time, and one disabled meanwhile adds nothing, as one
            // that is no longer a manager is counted, and recorded, as the
            // account it now is.
            let role: Option<String> =
                sqlx::query_scalar("SELECT role FROM account WHERE id=? AND disabled=0")
                    .bind(user_id.to_string())
                    .fetch_optional(&mut *tx)
                    .await?;
            let Some(role) = role else {
                tx.rollback().await?;
                return Err(ServiceError::Forbidden.into());
            };
            let manager = role.parse::<AccountRole>().ok() == Some(AccountRole::Admin);
            // Looked for again here: of two accounts subscribing to the same
            // show at once, one stores the channel and the other is answered
            // that same channel.
            // The channel that carries this show's id comes before one that
            // only follows the same feed, whatever id that one carries.
            let existing: Option<(String, Option<i64>)> = sqlx::query_as(
                "SELECT id, directory_id FROM podcast_channel \
                 WHERE directory_id=?1 OR feed_url=?2 \
                 ORDER BY COALESCE(directory_id=?1, 0) DESC LIMIT 1",
            )
            .bind(stored_show)
            .bind(url.as_str())
            .fetch_optional(&mut *tx)
            .await?;
            // While the feed was fetched the directory may have said the
            // show has another, or one no channel may follow: this one is
            // then the feed it left, and storing it, or writing the show's
            // id onto the channel that follows it, would follow that for the
            // whole instance. Asking again subscribes to the one it has.
            let moved = directory
                .remembered_feed(show_id)
                .is_some_and(|feed| self.stored_feed(&feed).as_ref() != Some(&url));
            if let Some((existing, carried)) = existing {
                if moved && carried != Some(stored_show) {
                    tx.rollback().await?;
                    return Err(ServiceError::Conflict.into());
                }
                sqlx::query(
                    "UPDATE OR IGNORE podcast_channel SET directory_id=? \
                     WHERE id=? AND directory_id IS NULL",
                )
                .bind(stored_show)
                .bind(&existing)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                let channel = parse_uuid(existing)?;
                return Ok((self.podcast_channel(user_id, channel).await?, false));
            }
            if moved {
                tx.rollback().await?;
                return Err(ServiceError::Conflict.into());
            }
            if let Err(refusal) = directory_room(&mut tx, user_id, manager, now).await {
                tx.rollback().await?;
                return Err(refusal);
            }
            let inserted = sqlx::query(
                "INSERT INTO podcast_channel \
                   (id, feed_url, title, description, site_url, image_url, status, error_code, \
                    created_by, created_at, updated_at, refreshed_at, directory_id, added_by) \
                 VALUES (?, ?, ?, ?, ?, ?, 'completed', NULL, ?, ?, ?, ?, ?, ?) \
                 ON CONFLICT DO NOTHING",
            )
            .bind(id.to_string())
            .bind(url.as_str())
            .bind(&feed.title)
            .bind(feed.description.as_deref())
            .bind(feed.site_url.as_deref())
            .bind(feed.image_url.as_deref())
            .bind(user_id.to_string())
            .bind(now)
            .bind(now)
            .bind(now)
            .bind(stored_show)
            .bind(if manager { "manager" } else { "account" })
            .execute(&mut *tx)
            .await?;
            if inserted.rows_affected() == 0 {
                tx.rollback().await?;
                return Err(ServiceError::Conflict.into());
            }
            upsert_episodes(&mut tx, id, &feed.episodes, now).await?;
            tx.commit().await?;
        }
        self.start_first_cover(id, feed.image_url).await;
        Ok((self.podcast_channel(user_id, id).await?, true))
    }

    /// Counts this subscription against the account's hour, once, the first
    /// time the server is about to contact anybody for it. A manager's is not
    /// counted. `attempted` holds the moment it was counted at, which is what
    /// gives it back.
    fn spend_directory_attempt(
        &self,
        user_id: Uuid,
        manager: bool,
        attempted: &mut Option<i64>,
    ) -> Result<(), DirectoryFailure> {
        if manager || attempted.is_some() {
            return Ok(());
        }
        let at = now_ms();
        if !self.podcasts.directory_attempts.take(user_id, at) {
            return Err(DirectoryFailure::Rate(DirectoryRate::Attempts));
        }
        *attempted = Some(at);
        Ok(())
    }

    async fn channel_of_show(&self, show: i64) -> Result<Option<Uuid>, ServiceError> {
        let id: Option<String> =
            sqlx::query_scalar("SELECT id FROM podcast_channel WHERE directory_id=?")
                .bind(show)
                .fetch_optional(self.db.pool())
                .await?;
        Ok(id.map(parse_uuid).transpose()?)
    }

    /// The channel that follows `feed`, when there is one, having written
    /// `show` onto it if it carried no directory id. One that already carries
    /// another is left as it is.
    async fn adopt_channel_of_feed(
        &self,
        feed: &str,
        show: i64,
    ) -> Result<Option<Uuid>, ServiceError> {
        let found: Option<(String, Option<i64>)> =
            sqlx::query_as("SELECT id, directory_id FROM podcast_channel WHERE feed_url=?")
                .bind(feed)
                .fetch_optional(self.db.pool())
                .await?;
        let Some((id, directory_id)) = found else {
            return Ok(None);
        };
        if directory_id.is_none() {
            let _writer = self.db.writer_guard().await;
            let mut connection = self.db.pool().acquire().await?;
            sqlx::query(
                "UPDATE OR IGNORE podcast_channel SET directory_id=? \
                 WHERE id=? AND directory_id IS NULL",
            )
            .bind(show)
            .bind(&id)
            .execute(&mut *connection)
            .await?;
        }
        Ok(Some(parse_uuid(id)?))
    }
}

/// Whether one more channel may be stored for this account, or why not.
///
/// Counted on `added_by`, which says how each channel came and is never
/// worked out again: a channel whose account was deleted counts against no
/// account's fifty and still against the accounts' half, and a role changed
/// since moves no channel from one side to the other.
async fn directory_room(
    connection: &mut sqlx::SqliteConnection,
    user_id: Uuid,
    manager: bool,
    now: i64,
) -> Result<(), DirectoryFailure> {
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
        .fetch_one(&mut *connection)
        .await?;
    if total >= MAX_PODCAST_CHANNELS {
        return Err(DirectoryFailure::Full(DirectoryFull::List));
    }
    if manager {
        return Ok(());
    }
    let (own, all, hour): (i64, i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(created_by=?), 0), COUNT(*), COALESCE(SUM(created_at>?), 0) \
         FROM podcast_channel WHERE added_by='account'",
    )
    .bind(user_id.to_string())
    .bind(now.saturating_sub(HOUR_MS))
    .fetch_one(&mut *connection)
    .await?;
    if own >= MAX_ACCOUNT_CHANNELS {
        return Err(DirectoryFailure::Full(DirectoryFull::Account));
    }
    if all >= MAX_ACCOUNTS_CHANNELS {
        return Err(DirectoryFailure::Full(DirectoryFull::Accounts));
    }
    if hour >= MAX_ACCOUNTS_CHANNELS_PER_HOUR {
        return Err(DirectoryFailure::Rate(DirectoryRate::InstanceHour));
    }
    Ok(())
}
