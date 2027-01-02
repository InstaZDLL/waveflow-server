//! Adding a set of tracks to a playlist without repeating one, taking them
//! back, and saying which playlists hold them already.

use std::collections::HashSet;

use super::*;

impl DomainServices {
    /// How many of `tracks` each of this account's own playlists holds,
    /// counted once however often a playlist repeats one. A playlist holding
    /// none is not listed. Counted over the tracks this account can read, as
    /// every other count of a playlist is.
    pub async fn playlist_membership(
        &self,
        user_id: Uuid,
        tracks: &[Uuid],
    ) -> Result<Vec<PlaylistMembership>, ServiceError> {
        if tracks.len() > MAX_PLAYLIST_TRACKS {
            return Err(ServiceError::Invalid);
        }
        let tracks = serde_json::to_string(tracks).map_err(|_| ServiceError::Invalid)?;
        sqlx::query(
            "SELECT pt.playlist_id, COUNT(DISTINCT pt.track_id) AS held \
             FROM playlist_track pt \
             JOIN playlist p ON p.id=pt.playlist_id AND p.owner_user_id=? \
             JOIN track t ON t.id=pt.track_id AND t.is_available=1 \
             JOIN library_member m ON m.library_id=t.library_id AND m.user_id=p.owner_user_id \
             WHERE pt.track_id IN (SELECT value FROM json_each(?)) \
             GROUP BY pt.playlist_id ORDER BY pt.playlist_id",
        )
        .bind(user_id.to_string())
        .bind(tracks)
        .fetch_all(self.db.pool())
        .await?
        .into_iter()
        .map(|row| {
            Ok(PlaylistMembership {
                playlist_id: parse_uuid(row.try_get("playlist_id")?)?,
                held: row.try_get("held")?,
            })
        })
        .collect()
    }

    /// Appends those of `tracks` the playlist does not hold, and answers them.
    ///
    /// What is missing is read under the writer, so two devices adding one
    /// album at once leave one copy of it.
    pub async fn add_missing_playlist_tracks(
        &self,
        user_id: Uuid,
        id: Uuid,
        tracks: &[Uuid],
        context: MutationContext,
    ) -> Result<PlaylistAddition, ServiceError> {
        let mut added = Vec::new();
        let applied = self
            .edit_tracks(
                user_id,
                id,
                tracks,
                "add-missing",
                context,
                |stored, _, asked| {
                    let mut held: HashSet<Uuid> = stored.iter().copied().collect();
                    added = asked
                        .iter()
                        .copied()
                        .filter(|track| held.insert(*track))
                        .collect();
                    stored.iter().chain(&added).copied().collect()
                },
            )
            .await?;
        Ok(PlaylistAddition {
            added: applied.then_some(added),
        })
    }

    /// Removes every entry of `tracks` this account is shown, and answers the
    /// tracks that went. Hidden entries stay, for when their track comes back,
    /// as they do for a removal by position.
    pub async fn remove_playlist_tracks(
        &self,
        user_id: Uuid,
        id: Uuid,
        tracks: &[Uuid],
        context: MutationContext,
    ) -> Result<PlaylistRemoval, ServiceError> {
        let mut removed = Vec::new();
        let applied = self
            .edit_tracks(
                user_id,
                id,
                tracks,
                "remove-tracks",
                context,
                |stored, visible, asked| {
                    let held: HashSet<Uuid> = stored.iter().copied().collect();
                    let mut gone = HashSet::new();
                    removed = asked
                        .iter()
                        .copied()
                        .filter(|track| held.contains(track) && visible.contains(track))
                        .filter(|track| gone.insert(*track))
                        .collect();
                    stored
                        .iter()
                        .copied()
                        .filter(|track| !gone.contains(track))
                        .collect()
                },
            )
            .await?;
        Ok(PlaylistRemoval {
            removed: applied.then_some(removed),
        })
    }

    /// One edit of a playlist's track list by the tracks it is about. Answers
    /// `false` for a request repeating one already applied, which is not
    /// applied again.
    ///
    /// An edit that changes nothing is recorded like any other. Its answer can
    /// be lost too, and a repeat that found no trace of it would be applied to
    /// what the playlist has become since.
    async fn edit_tracks(
        &self,
        user_id: Uuid,
        id: Uuid,
        tracks: &[Uuid],
        verb: &'static str,
        context: MutationContext,
        edit: impl FnOnce(&[Uuid], &HashSet<Uuid>, &[Uuid]) -> Vec<Uuid>,
    ) -> Result<bool, ServiceError> {
        if tracks.len() > MAX_PLAYLIST_TRACKS {
            return Err(ServiceError::Invalid);
        }
        let intent = MutationIntent::new(
            verb,
            &format!("playlist:{id}"),
            &serde_json::json!({ "track_ids": tracks }),
        );
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        if let OperationClaim::Replayed(receipt) = self
            .sync
            .claim_operation(&_writer, &mut tx, user_id, context, intent)
            .await?
        {
            tx.rollback().await?;
            validate_replay_type(&receipt, "playlist")?;
            return Ok(false);
        }
        let current = self.playlist_on(&mut tx, user_id, id, Reach::Owned).await?;
        if verb == "add-missing" {
            self.songs_by_ids_on(&mut tx, user_id, tracks).await?;
        }
        let stored = playlist_track_ids_on(&mut tx, user_id, id).await?;
        let visible: HashSet<Uuid> = current.songs.iter().map(|song| song.id).collect();
        let ids = edit(&stored, &visible, tracks);
        if ids.len() > MAX_PLAYLIST_TRACKS {
            return Err(ServiceError::Invalid);
        }
        let receipt = self
            .store_entries(&mut tx, user_id, &current, &ids, context)
            .await?;
        tx.commit().await?;
        drop(_writer);
        self.sync.publish(user_id, receipt);
        Ok(true)
    }
}
