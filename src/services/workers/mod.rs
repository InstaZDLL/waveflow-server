//! The registry of external workers (RFC-033 decisions 2 and 9).
//!
//! A worker is a program an operator runs beside the server, which only ever
//! calls it. An administrator registers each one here and hands it a token of
//! its own; the worker then says `hello`, declaring the protocol versions it
//! speaks and the capabilities it implements, and the server answers which of
//! them it recognises.
//!
//! **Registering grants nothing.** It says that this program may knock. What it
//! may do in a library or an account is granted by the people concerned, in a
//! later step of RFC-033's order of work; until then a worker can say `hello`
//! and nothing more.

use super::*;
use crate::storage::database::{
    NewWorker, WorkerActor, WorkerChange, WorkerGreeting, WorkerIdentity, WorkerRecord,
    WorkerRefusal, WorkerWrite,
};

pub use crate::auth::security::WORKER_TOKEN_PREFIX;

/// The protocol versions this server speaks, the one it prefers first.
///
/// `1-draft` until the conformance suite has settled it (RFC-033 decision 9):
/// a release may still change it.
pub const WORKER_PROTOCOLS: &[&str] = &["1-draft"];

/// The capabilities of the protocol's core this server recognises (RFC-033
/// decision 3).
///
/// The account capabilities (`account:*`) belong to the `accounts` extension,
/// versioned apart, which this server does not speak yet: a worker declaring
/// them hears that they are unknown, never an error.
pub const WORKER_CAPABILITIES: &[&str] = &[
    "job:acquire.release",
    "job:acquire.recording",
    "job:acquire.clip",
    "catalog:read",
    "audio:read",
    "library:deliver",
    "request:create",
];

/// How many jobs a worker may hold at once when its registration names no
/// figure (RFC-033 decision 5).
pub const DEFAULT_WORKER_MAX_JOBS: i64 = 4;

/// The most an administrator may let one worker hold at once.
pub const MAX_WORKER_MAX_JOBS: i64 = 64;

const NAME_MAX_CHARS: usize = 64;
const DESCRIPTION_MAX_CHARS: usize = 500;
const SOFTWARE_MAX_CHARS: usize = 64;
const PROTOCOL_MAX_CHARS: usize = 32;
const PROTOCOLS_MAX: usize = 8;
const CAPABILITY_MAX_CHARS: usize = 64;
const CAPABILITIES_MAX: usize = 64;

/// A change an administrator asks for; `None` leaves a field as it is.
#[derive(Debug, Default)]
pub struct WorkerUpdate {
    pub name: Option<String>,
    pub description: Option<String>,
    pub max_jobs: Option<i64>,
    pub disabled: Option<bool>,
}

/// What a worker says in its `hello`.
#[derive(Debug)]
pub struct WorkerHello {
    /// The protocol versions it speaks, the one it prefers first.
    pub protocols: Vec<String>,
    pub software_name: String,
    pub software_version: String,
    pub capabilities: Vec<String>,
}

/// What the server answers a `hello`.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct WorkerHelloAnswer {
    /// The worker the token belongs to.
    pub worker_id: Uuid,
    pub worker_name: String,
    /// The version agreed on: the first the worker offered that this server
    /// speaks, or `null` when there is none, in which case nothing else the
    /// worker might do is understood.
    pub protocol: Option<String>,
    /// Every version this server speaks, so a worker offering none of them
    /// knows what it would need.
    pub protocols: Vec<String>,
    /// The declared capabilities this server recognises, sorted.
    pub recognised: Vec<String>,
    /// The declared capabilities it does not, in the order they came: ignored,
    /// never an error, so a newer worker still runs against an older server.
    pub unknown: Vec<String>,
    /// How many jobs it may hold at once.
    pub max_jobs: i64,
    /// What is in force, library by library: what a library grants it that
    /// it has just declared. A library that grants it nothing it declared is
    /// not listed.
    pub libraries: Vec<WorkerLibraryGrant>,
}

/// What one library lets a worker do, as far as the worker declared it.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct WorkerLibraryGrant {
    pub library_id: Uuid,
    pub capabilities: Vec<String>,
}

impl DomainServices {
    /// Every registered worker; administrators only.
    pub async fn workers(&self, actor_id: Uuid) -> Result<Vec<WorkerRecord>, ServiceError> {
        self.require_admin(actor_id).await?;
        Ok(self.db.list_workers().await?)
    }

    /// Registers a worker and returns its token beside its record.
    ///
    /// The token is returned once and stored only as a SHA-256 hash, as an API
    /// token is: an administrator who loses it rotates it rather than reading
    /// it back.
    ///
    /// The actor's authority is asked again inside the write, where an account
    /// demoted while the request waited mints nothing (`Forbidden`), nor does
    /// a session signed out (`CredentialGone`).
    pub async fn register_worker(
        &self,
        actor: WorkerActor,
        name: &str,
        description: &str,
        max_jobs: Option<i64>,
    ) -> Result<(WorkerRecord, String), ServiceError> {
        self.require_admin(actor.id).await?;
        let max_jobs = max_jobs.unwrap_or(DEFAULT_WORKER_MAX_JOBS);
        validate_worker_name(name)?;
        validate_description(description)?;
        validate_max_jobs(max_jobs)?;
        let secret = security::generate_token(WORKER_TOKEN_PREFIX);
        let hash = security::token_hash(&secret);
        let record = self
            .db
            .create_worker(
                actor,
                NewWorker {
                    name,
                    description,
                    max_jobs,
                    token_hash: &hash,
                },
                now_ms(),
            )
            .await
            .map_err(name_taken)?;
        Ok((written(record)?, secret))
    }

    /// Changes a worker. Disabling one stops its token at once; enabling one
    /// puts it back in service, and asks the session minting would.
    pub async fn update_worker(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
        update: WorkerUpdate,
    ) -> Result<WorkerRecord, ServiceError> {
        self.require_admin(actor.id).await?;
        let disabling = update.disabled == Some(true);
        if let Some(name) = &update.name {
            validate_worker_name(name)?;
        }
        if let Some(description) = &update.description {
            validate_description(description)?;
        }
        if let Some(max_jobs) = update.max_jobs {
            validate_max_jobs(max_jobs)?;
        }
        let record = self
            .db
            .update_worker(
                actor,
                worker_id,
                WorkerChange {
                    name: update.name.as_deref(),
                    description: update.description.as_deref(),
                    max_jobs: update.max_jobs,
                    disabled: update.disabled,
                },
                now_ms(),
            )
            .await
            .map_err(name_taken)
            .and_then(written)?;
        if disabling {
            // Its claims went back to the queue with it, and what its attempts
            // were handed goes.
            self.attempts_ended();
        }
        Ok(record)
    }

    /// Gives a worker a new token. The old one stops working at once.
    pub async fn rotate_worker_token(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
    ) -> Result<(WorkerRecord, String), ServiceError> {
        self.require_admin(actor.id).await?;
        let secret = security::generate_token(WORKER_TOKEN_PREFIX);
        let hash = security::token_hash(&secret);
        let record = self
            .db
            .rotate_worker_token(actor, worker_id, &hash, now_ms())
            .await?;
        let record = written(record)?;
        self.attempts_ended();
        Ok((record, secret))
    }

    /// Deletes a worker. Its token stops working at once.
    pub async fn delete_worker(
        &self,
        actor: WorkerActor,
        worker_id: Uuid,
    ) -> Result<(), ServiceError> {
        self.require_admin(actor.id).await?;
        written(self.db.delete_worker(actor, worker_id, now_ms()).await?)?;
        self.attempts_ended();
        Ok(())
    }

    /// The enabled worker a token belongs to.
    ///
    /// A token without the worker prefix is refused by its shape and never
    /// looked up; one with it that names no enabled worker finds nothing.
    pub async fn authenticate_worker(
        &self,
        token: &str,
    ) -> Result<Option<WorkerIdentity>, ServiceError> {
        if !token.starts_with(WORKER_TOKEN_PREFIX) {
            return Ok(None);
        }
        let worker = self
            .db
            .worker_by_token_hash(&security::token_hash(token))
            .await?;
        // Every call a worker makes passes here: this is when it was heard.
        if let Some(worker) = &worker {
            self.workers_heard.heard(worker.id, now_ms());
        }
        Ok(worker)
    }

    /// Answers a worker's `hello` and records what it said.
    pub async fn worker_hello(
        &self,
        worker: &WorkerIdentity,
        hello: WorkerHello,
    ) -> Result<WorkerHelloAnswer, ServiceError> {
        validate_hello(&hello)?;
        let protocol = agreed_protocol(&hello.protocols);
        let (recognised, unknown) = match protocol {
            Some(_) => split_capabilities(&hello.capabilities),
            // Without a protocol in common nothing it declared means anything
            // here, so nothing is recognised.
            None => (Vec::new(), dedup_in_order(&hello.capabilities)),
        };
        let record = self
            .db
            .record_worker_greeting(
                worker,
                WorkerGreeting {
                    protocol,
                    software_name: hello.software_name.trim(),
                    software_version: hello.software_version.trim(),
                    capabilities: &recognised,
                },
                now_ms(),
            )
            .await?
            // Disabled, deleted or given a new token since its token was
            // checked: answered as the token itself would now be.
            .ok_or(ServiceError::NotFound)?;
        // Read under the token that said `hello`: had it been replaced or the
        // worker disabled since the greeting, the grants are no longer this
        // caller's to learn.
        let grants = sqlx::query(
            "SELECT g.library_id, g.capabilities_json FROM library_worker_grant g \
             JOIN worker w ON w.id = g.worker_id \
             WHERE w.id = ? AND w.token_hash = ? AND w.disabled = 0 \
             ORDER BY g.library_id",
        )
        .bind(record.id.to_string())
        .bind(&worker.token_hash[..])
        .fetch_all(self.db.pool())
        .await?;
        let mut libraries = Vec::with_capacity(grants.len());
        for grant in grants {
            let granted: Vec<String> =
                serde_json::from_str(&grant.try_get::<String, _>("capabilities_json")?)
                    .unwrap_or_default();
            let capabilities: Vec<String> = granted
                .into_iter()
                .filter(|capability| recognised.contains(capability))
                .collect();
            if capabilities.is_empty() {
                continue;
            }
            libraries.push(WorkerLibraryGrant {
                library_id: grant
                    .try_get::<String, _>("library_id")?
                    .parse()
                    .map_err(|_| ServiceError::Invalid)?,
                capabilities,
            });
        }
        // What it declared may make a queued job claimable.
        self.wake_claims();
        Ok(WorkerHelloAnswer {
            worker_id: record.id,
            worker_name: record.name,
            protocol: protocol.map(str::to_owned),
            protocols: WORKER_PROTOCOLS.iter().map(|&p| p.to_owned()).collect(),
            recognised,
            unknown,
            max_jobs: record.max_jobs,
            libraries,
        })
    }
}

/// A registry write as the service answers it: a worker that is not there is
/// `NotFound`; an account demoted while the write waited `Forbidden`, a
/// session gone `CredentialGone`.
fn written<T>(write: WorkerWrite<T>) -> Result<T, ServiceError> {
    match write {
        WorkerWrite::Done(value) => Ok(value),
        WorkerWrite::Missing => Err(ServiceError::NotFound),
        WorkerWrite::Refused(WorkerRefusal::NotAdmin) => Err(ServiceError::Forbidden),
        WorkerWrite::Refused(WorkerRefusal::SessionGone) => Err(ServiceError::CredentialGone),
    }
}

/// A name already taken is a conflict, not a malformed request.
fn name_taken(error: sqlx::Error) -> ServiceError {
    match error {
        sqlx::Error::Database(ref db) if db.is_unique_violation() => ServiceError::Conflict,
        other => ServiceError::Database(other),
    }
}

fn validate_worker_name(name: &str) -> Result<(), ServiceError> {
    let name = name.trim();
    if (1..=NAME_MAX_CHARS).contains(&name.chars().count()) && !name.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(ServiceError::Invalid)
    }
}

fn validate_description(description: &str) -> Result<(), ServiceError> {
    let description = description.trim();
    if description.chars().count() <= DESCRIPTION_MAX_CHARS
        && !description
            .chars()
            .any(|character| character.is_control() && character != '\n')
    {
        Ok(())
    } else {
        Err(ServiceError::Invalid)
    }
}

fn validate_max_jobs(max_jobs: i64) -> Result<(), ServiceError> {
    if (1..=MAX_WORKER_MAX_JOBS).contains(&max_jobs) {
        Ok(())
    } else {
        Err(ServiceError::Invalid)
    }
}

/// A bounded line of printable text: what a worker names itself and its
/// version with.
fn printable(value: &str, max_chars: usize) -> bool {
    let value = value.trim();
    (1..=max_chars).contains(&value.chars().count()) && !value.chars().any(char::is_control)
}

/// A word of the protocol's vocabulary: lower-case ASCII letters, digits and
/// `:._-`, which is all a capability or a version is ever spelled with.
fn vocabulary_word(value: &str, max_chars: usize) -> bool {
    (1..=max_chars).contains(&value.len())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b':' | b'.' | b'_' | b'-')
        })
}

fn validate_hello(hello: &WorkerHello) -> Result<(), ServiceError> {
    let protocols_valid = !hello.protocols.is_empty()
        && hello.protocols.len() <= PROTOCOLS_MAX
        && hello
            .protocols
            .iter()
            .all(|protocol| vocabulary_word(protocol, PROTOCOL_MAX_CHARS));
    let capabilities_valid = hello.capabilities.len() <= CAPABILITIES_MAX
        && hello
            .capabilities
            .iter()
            .all(|capability| vocabulary_word(capability, CAPABILITY_MAX_CHARS));
    if protocols_valid
        && capabilities_valid
        && printable(&hello.software_name, SOFTWARE_MAX_CHARS)
        && printable(&hello.software_version, SOFTWARE_MAX_CHARS)
    {
        Ok(())
    } else {
        Err(ServiceError::Invalid)
    }
}

/// The first version the worker offered that this server speaks: the
/// worker's order of preference, among what both understand.
fn agreed_protocol(offered: &[String]) -> Option<&'static str> {
    offered.iter().find_map(|offered| {
        WORKER_PROTOCOLS
            .iter()
            .copied()
            .find(|&spoken| spoken == offered)
    })
}

/// The declared capabilities this server recognises, sorted, and the others in
/// the order they came, each once.
fn split_capabilities(declared: &[String]) -> (Vec<String>, Vec<String>) {
    let mut recognised: Vec<String> = declared
        .iter()
        .filter(|capability| WORKER_CAPABILITIES.contains(&capability.as_str()))
        .cloned()
        .collect();
    recognised.sort();
    recognised.dedup();
    let unknown = dedup_in_order(
        &declared
            .iter()
            .filter(|capability| !WORKER_CAPABILITIES.contains(&capability.as_str()))
            .cloned()
            .collect::<Vec<_>>(),
    );
    (recognised, unknown)
}

fn dedup_in_order(values: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .iter()
        .filter(|value| seen.insert(value.as_str()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests;
