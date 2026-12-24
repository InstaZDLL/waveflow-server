//! Downloading an episode for whoever asks, and giving the copy back
//! (RFC-025 decision 11, RFC-035).
//!
//! **Every enabled account may ask.** A manager is held to the instance's
//! bounds alone. Any other account — a *listener* here — asks only for an
//! episode of a channel the directory knows, never of a feed a manager
//! pasted, which may be a private one; and it is held to a share in bytes of
//! its own, a share for all listeners together, a number of downloads an hour
//! and a number waiting at once.
//!
//! **A download answers for its own attempt.** A copy can be given back while
//! its download runs and asked for again by another account, so the episode's
//! status is not enough to tell whose download is ending. Each request draws
//! a `download_id`; every write a download makes names it, it is read again
//! before the first byte is asked for, the staging file is named after it,
//! and the file takes the episode's name only under the writer gate, for the
//! attempt the episode still names.
//!
//! **One download at a time**, so that what is left of each bound is read
//! against everything on disk and nothing half written. Who is next is
//! [`super::download_line::DownloadLine`]'s: a manager's download ahead of
//! listeners', and a listener's after two of managers'.

use super::download_write::write_bounded;
use super::*;

/// How many downloads one listener may queue in an hour, whatever became of
/// them: one that fails has still made the server reach out.
pub(super) const DOWNLOADS_PER_HOUR: u32 = 10;

/// How many episodes one listener may have waiting or running.
const ACCOUNT_WAITING: i64 = 2;

/// How many episodes all listeners may have waiting or running.
const LISTENERS_WAITING: i64 = 10;

/// How often a running download asks whether its episode still names it. A
/// copy given back, or an episode or a channel deleted, while the bytes
/// arrive stops the download within this long: it would otherwise hold the
/// one turn, for up to the download timeout, for bytes nobody will keep.
const ATTEMPT_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

/// What this account may have downloaded, in `GET /api/v2/podcasts`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PodcastDownloads {
    /// Whether this account may ask for an episode to be downloaded at all.
    /// For an account that is not a manager, only from a channel the
    /// directory knows: each episode's `can_download` says which.
    pub allowed: bool,
    /// What the episodes this account asked for occupy. Absent for a manager,
    /// whom no share holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_bytes: Option<i64>,
    /// The most they may occupy. Absent for a manager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_bytes: Option<u64>,
}

/// What only giving a copy back makes room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFull {
    /// The account's own share is spent.
    Account,
    /// The share of all accounts that are not managers is spent.
    Listeners,
}

/// What time gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadRate {
    /// The account, or all such accounts together, have as many episodes
    /// waiting as they may.
    Busy,
    /// The account queued as many downloads as an hour allows.
    Hour,
}

/// Why a download was not queued.
#[derive(Debug)]
pub enum DownloadFailure {
    Service(ServiceError),
    Full(DownloadFull),
    Rate(DownloadRate),
}

impl From<ServiceError> for DownloadFailure {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl From<sqlx::Error> for DownloadFailure {
    fn from(error: sqlx::Error) -> Self {
        Self::Service(ServiceError::Database(error))
    }
}

/// Who is reading an episode, for the three fields that depend on it.
#[derive(Debug, Clone, Copy)]
pub(super) struct EpisodeViewer {
    user: Uuid,
    /// An enabled administrator while podcasts are on.
    pub(super) manager: bool,
    /// An enabled account that is not a manager, while podcasts are on and
    /// neither share is zero.
    listener: bool,
    /// An enabled account while podcasts are on. A listener keeps the right
    /// to give back what it asked for when the shares are set to zero.
    enabled: bool,
}

/// What an account may do with one episode.
pub(super) struct EpisodeRights {
    pub(super) requested_by_me: bool,
    pub(super) can_download: bool,
    pub(super) can_remove_download: bool,
}

impl EpisodeViewer {
    /// The rules of RFC-035 decisions 1 and 5, for one episode. The same ones
    /// the two routes apply inside their own writes.
    pub(super) fn rights(
        &self,
        status: &str,
        requested_by: Option<&str>,
        requested_as: Option<&str>,
        directory_known: bool,
        on_disk: bool,
    ) -> EpisodeRights {
        let by_me = requested_by.is_some_and(|account| account == self.user.to_string());
        let mine_as_listener = by_me && requested_as == Some("listener");
        let can_download = match status {
            "new" | "error" => self.manager || (self.listener && directory_known),
            // Stored in the database and gone from the disk: asking fetches
            // it again, and a client has to be told it may ask, or it shows
            // neither a way to play the episode nor one to get it back.
            "completed" if !on_disk => self.manager || (self.listener && directory_known),
            // A manager fetches again what a manager deleted; nobody else.
            "deleted" => self.manager,
            _ => false,
        };
        let can_remove_download = matches!(status, "downloading" | "completed" | "error")
            && (self.manager || (self.enabled && mine_as_listener));
        EpisodeRights {
            requested_by_me: by_me && status != "new" && status != "deleted",
            can_download,
            can_remove_download,
        }
    }
}

/// A file a download wrote and has not named yet.
struct Staged {
    path: std::path::PathBuf,
    size: i64,
    hash: String,
    suffix: &'static str,
}

/// How a download ended, before anything is recorded.
enum Fetched {
    /// The episode no longer names this attempt: nobody was contacted.
    Abandoned,
    Staged(Staged),
    Failed(String),
}

impl DomainServices {
    /// Who is reading: one account lookup for a whole listing.
    pub(super) async fn episode_viewer(
        &self,
        user_id: Uuid,
    ) -> Result<EpisodeViewer, ServiceError> {
        let account = self.db.account_by_id(user_id).await?;
        Ok(self.viewer_of(
            user_id,
            account.map(|account| (account.role == AccountRole::Admin, account.disabled)),
        ))
    }

    /// The same, read inside a write. A role is changed, and an account
    /// disabled, under the writer gate; a viewer read before the gate was
    /// taken may be one a demotion has replaced while the request waited
    /// for it, and a write must not be decided, nor an episode marked as a
    /// manager's, on that.
    async fn episode_viewer_in(
        &self,
        tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
        user_id: Uuid,
    ) -> Result<EpisodeViewer, ServiceError> {
        let account: Option<(String, i64)> =
            sqlx::query_as("SELECT role, disabled FROM account WHERE id=?")
                .bind(user_id.to_string())
                .fetch_optional(&mut **tx)
                .await?;
        Ok(self.viewer_of(
            user_id,
            account.map(|(role, disabled)| (role == "admin", disabled != 0)),
        ))
    }

    /// What an account is to podcasts, from whether it is an administrator
    /// and whether it is disabled; `None` for an account that does not exist.
    fn viewer_of(&self, user: Uuid, account: Option<(bool, bool)>) -> EpisodeViewer {
        let enabled =
            self.podcasts.settings.enabled && account.is_some_and(|(_, disabled)| !disabled);
        let manager = enabled && account.is_some_and(|(admin, _)| admin);
        EpisodeViewer {
            user,
            manager,
            listener: enabled && !manager && self.listeners_may_download(),
            enabled,
        }
    }

    /// Whether RFC-035 is open: either share at zero closes it.
    fn listeners_may_download(&self) -> bool {
        self.podcasts.settings.account_quota_bytes > 0
            && self.podcasts.settings.listeners_quota_bytes > 0
    }

    /// What `GET /api/v2/podcasts` says of this account's downloads.
    pub(super) async fn podcast_downloads(
        &self,
        viewer: &EpisodeViewer,
    ) -> Result<PodcastDownloads, ServiceError> {
        if viewer.manager {
            return Ok(PodcastDownloads {
                allowed: true,
                used_bytes: None,
                limit_bytes: None,
            });
        }
        let used: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(file_size), 0) FROM podcast_episode \
             WHERE status='completed' AND requested_as='listener' AND requested_by=?",
        )
        .bind(viewer.user.to_string())
        .fetch_one(self.db.pool())
        .await?;
        Ok(PodcastDownloads {
            allowed: viewer.listener,
            used_bytes: Some(used),
            limit_bytes: Some(self.podcasts.settings.account_quota_bytes),
        })
    }

    /// Queues an episode's download and answers at once.
    ///
    /// An episode already stored, or on its way, stays as it is and costs the
    /// caller nothing. One that failed is fetched again; one a manager
    /// deleted, by a manager only.
    pub async fn download_podcast_episode(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), DownloadFailure> {
        // In a task of its own: a request dropped while the write commits —
        // a client gone, the route's timeout — would otherwise leave the
        // episode `downloading` with no download started for it, answering
        // `202` to everybody after and holding a place in the counts.
        self.start_download(user_id, id, false).await
    }

    /// The same, for a surface that gives it to managers only: Subsonic,
    /// whose `downloadPodcastEpisode` stays held to `podcastRole` (RFC-035
    /// decision 6). The role is asked of the one reading that decides
    /// everything else, so an account demoted between a check made by the
    /// caller and this one is not queued as the listener it has become.
    pub async fn download_podcast_episode_as_manager(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), ServiceError> {
        match self.start_download(user_id, id, true).await {
            Ok(()) => Ok(()),
            Err(DownloadFailure::Service(error)) => Err(error),
            // A listener's bounds, which a manager is never held to.
            Err(DownloadFailure::Full(_) | DownloadFailure::Rate(_)) => {
                Err(ServiceError::Forbidden)
            }
        }
    }

    async fn start_download(
        &self,
        user_id: Uuid,
        id: Uuid,
        managers_only: bool,
    ) -> Result<(), DownloadFailure> {
        let this = self.clone();
        tokio::spawn(async move { this.queue_download(user_id, id, managers_only).await })
            .await
            .map_err(|_| ServiceError::Unavailable)?
    }

    async fn queue_download(
        &self,
        user_id: Uuid,
        id: Uuid,
        managers_only: bool,
    ) -> Result<(), DownloadFailure> {
        let viewer = self.episode_viewer(user_id).await?;
        if !viewer.manager && (managers_only || !viewer.listener) {
            return Err(ServiceError::Forbidden.into());
        }
        let attempt = Uuid::new_v4();
        let now = now_ms();
        let manager = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // Asked again, now that nothing can change it: the refusal above
            // spares the gate to a request that had no chance, and decides
            // nothing.
            let viewer = self.episode_viewer_in(&mut tx, user_id).await?;
            if !viewer.manager && (managers_only || !viewer.listener) {
                return Err(ServiceError::Forbidden.into());
            }
            let row = sqlx::query(
                "SELECT e.status, e.file_name, c.directory_id FROM podcast_episode e \
                 JOIN podcast_channel c ON c.id=e.channel_id WHERE e.id=?",
            )
            .bind(id.to_string())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ServiceError::NotFound)?;
            let status: String = row.try_get("status")?;
            let file: Option<String> = row.try_get("file_name")?;
            let known = row.try_get::<Option<i64>, _>("directory_id")?.is_some();
            // A pasted feed's episodes are its manager's to choose, and what
            // a manager deleted does not come back through a listener.
            if !viewer.manager && (!known || status == "deleted") {
                return Err(ServiceError::NotFound.into());
            }
            if status == "downloading" || (status == "completed" && self.is_stored(file).await) {
                return Ok(());
            }
            // From here the episode is fetched: new, failed, deleted for a
            // manager, or stored in the database with no file on disk, which
            // a write that failed and could not put its file back leaves. It
            // is repaired here, by whoever asks, and not at start for every
            // episode at once.
            if !viewer.manager {
                self.listener_may_queue(&mut tx, user_id, id, now).await?;
            }
            let queued: Result<(), sqlx::Error> = async {
                sqlx::query(
                    "UPDATE podcast_episode SET status='downloading', error_code=NULL, \
                       file_name=NULL, file_size=NULL, content_hash=NULL, suffix=NULL, \
                       requested_by=?, requested_as=?, download_id=?, updated_at=? WHERE id=?",
                )
                .bind(user_id.to_string())
                .bind(if viewer.manager {
                    "manager"
                } else {
                    "listener"
                })
                .bind(attempt.to_string())
                .bind(now)
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
                tx.commit().await
            }
            .await;
            if let Err(error) = queued {
                // Nothing was queued, so the hour is not spent.
                if !viewer.manager {
                    self.podcasts.download_hours.give_back(user_id, now);
                }
                return Err(error.into());
            }
            // The reading made inside the write, which is the one the row
            // was marked from: the line the download stands in is its
            // `requested_as`.
            viewer.manager
        };
        let this = self.clone();
        tokio::spawn(async move { this.run_download(id, attempt, manager).await });
        Ok(())
    }

    /// Whether the file a stored episode names is on disk. Anything but a
    /// plain "it is not there" counts as stored: a folder that cannot be
    /// read is no reason to fetch an episode again.
    async fn is_stored(&self, file_name: Option<String>) -> bool {
        match file_name {
            Some(name) => !matches!(
                tokio::fs::try_exists(self.podcasts.settings.dir.join(name)).await,
                Ok(false)
            ),
            None => false,
        }
    }

    /// The bounds of RFC-035 decision 3, in its order: the shares, the
    /// counts of waiting episodes, the hour. Read inside the write that
    /// queues, so that two requests sent at once do not both pass a count
    /// made before either wrote. The hour is taken last: only a request that
    /// queues spends it.
    async fn listener_may_queue(
        &self,
        tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
        user_id: Uuid,
        asked: Uuid,
        now: i64,
    ) -> Result<(), DownloadFailure> {
        let settings = &self.podcasts.settings;
        // Not the episode asked for: it is counted only when it is stored
        // with no file, about to be fetched again, and those bytes are on no
        // disk. Counted, they would refuse the one request that repairs it.
        let (mine, all): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(CASE WHEN requested_by=? THEN file_size END), 0), \
                    COALESCE(SUM(file_size), 0) \
             FROM podcast_episode \
             WHERE status='completed' AND requested_as='listener' AND id<>?",
        )
        .bind(user_id.to_string())
        .bind(asked.to_string())
        .fetch_one(&mut **tx)
        .await?;
        let spent = |used: i64, limit: u64| u64::try_from(used).unwrap_or(u64::MAX) >= limit;
        if spent(mine, settings.account_quota_bytes) {
            return Err(DownloadFailure::Full(DownloadFull::Account));
        }
        if spent(all, settings.listeners_quota_bytes) {
            return Err(DownloadFailure::Full(DownloadFull::Listeners));
        }
        let (waiting_mine, waiting_all): (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(CASE WHEN requested_by=? THEN 1 END), 0), COUNT(*) \
             FROM podcast_episode WHERE status='downloading' AND requested_as='listener'",
        )
        .bind(user_id.to_string())
        .fetch_one(&mut **tx)
        .await?;
        if waiting_mine >= ACCOUNT_WAITING || waiting_all >= LISTENERS_WAITING {
            return Err(DownloadFailure::Rate(DownloadRate::Busy));
        }
        if !self.podcasts.download_hours.take(user_id, now) {
            return Err(DownloadFailure::Rate(DownloadRate::Hour));
        }
        Ok(())
    }

    async fn run_download(&self, id: Uuid, attempt: Uuid, manager: bool) {
        let _turn = self.podcasts.line.turn(manager).await;
        let recorded = match self.fetch_episode(id, attempt).await {
            Fetched::Abandoned => return,
            Fetched::Staged(staged) => self.publish_episode(id, attempt, staged).await,
            Fetched::Failed(code) => {
                tracing::warn!(reason = %code, "a podcast episode could not be downloaded");
                self.record_download_error(id, attempt, &code).await
            }
        };
        if let Err(error) = recorded {
            tracing::error!(error = %error, "a podcast download could not be recorded");
            // Left `downloading`, the episode would answer `202` to every
            // request and hold a place in its account's count with nothing
            // running for it. Once more, as a failure; a database that
            // refuses this too leaves the row for the next boot to reset.
            if let Err(error) = self.record_download_error(id, attempt, "unavailable").await {
                tracing::error!(error = %error, "a failed podcast download could not be recorded");
            }
        }
    }

    /// Returns once the episode no longer names `attempt`: given back,
    /// deleted, or its channel removed. Never returns otherwise.
    async fn attempt_lost(&self, id: Uuid, attempt: Uuid) {
        loop {
            tokio::time::sleep(ATTEMPT_CHECK).await;
            let current: Result<Option<i64>, sqlx::Error> = sqlx::query_scalar(
                "SELECT 1 FROM podcast_episode \
                 WHERE id=? AND status='downloading' AND download_id=?",
            )
            .bind(id.to_string())
            .bind(attempt.to_string())
            .fetch_optional(self.db.pool())
            .await;
            // A read that fails says nothing either way: the download goes
            // on, and the write that ends it decides.
            if matches!(current, Ok(None)) {
                return;
            }
        }
    }

    /// The download itself: into a staging file named after the attempt,
    /// bounded by the episode ceiling and what is left of the quota and, for
    /// a listener's, of the two shares; hashed as it is written and
    /// recognised from its first bytes.
    async fn fetch_episode(&self, id: Uuid, attempt: Uuid) -> Fetched {
        let settings = &self.podcasts.settings;
        // Read once the turn is held, and before anybody is contacted: an
        // attempt given back while it waited makes no request at all.
        let plan = sqlx::query(
            "SELECT e.enclosure_url, e.requested_by, e.requested_as, \
                    (SELECT COALESCE(SUM(o.file_size), 0) FROM podcast_episode o \
                     WHERE o.status='completed') AS used, \
                    (SELECT COALESCE(SUM(o.file_size), 0) FROM podcast_episode o \
                     WHERE o.status='completed' AND o.requested_as='listener') \
                      AS listeners_used, \
                    (SELECT COALESCE(SUM(o.file_size), 0) FROM podcast_episode o \
                     WHERE o.status='completed' AND o.requested_as='listener' \
                       AND o.requested_by=e.requested_by) AS account_used \
             FROM podcast_episode e \
             WHERE e.id=? AND e.status='downloading' AND e.download_id=?",
        )
        .bind(id.to_string())
        .bind(attempt.to_string())
        .fetch_optional(self.db.pool())
        .await;
        let row = match plan {
            Ok(Some(row)) => row,
            Ok(None) => return Fetched::Abandoned,
            Err(_) => return Fetched::Failed("unavailable".to_owned()),
        };
        let read = || -> Result<_, sqlx::Error> {
            Ok((
                row.try_get::<String, _>("enclosure_url")?,
                row.try_get::<Option<String>, _>("requested_by")?,
                row.try_get::<Option<String>, _>("requested_as")?,
                row.try_get::<i64, _>("used")?,
                row.try_get::<i64, _>("listeners_used")?,
                row.try_get::<i64, _>("account_used")?,
            ))
        };
        let Ok((enclosure, requested_by, requested_as, used, listeners_used, account_used)) =
            read()
        else {
            return Fetched::Failed("unavailable".to_owned());
        };
        let left =
            |limit: u64, used: i64| limit.saturating_sub(u64::try_from(used).unwrap_or(u64::MAX));
        let instance = left(settings.quota_bytes, used);
        let mut ceiling = settings.max_episode_bytes.min(instance);
        let mut over = if instance < settings.max_episode_bytes {
            "quota_exceeded"
        } else {
            "too_large"
        };
        if requested_as.as_deref() == Some("listener") {
            let mut share = left(settings.listeners_quota_bytes, listeners_used);
            // An account deleted since it asked holds no share of its own any
            // more; the listeners' still holds its episode.
            if requested_by.is_some() {
                share = share.min(left(settings.account_quota_bytes, account_used));
            }
            if share < ceiling {
                ceiling = share;
                over = "share_exceeded";
            }
        }
        if ceiling == 0 {
            return Fetched::Failed(over.to_owned());
        }
        let Ok(url) = url::Url::parse(&enclosure) else {
            return Fetched::Failed("destination_refused".to_owned());
        };
        if tokio::fs::create_dir_all(&settings.dir).await.is_err() {
            return Fetched::Failed("unavailable".to_owned());
        }
        let staging = settings.dir.join(format!("{}.part", attempt.simple()));
        let policy = self.podcast_policy(settings.download_timeout);
        let written = tokio::select! {
            written = tokio::time::timeout(
                settings.download_timeout,
                write_bounded(&url, policy, &staging, ceiling, over),
            ) => written.unwrap_or_else(|_| Err("unreached".to_owned())),
            () = self.attempt_lost(id, attempt) => {
                let _ = tokio::fs::remove_file(&staging).await;
                return Fetched::Abandoned;
            }
        };
        let (size, hash, head) = match written {
            Ok(written) => written,
            Err(code) => {
                let _ = tokio::fs::remove_file(&staging).await;
                return Fetched::Failed(code);
            }
        };
        let Some((suffix, _)) = podcast::sniff_audio(&head) else {
            let _ = tokio::fs::remove_file(&staging).await;
            return Fetched::Failed("not_audio".to_owned());
        };
        Fetched::Staged(Staged {
            path: staging,
            size: i64::try_from(size).unwrap_or(i64::MAX),
            hash,
            suffix,
        })
    }

    /// Gives a staged file the episode's name and marks the episode stored,
    /// for the attempt the episode still names and for no other.
    ///
    /// The attempt is read, the file renamed and the row written under one
    /// hold of the writer gate: an attempt that lost its episode never puts a
    /// file under the episode's name, and a write that fails takes the file
    /// away again.
    async fn publish_episode(
        &self,
        id: Uuid,
        attempt: Uuid,
        staged: Staged,
    ) -> Result<(), ServiceError> {
        // Derived, never read from the feed: the episode's id and a suffix
        // from a fixed list.
        let file_name = format!("{}.{}", id.simple(), staged.suffix);
        let target = self.podcasts.settings.dir.join(&file_name);
        let _writer = self.db.writer_guard().await;
        let written: Result<bool, ServiceError> = async {
            let mut tx = self.db.begin_write(&_writer).await?;
            let current: Option<i64> = sqlx::query_scalar(
                "SELECT 1 FROM podcast_episode \
                 WHERE id=? AND status='downloading' AND download_id=?",
            )
            .bind(id.to_string())
            .bind(attempt.to_string())
            .fetch_optional(&mut *tx)
            .await?;
            if current.is_none() {
                return Ok(false);
            }
            if tokio::fs::rename(&staged.path, &target).await.is_err() {
                sqlx::query(
                    "UPDATE podcast_episode SET status='error', error_code='unavailable', \
                       updated_at=? WHERE id=? AND status='downloading' AND download_id=?",
                )
                .bind(now_ms())
                .bind(id.to_string())
                .bind(attempt.to_string())
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                return Ok(false);
            }
            let stored: Result<(), sqlx::Error> = async {
                sqlx::query(
                    "UPDATE podcast_episode SET status='completed', error_code=NULL, \
                       file_name=?, file_size=?, content_hash=?, suffix=?, updated_at=? \
                     WHERE id=? AND status='downloading' AND download_id=?",
                )
                .bind(&file_name)
                .bind(staged.size)
                .bind(&staged.hash)
                .bind(staged.suffix)
                .bind(now_ms())
                .bind(id.to_string())
                .bind(attempt.to_string())
                .execute(&mut *tx)
                .await?;
                tx.commit().await
            }
            .await;
            if let Err(error) = stored {
                // Still under the gate: no other attempt can have put a file
                // under this name since the rename above.
                let _ = tokio::fs::remove_file(&target).await;
                return Err(error.into());
            }
            Ok(true)
        }
        .await;
        if !matches!(written, Ok(true)) {
            // Its own file, named after the attempt: never another's.
            let _ = tokio::fs::remove_file(&staged.path).await;
        }
        written.map(|_| ())
    }

    async fn record_download_error(
        &self,
        id: Uuid,
        attempt: Uuid,
        code: &str,
    ) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut connection = self.db.pool().acquire().await?;
        sqlx::query(
            "UPDATE podcast_episode SET status='error', error_code=?, updated_at=? \
             WHERE id=? AND status='downloading' AND download_id=?",
        )
        .bind(code)
        .bind(now_ms())
        .bind(id.to_string())
        .bind(attempt.to_string())
        .execute(&mut *connection)
        .await?;
        Ok(())
    }

    /// Gives an episode's copy back: the file goes and the episode is `new`
    /// again, in the list, for anybody to ask for (RFC-035 decision 5).
    ///
    /// For the account that asked for it as a listener, and for every
    /// manager. Not a deletion: a `deleted` episode answers as one that does
    /// not exist, and so does one with nothing to give back.
    pub async fn remove_podcast_download(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), ServiceError> {
        // In a task of its own, as queueing is: the file is set aside, the
        // write committed and the file removed, and a request dropped part
        // of the way — a client gone, the route's timeout — would leave an
        // episode stored in the database and its file under another name.
        let this = self.clone();
        tokio::spawn(async move { this.give_copy_back(user_id, id).await })
            .await
            .map_err(|_| ServiceError::Unavailable)?
    }

    async fn give_copy_back(&self, user_id: Uuid, id: Uuid) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let viewer = self.episode_viewer_in(&mut tx, user_id).await?;
        // Who may, and the change, are one write: a status read before the
        // gate could be one a manager's deletion has replaced since.
        let row = sqlx::query(
            "SELECT e.status, e.file_name, e.requested_by, e.requested_as, c.directory_id \
             FROM podcast_episode e JOIN podcast_channel c ON c.id=e.channel_id WHERE e.id=?",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ServiceError::NotFound)?;
        let status: String = row.try_get("status")?;
        let rights = viewer.rights(
            &status,
            row.try_get::<Option<String>, _>("requested_by")?.as_deref(),
            row.try_get::<Option<String>, _>("requested_as")?.as_deref(),
            row.try_get::<Option<i64>, _>("directory_id")?.is_some(),
            // Whether the file is there changes nothing to who may give it
            // back.
            true,
        );
        if !rights.can_remove_download {
            return Err(ServiceError::NotFound);
        }
        let file: Option<String> = row.try_get("file_name")?;
        sqlx::query(
            "UPDATE podcast_episode SET status='new', error_code=NULL, file_name=NULL, \
               file_size=NULL, content_hash=NULL, suffix=NULL, requested_by=NULL, \
               requested_as=NULL, download_id=NULL, updated_at=? WHERE id=?",
        )
        .bind(now_ms())
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        // The file is set aside before the commit and removed after it: a
        // copy whose file would not move is not given back, and stays stored
        // and counted, to be given back again; and a commit that fails has
        // its file put back. Under the gate, since the next attempt names
        // its file after this episode too.
        let aside = match self.set_episode_file_aside(file.as_deref()).await {
            Ok(aside) => aside,
            Err(error) => {
                tx.rollback().await?;
                return Err(error);
            }
        };
        let committed = tx.commit().await;
        self.settle_episode_file(aside, committed).await?;
        self.remove_episode_strays(id).await;
        Ok(())
    }
}
