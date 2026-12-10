//! The credentials an account signs in with: OAuth authorizations, devices,
//! sessions and API tokens.

use sqlx::Row;
use uuid::Uuid;

use super::{
    insert_audit, parse_role, parse_uuid, AccountRole, CredentialKind, Database, SessionOrigin,
};

/// What a long-lived connection keeps of the credential that opened it, so it
/// can ask later whether that credential still authenticates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveCredential {
    /// A session, by its id: the access token it presented rotates.
    Session(Uuid),
    /// An API token, by its hash: it never rotates.
    ApiToken([u8; 32]),
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub device_id: Uuid,
    pub username: String,
    pub role: AccountRole,
    pub refresh_expires_at: i64,
    pub credential_expires_at: Option<i64>,
    /// The scopes this session was issued under. Empty for a password login
    /// and for a grant made by an unscoped credential; a narrowed token that
    /// authorized a device leaves its narrowing here.
    pub scopes: Vec<String>,
    /// How the session began; a refresh keeps it, since it rotates this row.
    pub origin: SessionOrigin,
    /// The API token this credential descends from, if any; see
    /// [`AccessRecord::authorizing_token_id`].
    pub authorizing_token_id: Option<Uuid>,
}

pub struct AccessRecord {
    pub user_id: Uuid,
    pub username: String,
    pub role: AccountRole,
    /// The scopes of the credential this request arrived on: an API token's,
    /// or those a session was issued under. Empty for a password login, and
    /// for a credential issued without any.
    pub scopes: Vec<String>,
    /// When the credential this request arrived on stops working for good: an
    /// API token's deadline, or the one a session inherited from the token
    /// that authorized it. `None` for a session a person opened, which is
    /// short-lived and refreshes, and for a token issued without an expiry.
    pub credential_expires_at: Option<i64>,
    /// What the request arrived on: a session and how it began, or an API
    /// token.
    pub credential: CredentialKind,
    /// The session's id, when the request arrived on one.
    pub session_id: Option<Uuid>,
    /// The API token this request's authority descends from: the token
    /// itself, when the request arrived on one, or the token that authorized
    /// the session it arrived on. `None` for a session a person opened, and
    /// for one made before the lineage was recorded.
    ///
    /// Whatever this request authorizes or mints is recorded under it, so that
    /// revoking the token revokes that too.
    pub authorizing_token_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct NewSession<'a> {
    pub id: Uuid,
    pub user_id: Uuid,
    /// The device the session is opened for, recorded with it under this id
    /// and this name.
    pub device_id: Uuid,
    pub device_name: &'a str,
    pub access_token_hash: &'a [u8],
    pub refresh_token_hash: &'a [u8],
    pub credential_expires_at: Option<i64>,
    /// Carried from the credential that issued this session, so it can never
    /// be broader than what asked for it.
    pub scopes: &'a [String],
    /// How it began. Always named: the column's default, `legacy`, is for the
    /// rows that predate it.
    pub origin: SessionOrigin,
    /// The API token this credential descends from, if any; see
    /// [`AccessRecord::authorizing_token_id`].
    pub authorizing_token_id: Option<Uuid>,
}

/// When a session is written and the two deadlines it is written with.
///
/// Computed under the writer gate, by the closure the issuer hands to
/// [`Database::create_device_session`] and [`Database::rotate_session`]:
/// computed before it, the wait for the gate came out of the access token's
/// lifetime, and near an inherited deadline could leave it none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionTimes {
    pub now_ms: i64,
    pub access_expires_at: i64,
    pub refresh_expires_at: i64,
}

#[derive(Debug, Clone)]
pub struct NewAuthorization<'a> {
    pub code_hash: [u8; 32],
    pub user_id: Uuid,
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub code_challenge: &'a str,
    pub device_name: &'a str,
    pub now_ms: i64,
    pub expires_at: i64,
    pub credential_expires_at: Option<i64>,
    /// The scopes of the credential that authorized this grant.
    pub scopes: &'a [String],
    /// The origin of the credential that consented, handed to the session
    /// this grant is redeemed for.
    pub origin: SessionOrigin,
    /// The API token this credential descends from, if any; see
    /// [`AccessRecord::authorizing_token_id`].
    pub authorizing_token_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct AuthorizationRecord {
    pub user_id: Uuid,
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: String,
    pub device_name: String,
    pub credential_expires_at: Option<i64>,
    /// Handed to the session this grant is redeemed for.
    pub scopes: Vec<String>,
    /// Handed on likewise, so a session is never more interactive than the
    /// consent that made it.
    pub origin: SessionOrigin,
    /// The API token this credential descends from, if any; see
    /// [`AccessRecord::authorizing_token_id`].
    pub authorizing_token_id: Option<Uuid>,
}

/// What switching the provider-only mode on ended, at one boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderOnlyEnforced {
    pub sessions_revoked: u64,
    pub codes_spent: u64,
}

impl Database {
    /// Ends what the provider did not open (RFC-031 decision 7), at each boot
    /// in the provider-only mode and before the listener opens, in one
    /// transaction: every live session whose origin is not `oidc` is revoked,
    /// delegated and `legacy` ones included, and every authorization code not
    /// yet redeemed whose origin is not `oidc` is marked spent, so a consent
    /// given a minute before the switch cannot be cashed in after it. One
    /// `oidc.only_enforced` event records how many of each. API tokens are
    /// left as they are.
    pub async fn enforce_provider_only(
        &self,
        now_ms: i64,
    ) -> Result<ProviderOnlyEnforced, sqlx::Error> {
        let writer = self.writer_guard().await;
        let mut tx = self.begin_write(&writer).await?;
        let sessions_revoked = sqlx::query(
            "UPDATE session SET revoked_at = ? WHERE revoked_at IS NULL AND origin <> 'oidc'",
        )
        .bind(now_ms)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        let codes_spent = sqlx::query(
            "UPDATE oauth_authorization SET redeemed_at = ? \
             WHERE redeemed_at IS NULL AND origin <> 'oidc'",
        )
        .bind(now_ms)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        sqlx::query(
            "INSERT INTO audit_event (kind, occurred_at, details_json) \
             VALUES ('oidc.only_enforced', ?, json_object('sessions_revoked', ?, 'codes_spent', ?))",
        )
        .bind(now_ms)
        .bind(i64::try_from(sessions_revoked).unwrap_or(i64::MAX))
        .bind(i64::try_from(codes_spent).unwrap_or(i64::MAX))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(ProviderOnlyEnforced {
            sessions_revoked,
            codes_spent,
        })
    }

    /// Records a consent, or answers `false` without writing when the API
    /// token it descends from has been revoked: the revocation spent the
    /// codes it found, and one written after it would be handed to a client
    /// that could never redeem it. Checked by the insert, as in
    /// `create_session`.
    pub async fn create_authorization(
        &self,
        grant: NewAuthorization<'_>,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        let authorizing = grant.authorizing_token_id.map(|id| id.to_string());
        let inserted = sqlx::query(
            "INSERT INTO oauth_authorization \
               (code_hash, user_id, client_id, redirect_uri, code_challenge, device_name, \
                created_at, expires_at, scopes_json, origin, credential_expires_at, \
                authorizing_token_id) \
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE ? IS NULL OR EXISTS \
               (SELECT 1 FROM api_token WHERE id = ? AND revoked_at IS NULL)",
        )
        .bind(grant.code_hash.as_slice())
        .bind(grant.user_id.to_string())
        .bind(grant.client_id)
        .bind(grant.redirect_uri)
        .bind(grant.code_challenge)
        .bind(grant.device_name)
        .bind(grant.now_ms)
        .bind(grant.expires_at)
        .bind(encode_scopes(grant.scopes)?)
        .bind(grant.origin.as_str())
        .bind(grant.credential_expires_at)
        .bind(&authorizing)
        .bind(&authorizing)
        .bind(&authorizing)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;
        if !inserted {
            return Ok(false);
        }
        // Delegating access to another application is exactly the kind of event
        // the audit trail exists for, alongside account and credential changes.
        insert_audit(
            &mut tx,
            Some(grant.user_id),
            "oauth.authorization.granted",
            Some(grant.user_id),
            grant.now_ms,
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Claims a grant for redemption, atomically marking it used.
    ///
    /// The `redeemed_at IS NULL` predicate inside the UPDATE is what makes a
    /// code single-use: two concurrent redemptions cannot both match, so a
    /// stolen code cannot be replayed alongside the legitimate exchange.
    ///
    /// A code is spent by the first presentation whatever its outcome, so a
    /// failed PKCE check burns it rather than leaving it open to further
    /// attempts. That forecloses guessing a verifier, and matches OAuth 2.1's
    /// rule that a code presented more than once must be revoked. The cost is
    /// that a client which botches its own exchange must restart the flow.
    pub async fn redeem_authorization(
        &self,
        code_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<AuthorizationRecord>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let row = sqlx::query(
            "UPDATE oauth_authorization SET redeemed_at = ? \
             WHERE code_hash = ? AND redeemed_at IS NULL AND expires_at > ? \
             RETURNING user_id, client_id, redirect_uri, code_challenge, device_name, \
                       scopes_json, origin, credential_expires_at, authorizing_token_id",
        )
        .bind(now_ms)
        .bind(code_hash)
        .bind(now_ms)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(AuthorizationRecord {
                user_id: parse_uuid(row.try_get("user_id")?)?,
                client_id: row.try_get("client_id")?,
                redirect_uri: row.try_get("redirect_uri")?,
                code_challenge: row.try_get("code_challenge")?,
                device_name: row.try_get("device_name")?,
                credential_expires_at: row.try_get("credential_expires_at")?,
                scopes: decode_scopes(row.try_get("scopes_json")?)?,
                origin: SessionOrigin::parse(row.try_get("origin")?)?,
                authorizing_token_id: parse_optional_uuid(row.try_get("authorizing_token_id")?)?,
            })
        })
        .transpose()
    }

    /// Sweeps expired grants hourly for the life of the process.
    ///
    /// Rows are kept after redemption so a replay is recognised rather than
    /// looking unknown, so nothing else ever deletes them; without this the
    /// table only grows.
    pub fn spawn_authorization_pruning(&self) {
        let db = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60 * 60));
            loop {
                ticker.tick().await;
                match db
                    .prune_authorizations(crate::auth::authentication::now_ms())
                    .await
                {
                    Ok(0) => {}
                    Ok(removed) => tracing::debug!(removed, "pruned expired authorization codes"),
                    Err(error) => {
                        tracing::warn!(error = %error, "could not prune authorization codes")
                    }
                }
            }
        });
    }

    /// Drops grants that can no longer be redeemed.
    pub async fn prune_authorizations(&self, now_ms: i64) -> Result<u64, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query("DELETE FROM oauth_authorization WHERE expires_at <= ?")
            .bind(now_ms)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    pub async fn create_device(
        &self,
        user_id: Uuid,
        name: &str,
        now_ms: i64,
    ) -> Result<Uuid, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO device (id, user_id, name, created_at, last_seen_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(user_id.to_string())
        .bind(name.trim())
        .bind(now_ms)
        .bind(now_ms)
        .execute(&self.pool)
        .await?;
        Ok(id)
    }

    /// Records a device and the session opened for it, together or not at
    /// all, and answers the times they were written with; `None`, having
    /// written nothing, when `times` finds no time left or the API token the
    /// session descends from has been revoked.
    ///
    /// Both are asked under the writer gate the revocation takes too. A code
    /// redeemed before the revocation, or a request authenticated before it,
    /// reaches here afterwards, and a check made before the gate would let it
    /// open a session the revocation had already swept past; the deadlines,
    /// computed before it, would have lost the wait. One transaction, so a
    /// refused session leaves no device behind it.
    pub async fn create_device_session(
        &self,
        session: NewSession<'_>,
        times: impl FnOnce() -> Option<SessionTimes>,
    ) -> Result<Option<SessionTimes>, sqlx::Error> {
        let writer = self.writer_guard().await;
        let Some(times) = times() else {
            return Ok(None);
        };
        let mut tx = self.begin_write(&writer).await?;
        sqlx::query(
            "INSERT INTO device (id, user_id, name, created_at, last_seen_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(session.device_id.to_string())
        .bind(session.user_id.to_string())
        .bind(session.device_name.trim())
        .bind(times.now_ms)
        .bind(times.now_ms)
        .execute(&mut *tx)
        .await?;
        let authorizing = session.authorizing_token_id.map(|id| id.to_string());
        let result = sqlx::query(
            "INSERT INTO session \
             (id, user_id, device_id, access_token_hash, refresh_token_hash, access_expires_at, \
              refresh_expires_at, created_at, last_used_at, scopes_json, origin, \
              credential_expires_at, authorizing_token_id) \
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ? WHERE ? IS NULL OR EXISTS \
               (SELECT 1 FROM api_token WHERE id = ? AND revoked_at IS NULL)",
        )
        .bind(session.id.to_string())
        .bind(session.user_id.to_string())
        .bind(session.device_id.to_string())
        .bind(session.access_token_hash)
        .bind(session.refresh_token_hash)
        .bind(times.access_expires_at)
        .bind(times.refresh_expires_at)
        .bind(times.now_ms)
        .bind(times.now_ms)
        .bind(encode_scopes(session.scopes)?)
        .bind(session.origin.as_str())
        .bind(session.credential_expires_at)
        .bind(&authorizing)
        .bind(&authorizing)
        .bind(&authorizing)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            // Dropped uncommitted: the device goes with the session.
            return Ok(None);
        }
        tx.commit().await?;
        Ok(Some(times))
    }

    pub async fn session_by_refresh_hash(
        &self,
        refresh_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<SessionRecord>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT s.id, s.user_id, s.device_id, a.username, a.role, s.refresh_expires_at, \
                    s.scopes_json, s.origin, s.credential_expires_at, s.authorizing_token_id \
             FROM session s JOIN account a ON a.id = s.user_id \
             WHERE s.refresh_token_hash = ? AND s.revoked_at IS NULL \
               AND s.refresh_expires_at > ? AND a.disabled = 0",
        )
        .bind(refresh_hash)
        .bind(now_ms)
        .fetch_optional(&self.pool)
        .await?;
        row.map(session_from_row).transpose()
    }

    pub async fn account_by_access_hash(
        &self,
        access_hash: &[u8],
        now_ms: i64,
    ) -> Result<Option<AccessRecord>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT a.id, a.username, a.role, s.scopes_json, s.origin, s.id AS session_id, \
                    s.credential_expires_at, s.authorizing_token_id \
             FROM session s \
             JOIN account a ON a.id = s.user_id \
             JOIN device d ON d.id = s.device_id \
             WHERE s.access_token_hash = ? AND s.revoked_at IS NULL \
               AND s.access_expires_at > ? AND a.disabled = 0 AND d.revoked_at IS NULL",
        )
        .bind(access_hash)
        .bind(now_ms)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(AccessRecord {
                user_id: parse_uuid(row.try_get("id")?)?,
                username: row.try_get("username")?,
                role: parse_role(row.try_get("role")?)?,
                scopes: decode_scopes(row.try_get("scopes_json")?)?,
                credential_expires_at: row.try_get("credential_expires_at")?,
                credential: CredentialKind::Session(SessionOrigin::parse(row.try_get("origin")?)?),
                session_id: Some(parse_uuid(row.try_get("session_id")?)?),
                authorizing_token_id: parse_optional_uuid(row.try_get("authorizing_token_id")?)?,
            })
        })
        .transpose()
    }

    /// Whether the credential a long-lived connection was opened with still
    /// authenticates `user_id` (#478): the session not revoked, its refresh
    /// still ahead and its device not revoked; or the API token neither
    /// revoked nor expired; and the account enabled either way. A deleted
    /// account takes its sessions and tokens with it, so it answers no.
    ///
    /// A session is asked by its id, not by the access token the connection
    /// presented: every refresh rotates that token while the session itself
    /// goes on, and a socket must not close because its client refreshed.
    /// Nothing is written — not even a token's `last_used_at`, which records
    /// requests, and a heartbeat is not one.
    pub async fn connection_credential_live(
        &self,
        credential: &LiveCredential,
        user_id: Uuid,
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let row = match credential {
            LiveCredential::Session(session_id) => {
                sqlx::query(
                    "SELECT 1 FROM session s \
                     JOIN account a ON a.id = s.user_id \
                     JOIN device d ON d.id = s.device_id \
                     WHERE s.id = ? AND s.user_id = ? AND s.revoked_at IS NULL \
                       AND s.refresh_expires_at > ? AND a.disabled = 0 \
                       AND d.revoked_at IS NULL",
                )
                .bind(session_id.to_string())
                .bind(user_id.to_string())
                .bind(now_ms)
                .fetch_optional(&self.pool)
                .await?
            }
            LiveCredential::ApiToken(token_hash) => {
                sqlx::query(
                    "SELECT 1 FROM api_token t \
                     JOIN account a ON a.id = t.user_id \
                     WHERE t.token_hash = ? AND t.user_id = ? AND t.revoked_at IS NULL \
                       AND (t.expires_at IS NULL OR t.expires_at > ?) AND a.disabled = 0",
                )
                .bind(token_hash.as_slice())
                .bind(user_id.to_string())
                .bind(now_ms)
                .fetch_optional(&self.pool)
                .await?
            }
        };
        Ok(row.is_some())
    }

    /// Replaces a session's token pair, if `expected_refresh_hash` is still
    /// its live refresh token, and answers the times it was written with.
    ///
    /// `None`, having written nothing, when the session moved on or `times`
    /// finds no time left: asked under the writer gate, so the refresh token
    /// presented is spent only on a rotation that hands back an access token
    /// still alive.
    pub async fn rotate_session(
        &self,
        session_id: Uuid,
        expected_refresh_hash: &[u8],
        access_hash: &[u8],
        refresh_hash: &[u8],
        times: impl FnOnce() -> Option<SessionTimes>,
    ) -> Result<Option<SessionTimes>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let Some(times) = times() else {
            return Ok(None);
        };
        let result = sqlx::query(
            "UPDATE session SET access_token_hash = ?, refresh_token_hash = ?, \
                access_expires_at = ?, refresh_expires_at = ?, last_used_at = ? \
             WHERE id = ? AND refresh_token_hash = ? AND revoked_at IS NULL \
               AND refresh_expires_at > ?",
        )
        .bind(access_hash)
        .bind(refresh_hash)
        .bind(times.access_expires_at)
        .bind(times.refresh_expires_at)
        .bind(times.now_ms)
        .bind(session_id.to_string())
        .bind(expected_refresh_hash)
        .bind(times.now_ms)
        .execute(&self.pool)
        .await?;
        Ok((result.rows_affected() == 1).then_some(times))
    }

    pub async fn revoke_session_by_access_hash(
        &self,
        access_hash: &[u8],
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query(
            "UPDATE session SET revoked_at = ? \
             WHERE access_token_hash = ? AND revoked_at IS NULL",
        )
        .bind(now_ms)
        .bind(access_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    pub async fn revoke_session_by_refresh_hash(
        &self,
        refresh_hash: &[u8],
        now_ms: i64,
    ) -> Result<bool, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let result = sqlx::query(
            "UPDATE session SET revoked_at = ? \
             WHERE refresh_token_hash = ? AND revoked_at IS NULL",
        )
        .bind(now_ms)
        .bind(refresh_hash)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }
}

fn session_from_row(row: sqlx::sqlite::SqliteRow) -> Result<SessionRecord, sqlx::Error> {
    Ok(SessionRecord {
        id: parse_uuid(row.try_get("id")?)?,
        user_id: parse_uuid(row.try_get("user_id")?)?,
        device_id: parse_uuid(row.try_get("device_id")?)?,
        username: row.try_get("username")?,
        role: parse_role(row.try_get("role")?)?,
        refresh_expires_at: row.try_get("refresh_expires_at")?,
        credential_expires_at: row.try_get("credential_expires_at")?,
        scopes: decode_scopes(row.try_get("scopes_json")?)?,
        origin: SessionOrigin::parse(row.try_get("origin")?)?,
        authorizing_token_id: parse_optional_uuid(row.try_get("authorizing_token_id")?)?,
    })
}

fn parse_optional_uuid(value: Option<String>) -> Result<Option<Uuid>, sqlx::Error> {
    value.map(parse_uuid).transpose()
}

/// Scopes are stored as a JSON array so a credential's limit travels as one
/// column, on the three tables that can carry one: `api_token`, and now
/// `oauth_authorization` and `session`.
pub(super) fn encode_scopes(scopes: &[String]) -> Result<String, sqlx::Error> {
    serde_json::to_string(scopes).map_err(|error| sqlx::Error::Encode(error.into()))
}

/// Counterpart of [`encode_scopes`]. An unreadable list is a decode error
/// rather than an empty one: silently reading a corrupt limit as "no limit"
/// would widen a credential exactly where it must not.
pub(super) fn decode_scopes(value: &str) -> Result<Vec<String>, sqlx::Error> {
    serde_json::from_str(value).map_err(|error| sqlx::Error::Decode(error.into()))
}
