//! Channels: reading them, subscribing and unsubscribing, refreshing their
//! feeds, and the background refresher.

use super::covers::{write_cover, CoverWrite, KnownCover};
use super::*;

impl DomainServices {
    /// The podcasts page: the switch, this account's role, the channels.
    pub async fn podcast_overview(&self, user_id: Uuid) -> Result<PodcastOverview, ServiceError> {
        let viewer = self.episode_viewer(user_id).await?;
        Ok(PodcastOverview {
            enabled: self.podcasts.settings.enabled,
            can_manage: viewer.manager,
            downloads: self.podcast_downloads(&viewer).await?,
            channels: self.podcast_channels(user_id, None, false).await?,
        })
    }

    /// Every channel, or one, with its episodes when asked. What `getPodcasts`
    /// answers.
    pub async fn podcast_channels(
        &self,
        user_id: Uuid,
        only: Option<Uuid>,
        with_episodes: bool,
    ) -> Result<Vec<PodcastChannelItem>, ServiceError> {
        let viewer = self.episode_viewer(user_id).await?;
        let can_manage = viewer.manager;
        let only = only.map(|id| id.to_string());
        let mut connection = self.db.pool().acquire().await?;
        let rows = sqlx::query(concat!(
            channel_columns!(),
            "WHERE (? IS NULL OR c.id=?) ORDER BY c.title COLLATE NOCASE, c.id"
        ))
        .bind(only.as_deref())
        .bind(only.as_deref())
        .fetch_all(&mut *connection)
        .await?;
        let mut channels = rows
            .iter()
            .map(|row| channel_from_row(row, can_manage))
            .collect::<Result<Vec<_>, _>>()?;
        if with_episodes {
            // One statement for every channel, ranked within each, rather than
            // one per channel.
            let rows = sqlx::query(concat!(
                episode_columns!(),
                "JOIN (SELECT id AS ranked_id, ROW_NUMBER() OVER (PARTITION BY channel_id \
                         ORDER BY published_at DESC NULLS LAST, title COLLATE NOCASE, id) \
                         AS listed_rank \
                       FROM podcast_episode \
                       WHERE status<>'deleted' AND (? IS NULL OR channel_id=?)) r \
                   ON r.ranked_id=e.id \
                 WHERE r.listed_rank<=? OR e.status IN ('completed', 'downloading') \
                 ORDER BY e.channel_id, r.listed_rank"
            ))
            .bind(user_id.to_string())
            .bind(only.as_deref())
            .bind(only.as_deref())
            .bind(MAX_EPISODES_LISTED)
            .fetch_all(&mut *connection)
            .await?;
            let mut by_channel: HashMap<Uuid, Vec<PodcastEpisodeItem>> = HashMap::new();
            for row in rows {
                let episode = episode_from_row(row, &viewer)?;
                by_channel
                    .entry(episode.channel_id)
                    .or_default()
                    .push(episode);
            }
            for channel in &mut channels {
                channel.episodes = Some(by_channel.remove(&channel.id).unwrap_or_default());
            }
        }
        Ok(channels)
    }

    /// One channel and its episodes.
    pub async fn podcast_channel(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<PodcastChannelItem, ServiceError> {
        self.podcast_channels(user_id, Some(id), true)
            .await?
            .into_iter()
            .next()
            .ok_or(ServiceError::NotFound)
    }

    /// Subscribes to a feed: validates the address, fetches and reads the
    /// feed, and stores the channel with its episodes — or stores nothing.
    pub async fn create_podcast_channel(
        &self,
        user_id: Uuid,
        url: &str,
    ) -> Result<PodcastChannelItem, PodcastFailure> {
        self.require_podcast_manager(user_id).await?;
        let url = podcast::validate_feed_url(
            url,
            self.podcasts.settings.allow_http,
            self.podcasts.settings.addresses,
        )
        .ok_or(ServiceError::Invalid)?;
        let exists: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM podcast_channel WHERE feed_url=?")
                .bind(url.as_str())
                .fetch_optional(self.db.pool())
                .await?;
        if exists.is_some() {
            return Err(ServiceError::Conflict.into());
        }
        // Asked before the feed is fetched as well as under the gate below, so
        // a full instance contacts nobody; the answer that counts is the one
        // the insert is made under.
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
            .fetch_one(self.db.pool())
            .await?;
        if count >= MAX_PODCAST_CHANNELS {
            return Err(ServiceError::Conflict.into());
        }
        let feed = self.fetch_feed(&url).await.map_err(PodcastFailure::Feed)?;
        let id = Uuid::new_v4();
        let now = now_ms();
        {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_channel")
                .fetch_one(&mut *tx)
                .await?;
            if count >= MAX_PODCAST_CHANNELS {
                tx.rollback().await?;
                return Err(ServiceError::Conflict.into());
            }
            let inserted = sqlx::query(
                "INSERT INTO podcast_channel \
                   (id, feed_url, title, description, site_url, image_url, status, error_code, \
                    created_by, created_at, updated_at, refreshed_at) \
                 VALUES (?, ?, ?, ?, ?, ?, 'completed', NULL, ?, ?, ?, ?) \
                 ON CONFLICT (feed_url) DO NOTHING",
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
            .execute(&mut *tx)
            .await?;
            if inserted.rows_affected() == 0 {
                tx.rollback().await?;
                return Err(ServiceError::Conflict.into());
            }
            upsert_episodes(&mut tx, id, &feed.episodes, now).await?;
            tx.commit().await?;
        }
        // Only once the channel is stored: a subscription refused for the
        // ceiling or as a duplicate has fetched no cover and written nothing
        // to the store.
        //
        // **And not in the request.** The feed has already spent up to its own
        // deadline, and a cover host as slow again would hold the answer for
        // the sum of both — past the native route's timeout, after the channel
        // is committed, and without any bound at all on Subsonic's
        // `createPodcastChannel`, which no `TimeoutLayer` covers. So the
        // subscription answers with the cover pending, and the cover follows
        // in the background, under its own deadline. A cover that cannot be
        // fetched leaves the channel without one; the next refresh tries
        // again.
        self.start_first_cover(id, feed.image_url).await;
        Ok(self.podcast_channel(user_id, id).await?)
    }

    /// Starts the fetch of a new channel's cover in the background, when its
    /// feed names one.
    pub(super) async fn start_first_cover(&self, id: Uuid, named: Option<String>) {
        let Some(named) = named else {
            return;
        };
        // Taken before the task is spawned, so a caller of
        // `podcast_covers_settled` that returns after this answer cannot
        // miss it.
        let pending = Arc::clone(&self.podcasts.covers).read_owned().await;
        let this = self.clone();
        tokio::spawn(async move {
            let _pending = pending;
            this.fill_first_cover(id, &named).await;
        });
    }

    /// Unsubscribes: the channel, its episodes, the bookmarks on them, and the
    /// files on disk.
    pub async fn delete_podcast_channel(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), ServiceError> {
        self.require_podcast_manager(user_id).await?;
        let files: Vec<Option<String>> = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            let files = sqlx::query_scalar(
                "SELECT file_name FROM podcast_episode WHERE channel_id=? AND file_name IS NOT NULL",
            )
            .bind(id.to_string())
            .fetch_all(&mut *tx)
            .await?;
            let deleted = sqlx::query("DELETE FROM podcast_channel WHERE id=?")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
            if deleted.rows_affected() == 0 {
                tx.rollback().await?;
                return Err(ServiceError::NotFound);
            }
            tx.commit().await?;
            files
        };
        for file in files.into_iter().flatten() {
            // The rows are gone with the channel; a file that would not go
            // is logged there and taken by the sweep at the next start.
            let _ = self.remove_episode_file(&file).await;
        }
        Ok(())
    }

    /// Fetches every channel again, in the background. Answers at once.
    pub async fn refresh_podcasts(&self, user_id: Uuid) -> Result<(), ServiceError> {
        self.require_podcast_manager(user_id).await?;
        let this = self.clone();
        tokio::spawn(async move {
            this.refresh_all_podcasts().await;
        });
        Ok(())
    }

    /// One pass over every channel. A failure is recorded on its channel and
    /// does not stop the others.
    pub async fn refresh_all_podcasts(&self) {
        if !self.podcasts.settings.enabled {
            return;
        }
        let Ok(_pass) = self.podcasts.refreshing.try_lock() else {
            return;
        };
        type ChannelRow = (String, String, Option<String>, Option<String>, Option<i64>);
        let channels: Vec<ChannelRow> = match sqlx::query_as(
            "SELECT id, feed_url, artwork_hash, artwork_url, artwork_fetched_at \
             FROM podcast_channel ORDER BY id",
        )
        .fetch_all(self.db.pool())
        .await
        {
            Ok(channels) => channels,
            Err(error) => {
                tracing::error!(error = %error, "podcast refresh could not list channels");
                return;
            }
        };
        let mut failed = 0usize;
        for (id, feed_url, hash, url, fetched_at) in &channels {
            let known = KnownCover {
                hash: hash.clone(),
                url: url.clone(),
                fetched_at: *fetched_at,
            };
            if let Err(error) = self.refresh_channel(id, feed_url, &known).await {
                failed += 1;
                tracing::warn!(error = %error, "a podcast channel could not be refreshed");
            }
        }
        // A count, never an address: a feed URL may carry a private token.
        tracing::info!(
            channels = channels.len(),
            failed,
            "podcast refresh finished"
        );
    }

    async fn refresh_channel(
        &self,
        id: &str,
        feed_url: &str,
        known: &KnownCover,
    ) -> Result<(), ServiceError> {
        let fetched = match url::Url::parse(feed_url) {
            Ok(url) => self.fetch_feed(&url).await,
            Err(_) => Err("destination_refused".to_owned()),
        };
        // A feed that could not be read says nothing about its cover, which
        // stays as it was.
        let cover = match &fetched {
            Ok(feed) => self.channel_cover(feed.image_url.as_deref(), known).await,
            Err(_) => CoverWrite::Keep,
        };
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        match fetched {
            Ok(feed) => {
                let updated = sqlx::query(
                    "UPDATE podcast_channel SET title=?, description=?, site_url=?, image_url=?, \
                       status='completed', error_code=NULL, updated_at=?, refreshed_at=? \
                     WHERE id=?",
                )
                .bind(&feed.title)
                .bind(feed.description.as_deref())
                .bind(feed.site_url.as_deref())
                .bind(feed.image_url.as_deref())
                .bind(now)
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
                // Deleted while it was being fetched: nothing to write.
                if updated.rows_affected() > 0 {
                    upsert_episodes(&mut tx, parse_uuid(id.to_owned())?, &feed.episodes, now)
                        .await?;
                    write_cover(&mut tx, id, &cover, now).await?;
                }
            }
            Err(code) => {
                sqlx::query(
                    "UPDATE podcast_channel SET status='error', error_code=?, updated_at=?, \
                       refreshed_at=? WHERE id=?",
                )
                .bind(&code)
                .bind(now)
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// The feed at `url`, read, or the code saying why not.
    pub(super) async fn fetch_feed(&self, url: &url::Url) -> Result<podcast::Feed, String> {
        let policy = self.podcast_policy(self.podcasts.settings.feed_timeout);
        let bytes = podcast::fetch_bounded(url, policy, self.podcasts.settings.max_feed_bytes)
            .await
            .map_err(podcast::FetchError::code)?;
        // Parsing is CPU work over up to the feed ceiling, off the runtime's
        // threads.
        let base = url.clone();
        tokio::task::spawn_blocking(move || podcast::parse_feed(&bytes, &base))
            .await
            .map_err(|_| "invalid_feed".to_owned())?
            .map_err(podcast::FeedError::code)
    }

    /// When the server starts — not for a command line, which may run beside
    /// a server whose downloads are very much alive: a download the last
    /// process left running is not running any
    /// more. It goes back to `new`, asked for by nobody, and the folder is
    /// held to the database: a staging file, and a file no stored episode
    /// names, are removed, and a file set aside by a write that never
    /// committed is put back (RFC-035 decision 5).
    ///
    /// **The database is never held to the folder**: here or anywhere, a
    /// row does not change because a file is not where it should be. A
    /// folder can be missing for one start — its disk not mounted — and
    /// rows that gave up their files on that would have those files swept,
    /// the disk back, as ones no episode names. A stored episode whose file
    /// is really gone stays stored until the account that asked for it, or
    /// a manager, gives it back.
    pub async fn reconcile_podcasts(&self) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        // One write transaction around the reset, the list of stored files
        // and the sweep: the list is then the one the sweep is held to, and
        // a second server started by mistake on the same data is kept by the
        // database's own write lock, which two processes share, from seeing
        // a file a download just named and has not yet recorded.
        let mut tx = self.db.begin_write(&_writer).await?;
        sqlx::query(
            "UPDATE podcast_episode SET status='new', requested_by=NULL, \
               requested_as=NULL, download_id=NULL, updated_at=? \
             WHERE status='downloading'",
        )
        .bind(now_ms())
        .execute(&mut *tx)
        .await?;
        let stored: std::collections::HashSet<String> =
            sqlx::query_scalar("SELECT file_name FROM podcast_episode WHERE status='completed'")
                .fetch_all(&mut *tx)
                .await?
                .into_iter()
                .collect();
        let dir = &self.podcasts.settings.dir;
        // A folder that cannot be listed, or a listing cut short, is said:
        // a file set aside that this pass did not reach is not put back
        // until a start that reads the folder through. A folder that is not
        // there yet has nothing to sweep.
        let mut listing = match tokio::fs::read_dir(dir).await {
            Ok(entries) => Some(entries),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                tracing::warn!(error = %error, "the podcast folder could not be read at start");
                None
            }
        };
        if let Some(entries) = listing.as_mut() {
            loop {
                let entry = match entries.next_entry().await {
                    Ok(Some(entry)) => entry,
                    Ok(None) => break,
                    Err(error) => {
                        tracing::warn!(
                            error = %error,
                            "the listing of the podcast folder was cut short at start"
                        );
                        break;
                    }
                };
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    continue;
                };
                // A file set aside by a give-back or a deletion that never
                // committed: the last process died between the two. The row
                // still says the episode is stored under that name, so the
                // file goes back to it; with no such row, or a file already
                // there, the write did commit and the file is what was to
                // be removed.
                if let Some(original) = name
                    .strip_suffix(super::episodes::ASIDE)
                    .and_then(|name| name.strip_suffix('.'))
                    .filter(|name| super::episodes::is_episode_file_name(name))
                {
                    let home = dir.join(original);
                    let moved = if !stored.contains(original) {
                        tokio::fs::remove_file(entry.path()).await
                    } else {
                        match tokio::fs::try_exists(&home).await {
                            Ok(false) => tokio::fs::rename(entry.path(), &home).await,
                            // The episode has its file: this one is a copy
                            // an earlier run left.
                            Ok(true) => tokio::fs::remove_file(entry.path()).await,
                            // Nothing is known of the file at home: this may
                            // be the only copy, and it is kept for a start
                            // that can tell.
                            Err(_) => Ok(()),
                        }
                    };
                    if let Err(error) = moved {
                        tracing::warn!(
                            error = %error,
                            "a podcast episode's file set aside could not be settled"
                        );
                    }
                    continue;
                }
                // Only what this code names: a staging file, or a stored
                // episode's. Anything else in the folder is not its to touch.
                let staging = entry.path().extension().is_some_and(|ext| ext == "part");
                let forgotten =
                    super::episodes::is_episode_file_name(name) && !stored.contains(name);
                if staging || forgotten {
                    if let Err(error) = tokio::fs::remove_file(entry.path()).await {
                        // Said, not swallowed: these bytes are counted by no
                        // share, and the next start tries again.
                        tracing::warn!(
                            error = %error,
                            "a file left in the podcast folder could not be removed"
                        );
                    }
                }
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// The periodic refresh, when the switch is on and an interval is set.
    /// The first pass waits one interval: a boot sends nothing.
    pub fn spawn_podcast_refresher(&self) {
        let Some(interval) = self
            .podcasts
            .settings
            .refresh_interval
            .filter(|_| self.podcasts.settings.enabled)
        else {
            return;
        };
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                this.refresh_all_podcasts().await;
            }
        });
    }
}

/// Writes a feed's episodes onto a channel. A known episode is updated —
/// title, description, dates and enclosure — and keeps its status, so one that
/// was deleted stays deleted and one that is stored keeps its file.
///
/// An episode heard to the end is bookmarked at its length. When the feed
/// corrects that length the bookmark moves with it, or the episode would read
/// as stopped a few seconds short of its end.
pub(super) async fn upsert_episodes(
    tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
    channel_id: Uuid,
    episodes: &[podcast::FeedEpisode],
    now: i64,
) -> Result<(), sqlx::Error> {
    for episode in episodes {
        if let Some(length) = episode.duration_ms.filter(|length| *length > 0) {
            sqlx::query(
                "UPDATE podcast_bookmark SET position_ms=? \
                 WHERE (episode_id, position_ms) IN \
                   (SELECT id, duration_ms FROM podcast_episode \
                    WHERE channel_id=? AND guid=? AND duration_ms>0 AND duration_ms<>?)",
            )
            .bind(length)
            .bind(channel_id.to_string())
            .bind(&episode.guid)
            .bind(length)
            .execute(&mut **tx)
            .await?;
        }
        sqlx::query(
            "INSERT INTO podcast_episode \
               (id, channel_id, guid, title, description, published_at, duration_ms, \
                enclosure_url, enclosure_type, enclosure_length, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'new', ?, ?) \
             ON CONFLICT (channel_id, guid) DO UPDATE SET title=excluded.title, \
               description=excluded.description, published_at=excluded.published_at, \
               duration_ms=COALESCE(excluded.duration_ms, duration_ms), \
               enclosure_url=excluded.enclosure_url, enclosure_type=excluded.enclosure_type, \
               enclosure_length=excluded.enclosure_length, updated_at=excluded.updated_at",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(channel_id.to_string())
        .bind(&episode.guid)
        .bind(&episode.title)
        .bind(episode.description.as_deref())
        .bind(episode.published_at)
        .bind(episode.duration_ms)
        .bind(&episode.enclosure_url)
        .bind(episode.enclosure_type.as_deref())
        .bind(episode.enclosure_length)
        .bind(now)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
