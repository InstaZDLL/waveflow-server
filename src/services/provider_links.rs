//! Linking an account to an identity at the provider, and unlinking it
//! (RFC-031 decision 5).
//!
//! Three ways to link, and none matches a name: by the owner, signed in, in a
//! round trip through the provider; by an administrator's invitation, which
//! whoever opens it completes at the provider; and by an administrator who
//! types the `sub`. Every link is under the configured issuer, and each is an
//! `audit_event`.

use super::*;

/// How long an invitation can be redeemed.
pub const INVITATION_TTL_MS: i64 = 24 * 60 * 60 * 1_000;

/// An invitation as issued: the secret, shown once, and when it stops opening
/// anything. Only its SHA-256 is stored.
#[derive(Debug, Clone)]
pub struct OidcInvitation {
    pub token: String,
    pub expires_at: i64,
}

/// A `sub` an administrator may type: what the table accepts, and no control
/// character, which no provider puts in one and which a pasted value can
/// carry unseen.
fn valid_subject(subject: &str) -> bool {
    (1..=255).contains(&subject.len()) && !subject.chars().any(char::is_control)
}

/// The link a row names in `subject`, `linked_at` and `last_sign_in_at`, or
/// none when `subject` is NULL, as a LEFT JOIN that finds no link reads.
pub(super) fn oidc_link_from_row(
    row: &sqlx::sqlite::SqliteRow,
) -> Result<Option<OidcLink>, sqlx::Error> {
    row.try_get::<Option<String>, _>("subject")?
        .map(|subject| {
            Ok(OidcLink {
                subject,
                linked_at: row.try_get("linked_at")?,
                last_sign_in_at: row.try_get("last_sign_in_at")?,
            })
        })
        .transpose()
}

impl DomainServices {
    /// The issuer links are made under, or `NotFound` without a provider.
    fn link_issuer(&self) -> Result<&str, ServiceError> {
        self.provider_issuer
            .as_deref()
            .ok_or(ServiceError::NotFound)
    }

    /// The asking account's link under the configured issuer, if any.
    pub async fn own_oidc_link(&self, user_id: Uuid) -> Result<Option<OidcLink>, ServiceError> {
        let issuer = self.link_issuer()?;
        let row = sqlx::query(
            "SELECT subject, created_at AS linked_at, last_sign_in_at \
             FROM account_oidc_identity WHERE user_id = ? AND issuer = ?",
        )
        .bind(user_id.to_string())
        .bind(issuer)
        .fetch_optional(self.db.pool())
        .await?;
        Ok(row.as_ref().map(oidc_link_from_row).transpose()?.flatten())
    }

    /// Whether the provider created this account (an `oidc.account_created`
    /// event names it): such an account has no password its owner knows, so
    /// only an administrator unlinks it.
    pub async fn created_by_provider(&self, user_id: Uuid) -> Result<bool, ServiceError> {
        let created: i64 = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM audit_event \
                            WHERE kind = 'oidc.account_created' AND subject_id = ?)",
        )
        .bind(user_id.to_string())
        .fetch_one(self.db.pool())
        .await?;
        Ok(created != 0)
    }

    /// Issues an invitation to link `username`, replacing any earlier one,
    /// which then opens nothing.
    pub async fn issue_oidc_invitation(
        &self,
        actor_id: Uuid,
        username: &str,
    ) -> Result<OidcInvitation, ServiceError> {
        self.require_admin(actor_id).await?;
        self.link_issuer()?;
        let account = self
            .db
            .account_by_username(username)
            .await?
            .ok_or(ServiceError::NotFound)?;
        let token = security::random_token();
        let now = now_ms();
        let expires_at = now + INVITATION_TTL_MS;
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        sqlx::query(
            "INSERT INTO account_oidc_invitation (user_id, token_hash, issued_by, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT (user_id) DO UPDATE SET token_hash = excluded.token_hash, \
               issued_by = excluded.issued_by, created_at = excluded.created_at, \
               expires_at = excluded.expires_at",
        )
        .bind(account.id.to_string())
        .bind(security::token_hash(&token).as_slice())
        .bind(actor_id.to_string())
        .bind(now)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
        audit(
            &mut tx,
            Some(actor_id),
            "oidc.invitation_issued",
            account.id,
            now,
        )
        .await?;
        tx.commit().await?;
        Ok(OidcInvitation { token, expires_at })
    }

    /// The account a live invitation is for, spending nothing: what `start`
    /// asks before it sends anyone to the provider.
    pub async fn oidc_invitation_account(
        &self,
        token_hash: &[u8],
    ) -> Result<Option<Uuid>, ServiceError> {
        self.link_issuer()?;
        let user_id: Option<String> = sqlx::query_scalar(
            "SELECT user_id FROM account_oidc_invitation WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(token_hash)
        .bind(now_ms())
        .fetch_optional(self.db.pool())
        .await?;
        user_id
            .map(|id| parse_uuid(id).map_err(ServiceError::from))
            .transpose()
    }

    /// Spends an invitation and answers the account it was for, if it was
    /// still live. Deleted whatever follows, so two attempts started from one
    /// invitation link at most one identity.
    pub async fn spend_oidc_invitation(
        &self,
        token_hash: &[u8],
    ) -> Result<Option<Uuid>, ServiceError> {
        self.link_issuer()?;
        let _writer = self.db.writer_guard().await;
        let row = sqlx::query(
            "DELETE FROM account_oidc_invitation WHERE token_hash = ? RETURNING user_id, expires_at",
        )
        .bind(token_hash)
        .fetch_optional(self.db.pool())
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        if row.try_get::<i64, _>("expires_at")? <= now_ms() {
            return Ok(None);
        }
        Ok(Some(parse_uuid(row.try_get("user_id")?)?))
    }

    /// Links `subject` under the configured issuer to `user_id`, on behalf
    /// of `actor_id`. `Conflict` when that identity is another account's or
    /// this account already has a link to the issuer; `NotFound` when the
    /// account is gone.
    pub async fn link_identity(
        &self,
        actor_id: Uuid,
        user_id: Uuid,
        subject: &str,
    ) -> Result<(), ServiceError> {
        let issuer = self.link_issuer()?.to_owned();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        insert_link(&mut tx, actor_id, user_id, &issuer, subject).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Links the identity the provider vouched for to the owner who asked,
    /// if the session they asked from is still live and still theirs: signing
    /// out, a password reset or a revoked device between `start` and the
    /// provider's answer cancels the link, with `Forbidden`. Checked in the
    /// transaction that writes the link, under the writer gate, so nothing
    /// revokes the session between the check and the row.
    pub async fn link_identity_for_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        subject: &str,
    ) -> Result<(), ServiceError> {
        let issuer = self.link_issuer()?.to_owned();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        let live: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM session s \
             JOIN account a ON a.id = s.user_id \
             JOIN device d ON d.id = s.device_id \
             WHERE s.id = ? AND s.user_id = ? AND s.revoked_at IS NULL \
               AND s.refresh_expires_at > ? AND a.disabled = 0 AND d.revoked_at IS NULL",
        )
        .bind(session_id.to_string())
        .bind(user_id.to_string())
        .bind(now_ms())
        .fetch_optional(&mut *tx)
        .await?;
        if live.is_none() {
            tracing::warn!(
                reason = "the session that asked for the link is no longer live",
                "an OIDC link was refused"
            );
            return Err(ServiceError::Forbidden);
        }
        insert_link(&mut tx, user_id, user_id, &issuer, subject).await?;
        tx.commit().await?;
        Ok(())
    }

    /// An administrator links `username` to the `sub` they typed.
    pub async fn link_oidc_subject(
        &self,
        actor_id: Uuid,
        username: &str,
        subject: &str,
    ) -> Result<(), ServiceError> {
        self.require_admin(actor_id).await?;
        let issuer = self.link_issuer()?.to_owned();
        if !valid_subject(subject) {
            return Err(ServiceError::Invalid);
        }
        let account = self
            .db
            .account_by_username(username)
            .await?
            .ok_or(ServiceError::NotFound)?;
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        insert_link(&mut tx, actor_id, account.id, &issuer, subject).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Creates `username` with no password anyone knows, linked to `subject`
    /// when one is given: how an administrator adds an account in the
    /// provider-only mode (RFC-031 decision 7), or alongside one who will
    /// only ever sign in through the provider. One transaction, so a `sub`
    /// another account holds creates no account either.
    pub async fn create_provider_user(
        &self,
        actor_id: Uuid,
        username: &str,
        role: AccountRole,
        subject: Option<&str>,
    ) -> Result<UserItem, ServiceError> {
        self.require_admin(actor_id).await?;
        let issuer = self.link_issuer()?.to_owned();
        validate_username(username)?;
        if subject.is_some_and(|subject| !valid_subject(subject)) {
            return Err(ServiceError::Invalid);
        }
        let placeholder = security::random_token();
        let password_hash =
            tokio::task::spawn_blocking(move || security::hash_password(&placeholder))
                .await
                .map_err(|_| ServiceError::Unavailable)??;
        let now = now_ms();
        let id = Uuid::new_v4();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        let inserted = sqlx::query(
            "INSERT INTO account (id, username, password_hash, role, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(username.trim())
        .bind(password_hash)
        .bind(role.as_str())
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await;
        match inserted {
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                return Err(ServiceError::Conflict);
            }
            other => {
                other?;
            }
        }
        audit(&mut tx, Some(actor_id), "account.created", id, now).await?;
        // The marker every view reads as "no password its owner knows": the
        // owner is offered no unlink by password, and an administrator's
        // unlink warns that the account may be left with no way in.
        audit(&mut tx, Some(actor_id), "oidc.account_created", id, now).await?;
        if let Some(subject) = subject {
            insert_link(&mut tx, actor_id, id, &issuer, subject).await?;
        }
        tx.commit().await?;
        drop(writer);
        self.users(actor_id)
            .await?
            .into_iter()
            .find(|user| user.id == id)
            .ok_or(ServiceError::NotFound)
    }

    /// An administrator removes `username`'s link. No password is asked, so
    /// this can leave the account with no way in; the administration page
    /// says so first.
    pub async fn unlink_oidc(&self, actor_id: Uuid, username: &str) -> Result<(), ServiceError> {
        self.require_admin(actor_id).await?;
        let issuer = self.link_issuer()?.to_owned();
        let account = self
            .db
            .account_by_username(username)
            .await?
            .ok_or(ServiceError::NotFound)?;
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        Self::require_admin_in(&mut tx, actor_id).await?;
        remove_link(&mut tx, actor_id, account.id, &issuer).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The owner removes their own link. The caller has checked their
    /// password and that they signed in themselves.
    pub async fn unlink_own_oidc(&self, user_id: Uuid) -> Result<(), ServiceError> {
        let issuer = self.link_issuer()?.to_owned();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        remove_link(&mut tx, user_id, user_id, &issuer).await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn insert_link(
    tx: &mut sqlx::SqliteConnection,
    actor_id: Uuid,
    user_id: Uuid,
    issuer: &str,
    subject: &str,
) -> Result<(), ServiceError> {
    let now = now_ms();
    let inserted = sqlx::query(
        "INSERT INTO account_oidc_identity (issuer, subject, user_id, created_at) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(issuer)
    .bind(subject)
    .bind(user_id.to_string())
    .bind(now)
    .execute(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        // The identity is another account's, or this account already has a
        // link to the issuer: the two unique keys of the table.
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            tracing::warn!(
                reason = "the identity or the account is already linked",
                "an OIDC link was refused"
            );
            return Err(ServiceError::Conflict);
        }
        Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
            return Err(ServiceError::NotFound);
        }
        Err(error) => return Err(error.into()),
    }
    audit(tx, Some(actor_id), "oidc.linked", user_id, now).await
}

async fn remove_link(
    tx: &mut sqlx::SqliteConnection,
    actor_id: Uuid,
    user_id: Uuid,
    issuer: &str,
) -> Result<(), ServiceError> {
    let removed = sqlx::query("DELETE FROM account_oidc_identity WHERE user_id = ? AND issuer = ?")
        .bind(user_id.to_string())
        .bind(issuer)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ServiceError::NotFound);
    }
    audit(tx, Some(actor_id), "oidc.unlinked", user_id, now_ms()).await
}

async fn audit(
    tx: &mut sqlx::SqliteConnection,
    actor_id: Option<Uuid>,
    kind: &str,
    subject: Uuid,
    now: i64,
) -> Result<(), ServiceError> {
    sqlx::query(
        "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at) VALUES (?, ?, ?, ?)",
    )
    .bind(actor_id.map(|id| id.to_string()))
    .bind(kind)
    .bind(subject.to_string())
    .bind(now)
    .execute(tx)
    .await?;
    Ok(())
}
