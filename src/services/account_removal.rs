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
        let account = self
            .db
            .account_by_username(username)
            .await?
            .ok_or(ServiceError::NotFound)?;
        if account.id == actor_id {
            return Err(ServiceError::Forbidden);
        }
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        // A library is owned by one account and outlives none of its members,
        // so its owner is refused rather than taking everyone's catalogue with
        // it; the schema would refuse too (`ON DELETE RESTRICT`), as an error
        // nobody could read. Disabling stays open to such an account.
        let owned: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library WHERE owner_user_id=?")
            .bind(account.id.to_string())
            .fetch_one(&mut *tx)
            .await?;
        if owned > 0 {
            return Err(ServiceError::Conflict);
        }
        sqlx::query("DELETE FROM account WHERE id=?")
            .bind(account.id.to_string())
            .execute(&mut *tx)
            .await?;
        // In the same transaction, so no deletion goes unrecorded. The row
        // names the account by its username as well, since the id alone
        // points at nothing once the account is gone.
        sqlx::query(
            "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at, details_json) \
             VALUES (?, 'account.deleted', ?, ?, json_object('username', ?))",
        )
        .bind(actor_id.to_string())
        .bind(account.id.to_string())
        .bind(now_ms())
        .bind(&account.username)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
