//! Moving the bytes: a session's state, receiving its fragments, and
//! committing the file it became.

use super::sweep::{final_file_is_there, staging_is_gone, LOOK};
use super::*;

/// What a session looks like to the code that has to act on it.
struct SessionTarget {
    library_id: Uuid,
    root: std::path::PathBuf,
    declared_hash: String,
    declared_size: i64,
    extension: String,
    next_chunk: i64,
    received_bytes: i64,
    expires_at: i64,
}

impl SessionTarget {
    /// Where this session's fragments accumulate: see [`staging_path`].
    fn staging_path(&self, session_id: Uuid) -> std::path::PathBuf {
        staging_path(&self.root, session_id)
    }

    /// The name this session's file keeps: see [`relative_final`].
    fn relative_final(&self, hash: &str) -> String {
        relative_final(hash, &self.extension)
    }
}

impl DomainServices {
    /// Reads a session and re-decides, from scratch, whether it may continue.
    ///
    /// Every step re-asks: a session is not an authorisation a client carries
    /// away with it. The server already holds this rule for playback, where a
    /// ticket re-checks membership on each redemption so revoking access takes
    /// effect immediately rather than when the ticket expires. A transfer lasts
    /// far longer than a ticket and costs far more, so a member removed or a
    /// library closed mid-transfer must stop writing at the next request.
    async fn session_target(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        now: i64,
    ) -> Result<SessionTarget, ServiceError> {
        let row = sqlx::query(
            "SELECT s.library_id, s.declared_hash, s.declared_size, s.extension, \
                    s.next_chunk, s.received_bytes, s.expires_at, \
                    l.root_path, l.accepts_uploads, m.role \
             FROM upload_session s \
             JOIN library l ON l.id = s.library_id \
             JOIN library_member m ON m.library_id = s.library_id AND m.user_id = s.user_id \
             WHERE s.id = ? AND s.user_id = ?",
        )
        .bind(session_id.to_string())
        .bind(user_id.to_string())
        .fetch_optional(self.db.pool())
        .await?
        .ok_or(ServiceError::NotFound)?;
        let role = crate::storage::database::LibraryRole::from_str(row.try_get::<&str, _>("role")?)
            .map_err(|_| ServiceError::Invalid)?;
        if !role.may_upload() {
            // Blurred onto 404: someone who may no longer upload learns nothing
            // about a session they may no longer act on.
            return Err(ServiceError::Forbidden);
        }
        if row.try_get::<i64, _>("expires_at")? <= now {
            return Err(ServiceError::NotFound);
        }
        if row.try_get::<i64, _>("accepts_uploads")? == 0 {
            // Not a 404. The caller is still entitled to be here — it is the
            // library that stopped taking files, and saying so is what lets a
            // client stop rather than retry.
            return Err(ServiceError::Conflict);
        }
        Ok(SessionTarget {
            library_id: parse_uuid(row.try_get("library_id")?)?,
            root: std::path::PathBuf::from(row.try_get::<String, _>("root_path")?),
            declared_hash: row.try_get("declared_hash")?,
            declared_size: row.try_get("declared_size")?,
            extension: row.try_get("extension")?,
            next_chunk: row.try_get("next_chunk")?,
            received_bytes: row.try_get("received_bytes")?,
            expires_at: row.try_get("expires_at")?,
        })
    }

    fn state_of(&self, session_id: Uuid, target: &SessionTarget) -> UploadSessionState {
        UploadSessionState {
            session_id,
            next_chunk: target.next_chunk,
            received_bytes: target.received_bytes,
            chunk_bytes: self.uploads.chunk_bytes,
            expires_at: target.expires_at,
        }
    }

    /// Where a transfer stands, so a client that restarted can ask instead of
    /// assuming.
    pub async fn upload_session_state(
        &self,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<UploadSessionState, ServiceError> {
        let target = self.session_target(user_id, session_id, now_ms()).await?;
        Ok(self.state_of(session_id, &target))
    }

    /// Takes one fragment.
    ///
    /// Three cases, and only one is an error. A fragment already written is
    /// answered idempotently rather than rejected: an acknowledgement lost
    /// after the write is what a dropped link ordinarily produces, and treating
    /// the client's honest retry as a fault would make the protocol fragile
    /// exactly where it exists to absorb interruptions. A fragment from the
    /// future is refused, because the gap it would leave is one only the final
    /// hash could reveal, far too late.
    pub async fn receive_chunk(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        index: i64,
        bytes: &[u8],
    ) -> Result<UploadSessionState, ServiceError> {
        // Resolved before any lock exists for it. `session_lock` inserts on
        // lookup, so locking first would let a caller mint a map entry for
        // every uuid they can type; resolving first bounds the entries to
        // sessions that are real and theirs.
        self.session_target(user_id, session_id, now_ms()).await?;
        let lock = self.session_lock(session_id);
        let _held = lock.lock().await;
        // Read again under the lock. The check above decided whether to take
        // the lock; this one is what the rest of the call acts on, and only it
        // is protected from a sweep or another fragment moving underneath.
        let now = now_ms();
        let target = self.session_target(user_id, session_id, now).await?;
        if index < 0 {
            return Err(ServiceError::Invalid);
        }
        if index < target.next_chunk {
            return Ok(self.state_of(session_id, &target));
        }
        if index > target.next_chunk {
            return Err(ServiceError::Conflict);
        }
        // Exactly what this position calls for, not merely no more than it. A
        // short fragment anywhere but the end would put every later one at the
        // wrong offset, and nothing would notice until the hash did.
        let remaining = target
            .declared_size
            .saturating_sub(target.received_bytes)
            .max(0);
        let expected = remaining.min(self.uploads.chunk_bytes);
        if expected == 0 || i64::try_from(bytes.len()).unwrap_or(i64::MAX) != expected {
            return Err(ServiceError::Invalid);
        }

        let staging = target.staging_path(session_id);
        if let Some(parent) = staging.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                tracing::error!(%error, "cannot create the managed directory");
                ServiceError::Unavailable
            })?;
        }
        // Written before the row moves. A fragment written twice at the same
        // offset is the same file; a row that moved without its bytes is not.
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&staging)
            .await
            .map_err(|error| {
                tracing::error!(%error, "cannot open a staging file");
                ServiceError::Unavailable
            })?;
        {
            use tokio::io::AsyncSeekExt;
            use tokio::io::AsyncWriteExt;
            file.seek(std::io::SeekFrom::Start(
                u64::try_from(target.received_bytes).unwrap_or(0),
            ))
            .await
            .map_err(|_| ServiceError::Unavailable)?;
            file.write_all(bytes)
                .await
                .map_err(|_| ServiceError::Unavailable)?;
            // tokio's `sync_data` keeps the error of a write still in flight
            // for the next call and answers success: flushed first, so a
            // fragment the disk refused is not confirmed.
            file.flush().await.map_err(|_| ServiceError::Unavailable)?;
            file.sync_data()
                .await
                .map_err(|_| ServiceError::Unavailable)?;
        }

        let _writer = self.db.writer_guard().await;
        let received = target.received_bytes + expected;
        // Guarded on the position this call claimed: if anything moved the
        // session while the bytes were being written, this updates nothing and
        // the client is told where the session actually stands.
        let moved = sqlx::query(
            "UPDATE upload_session SET next_chunk = ?, received_bytes = ? \
             WHERE id = ? AND next_chunk = ?",
        )
        .bind(index + 1)
        .bind(received)
        .bind(session_id.to_string())
        .bind(target.next_chunk)
        .execute(self.db.pool())
        .await?
        .rows_affected()
            == 1;
        drop(_writer);
        if !moved {
            return Err(ServiceError::Conflict);
        }
        Ok(UploadSessionState {
            session_id,
            next_chunk: index + 1,
            received_bytes: received,
            chunk_bytes: self.uploads.chunk_bytes,
            expires_at: target.expires_at,
        })
    }

    /// Turns a completed transfer into a track.
    ///
    /// In a task of its own, which a caller that goes away does not take
    /// with it. A commit is a request, and one that times out is dropped
    /// where it stands: between the rename and the track, which leaves the
    /// file under its final name with a session and no track; or while a file
    /// that cannot be read is moved back or removed under the writer gate,
    /// which would free the gate while that move is still to come, in time
    /// for a worker's publication to put its own file under the name and see
    /// it be the one removed. Run to its end, a commit leaves a retry one of
    /// two things to find: a commit still running, which it waits for on the
    /// session's lock as long as its own request lasts, or a finished one. A
    /// commit that made its track took its session with it, so the retry of
    /// a request that lost that answer hears 404, and a new negotiation
    /// answers `present` with the track.
    pub async fn commit_upload(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        origin_device_id: Option<Uuid>,
    ) -> Result<CommittedUpload, ServiceError> {
        // Resolved before a task or a lock exists for it, for the same reason
        // as above: neither is made for a session that is not the caller's.
        self.session_target(user_id, session_id, now_ms()).await?;
        // The lock is waited for here, in the request, and the task made
        // only once it is held: a session has one commit at work at most,
        // and a request that goes away while it waits leaves nothing behind.
        // Made before the lock, every call would leave a task waiting its
        // turn to hash the file again, long after its caller had gone.
        let held = self.session_lock(session_id).lock_owned().await;
        let services = self.clone();
        tokio::spawn(async move {
            services
                .commit_session(held, user_id, session_id, origin_device_id)
                .await
        })
        .await
        .map_err(|error| {
            tracing::error!(%error, session = %session_id, "a commit did not run to its end");
            ServiceError::Unavailable
        })?
    }

    /// The commit itself, to its end whatever becomes of the caller.
    ///
    /// SQLite and the filesystem share no transaction, so the order below is a
    /// decision rather than a detail. A crash between the rename and the
    /// transaction leaves a file with no catalogue row — which is precisely
    /// what the next scan collects, since the file already carries its final
    /// name. The other order leaves a row pointing at nothing, a state nothing
    /// repairs on its own and every read runs into.
    ///
    /// **A commit called again resumes.** A step that fails after the rename
    /// — the track's transaction refused, a file that could be neither moved
    /// back nor removed, the question asked before moving it back — leaves
    /// the file under its final name and keeps the session, the only thing
    /// that remembers it. The next commit of that session finds no staging
    /// file and one under the name its declared hash leads to: it hashes that
    /// file and goes on from the read, as if the rename had just happened.
    /// What it must not do is read the missing staging file as a transfer
    /// with nothing left and drop the session: the file would then stand
    /// under its final name with no track and no session, where no sweep
    /// looks and, if the catalogue cannot read it, no scan either.
    ///
    /// `_held` is the session's lock, taken by the caller and kept to the
    /// end.
    async fn commit_session(
        &self,
        _held: tokio::sync::OwnedMutexGuard<()>,
        user_id: Uuid,
        session_id: Uuid,
        origin_device_id: Option<Uuid>,
    ) -> Result<CommittedUpload, ServiceError> {
        let now = now_ms();
        let target = self.session_target(user_id, session_id, now).await?;
        let staging = target.staging_path(session_id);
        if target.received_bytes != target.declared_size {
            return Err(ServiceError::Invalid);
        }

        // The name the declared hash leads to. The file goes there only once
        // its bytes are known to be the ones declared, so it is also the name
        // the recomputed hash leads to.
        let relative = target.relative_final(&target.declared_hash);
        let final_path = target.root.join(&relative);
        // A name being unlinked is not renamed onto, nor resumed on: the
        // unlink of a file removed under it may land at any moment (RFC-036
        // decision 8). The session is kept, and the commit is asked again.
        //
        // Read without the gate, which this commit would otherwise wait for
        // before it has done anything. A name is entered only by a removal
        // that asked, under the gate, whether a session leads to it, and
        // found none: this one has stood since its negotiation, so no name
        // of its own is entered from here to its track. What is read is a
        // name entered before the session was, and it is there or gone.
        if self.is_being_unlinked(&final_path) {
            return Err(ServiceError::Unavailable);
        }
        let received = match received_file(&staging, &final_path, session_id).await? {
            Some(received) => received,
            None => {
                // Under neither name: there is nothing left to commit, and
                // nothing the row would remember.
                self.abandon(session_id, &staging, (&final_path, &relative))
                    .await;
                return Err(ServiceError::Unavailable);
            }
        };

        // A file under the final name is this session's only if it is as long
        // as what the session received. One that is not was put there by
        // somebody else, whatever its hash: resuming on it would settle this
        // session's reservation against a file of another size.
        if matches!(received, Received::Placed) {
            let length = tokio::fs::metadata(&final_path)
                .await
                .map(|file| file.len());
            let length = length.map_err(|error| {
                // A file that cannot be asked about is not one of another
                // size: the session is kept, and the commit can be repeated.
                tracing::warn!(
                    %error,
                    session = %session_id,
                    file = %relative,
                    "cannot read back a file an earlier commit moved into place"
                );
                ServiceError::Unavailable
            })?;
            if i64::try_from(length) != Ok(target.declared_size) {
                tracing::warn!(
                    session = %session_id,
                    file = %relative,
                    "the file under a session's final name is not the size it declared"
                );
                return Err(ServiceError::Invalid);
            }
        }

        // Recomputed, never taken on trust. The declared hash exists to avoid a
        // transfer; letting it establish an identity would let any authorised
        // member pass one file off as another, and turn the deduplication into
        // a means of substitution. A file found under the final name is hashed
        // like one still staged: the name says what an earlier commit read
        // there, not what stands there now.
        let hashed = {
            let path = match received {
                Received::Staged => staging.clone(),
                Received::Placed => final_path.clone(),
            };
            tokio::task::spawn_blocking(move || waveflow_core::scanner::hash_file_full(&path))
                .await
                .map_err(|_| ServiceError::Unavailable)?
        };
        match received {
            Received::Staged => {
                let Ok(hash) = hashed else {
                    self.abandon(session_id, &staging, (&final_path, &relative))
                        .await;
                    return Err(ServiceError::Unavailable);
                };
                if hash != target.declared_hash {
                    // What arrived is not what was promised, and nothing about
                    // it is worth keeping.
                    self.abandon(session_id, &staging, (&final_path, &relative))
                        .await;
                    return Err(ServiceError::Invalid);
                }
                tokio::fs::rename(&staging, &final_path)
                    .await
                    .map_err(|error| {
                        tracing::error!(%error, "cannot move a received file into place");
                        ServiceError::Unavailable
                    })?;
            }
            // An earlier commit of this session got past its rename. The
            // session is kept whatever the file turns out to be: it is what
            // leads the sweep to that name, under its guards.
            Received::Placed => match hashed {
                Ok(hash) if hash == target.declared_hash => {}
                Ok(_) => {
                    // Not the bytes this session declared, so not a file an
                    // earlier commit of it put there, and not this commit's
                    // to read, move or remove.
                    tracing::warn!(
                        session = %session_id,
                        file = %relative,
                        "the file under a session's final name is not the one it declared"
                    );
                    return Err(ServiceError::Invalid);
                }
                Err(error) => {
                    tracing::warn!(
                        %error,
                        session = %session_id,
                        file = %relative,
                        "cannot read back a file an earlier commit moved into place"
                    );
                    return Err(ServiceError::Unavailable);
                }
            },
        }
        let hash = target.declared_hash.clone();

        // The extension was never proof — anything at all can be called .flac.
        // Reading the file is, and reading it through the scan's own extractor
        // is what makes what lands here identical to what a scan would have
        // written. A file that will not open is removed rather than left to
        // occupy a disk the catalogue can never show.
        let input = match self.scanner.read_track_input(&target.root, &relative).await {
            Ok(input) => input,
            Err(error) => {
                tracing::warn!(%error, "a received file is not one the catalogue can read");
                // Put back under the name this session owns, before anything
                // else is decided.
                //
                // Everything that cleans up after a session — the sweep, and
                // the rule that keeps a session whose file would not go — knows
                // one name: the staging one. A file left under the final name
                // is outside all of it, and the sweep would then find nothing,
                // call it already gone, drop the row, and leave the file with
                // nothing that remembers it.
                //
                // Teaching the sweep the final name is the obvious repair and
                // the wrong one: that name is the hash, and two members may
                // hold sessions for the same hash in one library — the unique
                // index is per member. A sweep that removed it could delete a
                // live track's file to clean up a stranger's failure. Moving
                // the file back needs no such judgement.
                //
                // Under the writer gate, and not at all when something else
                // holds that name: a track of the library, another member's
                // session for the same bytes and extension, whose commit may
                // be between its rename and its track, or a worker's
                // publication of them, which found this file in place and
                // may have read it.
                {
                    let _writer = self.db.writer_guard().await;
                    if self
                        .final_name_is_held(&target, &relative, &hash, session_id)
                        .await?
                    {
                        // Let go in the hold that left the file: a session
                        // still there a moment later would have an abandoned
                        // publication spare the file for it, and it would
                        // then leave the file to nobody.
                        sqlx::query("DELETE FROM upload_session WHERE id=?")
                            .bind(session_id.to_string())
                            .execute(self.db.pool())
                            .await?;
                        // Nothing is left under the staging name, and the
                        // file under the final one is no longer this
                        // session's to answer for.
                        self.upload_locks.remove(&session_id);
                        return Err(ServiceError::Invalid);
                    } else {
                        let put_back = tokio::fs::rename(&final_path, &staging).await.is_ok();
                        if !put_back {
                            if let Err(error) = tokio::fs::remove_file(&final_path).await {
                                tracing::error!(
                                    %error,
                                    file = %relative,
                                    "a file the catalogue cannot read is stuck in the library"
                                );
                                // Neither moved nor removed. The session is
                                // kept, and the sweep reaches the final name
                                // too — under guards, since that name is the
                                // hash rather than this session's own — so the
                                // file does not outlive the row that remembers
                                // it.
                                return Err(ServiceError::Unavailable);
                            }
                        }
                    }
                }
                // Removes the staging file if it is back, and keeps the session
                // if it will not go — the same rule as everywhere else, which
                // is the point of putting the file back first.
                self.abandon(session_id, &staging, (&final_path, &relative))
                    .await;
                return Err(ServiceError::Invalid);
            }
        };

        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        // The session is what this commit stands on, and it was read before
        // the file was. Nothing takes one from under a commit while its lock
        // is held; this is the second line (RFC-036 decision 8).
        let standing: Option<i64> = sqlx::query_scalar("SELECT 1 FROM upload_session WHERE id = ?")
            .bind(session_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
        if standing.is_none() {
            tx.rollback().await?;
            let library = target.library_id.to_string();
            let named = (library.as_str(), hash.as_str(), target.extension.as_str());
            self.let_go_without_session(named, (&final_path, &relative), session_id)
                .await;
            return Err(ServiceError::NotFound);
        }
        // A track may already sit at this name — the same bytes uploaded again
        // after their track went unavailable. Reviving it is what keeps a
        // second row from claiming a path the schema makes unique anyway.
        let existing_id: Option<String> =
            sqlx::query_scalar("SELECT id FROM track WHERE library_id=? AND relative_path=?")
                .bind(target.library_id.to_string())
                .bind(&relative)
                .fetch_optional(&mut *tx)
                .await?;
        // The set a track already at this name stands in, drawn again below:
        // the file put back may carry other tags than the one it replaces,
        // and the versions it leaves would keep pointing at it.
        let left = match &existing_id {
            Some(existing) => crate::services::track_versions::set_of(&mut tx, existing).await?,
            None => None,
        };
        let decisions =
            crate::storage::catalog::credit_decisions(&mut tx, target.library_id).await?;
        crate::storage::database::Database::apply_catalog_track_in_transaction(
            &mut tx,
            self.db.pid(),
            target.library_id,
            // No scan walked for this file. The column says so rather than
            // borrowing an unrelated job's identity, and the end-of-scan sweep
            // knows what that means.
            None,
            &crate::storage::catalog::CatalogApply {
                input,
                existing_id: existing_id.map(parse_uuid).transpose()?,
                moved: false,
                // So the client that sent this file does not read it back off
                // the feed as a track it has just discovered.
                origin_device_id,
            },
            &decisions,
            now,
        )
        .await?;
        // Deleted in the same transaction that inserts the track: the space the
        // session was holding becomes the space the file occupies, with no
        // interval during which it is neither. Releasing it and recounting
        // would leave exactly that interval, and two commits would race through
        // it.
        // Read back rather than derived: the apply owns whether this was a new
        // row or a revived one, and the path is what identifies it either way.
        let track_id: String =
            sqlx::query_scalar("SELECT id FROM track WHERE library_id=? AND relative_path=?")
                .bind(target.library_id.to_string())
                .bind(&relative)
                .fetch_one(&mut *tx)
                .await?;
        // A version of a track the library holds, or the track itself: its
        // set is drawn again with it in (RFC-036 decision 5).
        let left: Vec<_> = left.into_iter().collect();
        crate::services::track_versions::draw_sets(&mut tx, target.library_id, &left, now).await?;
        crate::services::track_versions::draw_versions_of(
            &mut tx,
            target.library_id,
            std::slice::from_ref(&track_id),
            now,
        )
        .await?;
        // Filed where its album is, in the transaction that makes it
        // (RFC-036 decision 3): it has no disk folder to mirror. A filing
        // that fails leaves it in To sort and commits all the same.
        crate::services::file_received_tracks(
            &mut tx,
            target.library_id,
            std::slice::from_ref(&track_id),
            now,
        )
        .await?;
        sqlx::query("DELETE FROM upload_session WHERE id=?")
            .bind(session_id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        drop(_writer);
        self.upload_locks.remove(&session_id);

        // The apply announced the track on the library feed itself, which is
        // the point of going through it: a received file is a catalogue change
        // like any other, and nothing here had to remember to say so.
        Ok(CommittedUpload {
            track_id: parse_uuid(track_id)?,
            full_hash: hash,
        })
    }

    /// Whether something other than session `session_id` holds the final
    /// name `relative` in the target's library: an available track, another
    /// member's session that leads to that name, or a worker's publication
    /// counting on the bytes it found there. The publication then has the
    /// file to take back, should it be abandoned, as when the sweep spares
    /// one for it. The caller holds the writer gate.
    ///
    /// Another session holds the name only under the same extension: the
    /// name is the hash and the extension, and a session for the same bytes
    /// under another one would never look at this file, which would then
    /// outlive every row that remembers it.
    async fn final_name_is_held(
        &self,
        target: &SessionTarget,
        relative: &str,
        declared_hash: &str,
        session_id: Uuid,
    ) -> Result<bool, ServiceError> {
        let library_id = target.library_id;
        let tracked: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM track \
                           WHERE library_id = ?1 AND relative_path = ?2 AND is_available = 1) \
                 OR EXISTS(SELECT 1 FROM upload_session \
                           WHERE library_id = ?1 AND declared_hash = ?3 AND id <> ?4 \
                             AND extension = ?5)",
        )
        .bind(library_id.to_string())
        .bind(relative)
        .bind(declared_hash)
        .bind(session_id.to_string())
        .bind(&target.extension)
        .fetch_one(self.db.pool())
        .await?;
        let handed = sqlx::query(
            "UPDATE worker_publication_file SET renamed = 1 \
             WHERE relative_path = ? \
               AND job_id IN (SELECT id FROM worker_job \
                              WHERE library_id = ? AND state = 'publishing')",
        )
        .bind(relative)
        .bind(library_id.to_string())
        .execute(self.db.pool())
        .await?
        .rows_affected();
        Ok(tracked != 0 || handed != 0)
    }

    /// Drops a session and whatever it had accumulated under its staging
    /// name.
    ///
    /// File first, row second, like the sweep: dying in between leaves a row
    /// whose file is gone, which the next sweep repeats harmlessly.
    ///
    /// The row stays while a file stands under the session's final name,
    /// whoever put it there. It may be this session's own, should a commit
    /// ever get here past its rename. And it may be one another member's
    /// commit left to this session: a file that could not be read is not
    /// taken back while another session leads to its name, and that commit
    /// drops its own row, so this one is then the only row that remembers
    /// the file. Dropped here, on bytes that were not the ones declared,
    /// say, it would leave that file to nobody. Kept, it leads the sweep
    /// to the name once it expires, and the sweep records the file as one
    /// to remove unless a track, another session or a publication holds it. It is kept empty,
    /// as a session that has received nothing, so that no later commit of
    /// it takes that file for its own.
    ///
    /// The bytes go first and the row is decided after, in one hold. A
    /// process that stops between the two, or a row that cannot be written
    /// then, leaves a session complete with no staging file; should a file
    /// of the declared bytes come under its final name before it expires, a
    /// commit of it would resume there. Emptying the row first would close
    /// that, at the price of a second hold of the gate around the removal,
    /// with the look no longer in the hold the removal leads to.
    ///
    /// The final name is looked at under the writer gate, in the hold that
    /// drops the row. A commit that leaves a file to this session asks
    /// whether the session is there, and drops its own row, under the gate
    /// too: looked at before, the name could be free, that commit could then
    /// find this session and leave its file to it, and this row would go on
    /// an answer that was no longer true. In one hold, either this row goes
    /// first and that commit finds no session to leave its file to, or the
    /// file is seen and the row stays. The look gives up after [`LOOK`], as
    /// the sweep's does under the gate, and a name that cannot be asked
    /// about keeps the row.
    async fn abandon(
        &self,
        session_id: Uuid,
        staging: &std::path::Path,
        (final_path, relative): (&std::path::Path, &str),
    ) {
        if !staging_is_gone(staging, session_id).await {
            // Kept for the sweep, for the same reason it is kept there: the row
            // is what remembers the file. The session expires on its own, and
            // its reservation keeps counting the space the file is still using
            // until it does.
            return;
        }
        let _writer = self.db.writer_guard().await;
        // A name that cannot be asked about is not an absent file.
        if final_file_is_there(final_path, relative, session_id, Some(LOOK)).await != Some(false) {
            // The row stays, as a session that has received nothing: its
            // bytes are gone, and the file under the final name is not one
            // it sent. Left complete, its next commit would find no staging
            // file and one under the final name, and resume on it: a file a
            // worker's publication moved there, say, made a track before
            // its manifest was done with it, by a member who sent other
            // bytes. Sent again, the fragments start from the first.
            if let Err(error) = sqlx::query(
                "UPDATE upload_session SET next_chunk = 0, received_bytes = 0 WHERE id = ?",
            )
            .bind(session_id.to_string())
            .execute(self.db.pool())
            .await
            {
                tracing::warn!(%error, session = %session_id, "cannot empty an abandoned session");
            }
            return;
        }
        if let Err(error) = sqlx::query("DELETE FROM upload_session WHERE id=?")
            .bind(session_id.to_string())
            .execute(self.db.pool())
            .await
        {
            tracing::warn!(%error, session = %session_id, "cannot close an abandoned session");
        }
        drop(_writer);
        self.upload_locks.remove(&session_id);
    }
}

/// Where a session's file stands when its commit begins.
#[derive(Clone, Copy)]
enum Received {
    /// Under its staging name, as the last fragment left it.
    Staged,
    /// Under its final name, and no longer under its staging one: an earlier
    /// commit of the session renamed it and did not finish.
    Placed,
}

/// Where the file of a session that received every byte stands; `None` when
/// it is under neither of its names.
///
/// The staging name is asked about first and wins. A session that still has
/// its staging file never got past its rename, or had the file moved back,
/// so whatever stands under the final name then is somebody else's: a track,
/// or another member's commit of the same bytes. And once every byte is
/// received no fragment writes any more, so a staging file gone is not coming
/// back, and nothing changes the answer under the session's lock.
///
/// So a file found under the final name by a session with no staging file
/// is the one an earlier commit of that session renamed. A session that
/// gave its bytes up does not get here: `abandon` drops it or empties it,
/// and an emptied session has not received every byte. That matters because
/// the final name is shared: another member's commit, or a worker's
/// publication, may have put the file there, and a session that sent other
/// bytes must not make a track of it. What is left is a session complete
/// with no staging file that renamed nothing: one whose staging file was
/// removed from outside the server, or that `abandon` could not finish
/// with. The commit holds the file it finds to the size the session
/// received as well as to its hash.
///
/// A name that cannot be asked about is an error, not an absence: reading it
/// as absent would drop the session while its file may well be there.
async fn received_file(
    staging: &std::path::Path,
    final_path: &std::path::Path,
    session_id: Uuid,
) -> Result<Option<Received>, ServiceError> {
    for (path, received) in [(staging, Received::Staged), (final_path, Received::Placed)] {
        match tokio::fs::try_exists(path).await {
            Ok(true) => return Ok(Some(received)),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(
                    %error,
                    session = %session_id,
                    "cannot tell where a session's file is; keeping the session"
                );
                return Err(ServiceError::Unavailable);
            }
        }
    }
    Ok(None)
}
