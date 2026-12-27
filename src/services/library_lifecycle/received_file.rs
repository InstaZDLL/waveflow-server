//! Deleting a received file, and saying beforehand what that would take
//! (RFC-036 decision 8).
//!
//! The track goes here, in one transaction that records the file as one to
//! remove; the file goes after it, in `uploads::removal`.

use super::purge::purge_in;
use super::*;
use crate::storage::catalog::{record_library_event, LibraryChange};

/// What deleting a received file would take, and what stands in its way as
/// things are. Nothing here is a promise: the deletion sweeps the sessions
/// that have expired before it decides, and this read sweeps nothing.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReceivedFileRemoval {
    /// Favourites set on this version, over every account.
    pub favorites: i64,
    /// Ratings set on this version, over every account.
    pub ratings: i64,
    /// Entries of playlists that hold this version, over every account.
    pub playlist_entries: i64,
    /// The track has no other available version: the deletion is refused.
    pub last_version: bool,
    /// Upload sessions of the library for the same bytes and extension that
    /// have not expired. Each refuses the deletion.
    pub upload_sessions: i64,
    /// Those that have expired. The deletion sweeps them first, and is
    /// refused only by one the sweep had to keep.
    pub expired_upload_sessions: i64,
    /// A worker's publication names the track or its path: the deletion is
    /// refused until it is over.
    pub publishing: bool,
}

/// What deleting a received file took.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReceivedFileRemoved {
    /// Favourites that went with the version, over every account.
    pub favorites: i64,
    /// Ratings that went with it.
    pub ratings: i64,
    /// Playlist entries that went with it.
    pub playlist_entries: i64,
    /// Whether the file is gone from the disk. `false` when the disk did not
    /// let go of it: the track is deleted all the same, and the server tries
    /// the file again on its own.
    pub file_removed: bool,
    /// Whether the server will try the file again; also true when it could
    /// not be read whether it will. With `file_removed`
    /// false, `false` here means it will not: either the file is no longer
    /// one the server may remove, a link, other bytes, a library moved
    /// meanwhile, and it stays where it is; or it was removed and the disk
    /// did not say so in time for this answer.
    pub removal_pending: bool,
}

/// How long the request waits, once its track is deleted, for the file to
/// go and then for the disk to say so. Past that it answers with what it
/// knows: the removal goes on without it.
const ANSWER: std::time::Duration = std::time::Duration::from_secs(10);

/// A track this route may delete: the caller looks after its library, it is
/// available, and it stands under the name the server gave its bytes.
struct Received {
    library_id: Uuid,
    relative: String,
    hash: String,
    extension: String,
    /// The root the library is on as the track was read.
    root: std::path::PathBuf,
}

/// Reads the track as a received file the caller may delete. Anything else
/// is not found: a track that does not exist, one in a library the caller
/// does not look after, one the operator filed, one that is missing.
async fn received_track(
    connection: &mut SqliteConnection,
    actor: LibraryActor,
    track_id: Uuid,
) -> Result<Received, ServiceError> {
    let row: Option<(String, String, String, bool, String)> = sqlx::query_as(
        "SELECT t.library_id, t.relative_path, t.full_hash, t.is_available, l.root_path \
         FROM track t JOIN library l ON l.id = t.library_id WHERE t.id = ?",
    )
    .bind(track_id.to_string())
    .fetch_optional(&mut *connection)
    .await?;
    let (library, relative, full_hash, available, root) = row.ok_or(ServiceError::NotFound)?;
    let library_id = parse_uuid(library)?;
    if !standing_on(connection, actor, library_id).await?.curates() {
        return Err(ServiceError::Forbidden);
    }
    let (hash, extension) =
        crate::services::uploads::managed_name(&relative).ok_or(ServiceError::NotFound)?;
    if !available || hash != full_hash {
        return Err(ServiceError::NotFound);
    }
    Ok(Received {
        library_id,
        hash: hash.to_owned(),
        extension: extension.to_owned(),
        relative,
        root: root.into(),
    })
}

/// What stands in the way of a deletion, and what it would take, as the
/// connection reads them now.
async fn removal_facts(
    connection: &mut SqliteConnection,
    received: &Received,
    track_id: Uuid,
    now: i64,
) -> Result<ReceivedFileRemoval, sqlx::Error> {
    let track = track_id.to_string();
    let library = received.library_id.to_string();
    let (favorites, ratings, playlist_entries, others): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM user_star \
                 WHERE entity_type = 'track' AND entity_id = t.id), \
                (SELECT COUNT(*) FROM user_rating \
                 WHERE entity_type = 'track' AND entity_id = t.id), \
                (SELECT COUNT(*) FROM playlist_track WHERE track_id = t.id), \
                (SELECT COUNT(*) FROM track o \
                 WHERE o.library_id = t.library_id AND o.id <> t.id AND o.is_available = 1 \
                   AND (o.id = COALESCE(t.version_of, t.id) \
                        OR o.version_of = COALESCE(t.version_of, t.id))) \
         FROM track t WHERE t.id = ?",
    )
    .bind(&track)
    .fetch_one(&mut *connection)
    .await?;
    let (upload_sessions, expired_upload_sessions, publishing): (i64, i64, bool) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM upload_session \
                 WHERE library_id = ?1 AND declared_hash = ?2 AND extension = ?3 \
                   AND expires_at > ?4), \
                (SELECT COUNT(*) FROM upload_session \
                 WHERE library_id = ?1 AND declared_hash = ?2 AND extension = ?3 \
                   AND expires_at <= ?4), \
                EXISTS(SELECT 1 FROM worker_publication_file f \
                       JOIN worker_job j ON j.id = f.job_id \
                       WHERE j.library_id = ?1 AND j.state = 'publishing' \
                         AND (f.relative_path = ?5 OR f.track_id = ?6))",
    )
    .bind(&library)
    .bind(&received.hash)
    .bind(&received.extension)
    .bind(now)
    .bind(&received.relative)
    .bind(&track)
    .fetch_one(&mut *connection)
    .await?;
    Ok(ReceivedFileRemoval {
        favorites,
        ratings,
        playlist_entries,
        last_version: others == 0,
        upload_sessions,
        expired_upload_sessions,
        publishing,
    })
}

impl DomainServices {
    /// What deleting this received file would take and what stands in its
    /// way, for the confirmation a manager is shown. Writes nothing.
    pub async fn received_file_removal(
        &self,
        actor: LibraryActor,
        track_id: Uuid,
    ) -> Result<ReceivedFileRemoval, ServiceError> {
        // One read transaction: the counts and what stands in the way are
        // of one state of the database.
        let mut tx = self.db.pool().begin().await?;
        let received = received_track(&mut tx, actor, track_id).await?;
        Ok(removal_facts(&mut tx, &received, track_id, now_ms()).await?)
    }

    /// Deletes a received file: its track now, its file right after.
    ///
    /// Refused, [`ServiceError::Conflict`], while the library is being
    /// scanned, for a track with no other available version, and while an
    /// upload session or a worker's publication is on the name: either may
    /// be between putting a file there and making its track.
    ///
    /// The track is deleted as a purge deletes one, and not restored: its
    /// file will not come back. What accounts had set on it goes with it and
    /// their journals say so.
    ///
    /// In a task of its own, to its end whatever becomes of the request:
    /// what follows the transaction, the file among it, is not left undone
    /// by a caller that went away.
    pub async fn delete_received_file(
        &self,
        actor: LibraryActor,
        track_id: Uuid,
    ) -> Result<ReceivedFileRemoved, ServiceError> {
        let services = self.clone();
        tokio::spawn(async move { services.delete_received_file_now(actor, track_id).await })
            .await
            .map_err(|error| {
                tracing::error!(%error, %track_id, "a deletion did not run to its end");
                ServiceError::Unavailable
            })?
    }

    async fn delete_received_file_now(
        &self,
        actor: LibraryActor,
        track_id: Uuid,
    ) -> Result<ReceivedFileRemoved, ServiceError> {
        // Who and what before any lock: a `409` for a track the caller may
        // not delete would say that it exists.
        let asked = {
            let mut connection = self.db.pool().acquire().await?;
            received_track(&mut connection, actor, track_id).await?
        };
        let library_id = asked.library_id;
        // And what the disk holds under that name, before anything is
        // deleted: a file reached through a link, or whose bytes are no
        // longer those the track was read with, is not one this route
        // deletes. Found only by the pass, after the track had gone, it
        // would be a track deleted for a file left where it is. A disk
        // that does not say, away or too slow, or already being read for
        // another request, is not a yes either: nothing is deleted on it,
        // and the request is asked again.
        match crate::services::uploads::deletable_on_disk(
            asked.root.clone(),
            asked.relative.clone(),
            asked.hash.clone(),
        )
        .await
        {
            Some(true) => {}
            Some(false) => return Err(ServiceError::NotFound),
            None => return Err(ServiceError::Unavailable),
        }
        // The sessions that have expired are swept first, as a negotiation
        // sweeps them: one nobody will finish does not refuse the deletion
        // until its turn comes. Before the gate, which the sweep takes, and
        // this library's only: the deletion does not wait on the disks of
        // the others.
        self.sweep_expired_sessions_of(Some(library_id), now_ms())
            .await?;
        let scan_lock = self
            .scanner
            .try_lock_library(library_id)
            .ok_or(ServiceError::Conflict)?;
        let now = now_ms();
        let generation = Uuid::new_v4().to_string();
        let (taken, relative, root, canvases, receipts) = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // Read again under the gate: the track may have moved, gone
            // missing or lost its last other version since.
            let received = received_track(&mut tx, actor, track_id).await?;
            // The file looked at above is the one this deletes, or nothing
            // is deleted: a library moved since, a track rewritten, is a
            // root or a name the disk was never asked about. Asked again,
            // the request reads the disk where the track now is.
            if (&received.root, &received.relative, &received.hash)
                != (&asked.root, &asked.relative, &asked.hash)
            {
                return Err(ServiceError::Conflict);
            }
            let facts = removal_facts(&mut tx, &received, track_id, now).await?;
            // An expired session still there is one the sweep had to keep,
            // its lock held or its file not gone: somebody is on the name.
            if facts.last_version
                || facts.upload_sessions + facts.expired_upload_sessions > 0
                || facts.publishing
            {
                return Err(ServiceError::Conflict);
            }
            let track = track_id.to_string();
            let library = library_id.to_string();
            // A library rooted inside this one's folder indexes the same
            // file under a path of its own: a duplicate here may be its
            // only copy there. Not deleted while it holds a track on it.
            if crate::services::uploads::held_by_another_library(
                &mut tx,
                &library,
                &received.root,
                &received.relative,
            )
            .await?
            {
                return Err(ServiceError::Conflict);
            }
            // The file is to go, under the root the library has now.
            sqlx::query(
                "INSERT OR REPLACE INTO managed_file_removal \
                   (library_id, relative_path, root_path, generation, created_at) \
                 SELECT id, ?, root_path, ?, ? FROM library WHERE id = ?",
            )
            .bind(&received.relative)
            .bind(&generation)
            .bind(now)
            .bind(&library)
            .execute(&mut *tx)
            .await?;
            // The set is drawn again without the track before its row goes:
            // marked unavailable, its versions let go and announced, as the
            // scan's sweep does for a file it no longer finds. Deleted
            // first, the row would empty `version_of` on its own and hide
            // from the draw the versions that then stand for the group.
            let set = crate::services::track_versions::set_of(&mut tx, &track).await?;
            sqlx::query("UPDATE track SET is_available = 0, unavailable_since = ? WHERE id = ?")
                .bind(now)
                .bind(&track)
                .execute(&mut *tx)
                .await?;
            let released: Vec<(String, String, bool)> = sqlx::query_as(
                "UPDATE track SET version_of = NULL WHERE version_of = ? \
                 RETURNING id, full_hash, is_available",
            )
            .bind(&track)
            .fetch_all(&mut *tx)
            .await?;
            for (id, full_hash, available) in released {
                if !available {
                    continue;
                }
                record_library_event(
                    &mut tx,
                    LibraryChange {
                        library_id,
                        entity_type: "track",
                        entity_id: parse_uuid(id)?,
                        action: "upsert",
                        payload: serde_json::json!({ "full_hash": full_hash }),
                        changed_at: now,
                        origin_device_id: None,
                    },
                )
                .await?;
            }
            let sets: Vec<_> = set.into_iter().collect();
            crate::services::track_versions::draw_sets(&mut tx, library_id, &sets, now).await?;
            // As the purge deletes one, with what cascades and what does
            // not, and the consolidation after it.
            let named = serde_json::to_string(&[&track]).expect("a list of strings serializes");
            let mut purged = purge_in(&mut tx, library_id, &Selection::Named(named)).await?;
            if purged.tracks != 1 {
                // Nothing else writes under the gate: the track read above
                // is the one deleted, or the transaction is not kept.
                return Err(ServiceError::Unavailable);
            }
            let count = |rows: &[(String, String, String)]| {
                rows.iter().filter(|(_, kind, _)| kind == "track").count() as i64
            };
            let taken = (
                count(&purged.removed.stars),
                count(&purged.removed.ratings),
                facts.playlist_entries,
            );
            // The purge writes no library event, the scan having said the
            // track was gone when it marked it missing. This one was there.
            record_library_event(
                &mut tx,
                LibraryChange {
                    library_id,
                    entity_type: "track",
                    entity_id: track_id,
                    action: "delete",
                    payload: serde_json::json!({}),
                    changed_at: now,
                    origin_device_id: None,
                },
            )
            .await?;
            audit(
                &mut tx,
                Some(actor.id),
                "library.received_file_deleted",
                library_id,
                serde_json::json!({
                    "track_id": track_id,
                    "relative_path": received.relative,
                    "full_hash": received.hash,
                }),
            )
            .await?;
            let receipts = self
                .journal_removed(&_writer, &mut tx, &std::mem::take(&mut purged.removed))
                .await?;
            tx.commit().await?;
            (
                taken,
                received.relative,
                received.root,
                purged.canvases,
                receipts,
            )
        };
        drop(scan_lock);
        for (user_id, receipt) in receipts {
            self.sync.publish(user_id, receipt);
        }
        // After the commit and out of the writer gate, which releasing
        // takes, and in a task of its own: a blob that is slow to go does
        // not keep the caller from hearing that its deletion was done.
        if !canvases.is_empty() {
            let services = self.clone();
            tokio::spawn(async move {
                for hash in &canvases {
                    services.release_canvas_blob(hash).await;
                }
            });
        }
        // The file, now: the pass, for this record. What it could not do is
        // not this request's failure: the track is deleted, the record
        // stands, and the sweeper comes back to it. Waited for a moment
        // only: the pass runs to its end in a task of its own whoever
        // waits, and a caller made to wait past its own time would never
        // hear that its deletion was done.
        match tokio::time::timeout(
            ANSWER,
            self.remove_recorded_files(Some((library_id, &relative))),
        )
        .await
        {
            Ok(Ok(_)) | Err(_) => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, %library_id, "could not remove a deleted received file yet");
            }
        }
        // Nothing below can fail the request: the track is gone, and an
        // error here would read as a deletion that did not happen. A record
        // that cannot be read is taken to be there, which the server acts
        // on either way.
        // This deletion's own record, by its generation: the same path
        // recorded again since, the bytes received and deleted once more,
        // is another deletion's to answer for. And waited for a moment
        // only, like the rest: the pass may hold the one connection there
        // is while its unlink is out.
        let waiting = tokio::time::timeout(
            ANSWER,
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM managed_file_removal \
                               WHERE library_id = ? AND relative_path = ? AND generation = ?)",
            )
            .bind(library_id.to_string())
            .bind(&relative)
            .bind(&generation)
            .fetch_one(self.db.pool()),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or(true);
        // Said gone only if it is: a record dropped for a file the pass
        // would not touch, a library moved meanwhile, is not a file removed.
        // The name itself, not what it leads to, and under a folder that is
        // there: on a disk that went away nothing is found, which is not a
        // file removed. A disk that does not answer in time has not said.
        let folder = root.join(crate::services::uploads::MANAGED_DIR);
        let gone = tokio::time::timeout(ANSWER, async {
            matches!(tokio::fs::symlink_metadata(&folder).await, Ok(found) if found.is_dir())
                && matches!(
                    tokio::fs::symlink_metadata(root.join(&relative)).await,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound
                )
        })
        .await
        .unwrap_or(false);
        Ok(ReceivedFileRemoved {
            favorites: taken.0,
            ratings: taken.1,
            playlist_entries: taken.2,
            file_removed: !waiting && gone,
            removal_pending: waiting,
        })
    }
}
