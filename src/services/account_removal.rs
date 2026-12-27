//! Deleting an account from administration.
//!
//! Split out of `admin.rs`, which held it with the rest of account
//! administration until it outgrew its size limit.

use super::*;

impl DomainServices {
    /// Deletes an account and everything it owns, as an administrator other
    /// than the account itself. Refused for the owner of a library
    /// ([`ServiceError::Conflict`]), and recorded as `account.deleted`.
    ///
    /// Its upload sessions are made sure of first (RFC-036 decision 8). They
    /// used to go by cascade, whatever one of them was doing: a commit
    /// between its rename and its track was then on a name nothing said it
    /// was on. So a session at work refuses the deletion, also
    /// [`ServiceError::Conflict`]; each of the others is emptied, has its
    /// staged file removed, and its final name settled; and a staged file
    /// that will not go keeps the account ([`ServiceError::Unavailable`]),
    /// to be deleted again.
    ///
    /// **No disk under the writer gate** (*Removals out of the writer
    /// gate*): two holds of it, each one transaction, and the staged files
    /// removed between them, under their sessions' locks alone. A disk that
    /// does not answer then holds this deletion and those sessions, and no
    /// write of any library.
    ///
    /// In a task of its own, which a request that goes away does not take
    /// with it: a removal given up on with its request would still run to
    /// its end after the sessions' locks were free.
    pub async fn delete_user(&self, actor_id: Uuid, username: &str) -> Result<(), ServiceError> {
        let services = self.clone();
        let username = username.to_owned();
        tokio::spawn(async move { services.delete_user_now(actor_id, &username).await })
            .await
            .map_err(|error| {
                tracing::error!(%error, "an account's deletion did not run to its end");
                ServiceError::Unavailable
            })?
    }

    /// What refuses an account's deletion, read in the transaction given:
    /// an actor who is no administrator, the actor's own account, the owner
    /// of a library.
    async fn deletable(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        actor_id: Uuid,
        id: &str,
    ) -> Result<(), ServiceError> {
        Self::require_admin_in(tx, actor_id).await?;
        if id == actor_id.to_string() {
            return Err(ServiceError::Forbidden);
        }
        // A library is owned by one account and outlives none of its members,
        // so its owner is refused rather than taking everyone's catalogue with
        // it; the schema would refuse too (`ON DELETE RESTRICT`), as an error
        // nobody could read. Disabling stays open to such an account.
        let owned: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library WHERE owner_user_id=?")
            .bind(id)
            .fetch_one(&mut **tx)
            .await?;
        if owned > 0 {
            return Err(ServiceError::Conflict);
        }
        Ok(())
    }

    async fn delete_user_now(&self, actor_id: Uuid, username: &str) -> Result<(), ServiceError> {
        self.require_admin(actor_id).await?;
        // The first hold: the refusals, the sessions and their locks, and
        // the sessions emptied.
        let (id, ids, sessions, held) = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // Looked up under the writer gate, not before it: two
            // administrators deleting the same account at once would
            // otherwise both find it, and the second would record a deletion
            // it never made.
            let account: Option<(String, String)> = sqlx::query_as(
                "SELECT id, username FROM account WHERE username = ? COLLATE NOCASE",
            )
            .bind(username.trim())
            .fetch_optional(&mut *tx)
            .await?;
            let (id, _) = account.ok_or(ServiceError::NotFound)?;
            Self::deletable(&mut tx, actor_id, &id).await?;
            // After every refusal above, so that a deletion they refuse has
            // changed nothing.
            let sessions: Vec<(String, String, String, String, String)> = sqlx::query_as(
                "SELECT s.id, s.library_id, s.declared_hash, s.extension, l.root_path \
                 FROM upload_session s JOIN library l ON l.id = s.library_id \
                 WHERE s.user_id = ? ORDER BY s.id",
            )
            .bind(&id)
            .fetch_all(&mut *tx)
            .await?;
            let sessions = sessions
                .into_iter()
                .map(|(session, library_id, declared_hash, extension, root)| {
                    Ok(crate::services::uploads::Leaving {
                        id: parse_uuid(session)?,
                        library_id,
                        declared_hash,
                        extension,
                        root,
                    })
                })
                .collect::<Result<Vec<_>, ServiceError>>()?;
            // Tried, never waited for: a commit that holds one will want
            // the gate this holds. Kept to the end, so nothing starts on a
            // session behind this, and so its library's root is not moved
            // from under its files, a move needing the lock of a session it
            // would drop.
            let mut held = Vec::with_capacity(sessions.len());
            for session in &sessions {
                held.push(
                    self.session_lock(session.id)
                        .try_lock_owned()
                        .map_err(|_| ServiceError::Conflict)?,
                );
            }
            // Emptied before their files are touched, and those sessions
            // only, by their ids: a row never says more than the disk
            // holds, whatever stops the deletion after this.
            let ids = serde_json::to_string(
                &sessions
                    .iter()
                    .map(|session| session.id.to_string())
                    .collect::<Vec<_>>(),
            )
            .expect("a list of strings serializes");
            sqlx::query(
                "UPDATE upload_session SET next_chunk = 0, received_bytes = 0 \
                 WHERE id IN (SELECT value FROM json_each(?))",
            )
            .bind(&ids)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            (id, ids, sessions, held)
        };

        // What is left runs with the sessions' locks held and the gate
        // free; however it ends, the locks are let go, and so is the entry
        // of each session whose row is gone: with the account, or with a
        // library deleted while the disk was at work, which takes its
        // sessions and asks for no lock.
        let ended = self.finish_deleting(actor_id, &id, &sessions).await;
        drop(held);
        let standing: Vec<String> = match sqlx::query_scalar(
            "SELECT id FROM upload_session WHERE id IN (SELECT value FROM json_each(?))",
        )
        .bind(&ids)
        .fetch_all(self.db.pool())
        .await
        {
            Ok(standing) => standing,
            // Not known: the entries stay, as those of sessions that stand.
            Err(_) => return ended,
        };
        for session in &sessions {
            if !standing.contains(&session.id.to_string()) {
                self.upload_locks.remove(&session.id);
            }
        }
        ended
    }

    /// The deletion, past its first hold: the staged files with no gate,
    /// then the second hold. The caller holds the sessions' locks.
    async fn finish_deleting(
        &self,
        actor_id: Uuid,
        id: &str,
        sessions: &[crate::services::uploads::Leaving],
    ) -> Result<(), ServiceError> {
        // No gate: each staged file, under its session's lock. One that
        // will not go ends the deletion here, the account kept and its
        // sessions empty.
        for session in sessions {
            if !self.remove_staged_file(session).await {
                return Err(ServiceError::Unavailable);
            }
        }

        // The second hold: everything else, in one transaction.
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        // The refusals again: the disk was at work with no gate held, and an
        // account can have been given a library, or its deleter have lost
        // the right, meanwhile. Refused here, the account is kept as a
        // deletion that fails on a file keeps it, its sessions empty and
        // their staged files gone.
        //
        // The name is read here, and not kept from the first hold: the
        // account may have been renamed since, and the audit row names it
        // because its id points at nothing once it is gone.
        let username: String = sqlx::query_scalar("SELECT username FROM account WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ServiceError::NotFound)?;
        Self::deletable(&mut tx, actor_id, id).await?;
        // And its sessions again: nothing kept one from being opened while
        // the gate was free. One that is not among those locked is not this
        // deletion's to drop, its row and its files untouched: asked again,
        // the deletion takes it too.
        let now_open: Vec<String> =
            sqlx::query_scalar("SELECT id FROM upload_session WHERE user_id = ?")
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
        if now_open
            .iter()
            .any(|open| !sessions.iter().any(|held| held.id.to_string() == *open))
        {
            return Err(ServiceError::Conflict);
        }
        // Each final name settled, which writes a record where nobody else
        // is on it and touches no disk: the pass removes the file.
        for session in sessions {
            crate::services::uploads::settle_session_name(&mut tx, session).await?;
        }
        crate::storage::database::revoke_lineage_of_account(&mut tx, &id, now_ms()).await?;
        // The account's requests go with it; a job one of them alone kept
        // alive, and no worker has started, is abandoned as a withdrawal
        // would have abandoned it.
        let requested =
            crate::storage::database::worker_jobs::jobs_requested_by(&mut tx, &id).await?;
        // A job says who asked for it and how many withdrew, and loses this
        // account from both: it is dated again, as nothing else that takes a
        // request off a job leaves it looking older than it was. Past the
        // date it had, even within the same millisecond.
        sqlx::query(
            "UPDATE worker_job SET updated_at = MAX(updated_at + 1, ?) \
             WHERE id IN (SELECT job_id FROM worker_request WHERE user_id = ?)",
        )
        .bind(now_ms())
        .bind(&id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM account WHERE id=?")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        for job in requested {
            crate::storage::database::worker_jobs::abandon_if_unrequested(
                &mut tx,
                job,
                crate::storage::database::worker_jobs::JobActor::account(actor_id),
                serde_json::json!({ "account_deleted": username }),
                now_ms(),
            )
            .await?;
        }
        // In the same transaction, so no deletion goes unrecorded. The row
        // names the account by its username as well, since the id alone
        // points at nothing once the account is gone.
        sqlx::query(
            "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at, details_json) \
             VALUES (?, 'account.deleted', ?, ?, json_object('username', ?))",
        )
        .bind(actor_id.to_string())
        .bind(&id)
        .bind(now_ms())
        .bind(&username)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
