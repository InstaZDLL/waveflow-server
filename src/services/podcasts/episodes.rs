//! Episodes: reading them, deleting them, streaming them, and the bookmarks
//! kept in them. Downloading one, and giving its copy back, is `downloads`.

use super::*;

impl DomainServices {
    /// The newest episodes across every channel.
    pub async fn newest_podcast_episodes(
        &self,
        user_id: Uuid,
        count: i64,
    ) -> Result<Vec<PodcastEpisodeItem>, ServiceError> {
        let rows = sqlx::query(concat!(
            episode_columns!(),
            "WHERE e.status<>'deleted' \
             ORDER BY e.published_at DESC NULLS LAST, e.id LIMIT ?"
        ))
        .bind(user_id.to_string())
        .bind(count.clamp(0, NEWEST_EPISODES_MAX))
        .fetch_all(self.db.pool())
        .await?;
        let viewer = self.episode_viewer(user_id).await?;
        let files = self.stored_files().await;
        rows.into_iter()
            .map(|row| episode_from_row(row, &viewer, &files))
            .collect::<Result<Vec<_>, _>>()
            .map_err(ServiceError::from)
    }

    pub async fn podcast_episode(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<PodcastEpisodeItem, ServiceError> {
        let row = sqlx::query(concat!(episode_columns!(), "WHERE e.id=?"))
            .bind(user_id.to_string())
            .bind(id.to_string())
            .fetch_optional(self.db.pool())
            .await?
            .ok_or(ServiceError::NotFound)?;
        Ok(episode_from_row(
            row,
            &self.episode_viewer(user_id).await?,
            &self.stored_files().await,
        )?)
    }

    /// Removes an episode's file and marks it deleted, so the next refresh
    /// does not bring it back.
    pub async fn delete_podcast_episode(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), ServiceError> {
        // In a task of its own: the file is set aside, the write committed
        // and the file removed, and a request dropped part of the way would
        // leave an episode stored in the database and its file under
        // another name.
        let this = self.clone();
        tokio::spawn(async move { this.forget_episode(user_id, id).await })
            .await
            .map_err(|_| ServiceError::Unavailable)?
    }

    async fn forget_episode(&self, user_id: Uuid, id: Uuid) -> Result<(), ServiceError> {
        self.require_podcast_manager(user_id).await?;
        {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // Asked again inside the write: a role is changed under this
            // gate, and the reading above may be one a demotion replaced
            // while the request waited for it.
            let manager: Option<i64> = sqlx::query_scalar(
                "SELECT 1 FROM account WHERE id=? AND role='admin' AND disabled=0",
            )
            .bind(user_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
            if manager.is_none() {
                return Err(ServiceError::Forbidden);
            }
            let file: Option<Option<String>> =
                sqlx::query_scalar("SELECT file_name FROM podcast_episode WHERE id=?")
                    .bind(id.to_string())
                    .fetch_optional(&mut *tx)
                    .await?;
            let Some(file) = file else {
                tx.rollback().await?;
                return Err(ServiceError::NotFound);
            };
            sqlx::query(
                "UPDATE podcast_episode SET status='deleted', error_code=NULL, file_name=NULL, \
                   file_size=NULL, content_hash=NULL, suffix=NULL, requested_by=NULL, \
                   requested_as=NULL, download_id=NULL, updated_at=? WHERE id=?",
            )
            .bind(now_ms())
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
            // The file is set aside before the commit and removed after
            // it, under the gate: an episode whose file would not move stays
            // stored, to be deleted again, rather than leave bytes on disk
            // that no row names; a commit that fails has its file put back;
            // and a manager who asks for this episode again at once names
            // its file as this one was.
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

    /// Removes any file named after this episode, whatever the row says of
    /// one. Called once an episode has been given back or deleted, under
    /// the gate.
    ///
    /// A row can lose the name of a file that exists: an episode stored
    /// while its folder's disk was away is asked for again, the row forgets
    /// its file to be fetched anew, the fetch fails, and the disk comes
    /// back. The start's sweep keeps that file, since its episode exists;
    /// giving the copy back or deleting the episode is the moment somebody
    /// said those bytes should go, and their name is derived from the
    /// episode's id, so they can be found without the row.
    pub(super) async fn remove_episode_strays(&self, id: Uuid) {
        for suffix in EPISODE_SUFFIXES {
            let _ = self
                .remove_episode_file(&format!("{}.{suffix}", id.simple()))
                .await;
        }
    }

    /// The names in the podcast folder, read once for a whole listing: which
    /// of its stored episodes have their file.
    pub(super) async fn stored_files(&self) -> StoredFiles {
        let mut names = std::collections::HashSet::new();
        match tokio::fs::read_dir(&self.podcasts.settings.dir).await {
            Ok(mut entries) => loop {
                match entries.next_entry().await {
                    Ok(Some(entry)) => {
                        if let Some(name) = entry.file_name().to_str() {
                            names.insert(name.to_owned());
                        }
                    }
                    Ok(None) => break StoredFiles::Listed(names),
                    // Half a listing would call missing every file it did
                    // not reach.
                    Err(_) => break StoredFiles::Unread,
                }
            },
            // No folder: nothing was ever stored, or everything is gone.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                StoredFiles::Listed(names)
            }
            Err(_) => StoredFiles::Unread,
        }
    }

    /// Moves a stored episode's file out of its name, to a staging name
    /// beside it, and answers where it went and what it was called; `None`
    /// when there is no file to move. The first half of forgetting a file:
    /// the write that forgets it is committed next, and
    /// [`Self::settle_episode_file`] then removes the file, or puts it back
    /// if that write failed. Removing it outright before the commit would
    /// leave, on a commit that fails, an episode stored in the database and
    /// gone from the disk.
    ///
    /// A name that will not move — or that is not a regular file, which this
    /// code never wrote — refuses the whole operation: nothing is changed.
    pub(super) async fn set_episode_file_aside(
        &self,
        file_name: Option<&str>,
    ) -> Result<Option<(std::path::PathBuf, std::path::PathBuf)>, ServiceError> {
        let Some(file_name) = file_name.filter(|name| is_episode_file_name(name)) else {
            return Ok(None);
        };
        let dir = &self.podcasts.settings.dir;
        let stored = dir.join(file_name);
        match tokio::fs::symlink_metadata(&stored).await {
            Ok(found) if found.is_file() => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(_) | Err(_) => {
                tracing::warn!("a podcast episode's file is not one that can be removed");
                return Err(ServiceError::Unavailable);
            }
        }
        // Its own name and a suffix that says where it is. A process that
        // dies before the commit leaves the row saying the episode is
        // stored: the next start finds this file, knows whose it is from its
        // name, and puts it back (`reconcile_podcasts`).
        let aside = dir.join(format!("{file_name}.{ASIDE}"));
        match tokio::fs::rename(&stored, &aside).await {
            Ok(()) => Ok(Some((aside, stored))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => {
                tracing::warn!(error = %error, "a podcast episode's file could not be removed");
                Err(ServiceError::Unavailable)
            }
        }
    }

    /// The second half: the write is committed and the file goes, or it
    /// failed and the file is put back under its name.
    pub(super) async fn settle_episode_file(
        &self,
        aside: Option<(std::path::PathBuf, std::path::PathBuf)>,
        committed: Result<(), sqlx::Error>,
    ) -> Result<(), ServiceError> {
        match (committed, aside) {
            (Ok(()), None) => Ok(()),
            (Ok(()), Some((aside, _))) => {
                if let Err(error) = tokio::fs::remove_file(&aside).await {
                    // Forgotten by the database and still on disk, under a
                    // staging name: the sweep at start takes it.
                    tracing::warn!(error = %error, "a podcast episode's file could not be removed");
                }
                Ok(())
            }
            (Err(error), aside) => {
                if let Some((aside, stored)) = aside {
                    if let Err(error) = tokio::fs::rename(&aside, &stored).await {
                        // The row still says stored and its file is under
                        // a staging name: whoever asks for the episode next
                        // has it fetched again.
                        tracing::error!(error = %error, "a podcast episode's file could not be put back");
                    }
                }
                Err(error.into())
            }
        }
    }

    /// Unlinks a stored episode by the name the database holds for it, which
    /// this code derived. Checked again here anyway: a name that is not one
    /// this code could have produced is not unlinked.
    ///
    /// Answers whether the file is gone, one that was never there included.
    /// A caller that gives bytes back to a share waits for `true`: a file
    /// still on disk with no row naming it would be counted by nobody.
    #[must_use]
    pub(super) async fn remove_episode_file(&self, file_name: &str) -> bool {
        if !is_episode_file_name(file_name) {
            return true;
        }
        match tokio::fs::remove_file(self.podcasts.settings.dir.join(file_name)).await {
            Ok(()) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(error) => {
                tracing::warn!(error = %error, "a podcast episode's file could not be removed");
                false
            }
        }
    }

    /// What the media service streams for an episode id, when the episode is
    /// stored. Any account may play one.
    pub async fn podcast_stream_source(
        &self,
        episode_id: Uuid,
    ) -> Result<Option<crate::storage::catalog::StreamTrack>, ServiceError> {
        let row = sqlx::query(
            "SELECT file_name, content_hash, suffix, duration_ms FROM podcast_episode \
             WHERE id=? AND status='completed'",
        )
        .bind(episode_id.to_string())
        .fetch_optional(self.db.pool())
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(crate::storage::catalog::StreamTrack {
            id: episode_id,
            library_id: Uuid::nil(),
            library_root: self.podcasts.settings.dir.clone(),
            relative_path: row.try_get("file_name")?,
            full_hash: row.try_get("content_hash")?,
            codec: row.try_get("suffix")?,
            bitrate: None,
            duration_ms: row.try_get::<Option<i64>, _>("duration_ms")?.unwrap_or(0),
            available: true,
            // The server's own folder, written by its downloads: no link in
            // it is ever followed (RFC-021), and an episode carries no
            // ReplayGain tags (RFC-022).
            link_policy: crate::library::link_roots::LinkPolicy::default(),
            replay_gain: crate::media::replay_gain::ReplayGainTags::default(),
        }))
    }

    /// What a stream route plays for an id: the track this account can read,
    /// or else a stored podcast episode.
    pub async fn stream_source_for_user(
        &self,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<Option<crate::storage::catalog::StreamTrack>, ServiceError> {
        if let Some(track) = self.db.stream_track_for_user(user_id, id).await? {
            return Ok(Some(track));
        }
        self.podcast_stream_source(id).await
    }

    /// Whether `id` names an episode that has not been deleted. The bookmark
    /// surfaces ask before treating an id as a track.
    pub(in crate::services) async fn is_podcast_episode(
        &self,
        id: Uuid,
    ) -> Result<bool, ServiceError> {
        let found: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM podcast_episode WHERE id=? AND status<>'deleted'")
                .bind(id.to_string())
                .fetch_optional(self.db.pool())
                .await?;
        Ok(found.is_some())
    }

    pub(in crate::services) async fn set_episode_bookmark(
        &self,
        user_id: Uuid,
        episode_id: Uuid,
        position_ms: i64,
        comment: Option<&str>,
    ) -> Result<(), ServiceError> {
        let now = now_ms();
        let _writer = self.db.writer_guard().await;
        let mut connection = self.db.pool().acquire().await?;
        sqlx::query(
            "INSERT INTO podcast_bookmark \
               (user_id, episode_id, position_ms, comment, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?) \
             ON CONFLICT (user_id, episode_id) DO UPDATE SET position_ms=excluded.position_ms, \
               comment=excluded.comment, updated_at=excluded.updated_at",
        )
        .bind(user_id.to_string())
        .bind(episode_id.to_string())
        .bind(position_ms)
        .bind(comment)
        .bind(now)
        .bind(now)
        .execute(&mut *connection)
        .await?;
        Ok(())
    }

    pub(in crate::services) async fn delete_episode_bookmark(
        &self,
        user_id: Uuid,
        episode_id: Uuid,
    ) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut connection = self.db.pool().acquire().await?;
        sqlx::query("DELETE FROM podcast_bookmark WHERE user_id=? AND episode_id=?")
            .bind(user_id.to_string())
            .bind(episode_id.to_string())
            .execute(&mut *connection)
            .await?;
        Ok(())
    }

    /// This account's episode bookmarks, most recently changed first.
    pub async fn episode_bookmarks(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<EpisodeBookmark>, ServiceError> {
        let rows = sqlx::query(concat!(
            episode_columns!(),
            "WHERE b.position_ms IS NOT NULL AND e.status<>'deleted' \
             ORDER BY b.updated_at DESC, e.id"
        ))
        .bind(user_id.to_string())
        .fetch_all(self.db.pool())
        .await?;
        let details: HashMap<String, (Option<String>, i64, i64)> = sqlx::query(
            "SELECT episode_id, comment, created_at, updated_at FROM podcast_bookmark \
             WHERE user_id=?",
        )
        .bind(user_id.to_string())
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(|row| {
            Ok((
                row.try_get::<String, _>("episode_id")?,
                (
                    row.try_get("comment")?,
                    row.try_get("created_at")?,
                    row.try_get("updated_at")?,
                ),
            ))
        })
        .collect::<Result<_, sqlx::Error>>()?;
        let mut bookmarks = Vec::with_capacity(rows.len());
        let viewer = self.episode_viewer(user_id).await?;
        let files = self.stored_files().await;
        for row in rows {
            let episode = episode_from_row(row, &viewer, &files)?;
            let (comment, created_at, updated_at) = details
                .get(&episode.id.to_string())
                .cloned()
                .unwrap_or((None, 0, 0));
            bookmarks.push(EpisodeBookmark {
                position_ms: episode.position_ms.unwrap_or(0),
                comment,
                created_at,
                updated_at,
                episode,
            });
        }
        Ok(bookmarks)
    }
}

/// Whether `file_name` is one this code could have given a stored episode:
/// an id and a suffix from the fixed list's alphabet.
pub(super) fn is_episode_file_name(file_name: &str) -> bool {
    file_name.split_once('.').is_some_and(|(stem, suffix)| {
        Uuid::parse_str(stem).is_ok()
            && !suffix.is_empty()
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

/// What the podcast folder holds, as far as it could be read.
pub(super) enum StoredFiles {
    Listed(std::collections::HashSet<String>),
    /// The folder could not be read: nothing is said to be missing on that.
    Unread,
}

impl StoredFiles {
    pub(super) fn has(&self, file_name: &str) -> bool {
        match self {
            Self::Listed(names) => names.contains(file_name),
            Self::Unread => true,
        }
    }
}

/// The suffixes a stored episode's file may carry: the ones
/// `podcast::sniff_audio` chooses among.
pub(super) const EPISODE_SUFFIXES: [&str; 6] = ["mp3", "m4a", "ogg", "flac", "wav", "aac"];

/// What follows a stored file's name while the write that forgets it is
/// being committed.
pub(super) const ASIDE: &str = "aside";
