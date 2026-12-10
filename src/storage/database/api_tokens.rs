//! API tokens: the long-lived credentials an account hands to a script or a
//! client, and the lineage that lets revoking one end what it authorized.

use sqlx::Row;
use uuid::Uuid;

use super::sessions::{decode_scopes, encode_scopes};
use super::{insert_audit, parse_role, parse_uuid, AccessRecord, CredentialKind, Database};

/// One issued API token, without its secret.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ApiTokenRecord {
    pub id: Uuid,
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone)]
/// One API token to write, gathered rather than passed as seven arguments.
///
/// `actor_id` is who registered it, which the audit entry records and which
/// is not always the owner: an administrator provisioning a service account is
/// the actor, and the account is the subject.
pub struct NewApiToken<'a> {
    pub actor_id: Uuid,
    pub user_id: Uuid,
    pub name: &'a str,
    pub token_hash: &'a [u8],
    pub scopes: &'a [String],
    pub expires_at: Option<i64>,
}

impl Database {
    pub async fn account_by_api_token_hash(
        &self,
        token_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<AccessRecord>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT a.id, a.username, a.role, t.scopes_json, t.last_used_at, \
                    t.expires_at FROM api_token t \
             JOIN account a ON a.id = t.user_id \
             WHERE t.token_hash = ? AND t.revoked_at IS NULL \
               AND (t.expires_at IS NULL OR t.expires_at > ?) AND a.disabled = 0",
        )
        .bind(token_hash)
        .bind(now_ms)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let last_used_at: Option<i64> = row.try_get("last_used_at")?;
        let account = AccessRecord {
            user_id: parse_uuid(row.try_get("id")?)?,
            username: row.try_get("username")?,
            role: parse_role(row.try_get("role")?)?,
            scopes: decode_scopes(row.try_get("scopes_json")?)?,
            credential_expires_at: row.try_get("expires_at")?,
            credential: CredentialKind::ApiToken,
            session_id: None,
        };
        if last_used_at.is_none_or(|last_used| last_used <= now_ms.saturating_sub(60_000)) {
            let _writer = self.writer_guard().await;
            sqlx::query(
                "UPDATE api_token SET last_used_at = ? WHERE token_hash = ? \
                 AND revoked_at IS NULL AND (last_used_at IS NULL OR last_used_at <= ?)",
            )
            .bind(now_ms)
            .bind(token_hash)
            .bind(now_ms.saturating_sub(60_000))
            .execute(&self.pool)
            .await?;
        }
        Ok(Some(account))
    }

    /// Issues a token and returns its record.
    ///
    /// `RETURNING` rather than an insert followed by a read: the caller wants
    /// the row it just wrote, and looking it up afterwards meant listing every
    /// token the account holds to find one whose id was already known.
    pub async fn create_api_token(
        &self,
        token: NewApiToken<'_>,
        now_ms: i64,
    ) -> Result<ApiTokenRecord, sqlx::Error> {
        let NewApiToken {
            actor_id,
            user_id,
            name,
            token_hash,
            scopes,
            expires_at,
        } = token;
        let _writer = self.writer_guard().await;
        let id = Uuid::new_v4();
        // `expires_at` has been a column, and honoured by the lookup, since
        // the table existed — and never written. Nothing minted a bounded
        // token, so every one of them outlived whatever asked for it.
        let mut tx = self.begin_write(&_writer).await?;
        let row = sqlx::query(
            "INSERT INTO api_token \
               (id, user_id, name, token_hash, scopes_json, expires_at, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?) \
             RETURNING id, name, scopes_json, expires_at, created_at, last_used_at, revoked_at",
        )
        .bind(id.to_string())
        .bind(user_id.to_string())
        .bind(name.trim())
        .bind(token_hash)
        .bind(encode_scopes(scopes)?)
        .bind(expires_at)
        .bind(now_ms)
        .fetch_one(&mut *tx)
        .await?;
        // In the same transaction as the row it describes, the way the
        // revocation beside it already is. Revoking a credential left an audit
        // entry and registering one left none, which is the wrong half to
        // record: it became an act an account can perform for itself without
        // an administrator anywhere, so it is exactly the event an operator
        // would want to find afterwards.
        insert_audit(
            &mut tx,
            Some(actor_id),
            "api_token.created",
            Some(id),
            now_ms,
        )
        .await?;
        tx.commit().await?;
        api_token_from_row(row)
    }

    pub async fn revoke_api_token_by_hash(
        &self,
        token_hash: &[u8],
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query(
            "UPDATE api_token SET revoked_at = ? \
             WHERE token_hash = ? AND revoked_at IS NULL",
        )
        .bind(now_ms)
        .bind(token_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    /// The tokens issued to one account, newest first, secrets excluded.
    ///
    /// `token_hash` is never projected. The secret exists once, in the creation
    /// response; a listing that could return it would make every read of this
    /// route as sensitive as issuing a new one.
    pub async fn api_tokens_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<ApiTokenRecord>, sqlx::Error> {
        sqlx::query(
            "SELECT id, name, scopes_json, expires_at, created_at, last_used_at, revoked_at \
             FROM api_token WHERE user_id = ? ORDER BY created_at DESC, id",
        )
        .bind(user_id.to_string())
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(api_token_from_row)
        .collect()
    }

    /// Revokes one token of one account.
    ///
    /// The account is part of the condition rather than checked beforehand, so
    /// an administrator cannot revoke a token by naming the wrong owner, and a
    /// token already revoked answers the same as one that never existed: the
    /// caller asked for it to stop working, and it does not.
    pub async fn revoke_api_token(
        &self,
        actor_id: Uuid,
        user_id: Uuid,
        token_id: Uuid,
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        let result = sqlx::query(
            "UPDATE api_token SET revoked_at = ? \
             WHERE id = ? AND user_id = ? AND revoked_at IS NULL",
        )
        .bind(now_ms)
        .bind(token_id.to_string())
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;
        let revoked = result.rows_affected() == 1;
        if revoked {
            insert_audit(
                &mut tx,
                Some(actor_id),
                "api_token.revoked",
                Some(token_id),
                now_ms,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(revoked)
    }
}

fn api_token_from_row(row: sqlx::sqlite::SqliteRow) -> Result<ApiTokenRecord, sqlx::Error> {
    Ok(ApiTokenRecord {
        id: parse_uuid(row.try_get("id")?)?,
        name: row.try_get("name")?,
        scopes: decode_scopes(row.try_get("scopes_json")?)?,
        expires_at: row.try_get("expires_at")?,
        created_at: row.try_get("created_at")?,
        last_used_at: row.try_get("last_used_at")?,
        revoked_at: row.try_get("revoked_at")?,
    })
}
