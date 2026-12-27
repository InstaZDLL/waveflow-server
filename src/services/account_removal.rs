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
    /// Its upload sessions are made sure of first, in the same hold of the
    /// writer gate (RFC-036 decision 8). They used to go by cascade,
    /// whatever one of them was doing: a commit between its rename and its
    /// track was then on a name nothing said it was on. So a session at work
    /// refuses the deletion, also [`ServiceError::Conflict`]; each of the
    /// others is emptied, then has its files let go of as the sweep lets go
    /// of them; and a file that will not go keeps the account
    /// ([`ServiceError::Unavailable`]), to be deleted again.
    ///
    /// In a task of its own, which a request that goes away does not take
    /// with it: the files are let go of under the gate, and an unlink given
    /// up on with its request would still run to its end after the gate and
    /// the sessions' locks were free.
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

    async fn delete_user_now(&self, actor_id: Uuid, username: &str) -> Result<(), ServiceError> {
        self.require_admin(actor_id).await?;
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        // Looked up under the writer gate, not before it: two administrators
        // deleting the same account at once would otherwise both find it, and
        // the second would record a deletion it never made.
        let account: Option<(String, String)> =
            sqlx::query_as("SELECT id, username FROM account WHERE username = ? COLLATE NOCASE")
                .bind(username.trim())
                .fetch_optional(&mut *tx)
                .await?;
        let (id, username) = account.ok_or(ServiceError::NotFound)?;
        if id == actor_id.to_string() {
            return Err(ServiceError::Forbidden);
        }
        // A library is owned by one account and outlives none of its members,
        // so its owner is refused rather than taking everyone's catalogue with
        // it; the schema would refuse too (`ON DELETE RESTRICT`), as an error
        // nobody could read. Disabling stays open to such an account.
        let owned: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library WHERE owner_user_id=?")
            .bind(&id)
            .fetch_one(&mut *tx)
            .await?;
        if owned > 0 {
            return Err(ServiceError::Conflict);
        }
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
        // Tried, never waited for: a commit that holds one will want the
        // gate this holds. Kept to the end, so nothing starts on a session
        // behind this; and none is opened meanwhile, a negotiation needing
        // the gate to insert one.
        let mut held = Vec::with_capacity(sessions.len());
        for session in &sessions {
            held.push(
                self.session_lock(session.id)
                    .try_lock_owned()
                    .map_err(|_| ServiceError::Conflict)?,
            );
        }
        if !sessions.is_empty() {
            // Emptied before their files are touched, in a write committed
            // on its own: a row never says more than the disk holds,
            // whatever stops the deletion after this. The gate is held
            // across both transactions, so what the second one reads is
            // what this one read.
            sqlx::query(
                "UPDATE upload_session SET next_chunk = 0, received_bytes = 0 WHERE user_id = ?",
            )
            .bind(&id)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            {
                let mut connection = self.db.pool().acquire().await?;
                for session in &sessions {
                    if !crate::services::uploads::let_go_of_session_files(&mut connection, session)
                        .await?
                    {
                        return Err(ServiceError::Unavailable);
                    }
                }
            }
            tx = self.db.begin_write(&_writer).await?;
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
        drop(held);
        for session in &sessions {
            self.upload_locks.remove(&session.id);
        }
        Ok(())
    }
}
