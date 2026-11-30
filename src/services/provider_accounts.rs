//! Which account an OpenID Connect identity is (RFC-031 decisions 4 and 6).
//!
//! An identity is the pair (issuer, `sub`) and nothing else. It is never
//! matched to an account by its name or its email, and a username already
//! taken refuses the sign-in rather than handing that account over.

use super::*;
use crate::auth::oidc::Identity;

/// The account an identity is linked to, with whether it is disabled.
const LINKED_ACCOUNT: &str = "SELECT a.id, a.disabled FROM account_oidc_identity i \
     JOIN account a ON a.id = i.user_id \
     WHERE i.issuer = ? AND i.subject = ?";

/// What the operator decided about accounts the provider vouches for.
#[derive(Debug, Clone, Copy)]
pub struct ProviderAccountPolicy<'a> {
    /// `WAVEFLOW_OIDC_AUTO_CREATE`.
    pub auto_create: bool,
    /// `WAVEFLOW_OIDC_ADMIN_GROUP`.
    pub admin_group: Option<&'a str>,
}

/// The rule that makes the provider the source of a linked account's role,
/// when `WAVEFLOW_OIDC_ADMIN_GROUP` is set: kept here so the administration
/// path can refuse a change the next sign-in would undo.
#[derive(Debug, Clone)]
pub struct ProviderRoles {
    pub issuer: String,
}

impl DomainServices {
    /// The account `identity` signs in as: the one linked to it, or one
    /// created for it. `Forbidden` covers every refusal that would name an
    /// account — none linked and none creatable, a username taken, a linked
    /// account disabled — so the answer never confirms that a given account
    /// exists. The reason is logged, without a name.
    pub async fn account_for_identity(
        &self,
        identity: &Identity,
        policy: ProviderAccountPolicy<'_>,
    ) -> Result<Uuid, ServiceError> {
        let now = now_ms();
        let linked = sqlx::query(LINKED_ACCOUNT)
            .bind(&identity.issuer)
            .bind(&identity.subject)
            .fetch_optional(self.db.pool())
            .await?;
        if let Some(row) = linked {
            return self.sign_in_linked(row, identity, policy, now).await;
        }

        if !policy.auto_create {
            tracing::warn!(
                reason = "no account is linked, and WAVEFLOW_OIDC_AUTO_CREATE is off",
                "an OIDC sign-in was refused"
            );
            return Err(ServiceError::Forbidden);
        }
        let Some(username) = identity
            .username
            .as_deref()
            .map(str::trim)
            .filter(|username| validate_username(username).is_ok())
        else {
            tracing::warn!(
                reason = "the username claim is missing or is not a valid username",
                "an OIDC sign-in was refused"
            );
            return Err(ServiceError::Forbidden);
        };
        let admin = policy
            .admin_group
            .is_some_and(|group| identity.groups.iter().any(|held| held == group));
        // A password nobody knows, as Subsonic's `createUser` gives an account
        // that must not sign in on the web: until an administrator sets one,
        // the provider is this account's only way in.
        let placeholder = security::random_token();
        let password_hash =
            tokio::task::spawn_blocking(move || security::hash_password(&placeholder))
                .await
                .map_err(|_| ServiceError::Unavailable)??;

        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        // Asked again under the writer gate: two first sign-ins of one
        // identity, in two tabs, both find no link above, and the second must
        // sign in to the account the first made rather than fail on it.
        let linked = sqlx::query(LINKED_ACCOUNT)
            .bind(&identity.issuer)
            .bind(&identity.subject)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some(row) = linked {
            drop(tx);
            drop(writer);
            return self.sign_in_linked(row, identity, policy, now).await;
        }
        let id = Uuid::new_v4();
        // `WHERE EXISTS`: while no account exists, the first one is the
        // setup's, made with the setup token (RFC-019). Checked in the insert
        // itself, so a setup running at the same moment cannot slip between a
        // check and this row.
        let inserted = sqlx::query(
            "INSERT INTO account (id, username, password_hash, role, created_at, updated_at) \
             SELECT ?, ?, ?, ?, ?, ? WHERE EXISTS (SELECT 1 FROM account)",
        )
        .bind(id.to_string())
        .bind(username)
        .bind(password_hash)
        .bind(if admin { "admin" } else { "user" })
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await;
        match inserted {
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                tracing::warn!(
                    reason =
                        "the username claim names an existing account, which is never taken over",
                    "an OIDC sign-in was refused"
                );
                return Err(ServiceError::Forbidden);
            }
            Err(error) => return Err(error.into()),
            Ok(result) if result.rows_affected() == 0 => {
                tracing::warn!(
                    reason = "no account exists yet, and the first one is made by setup",
                    "an OIDC sign-in was refused"
                );
                return Err(ServiceError::Forbidden);
            }
            Ok(_) => {}
        }
        sqlx::query(
            "INSERT INTO account_oidc_identity (issuer, subject, user_id, created_at, last_sign_in_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&identity.issuer)
        .bind(&identity.subject)
        .bind(id.to_string())
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at) \
             VALUES (?, 'oidc.account_created', ?, ?)",
        )
        .bind(id.to_string())
        .bind(id.to_string())
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Makes the first administrator of `identity`, linked to it, the setup
    /// through the provider (RFC-031 decision 7). One transaction under the
    /// writer gate: the account by the statement the password setup uses, an
    /// insert while no account exists, then the link, then the audit events.
    /// An insert that adds no row means another setup won: nothing is written
    /// and the answer is `Conflict`. A username claim missing or invalid is
    /// `Forbidden`, and leaves setup open.
    pub async fn bootstrap_admin_from_identity(
        &self,
        identity: &Identity,
    ) -> Result<Uuid, ServiceError> {
        let Some(username) = identity
            .username
            .as_deref()
            .map(str::trim)
            .filter(|username| validate_username(username).is_ok())
        else {
            tracing::warn!(
                reason = "the username claim is missing or is not a valid username",
                "a setup through the identity provider was refused"
            );
            return Err(ServiceError::Forbidden);
        };
        // A password nobody knows: the provider is this account's way in.
        let placeholder = security::random_token();
        let password_hash =
            tokio::task::spawn_blocking(move || security::hash_password(&placeholder))
                .await
                .map_err(|_| ServiceError::Unavailable)??;
        let now = now_ms();
        let id = Uuid::new_v4();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        let inserted = sqlx::query(
            "INSERT INTO account (id, username, password_hash, role, created_at, updated_at) \
             SELECT ?, ?, ?, 'admin', ?, ? WHERE NOT EXISTS (SELECT 1 FROM account)",
        )
        .bind(id.to_string())
        .bind(username)
        .bind(password_hash)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            // Dropped, not committed: no account, no link, no event.
            return Err(ServiceError::Conflict);
        }
        sqlx::query(
            "INSERT INTO account_oidc_identity (issuer, subject, user_id, created_at, last_sign_in_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&identity.issuer)
        .bind(&identity.subject)
        .bind(id.to_string())
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        // Both: the instance was set up, and by the provider, which is what
        // says this account has no password its owner knows.
        for kind in ["instance.bootstrapped", "oidc.account_created"] {
            sqlx::query(
                "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at) \
                 VALUES (?, ?, ?, ?)",
            )
            .bind(id.to_string())
            .bind(kind)
            .bind(id.to_string())
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    /// A linked account: refused when disabled, otherwise signed in to.
    async fn sign_in_linked(
        &self,
        row: sqlx::sqlite::SqliteRow,
        identity: &Identity,
        policy: ProviderAccountPolicy<'_>,
        now: i64,
    ) -> Result<Uuid, ServiceError> {
        if row.try_get::<i64, _>("disabled")? != 0 {
            tracing::warn!(
                reason = "the linked account is disabled",
                "an OIDC sign-in was refused"
            );
            return Err(ServiceError::Forbidden);
        }
        let id = parse_uuid(row.try_get("id")?)?;
        self.after_provider_sign_in(id, identity, policy, now)
            .await?;
        Ok(id)
    }

    /// Records the sign-in, and makes the role follow the admin group when one
    /// is set (RFC-031 decision 6), never demoting the last enabled
    /// administrator.
    async fn after_provider_sign_in(
        &self,
        id: Uuid,
        identity: &Identity,
        policy: ProviderAccountPolicy<'_>,
        now: i64,
    ) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        sqlx::query(
            "UPDATE account_oidc_identity SET last_sign_in_at = ? WHERE issuer = ? AND subject = ?",
        )
        .bind(now)
        .bind(&identity.issuer)
        .bind(&identity.subject)
        .execute(&mut *tx)
        .await?;
        if let Some(group) = policy.admin_group {
            let wanted = if identity.groups.iter().any(|held| held == group) {
                "admin"
            } else {
                "user"
            };
            let current: String = sqlx::query_scalar("SELECT role FROM account WHERE id = ?")
                .bind(id.to_string())
                .fetch_one(&mut *tx)
                .await?;
            if current != wanted {
                let admins: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM account WHERE role = 'admin' AND disabled = 0",
                )
                .fetch_one(&mut *tx)
                .await?;
                if wanted == "user" && admins <= 1 {
                    tracing::warn!(
                        "the OIDC admin group no longer lists the instance's only administrator; the role is kept"
                    );
                } else {
                    sqlx::query("UPDATE account SET role = ?, updated_at = ? WHERE id = ?")
                        .bind(wanted)
                        .bind(now)
                        .bind(id.to_string())
                        .execute(&mut *tx)
                        .await?;
                    sqlx::query(
                        "INSERT INTO audit_event (actor_user_id, kind, subject_id, occurred_at) \
                         VALUES (?, 'oidc.role_changed', ?, ?)",
                    )
                    .bind(id.to_string())
                    .bind(id.to_string())
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// Whether `account`'s role is the provider's to set: an admin group is
    /// configured and the account is linked to this issuer. Asked on the
    /// caller's connection, so a write transaction reads it under the gate.
    pub(super) async fn role_is_providers(
        &self,
        connection: &mut sqlx::SqliteConnection,
        account: Uuid,
    ) -> Result<bool, ServiceError> {
        let Some(roles) = &self.provider_roles else {
            return Ok(false);
        };
        let linked: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM account_oidc_identity WHERE user_id = ? AND issuer = ?",
        )
        .bind(account.to_string())
        .bind(&roles.issuer)
        .fetch_optional(connection)
        .await?;
        Ok(linked.is_some())
    }
}
