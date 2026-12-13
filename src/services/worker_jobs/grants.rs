//! What a library lets workers do (RFC-033 decisions 3 and 4): each worker's
//! grant there, and the policy for each job kind.

use super::*;
use crate::services::workers::WORKER_CAPABILITIES;
use crate::storage::database::worker_jobs::release_ungranted_attempts;

/// A registered worker as a library's owner or manager sees it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LibraryWorker {
    pub worker_id: Uuid,
    pub name: String,
    pub description: String,
    pub disabled: bool,
    /// When it last said `hello`; `null` if it never has.
    pub last_seen_at: Option<i64>,
    /// What it declared in its last `hello` that the server recognises, kept
    /// after its token is replaced, until the new token's `hello`.
    pub declared: Vec<String>,
    /// What this library grants it.
    pub granted: Vec<String>,
    /// What is in force: declared under its current token and granted, the
    /// worker enabled.
    pub in_force: Vec<String>,
}

/// What happens to a new job of one kind in one library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct JobPolicy {
    /// A job kind, such as `acquire.release`.
    pub kind: String,
    /// `off`: the kind cannot be asked for here. `manual`: an owner or a
    /// manager approves each job. `auto`, queued at once, is offered once
    /// files can be delivered.
    pub policy: String,
}

impl DomainServices {
    /// Every registered worker, with what this library grants it.
    pub async fn library_workers(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
    ) -> Result<Vec<LibraryWorker>, ServiceError> {
        let mut connection = self.db.pool().acquire().await?;
        require_steward(&mut connection, actor_id, library_id).await?;
        let rows = sqlx::query(
            "SELECT w.id, w.name, w.description, w.disabled, w.last_seen_at, w.token_greeted, \
                    w.capabilities_json, g.capabilities_json AS granted_json \
             FROM worker w \
             LEFT JOIN library_worker_grant g ON g.worker_id = w.id AND g.library_id = ? \
             ORDER BY w.name_key, w.id",
        )
        .bind(library_id.to_string())
        .fetch_all(&mut *connection)
        .await?;
        rows.into_iter().map(library_worker_from_row).collect()
    }

    /// One worker as this library sees it.
    pub async fn library_worker(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        worker_id: Uuid,
    ) -> Result<LibraryWorker, ServiceError> {
        let mut connection = self.db.pool().acquire().await?;
        require_steward(&mut connection, actor_id, library_id).await?;
        read_library_worker(&mut connection, library_id, worker_id).await
    }

    /// Sets what this library grants a worker; an empty list withdraws the
    /// grant. Capabilities are the core's library ones (RFC-033 decision 3).
    ///
    /// A grant narrowed or withdrawn ends, in the same transaction, the
    /// attempts the worker holds here on kinds it no longer covers: the next
    /// call the worker makes finds its attempt gone.
    ///
    /// The grant is replaced whole, so a caller that changes one capability
    /// sends back the others as it read them, and would hand back one that
    /// another manager took away in between. `expected` is the grant as the
    /// caller read it: when it is given and is no longer the grant stored,
    /// nothing is written and the answer is [`ServiceError::WorkerGrantMoved`]. The
    /// two are compared in the transaction that writes, as sets.
    pub async fn grant_worker(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        worker_id: Uuid,
        capabilities: &[String],
        expected: Option<&[String]>,
    ) -> Result<LibraryWorker, ServiceError> {
        let mut granted: Vec<String> = Vec::with_capacity(capabilities.len());
        for capability in capabilities {
            if !WORKER_CAPABILITIES.contains(&capability.as_str()) {
                return Err(ServiceError::Invalid);
            }
            if !granted.contains(capability) {
                granted.push(capability.clone());
            }
        }
        granted.sort();
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let now = now_ms();
        require_steward(&mut tx, actor_id, library_id).await?;
        let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM worker WHERE id = ?")
            .bind(worker_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_none() {
            return Err(ServiceError::NotFound);
        }
        if let Some(expected) = expected {
            let stored: Option<String> = sqlx::query_scalar(
                "SELECT capabilities_json FROM library_worker_grant \
                 WHERE library_id = ? AND worker_id = ?",
            )
            .bind(library_id.to_string())
            .bind(worker_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
            // No row is the grant of nothing, as the reading says it.
            let mut held = stored.map(|json| string_list(&json)).unwrap_or_default();
            held.sort();
            held.dedup();
            let mut expected = expected.to_vec();
            expected.sort();
            expected.dedup();
            if held != expected {
                return Err(ServiceError::WorkerGrantMoved);
            }
        }
        if granted.is_empty() {
            sqlx::query("DELETE FROM library_worker_grant WHERE library_id = ? AND worker_id = ?")
                .bind(library_id.to_string())
                .bind(worker_id.to_string())
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(
                "INSERT INTO library_worker_grant \
                   (library_id, worker_id, capabilities_json, granted_by, granted_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?) \
                 ON CONFLICT (library_id, worker_id) DO UPDATE SET \
                   capabilities_json = excluded.capabilities_json, \
                   granted_by = excluded.granted_by, updated_at = excluded.updated_at",
            )
            .bind(library_id.to_string())
            .bind(worker_id.to_string())
            .bind(serde_json::to_string(&granted).map_err(|_| ServiceError::Invalid)?)
            .bind(actor_id.to_string())
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        let released = release_ungranted_attempts(&mut tx, library_id, worker_id).await?;
        // `library:deliver` withdrawn closes the worker's sessions here for
        // good, in this transaction: given back before the cleanup has run,
        // the grant must not revive them. The attempt goes on, and opens new
        // sessions once it may deliver again. A job already `publishing` is
        // past the point of decision: its files are the library's now, and
        // its sessions stay until the publication is done with them.
        if !granted
            .iter()
            .any(|capability| capability == "library:deliver")
        {
            sqlx::query(
                "UPDATE worker_upload_session SET closed_at = ? \
                 WHERE closed_at IS NULL AND worker_id = ? \
                   AND job_id IN (SELECT id FROM worker_job WHERE library_id = ? \
                                  AND state IN ('claimed', 'delivering'))",
            )
            .bind(now)
            .bind(worker_id.to_string())
            .bind(library_id.to_string())
            .execute(&mut *tx)
            .await?;
        }
        audit(
            &mut tx,
            actor_id,
            if granted.is_empty() {
                "library.worker_grant_withdrawn"
            } else {
                "library.worker_granted"
            },
            library_id,
            serde_json::json!({ "worker_id": worker_id, "capabilities": granted }),
            now,
        )
        .await?;
        let worker = read_library_worker(&mut tx, library_id, worker_id).await?;
        tx.commit().await?;
        // A job already queued may be claimable now, and one released went
        // back to the queue: either way the claims waiting look again.
        if released > 0 {
            self.attempts_ended();
        } else if !granted.is_empty() {
            self.wake_claims();
        }
        // `library:deliver` withdrawn ends no attempt, but closed its
        // sessions: their files go now.
        self.spawn_delivery_cleanup();
        Ok(worker)
    }

    /// The policy of every kind this release offers, `off` where none was set.
    pub async fn job_policies(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
    ) -> Result<Vec<JobPolicy>, ServiceError> {
        let mut connection = self.db.pool().acquire().await?;
        require_steward(&mut connection, actor_id, library_id).await?;
        read_policies(&mut connection, library_id).await
    }

    /// Sets the policy of the kinds named; the others keep theirs. A kind
    /// turned to `auto` approves the jobs already waiting that name their
    /// edition, in the background.
    pub async fn set_job_policies(
        &self,
        actor_id: Uuid,
        library_id: Uuid,
        policies: &[JobPolicy],
    ) -> Result<Vec<JobPolicy>, ServiceError> {
        for policy in policies {
            if !OFFERED_JOB_KINDS.contains(&policy.kind.as_str())
                || !matches!(policy.policy.as_str(), "off" | "manual" | "auto")
            {
                return Err(ServiceError::Invalid);
            }
        }
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        let now = now_ms();
        require_steward(&mut tx, actor_id, library_id).await?;
        for policy in policies {
            sqlx::query(
                "INSERT INTO library_job_policy (library_id, kind, policy, updated_by, updated_at) \
                 VALUES (?, ?, ?, ?, ?) \
                 ON CONFLICT (library_id, kind) DO UPDATE SET \
                   policy = excluded.policy, updated_by = excluded.updated_by, \
                   updated_at = excluded.updated_at",
            )
            .bind(library_id.to_string())
            .bind(&policy.kind)
            .bind(&policy.policy)
            .bind(actor_id.to_string())
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        audit(
            &mut tx,
            actor_id,
            "library.job_policies_set",
            library_id,
            serde_json::to_value(policies).unwrap_or_default(),
            now,
        )
        .await?;
        let current = read_policies(&mut tx, library_id).await?;
        tx.commit().await?;
        drop(_writer);
        if policies.iter().any(|policy| policy.policy == "auto") {
            self.spawn_automatic_approvals();
        }
        Ok(current)
    }
}

/// The policy of one kind in one library, `off` when none was set.
pub(super) async fn policy_of(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    kind: &str,
) -> Result<String, sqlx::Error> {
    let policy: Option<String> = sqlx::query_scalar(
        "SELECT policy FROM library_job_policy WHERE library_id = ? AND kind = ?",
    )
    .bind(library_id.to_string())
    .bind(kind)
    .fetch_optional(connection)
    .await?;
    Ok(policy.unwrap_or_else(|| "off".to_owned()))
}

async fn read_policies(
    connection: &mut SqliteConnection,
    library_id: Uuid,
) -> Result<Vec<JobPolicy>, ServiceError> {
    let mut policies = Vec::with_capacity(OFFERED_JOB_KINDS.len());
    for kind in OFFERED_JOB_KINDS {
        policies.push(JobPolicy {
            kind: (*kind).to_owned(),
            policy: policy_of(&mut *connection, library_id, kind).await?,
        });
    }
    Ok(policies)
}

async fn read_library_worker(
    connection: &mut SqliteConnection,
    library_id: Uuid,
    worker_id: Uuid,
) -> Result<LibraryWorker, ServiceError> {
    let row = sqlx::query(
        "SELECT w.id, w.name, w.description, w.disabled, w.last_seen_at, w.token_greeted, \
                w.capabilities_json, g.capabilities_json AS granted_json \
         FROM worker w \
         LEFT JOIN library_worker_grant g ON g.worker_id = w.id AND g.library_id = ? \
         WHERE w.id = ?",
    )
    .bind(library_id.to_string())
    .bind(worker_id.to_string())
    .fetch_optional(connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    library_worker_from_row(row)
}

fn library_worker_from_row(row: sqlx::sqlite::SqliteRow) -> Result<LibraryWorker, ServiceError> {
    let disabled = row.try_get::<i64, _>("disabled")? != 0;
    // What a `hello` under an earlier token declared is history: nothing is in
    // force until the current token's holder says `hello`.
    let greeted = row.try_get::<i64, _>("token_greeted")? != 0;
    let declared = string_list(&row.try_get::<String, _>("capabilities_json")?);
    let granted = row
        .try_get::<Option<String>, _>("granted_json")?
        .map(|json| string_list(&json))
        .unwrap_or_default();
    let in_force = if disabled || !greeted {
        Vec::new()
    } else {
        granted
            .iter()
            .filter(|capability| declared.contains(capability))
            .cloned()
            .collect()
    };
    Ok(LibraryWorker {
        worker_id: parse_id(&row.try_get::<String, _>("id")?)?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        disabled,
        last_seen_at: row.try_get("last_seen_at")?,
        declared,
        granted,
        in_force,
    })
}
