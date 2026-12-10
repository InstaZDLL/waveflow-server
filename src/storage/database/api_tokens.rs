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
    /// The API token the request minting this one descends from, if any. See
    /// [`AccessRecord::authorizing_token_id`]: revoking that token revokes
    /// this one.
    pub authorizing_token_id: Option<Uuid>,
}

impl Database {
    pub async fn account_by_api_token_hash(
        &self,
        token_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<AccessRecord>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT a.id, a.username, a.role, t.id AS token_id, t.scopes_json, \
                    t.last_used_at, t.expires_at FROM api_token t \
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
            // The token itself: whatever this request authorizes descends
            // from it.
            authorizing_token_id: Some(parse_uuid(row.try_get("token_id")?)?),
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

    /// Issues a token and returns its record, or `None` when the token it
    /// descends from was revoked in the meantime, or when its deadline had
    /// passed by the time the writer gate was taken.
    ///
    /// `RETURNING` rather than an insert followed by a read: the caller wants
    /// the row it just wrote, and looking it up afterwards meant listing every
    /// token the account holds to find one whose id was already known.
    pub async fn create_api_token(
        &self,
        token: NewApiToken<'_>,
        now_ms: i64,
    ) -> Result<Option<ApiTokenRecord>, sqlx::Error> {
        let NewApiToken {
            actor_id,
            user_id,
            name,
            token_hash,
            scopes,
            expires_at,
            authorizing_token_id,
        } = token;
        let _writer = self.writer_guard().await;
        let id = Uuid::new_v4();
        // `expires_at` has been a column, and honoured by the lookup, since
        // the table existed — and never written. Nothing minted a bounded
        // token, so every one of them outlived whatever asked for it.
        let mut tx = self.begin_write(&_writer).await?;
        // The lineage is checked by the insert itself, under the writer gate
        // the revocation takes too: the request minting this one was
        // authenticated before the gate, and its token may have been revoked
        // since. Checked beforehand, that window would hand out a token the
        // revocation had already swept past.
        //
        // The deadline likewise, against a clock read once the gate is held:
        // one inherited from the caller can pass during the wait, and a token
        // dead on arrival would be answered as created and refused at its
        // first use.
        let authorizing = authorizing_token_id.map(|id| id.to_string());
        let gate_taken_at = crate::auth::authentication::now_ms();
        let Some(row) = sqlx::query(
            "INSERT INTO api_token \
               (id, user_id, name, token_hash, scopes_json, expires_at, created_at, \
                authorizing_token_id) \
             SELECT ?, ?, ?, ?, ?, ?, ?, ? \
             WHERE (? IS NULL OR ? > ?) \
               AND (? IS NULL OR EXISTS \
                 (SELECT 1 FROM api_token WHERE id = ? AND revoked_at IS NULL)) \
             RETURNING id, name, scopes_json, expires_at, created_at, last_used_at, revoked_at",
        )
        .bind(id.to_string())
        .bind(user_id.to_string())
        .bind(name.trim())
        .bind(token_hash)
        .bind(encode_scopes(scopes)?)
        .bind(expires_at)
        .bind(now_ms)
        .bind(&authorizing)
        .bind(expires_at)
        .bind(expires_at)
        .bind(gate_taken_at)
        .bind(&authorizing)
        .bind(&authorizing)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(None);
        };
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
        api_token_from_row(row).map(Some)
    }

    pub async fn revoke_api_token_by_hash(
        &self,
        token_hash: &[u8],
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        let revoked: Option<String> = sqlx::query_scalar(
            "UPDATE api_token SET revoked_at = ? \
             WHERE token_hash = ? AND revoked_at IS NULL RETURNING id",
        )
        .bind(now_ms)
        .bind(token_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = &revoked {
            revoke_descendants(&mut tx, id, now_ms).await?;
        }
        tx.commit().await?;
        Ok(revoked.is_some())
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
    ///
    /// What the token authorized goes with it, in the same transaction: see
    /// `revoke_descendants`.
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
            revoke_descendants(&mut tx, &token_id.to_string(), now_ms).await?;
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

/// Ends what a revoked token authorized: the tokens minted from it, in turn,
/// and every session and unspent authorization code descending from any of
/// them.
///
/// A token hands on its scopes and its deadline to what it authorizes, and
/// this is the third thing: a credential cannot outlive the revocation of the
/// one it came from. Without it, revoking a token that had paired a phone or
/// minted another left both working, and the revocation an account made to
/// stop a leaked token stopped only that token.
///
/// A code is marked spent rather than deleted, as the provider-only mode does,
/// so its presentation answers the way any spent code does. Rows written
/// before the lineage was recorded name no token and are not reached.
pub(crate) async fn revoke_descendants(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    token_id: &str,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    revoke_lineage(tx, &[token_id.to_owned()], now_ms).await
}

/// [`revoke_descendants`] for several tokens at once, in one walk: the
/// lineages of two roots can share descendants, and a walk per root visited
/// those again for every root above them.
async fn revoke_lineage(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    roots: &[String],
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    if roots.is_empty() {
        return Ok(());
    }
    let roots = serde_json::to_string(roots).map_err(|error| sqlx::Error::Encode(error.into()))?;
    // `UNION`, not `UNION ALL`: it drops an id already reached, whether from
    // another root or, were the lineage ever to loop, from the token itself.
    // A token cannot be its own ancestor, since it names one that existed
    // before it, but the walk must not depend on that.
    let lineage: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE lineage(id) AS ( \
           SELECT value FROM json_each(?) UNION \
           SELECT t.id FROM api_token t JOIN lineage l ON t.authorizing_token_id = l.id) \
         SELECT id FROM lineage",
    )
    .bind(&roots)
    .fetch_all(&mut **tx)
    .await?;
    let lineage =
        serde_json::to_string(&lineage).map_err(|error| sqlx::Error::Encode(error.into()))?;
    sqlx::query(
        "UPDATE api_token SET revoked_at = ? \
         WHERE revoked_at IS NULL AND id IN (SELECT value FROM json_each(?))",
    )
    .bind(now_ms)
    .bind(&lineage)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE session SET revoked_at = ? \
         WHERE revoked_at IS NULL AND authorizing_token_id IN (SELECT value FROM json_each(?))",
    )
    .bind(now_ms)
    .bind(&lineage)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE oauth_authorization SET redeemed_at = ? \
         WHERE redeemed_at IS NULL AND authorizing_token_id IN (SELECT value FROM json_each(?))",
    )
    .bind(now_ms)
    .bind(&lineage)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Ends what an account's tokens authorized beyond the account itself, before
/// it is deleted.
///
/// Its own tokens and sessions go with it by cascade, but a token its
/// administrator minted for another account, and what that one paired, belong
/// to that account and would outlive the credential that authorized them;
/// the lineage's foreign keys only clear the link. Deleting the account is the
/// end of every credential it held, so it ends theirs too.
pub(crate) async fn revoke_lineage_of_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    account_id: &str,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    let tokens: Vec<String> = sqlx::query_scalar("SELECT id FROM api_token WHERE user_id = ?")
        .bind(account_id)
        .fetch_all(&mut **tx)
        .await?;
    revoke_lineage(tx, &tokens, now_ms).await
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
