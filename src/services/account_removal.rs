//! Deleting an account from administration.
//!
//! Split out of `admin.rs`, which held it with the rest of account
//! administration until it outgrew its size limit.

use super::*;

impl DomainServices {
    /// Deletes an account and everything it owns, as an administrator other
    /// than the account itself. Refused for the owner of a library
    /// ([`ServiceError::Conflict`]), and recorded as `account.deleted`.
    pub async fn delete_user(&self, actor_id: Uuid, username: &str) -> Result<(), ServiceError> {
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
