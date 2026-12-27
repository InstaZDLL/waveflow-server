//! The upload sweeper: expired sessions, and staged or final files that are
//! gone.

use super::*;

/// Whether the file a session owned is gone — removed now, or already absent.
///
/// `false` means it is still there and the session must be kept: the row is the
/// only thing that remembers the file exists, so dropping it would leave the
/// operator's disk carrying something nothing will ever look for again. Absent
/// is success, and the ordinary case — this runs after crashes, and a session
/// that never received a fragment has no file at all.
pub(in crate::services) async fn staging_is_gone(path: &std::path::Path, session_id: Uuid) -> bool {
    match tokio::fs::remove_file(path).await {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            tracing::warn!(
                %error,
                session = %session_id,
                "cannot remove a staging file; keeping the session so the sweep retries"
            );
            false
        }
    }
}

impl DomainServices {
    /// Sweeps abandoned sessions on a schedule, so cleanup does not wait for
    /// somebody to offer another file.
    ///
    /// Without this the sweep only runs inside a negotiation. Nothing breaks —
    /// the quota is decided by that same negotiation, which sweeps first — but
    /// a client that abandons a batch of transfers and never returns leaves its
    /// staging files holding the operator's disk with nothing to signal it.
    ///
    /// Boot first, then one pass per session lifetime: an abandoned file then
    /// lives at most twice the lifetime a session was promised, which is the
    /// same order of magnitude that promise already makes, but for a session
    /// a commit is still at work on when its pass comes, which waits for the
    /// pass after. The shape is the scanner's `spawn_background`,
    /// deliberately.
    pub fn spawn_upload_sweeper(&self) {
        let services = self.clone();
        let interval = services.uploads.session_ttl;
        tokio::spawn(async move {
            services.sweep_now().await;
            let mut ticker = tokio::time::interval(interval);
            ticker.tick().await;
            loop {
                ticker.tick().await;
                services.sweep_now().await;
            }
        });
        // The files of received tracks that were deleted, and that the disk
        // had not let go of (RFC-036 decision 8): at boot and at each pass,
        // never inside a negotiation, which has a client waiting. In a task
        // of its own, beside the sweep and not behind it: a sweep held up
        // by the disk of one library must not keep every removal the server
        // owes from being taken up again.
        let services = self.clone();
        tokio::spawn(async move {
            services.remove_recorded_files_now().await;
            let mut ticker = tokio::time::interval(interval);
            ticker.tick().await;
            loop {
                ticker.tick().await;
                services.remove_recorded_files_now().await;
            }
        });
    }

    async fn sweep_now(&self) {
        if let Err(error) = self.sweep_expired_sessions(now_ms()).await {
            tracing::warn!(%error, "could not sweep expired upload sessions");
        }
    }

    /// Removes what expired sessions left behind, before anything counts them.
    ///
    /// Each session is swept under its own lock, and that is not tidiness. A
    /// fragment that read its session just before it expired can be writing
    /// while this runs: delete the file and the row without the lock, and that
    /// write recreates the staging file a moment later with no row left to
    /// remember it — a file on the operator's disk nothing will ever sweep
    /// again. The lock makes the two mutually exclusive. It is waited for a
    /// moment only ([`TURN`], for the whole pass): a session whose lock stays
    /// held, by a commit stuck on its file, is left to the next sweep.
    ///
    /// File first, row second, and that order is deliberate too: dying between
    /// the two leaves a row whose file is already gone, which the next sweep
    /// repeats harmlessly. The other order leaves the orphan.
    ///
    /// Run before the writer gate is taken. File I/O has no business happening
    /// while the process-wide gate is held, and a session that expires during
    /// this sweep is one the next sweep gets. The final name is decided in
    /// the hold that drops the row ([`Self::let_go_of_final_name`]), which
    /// touches no disk either: a file to remove there is left to a record.
    pub(in crate::services) async fn sweep_expired_sessions(
        &self,
        now: i64,
    ) -> Result<(), ServiceError> {
        self.sweep_expired_sessions_of(None, now).await
    }

    /// The sweep, for one library's sessions or for all of them. A caller
    /// that needs one library's expired sessions gone, to delete a received
    /// file of it, does not wait on the disks of the others.
    pub(in crate::services) async fn sweep_expired_sessions_of(
        &self,
        library_id: Option<Uuid>,
        now: i64,
    ) -> Result<(), ServiceError> {
        let library = library_id.map(|id| id.to_string());
        let expired = sqlx::query(
            "SELECT s.id, s.library_id, s.declared_hash, s.extension, l.root_path \
             FROM upload_session s \
             JOIN library l ON l.id = s.library_id \
             WHERE s.expires_at <= ?1 AND (?2 IS NULL OR s.library_id = ?2)",
        )
        .bind(now)
        .bind(library.as_deref())
        .fetch_all(self.db.pool())
        .await?;
        // One wait for the whole pass, not one for each session: a
        // negotiation is behind it, and a handful of sessions each held by
        // a commit stuck on its file would otherwise add up to more than its
        // request is given.
        let patience = tokio::time::Instant::now() + TURN;
        for row in &expired {
            let session = Expired {
                id: parse_uuid(row.try_get::<String, _>("id")?)?,
                library_id: row.try_get("library_id")?,
                declared_hash: row.try_get("declared_hash")?,
                extension: row.try_get("extension")?,
                root: row.try_get("root_path")?,
            };
            // In a task of its own, which a caller that goes away does not
            // take with it. A negotiation that times out is dropped where it
            // stands, and the deletion of a file is not: it runs on to its
            // end on a thread of its own. Dropped with the request, the gate
            // would be free while that deletion is still to come, a worker's
            // manifest could be accepted for the same name, and its file
            // moved there in time to be the one deleted.
            let services = self.clone();
            tokio::spawn(async move { services.sweep_session(session, now, patience).await })
                .await
                .map_err(|_| ServiceError::Unavailable)??;
        }
        Ok(())
    }

    /// One expired session, to its end whatever becomes of the caller. Its
    /// lock is waited for until `patience` at most, the instant the pass it
    /// belongs to stops waiting for sessions at work.
    async fn sweep_session(
        &self,
        session: Expired,
        now: i64,
        patience: tokio::time::Instant,
    ) -> Result<(), ServiceError> {
        let Expired {
            id: session_id,
            library_id,
            declared_hash,
            extension,
            root,
        } = session;
        let path = staging_path(std::path::Path::new(&root), session_id);

        let lock = self.session_lock(session_id);
        // Waited for a moment, and no longer. The lock is most often held
        // for a few milliseconds: by a fragment being written, or by another
        // sweep at work on this session, whose end this one must see, or the
        // negotiation behind it would count a session about to go. But a
        // commit runs to its end whatever becomes of its request, and one
        // whose file sits on a mount that stopped answering holds its lock
        // for as long as the mount takes. Waited for without a bound, that
        // one session would hold up this sweep, and behind it every
        // negotiation of the instance, in other libraries too. Left for the
        // next sweep, it keeps its files and its reservation until then.
        // Past the pass's patience a lock is still waited for an instant
        // ([`BRIEF`]): long enough for the fragment or the other sweep that
        // holds it for a few milliseconds, which a long pass would otherwise
        // start to skip. Those instants are bounded too, all of them together
        // ([`BRIEFS`]): past that, a lock is taken only if it is free, so a
        // pass waits three seconds at most however many sessions are stuck.
        let until = patience
            .max(tokio::time::Instant::now() + BRIEF)
            .min(patience + BRIEFS);
        let Ok(held) = tokio::time::timeout_at(until, lock.lock()).await else {
            return Ok(());
        };
        // Read again, under the lock: this pass read its sessions before it
        // took any of their locks, and a library's move takes the lock of an
        // expired session, drops its row and leaves its files under the old
        // root (RFC-036 decision 8). A session gone since, or whose library
        // is no longer on the root this pass read, is not this pass's to
        // clean up: its files stay where they are.
        let standing: Option<String> = sqlx::query_scalar(
            "SELECT l.root_path FROM upload_session s \
             JOIN library l ON l.id = s.library_id WHERE s.id = ?",
        )
        .bind(session_id.to_string())
        .fetch_optional(self.db.pool())
        .await?;
        if standing.as_deref() != Some(root.as_str()) {
            drop(held);
            if standing.is_none() {
                self.upload_locks.remove(&session_id);
            }
            return Ok(());
        }
        // A commit that got as far as renaming and could neither move the
        // file back nor remove it leaves one under the final name. Nothing
        // else would ever look there, so the sweep does — under two guards,
        // because that name is the hash and is not this session's to claim on
        // its own. Asked about first, and decided last: a name that cannot be
        // asked about now keeps everything, the staging file too.
        let relative = relative_final(&declared_hash, &extension);
        let final_path = std::path::Path::new(&root).join(&relative);
        if final_file_is_there(&final_path, &relative, session_id, None)
            .await
            .is_none()
        {
            return Ok(());
        }
        if !staging_is_gone(&path, session_id).await {
            // The row stays, and so does the lock entry. Deleting either
            // would discard the only record that this file exists — the order
            // of file-then-row was chosen so a failure could be retried, and
            // a failure that deletes the row anyway is not a retry, it is the
            // orphan the order was avoiding.
            return Ok(());
        }
        if !self
            .let_go_of_final_name(
                &library_id,
                &declared_hash,
                &extension,
                (&final_path, &relative),
                session_id,
                now,
            )
            .await?
        {
            return Ok(());
        }
        // Released before the entry goes, so a caller arriving between the
        // two waits on a mutex nobody holds rather than on one this sweep is
        // still using.
        drop(held);
        self.upload_locks.remove(&session_id);
        Ok(())
    }

    /// Lets go of the final name and drops the session's row, in one hold of
    /// the gate; `false` when the file under that name could not be dealt
    /// with, and the row stays. Called once the staging file is gone, since
    /// the row goes here: a staging file that will not go leaves the final
    /// name undecided too, and the row remembers both.
    ///
    /// The final name is `<hash>.<ext>`, and it is emphatically not this
    /// session's private property: the unique index is per member, so two
    /// members can hold sessions for the same hash in one library, and a
    /// successful commit by either produces exactly that file. Removing it
    /// unguarded would delete a live track's file to clean up a stranger's
    /// failure — which is why the earlier shape of this fix was refused.
    ///
    /// Two guards make it safe, and they are the two ways the file can belong
    /// to somebody else. A track naming that path is using it. Another session
    /// on the same hash and extension may be committing right now, between its
    /// rename and its transaction, in which case there is no track yet and the
    /// file is still not ours. One on the same hash under another extension
    /// leads to another name and never looks at this file: counted here, it
    /// would leave the file with no row that remembers it. A worker's
    /// publication holds it from the moment its manifest is accepted, before
    /// its own track exists. None of them, and the only thing that could have
    /// put a file there is the commit this session gave up on.
    ///
    /// The gate is held from the question to the row's deletion, and no
    /// disk is touched in it: where the file is nobody's, a record of it is
    /// written in the transaction that drops the row, and the pass removes
    /// it outside the gate (RFC-036 decision 8, *Removals out of the writer
    /// gate*). A worker's manifest is accepted under the gate, so it lands
    /// either before the question, which then hands it the file, or after,
    /// and its publication finds a recorded file the pass spares for it.
    /// And a publication abandoned while this session is swept reads the
    /// session's lock as a commit that may have just moved the file there,
    /// and leaves the file: were the row dropped in a later hold than the
    /// one that handed the file to that publication, the abandonment could
    /// run between the two, and the file would be left with nothing that
    /// remembers it.
    async fn let_go_of_final_name(
        &self,
        library_id: &str,
        declared_hash: &str,
        extension: &str,
        (path, relative): (&std::path::Path, &str),
        session_id: Uuid,
        now: i64,
    ) -> Result<bool, ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        if !settle_final_name(
            &mut tx,
            library_id,
            declared_hash,
            extension,
            (path, relative),
            session_id,
        )
        .await?
        {
            return Ok(false);
        }
        sqlx::query("DELETE FROM upload_session WHERE id=? AND expires_at <= ?")
            .bind(session_id.to_string())
            .bind(now)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }
}

impl DomainServices {
    /// What a commit does on finding its session gone, with the account or
    /// the library it belonged to: it makes no track, there being no member
    /// to make one for, and lets go of the name its file is under as the
    /// sweep lets go of one. The caller holds the writer gate, and no
    /// transaction.
    pub(super) async fn let_go_without_session(
        &self,
        (library_id, declared_hash, extension): (&str, &str, &str),
        (final_path, relative): (&std::path::Path, &str),
        session_id: Uuid,
    ) {
        // A library deleted from under the commit keeps its files, this one
        // with them (RFC-021 decision 5), and one moved since leaves under
        // its old root everything that was there: nothing is let go of
        // unless the library is still on the root this commit wrote under.
        let standing_root =
            sqlx::query_scalar::<_, String>("SELECT root_path FROM library WHERE id = ?")
                .bind(library_id)
                .fetch_optional(self.db.pool())
                .await;
        let on_its_root = matches!(
            &standing_root,
            Ok(Some(current)) if std::path::Path::new(current).join(relative) == final_path
        );
        if !on_its_root {
            self.upload_locks.remove(&session_id);
            return;
        }
        let settled = match self.db.pool().acquire().await {
            Ok(mut connection) => settle_final_name(
                &mut connection,
                library_id,
                declared_hash,
                extension,
                (final_path, relative),
                session_id,
            )
            .await
            .unwrap_or(false),
            Err(_) => false,
        };
        if !settled {
            tracing::warn!(
                session = %session_id,
                file = %relative,
                "a commit found its session gone and could not let go of its file"
            );
        }
        self.upload_locks.remove(&session_id);
    }
}

/// Decides what becomes of the file under a session's final name, for a
/// session that is letting go of it: recorded as one to remove if nobody
/// else is on the name, left to whoever is. It touches no disk, and always
/// answers `true`: the answer is kept for the callers that keep what
/// remembers a file when it is `false`.
///
/// The caller holds the writer gate: the question and what it writes are of
/// one hold. See `let_go_of_final_name`, the sweep's use of it.
pub(in crate::services) async fn settle_final_name(
    connection: &mut sqlx::SqliteConnection,
    library_id: &str,
    declared_hash: &str,
    extension: &str,
    (path, relative): (&std::path::Path, &str),
    session_id: Uuid,
) -> Result<bool, ServiceError> {
    {
        // Both guards in one statement, so they read one state of the
        // database. Asked one after the other, a commit landing between
        // them — its track inserted and its session deleted in a single
        // transaction — answered "no track yet" to the first and "no
        // session any more" to the second, and the sweep deleted the file
        // of the track just committed.
        //
        // A file whose track was deleted, and that waits to be removed, is
        // not this session's either (RFC-036 decision 8): with its track
        // gone, a session can be opened for those bytes and expire without
        // having put anything there. The file is left to the pass that
        // holds its record, which reads it before it removes it. Only a
        // record made under the root the library is on: one left from
        // before a move is about another file, and will remove nothing.
        let others: i64 = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM track WHERE library_id=? AND relative_path=?) \
                 OR EXISTS(SELECT 1 FROM managed_file_removal r \
                           JOIN library l ON l.id=r.library_id AND l.root_path=r.root_path \
                           WHERE r.library_id=? AND r.relative_path=?) \
                 OR EXISTS(SELECT 1 FROM upload_session \
                           WHERE library_id=? AND declared_hash=? AND id<>? AND extension=?)",
        )
        .bind(library_id)
        .bind(relative)
        .bind(library_id)
        .bind(relative)
        .bind(library_id)
        .bind(declared_hash)
        .bind(session_id.to_string())
        .bind(extension)
        .fetch_one(&mut *connection)
        .await?;
        // Nor is it this session's if another library holds a track on
        // this very file: one rooted inside this library's folder indexes
        // it under a path of its own, and may have no other copy.
        let depth = std::path::Path::new(relative).components().count();
        let elsewhere = match path.ancestors().nth(depth) {
            Some(root) => {
                super::held_by_another_library(connection, library_id, root, relative).await?
            }
            None => false,
        };
        let others = others + i64::from(elsewhere);
        // A worker's publication of the same bytes found this file in
        // place and counts on it. The file becomes that publication's to
        // take back, should it be abandoned: this session lets go, and
        // something must still hold it.
        let handed: u64 = sqlx::query(
            "UPDATE worker_publication_file SET renamed = 1 \
             WHERE relative_path = ? \
               AND job_id IN (SELECT id FROM worker_job \
                              WHERE library_id = ? AND state = 'publishing')",
        )
        .bind(relative)
        .bind(library_id)
        .execute(&mut *connection)
        .await?
        .rows_affected();
        // Somebody else's, either already or possibly, and nothing is
        // written. Nobody's, and the file, if there is one, is to go: a
        // record says so, and the pass removes it outside the gate, having
        // read it first (RFC-036 decision 8, *Removals out of the writer
        // gate*). Written whether a file was seen or not, and with no look
        // at the disk: another session's commit can leave its file to this
        // one after any look this session's sweep took. A record whose name
        // holds no file is removed by the pass at the price of a look.
        //
        // Only under the root the name was built on: a library moved since
        // leaves the file where it is. And over a record left from before a
        // move, which the question above does not count and which names
        // another file: left in place it would keep this one from being
        // written, and the file would be nobody's.
        if others == 0 && handed == 0 {
            if let Some(root) = path.ancestors().nth(depth) {
                sqlx::query(
                    "INSERT OR REPLACE INTO managed_file_removal \
                       (library_id, relative_path, root_path, generation, created_at) \
                     SELECT id, ?, root_path, ?, ? FROM library WHERE id = ? AND root_path = ?",
                )
                .bind(relative)
                .bind(Uuid::new_v4().to_string())
                .bind(now_ms())
                .bind(library_id)
                .bind(root.to_string_lossy().into_owned())
                .execute(&mut *connection)
                .await?;
            }
        }
    }
    Ok(true)
}

/// How many staged files accounts being deleted may be removing at once.
/// One deletion removes its files one after the other, so it takes one
/// place; the bound is on what a disk that does not answer can take from
/// everything else.
pub(in crate::services) const STAGED_REMOVALS_AT_ONCE: usize = 8;

/// A session whose files are to be let go of by something other than the
/// sweep, which holds its lock and the writer gate: an account being
/// deleted (RFC-036 decision 8).
pub(in crate::services) struct Leaving {
    pub(in crate::services) id: Uuid,
    pub(in crate::services) library_id: String,
    pub(in crate::services) declared_hash: String,
    pub(in crate::services) extension: String,
    pub(in crate::services) root: String,
}

/// Settles the final name of a session whose row its caller is about to
/// drop: recorded as one to remove if nobody else is on it, left to whoever
/// is. The caller holds the session's lock and the writer gate, and is in
/// the transaction that drops the row. No disk is touched.
pub(in crate::services) async fn settle_session_name(
    connection: &mut sqlx::SqliteConnection,
    session: &Leaving,
) -> Result<(), ServiceError> {
    let relative = relative_final(&session.declared_hash, &session.extension);
    let final_path = std::path::Path::new(&session.root).join(&relative);
    settle_final_name(
        connection,
        &session.library_id,
        &session.declared_hash,
        &session.extension,
        (&final_path, &relative),
        session.id,
    )
    .await?;
    Ok(())
}

impl DomainServices {
    /// Removes a session's staged file, for a caller that holds the
    /// session's lock and **not** the writer gate: a disk that does not
    /// answer here holds that session, and no write. `false` when the file
    /// will not go, and then the row must stay.
    ///
    /// It takes the turn an unlink takes, so that a test can stand in for
    /// that disk.
    ///
    /// And one of a few places, kept until the disk has answered: the
    /// deletions of several accounts no longer wait for one another behind
    /// the gate, and on a disk that answers none of them each would hold a
    /// thread the scans and the hashing of what is received also work on.
    /// With no place left the file is not tried, and the answer is the one
    /// of a file that will not go: the account is kept, to be deleted again.
    pub(in crate::services) async fn remove_staged_file(&self, session: &Leaving) -> bool {
        let Ok(_place) = self.staged_removals.try_acquire() else {
            tracing::warn!(
                session = %session.id,
                "too many staged files are being removed for accounts; not trying another"
            );
            return false;
        };
        let _turn = self.unlink_turn().await;
        staging_is_gone(
            &staging_path(std::path::Path::new(&session.root), session.id),
            session.id,
        )
        .await
    }
}

/// An expired session, as the sweep read it.
struct Expired {
    id: Uuid,
    library_id: String,
    declared_hash: String,
    extension: String,
    root: String,
}

/// How long one pass of the sweep waits for sessions' locks, all of them
/// together, before it leaves those still held to the next sweep. Long enough
/// for a fragment or another sweep to finish with a session, and short enough
/// that commits stuck on their files, however many, cost a negotiation two
/// seconds and not its whole request.
const TURN: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a pass that has used its [`TURN`] still waits for each session's
/// lock: what a fragment or another sweep holds it for, and no more.
const BRIEF: std::time::Duration = std::time::Duration::from_millis(50);

/// How long a pass may go on granting [`BRIEF`] waits once its [`TURN`] is
/// used: past `TURN` and this, a held lock is skipped at once.
const BRIEFS: std::time::Duration = std::time::Duration::from_secs(1);

/// How long the look at a final name may take while the writer gate is held.
/// A local disk answers in less than a millisecond and a network mount in a
/// few; one that has not answered by then is treated as one that cannot tell.
///
/// Only there. The look before the gate waits as long as the mount takes, as
/// it always did: no write waits behind it, only this sweep and the request
/// that asked for it, and a look given up on still holds its thread until the
/// mount answers, which a dead mount would otherwise cost once per session
/// and per sweep.
pub(super) const LOOK: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether a file is under a session's final name; `None` when the caller,
/// the sweep or a commit giving its bytes up, cannot tell, or was not told
/// `within` the time it gave.
///
/// That is not the same thing as absent, and reading it as absent would drop
/// the row while the file it names may well be there — the orphan this whole
/// path exists to prevent, one question earlier.
pub(super) async fn final_file_is_there(
    path: &std::path::Path,
    relative: &str,
    session_id: Uuid,
    within: Option<std::time::Duration>,
) -> Option<bool> {
    let looked = match within {
        Some(bound) => tokio::time::timeout(bound, tokio::fs::try_exists(path))
            .await
            .unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into())),
        None => tokio::fs::try_exists(path).await,
    };
    match looked {
        Ok(there) => Some(there),
        Err(error) => {
            tracing::warn!(
                %error,
                session = %session_id,
                file = %relative,
                "cannot tell whether a file is under a session's final name; keeping the session"
            );
            None
        }
    }
}
