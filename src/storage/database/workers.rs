//! The registry of external workers (RFC-033 decision 2): who may knock on
//! the worker routes, with which credential, and what each said of itself the
//! last time it did.

use sqlx::Row;
use uuid::Uuid;

use super::sessions::{decode_scopes, encode_scopes};
use super::{insert_audit, parse_uuid, Database};

/// What a listing or an answer reads of every row. A macro rather than a
/// constant so it can be `concat!`ed into the static SQL sqlx accepts.
macro_rules! worker_columns {
    () => {
        "id, name, description, max_jobs, disabled, protocol, software_name, \
         software_version, capabilities_json, created_at, updated_at, token_issued_at, \
         last_seen_at, token_greeted"
    };
}

/// One registered worker, without its credential.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct WorkerRecord {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    /// How many jobs it may hold at once.
    pub max_jobs: i64,
    pub disabled: bool,
    /// The protocol its last `hello` agreed on; `null` before its first one,
    /// or when that `hello` offered none this server speaks.
    pub protocol: Option<String>,
    pub software_name: Option<String>,
    pub software_version: Option<String>,
    /// The capabilities its last `hello` declared that this server recognises.
    pub capabilities: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// When its current token was issued: at registration, or at the last
    /// rotation.
    pub token_issued_at: i64,
    /// When it last said `hello`; `null` if it never has. A rotation keeps
    /// it: it is history until the new token says hello.
    pub last_seen_at: Option<i64>,
    /// Whether it has said `hello` with its current token since that token
    /// was issued.
    pub greeted_with_current_token: bool,
}

/// The worker a token belongs to, as a worker route needs it.
#[derive(Debug, Clone)]
pub struct WorkerIdentity {
    pub id: Uuid,
    pub name: String,
    /// The hash of the token that was checked. A write made on the strength
    /// of that check matches on it, so a token replaced in between writes
    /// nothing.
    pub token_hash: [u8; 32],
}

/// Who changes the registry, as the write checks it again once it holds the
/// writer gate (RFC-033 decision 2).
///
/// The request was authenticated before the gate, and the account may have
/// been demoted or disabled since, or the session that asked revoked. Every
/// write therefore asks again, in its own transaction, whether this account is
/// still an enabled administrator; one that hands out or restores a token asks
/// as well whether `session_id` is still live, so a session signed out while
/// its request waited mints nothing.
#[derive(Debug, Clone, Copy)]
pub struct WorkerActor {
    pub id: Uuid,
    /// The session the request arrived on; `None` for an API token, which
    /// may change the registry but never mint or restore a token in it.
    pub session_id: Option<Uuid>,
}

/// What a write to the registry came to.
#[derive(Debug)]
pub enum WorkerWrite<T> {
    Done(T),
    /// No worker has that id.
    Missing,
    /// The actor no longer holds the authority the write needs.
    Refused(WorkerRefusal),
}

/// Which authority went while the write waited, since the two are answered
/// differently: an account that is no longer an administrator is refused the
/// act, a session that is gone is no longer a credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerRefusal {
    /// The account was demoted or disabled.
    NotAdmin,
    /// The session the request arrived on was signed out, its device revoked
    /// or its access expired — or it came on no session where one is needed.
    SessionGone,
}

/// A worker to register.
pub struct NewWorker<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub max_jobs: i64,
    pub token_hash: &'a [u8],
}

/// What an administrator changes on a worker; `None` leaves a field as it is.
#[derive(Default)]
pub struct WorkerChange<'a> {
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub max_jobs: Option<i64>,
    pub disabled: Option<bool>,
}

/// What a worker's `hello` records about it.
pub struct WorkerGreeting<'a> {
    pub protocol: Option<&'a str>,
    pub software_name: &'a str,
    pub software_version: &'a str,
    pub capabilities: &'a [String],
}

impl Database {
    /// Every registered worker, by name.
    pub async fn list_workers(&self) -> Result<Vec<WorkerRecord>, sqlx::Error> {
        let rows = sqlx::query(concat!(
            "SELECT ",
            worker_columns!(),
            " FROM worker ORDER BY name_key, id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(worker_from_row).collect()
    }

    /// Registers a worker. A name already taken, compared by
    /// [`worker_name_key`], is the unique violation the caller turns into a
    /// conflict.
    pub async fn create_worker(
        &self,
        actor: WorkerActor,
        worker: NewWorker<'_>,
        now_ms: i64,
    ) -> Result<WorkerWrite<WorkerRecord>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        if let Some(refusal) = still_entitled(&mut tx, actor, true).await? {
            return Ok(WorkerWrite::Refused(refusal));
        }
        let id = Uuid::new_v4();
        let row = sqlx::query(concat!(
            "INSERT INTO worker \
               (id, name, name_key, description, token_hash, max_jobs, created_by, \
                created_at, updated_at, token_issued_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             RETURNING ",
            worker_columns!()
        ))
        .bind(id.to_string())
        .bind(worker.name.trim())
        .bind(worker_name_key(worker.name))
        .bind(worker.description.trim())
        .bind(worker.token_hash)
        .bind(worker.max_jobs)
        .bind(actor.id.to_string())
        .bind(now_ms)
        .bind(now_ms)
        .bind(now_ms)
        .fetch_one(&mut *tx)
        .await?;
        insert_audit(
            &mut tx,
            Some(actor.id),
            "worker.registered",
            Some(id),
            now_ms,
        )
        .await?;
        tx.commit().await?;
        worker_from_row(row).map(WorkerWrite::Done)
    }

    /// Changes a worker.
    ///
    /// Enabling one puts its token back in service, so it asks what minting
    /// one asks. Disabling one is audited apart from the other changes,
    /// because it is the one an operator looks for afterwards: the moment a
    /// worker stopped being let in.
    pub async fn update_worker(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
        change: WorkerChange<'_>,
        now_ms: i64,
    ) -> Result<WorkerWrite<WorkerRecord>, sqlx::Error> {
        let actor_id = actor.id;
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        if let Some(refusal) =
            still_entitled(&mut tx, actor, change.disabled == Some(false)).await?
        {
            return Ok(WorkerWrite::Refused(refusal));
        }
        let Some(row) = sqlx::query(concat!(
            "UPDATE worker SET \
               name = COALESCE(?, name), \
               name_key = COALESCE(?, name_key), \
               description = COALESCE(?, description), \
               max_jobs = COALESCE(?, max_jobs), \
               disabled = COALESCE(?, disabled), \
               updated_at = ? \
             WHERE id = ? \
             RETURNING ",
            worker_columns!()
        ))
        .bind(change.name.map(str::trim))
        .bind(change.name.map(worker_name_key))
        .bind(change.description.map(str::trim))
        .bind(change.max_jobs)
        .bind(change.disabled.map(i64::from))
        .bind(now_ms)
        .bind(worker_id.to_string())
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(WorkerWrite::Missing);
        };
        if change.name.is_some() || change.description.is_some() || change.max_jobs.is_some() {
            insert_audit(
                &mut tx,
                Some(actor_id),
                "worker.updated",
                Some(worker_id),
                now_ms,
            )
            .await?;
        }
        if let Some(disabled) = change.disabled {
            let kind = if disabled {
                "worker.disabled"
            } else {
                "worker.enabled"
            };
            insert_audit(&mut tx, Some(actor_id), kind, Some(worker_id), now_ms).await?;
            if disabled {
                // A disabled worker's claims are released at once (RFC-033
                // decision 2), in the transaction that disables it.
                super::worker_jobs::release_worker_attempts(
                    &mut tx,
                    worker_id,
                    "worker_disabled",
                    now_ms,
                )
                .await?;
            }
        }
        tx.commit().await?;
        worker_from_row(row).map(WorkerWrite::Done)
    }

    /// Replaces a worker's token. The old token stops working with this
    /// statement.
    pub async fn rotate_worker_token(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
        token_hash: &[u8],
        now_ms: i64,
    ) -> Result<WorkerWrite<WorkerRecord>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        if let Some(refusal) = still_entitled(&mut tx, actor, true).await? {
            return Ok(WorkerWrite::Refused(refusal));
        }
        let Some(row) = sqlx::query(concat!(
            "UPDATE worker SET token_hash = ?, token_issued_at = ?, updated_at = ?, \
               token_greeted = 0 \
             WHERE id = ? \
             RETURNING ",
            worker_columns!()
        ))
        .bind(token_hash)
        .bind(now_ms)
        .bind(now_ms)
        .bind(worker_id.to_string())
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(WorkerWrite::Missing);
        };
        insert_audit(
            &mut tx,
            Some(actor.id),
            "worker.token_rotated",
            Some(worker_id),
            now_ms,
        )
        .await?;
        // What the old token claimed goes back to the queue: whoever held the
        // old token holds no attempt.
        super::worker_jobs::release_worker_attempts(&mut tx, worker_id, "token_rotated", now_ms)
            .await?;
        tx.commit().await?;
        worker_from_row(row).map(WorkerWrite::Done)
    }

    /// Deletes a worker.
    pub async fn delete_worker(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
        now_ms: i64,
    ) -> Result<WorkerWrite<()>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let mut tx = self.begin_write(&_writer).await?;
        if let Some(refusal) = still_entitled(&mut tx, actor, false).await? {
            return Ok(WorkerWrite::Refused(refusal));
        }
        // Released while the jobs still name the worker; the delete then
        // clears the name from finished ones.
        super::worker_jobs::release_worker_attempts(&mut tx, worker_id, "worker_deleted", now_ms)
            .await?;
        let deleted = sqlx::query("DELETE FROM worker WHERE id = ?")
            .bind(worker_id.to_string())
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 1;
        if !deleted {
            return Ok(WorkerWrite::Missing);
        }
        insert_audit(
            &mut tx,
            Some(actor.id),
            "worker.deleted",
            Some(worker_id),
            now_ms,
        )
        .await?;
        tx.commit().await?;
        Ok(WorkerWrite::Done(()))
    }

    /// The enabled worker a token hash belongs to. A disabled worker's token
    /// finds nothing, exactly as an unknown one.
    pub async fn worker_by_token_hash(
        &self,
        token_hash: &[u8; 32],
    ) -> Result<Option<WorkerIdentity>, sqlx::Error> {
        let row = sqlx::query("SELECT id, name FROM worker WHERE token_hash = ? AND disabled = 0")
            .bind(token_hash.as_slice())
            .fetch_optional(&self.pool)
            .await?;
        row.map(|row| {
            Ok(WorkerIdentity {
                id: parse_uuid(row.try_get("id")?)?,
                name: row.try_get("name")?,
                token_hash: *token_hash,
            })
        })
        .transpose()
    }

    /// Records what a worker's `hello` said, and that it was seen now.
    ///
    /// `None` when the worker was disabled, deleted or given a new token after
    /// its token was checked: the write matches on the id, the switch and the
    /// token's hash, under the writer gate an administrator's change takes
    /// too, so a worker turned away in between records nothing.
    pub async fn record_worker_greeting(
        &self,
        worker: &WorkerIdentity,
        greeting: WorkerGreeting<'_>,
        now_ms: i64,
    ) -> Result<Option<WorkerRecord>, sqlx::Error> {
        let _writer = self.writer_guard().await;
        let row = sqlx::query(concat!(
            "UPDATE worker SET protocol = ?, software_name = ?, software_version = ?, \
               capabilities_json = ?, last_seen_at = ?, token_greeted = 1 \
             WHERE id = ? AND disabled = 0 AND token_hash = ? \
             RETURNING ",
            worker_columns!()
        ))
        .bind(greeting.protocol)
        .bind(greeting.software_name)
        .bind(greeting.software_version)
        .bind(encode_scopes(greeting.capabilities)?)
        .bind(now_ms)
        .bind(worker.id.to_string())
        .bind(worker.token_hash.as_slice())
        .fetch_optional(&self.pool)
        .await?;
        row.map(worker_from_row).transpose()
    }
}

/// What `actor` no longer holds, inside this write's transaction, of what the
/// write needs: an enabled administrator; the session the request arrived on,
/// if it came on one, still live on a device that is not revoked; and when
/// `needs_session`, a session at all — an API token mints nothing.
///
/// The clock is read here, under the gate, so a session whose access expired
/// while its request waited counts as gone.
async fn still_entitled(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    actor: WorkerActor,
    needs_session: bool,
) -> Result<Option<WorkerRefusal>, sqlx::Error> {
    let admin: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM account WHERE id = ? AND role = 'admin' AND disabled = 0",
    )
    .bind(actor.id.to_string())
    .fetch_optional(&mut **tx)
    .await?;
    if admin.is_none() {
        return Ok(Some(WorkerRefusal::NotAdmin));
    }
    // A request that came on a session is held to it whatever the write: a
    // session signed out while its request waited changes nothing. Only a
    // write that hands out or restores a token needs one at all.
    let Some(session_id) = actor.session_id else {
        return Ok(needs_session.then_some(WorkerRefusal::SessionGone));
    };
    let live: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM session s JOIN device d ON d.id = s.device_id \
         WHERE s.id = ? AND s.user_id = ? AND s.revoked_at IS NULL \
           AND d.revoked_at IS NULL AND s.access_expires_at > ?",
    )
    .bind(session_id.to_string())
    .bind(actor.id.to_string())
    .bind(crate::auth::authentication::now_ms())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(live.is_none().then_some(WorkerRefusal::SessionGone))
}

/// What two worker names are compared by: trimmed and NFKC, then folded —
/// upper case, back to lower, NFKC — until a round changes nothing, over all
/// of Unicode.
///
/// `Élodie`, `élodie` and an `e` followed by a combining accent are one name;
/// so are `Σ`, `σ` and the final `ς`, and `Straße`, `STRASSE` and `STRAẞE`,
/// which lower case alone keeps apart. One round is not enough: the capital
/// `ẞ` has no upper case of its own, so it only reaches `ss` once a first
/// round has made it `ß`. SQLite's own `lower` folds ASCII alone.
///
/// The key is at least as coarse as Unicode's full case folding under NFKC:
/// measured over every code point of Unicode 16, every pair the folding
/// makes one name is one name here too. It goes one step further, on
/// purpose: the dotless `ı` folds to itself in Unicode but to `i` here, so
/// `clips` and `clıps` — two names an operator cannot tell apart in a list —
/// cannot both be registered. (Cherokee folds the other way round, lower case
/// onto upper; the names it makes one are the same.)
pub fn worker_name_key(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut key: String = name.trim().nfkc().collect();
    // A fold maps every character to a stable form within two rounds; the
    // bound only keeps a pathological input from looping.
    for _ in 0..4 {
        let next: String = key.to_uppercase().to_lowercase().nfkc().collect();
        if next == key {
            break;
        }
        key = next;
    }
    key
}

fn worker_from_row(row: sqlx::sqlite::SqliteRow) -> Result<WorkerRecord, sqlx::Error> {
    let disabled: i64 = row.try_get("disabled")?;
    Ok(WorkerRecord {
        id: parse_uuid(row.try_get("id")?)?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        max_jobs: row.try_get("max_jobs")?,
        disabled: disabled != 0,
        protocol: row.try_get("protocol")?,
        software_name: row.try_get("software_name")?,
        software_version: row.try_get("software_version")?,
        capabilities: decode_scopes(row.try_get("capabilities_json")?)?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        token_issued_at: row.try_get("token_issued_at")?,
        last_seen_at: row.try_get("last_seen_at")?,
        greeted_with_current_token: row.try_get::<i64, _>("token_greeted")? != 0,
    })
}
