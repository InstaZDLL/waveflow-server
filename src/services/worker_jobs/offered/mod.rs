//! What a member may ask a library for (RFC-033 decision 9): the answer a
//! client reads before it offers "Request" anywhere.
//!
//! A kind is offered in a library when its policy there is not `off` and a
//! worker could take it and deliver: one the library grants `job:<kind>`,
//! that declared it under its current token, and that is enabled. Every kind
//! this release offers ends in files, so the same worker must also declare
//! and be granted `library:deliver`, and the library must accept uploads:
//! without either a delivery is refused, whatever the worker fetched. A
//! request can be made without all that, since the policy alone opens it,
//! but it would wait for a worker nobody registered or end in nothing, so
//! the client does not offer what cannot be honoured. Whether one of those workers was heard lately is said beside
//! the kind: a request made while none is online waits, and the client can
//! say so rather than let it wait unexplained.
//!
//! When a worker last called is kept in this process's memory and nowhere
//! else. The registry's `last_seen_at` is its last `hello`, said once when it
//! starts; a worker at work claims and heartbeats, and writing each of those
//! calls down would take the writer's turn for a hint. A restart forgets who
//! was heard: every worker reads as offline until its next call, which a
//! waiting one makes within a claim's wait. What is kept is who called in the
//! last five minutes and nobody else, so it is as large as the workers at
//! work and no larger.

use serde::Serialize;
use sqlx::Row;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{parse_id, OFFERED_JOB_KINDS};
use crate::services::{now_ms, DomainServices, ServiceError};

/// How long after a worker was last heard it still counts as online. A
/// worker that waits for work calls at least every claim wait, well inside
/// this.
const WORKER_ONLINE: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// When each worker last called with its token, in epoch milliseconds.
#[derive(Default)]
pub(in crate::services) struct WorkersHeard(std::sync::Mutex<std::collections::HashMap<Uuid, i64>>);

impl WorkersHeard {
    /// Notes that `worker` called at `now`, and forgets every worker not
    /// heard for as long as one counts as online: such a sighting says
    /// nothing any more, and a worker deleted since would otherwise be kept
    /// for as long as the server runs.
    pub(in crate::services) fn heard(&self, worker: Uuid, now: i64) {
        let oldest = now - WORKER_ONLINE.as_millis() as i64;
        let mut heard = self.0.lock().unwrap_or_else(|held| held.into_inner());
        heard.retain(|_, at| *at >= oldest);
        heard.insert(worker, now);
    }

    /// Whether `worker` called at `since` or later.
    fn heard_since(&self, worker: Uuid, since: i64) -> bool {
        let heard = self.0.lock().unwrap_or_else(|held| held.into_inner());
        heard.get(&worker).is_some_and(|&at| at >= since)
    }
}

/// What the caller may ask for, library by library.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RequestCapabilities {
    /// Every library the caller belongs to, the ones that offer nothing
    /// included.
    pub libraries: Vec<LibraryRequestKinds>,
}

/// The job kinds a member may ask one library for.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LibraryRequestKinds {
    pub library_id: Uuid,
    /// Empty where nothing can be asked for.
    pub job_kinds: Vec<RequestableKind>,
}

/// A kind a library takes requests of, and that a worker could fetch and
/// deliver there.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RequestableKind {
    /// Such as `acquire.release`.
    pub kind: String,
    /// Whether a worker that could take it was heard in the last five
    /// minutes. A request made while none is waits until one comes back.
    pub worker_online: bool,
}

impl DomainServices {
    /// The kinds the caller may ask each of their libraries for. With the
    /// worker contract off (`WAVEFLOW_WORKERS`), no worker can take anything
    /// and every library offers nothing.
    pub async fn request_capabilities(
        &self,
        user_id: Uuid,
        workers_on: bool,
    ) -> Result<RequestCapabilities, ServiceError> {
        let rows = sqlx::query(
            "SELECT m.library_id, p.kind, w.id AS worker_id \
             FROM library_member m \
             JOIN account a ON a.id = m.user_id AND a.disabled = 0 \
             LEFT JOIN library_job_policy p \
               ON p.library_id = m.library_id AND p.policy <> 'off' \
             LEFT JOIN library l \
               ON l.id = p.library_id AND l.accepts_uploads = 1 \
             LEFT JOIN library_worker_grant g \
               ON g.library_id = l.id \
              AND EXISTS (SELECT 1 FROM json_each(g.capabilities_json) c \
                          WHERE c.value = 'job:' || p.kind) \
              AND EXISTS (SELECT 1 FROM json_each(g.capabilities_json) c \
                          WHERE c.value = 'library:deliver') \
             LEFT JOIN worker w \
               ON w.id = g.worker_id AND w.disabled = 0 AND w.token_greeted = 1 \
              AND EXISTS (SELECT 1 FROM json_each(w.capabilities_json) d \
                          WHERE d.value = 'job:' || p.kind) \
              AND EXISTS (SELECT 1 FROM json_each(w.capabilities_json) d \
                          WHERE d.value = 'library:deliver') \
             WHERE m.user_id = ? \
             ORDER BY m.library_id, p.kind",
        )
        .bind(user_id.to_string())
        .fetch_all(self.db.pool())
        .await?;
        let heard_since = now_ms() - WORKER_ONLINE.as_millis() as i64;
        let mut libraries: Vec<LibraryRequestKinds> = Vec::new();
        for row in rows {
            let library_id = parse_id(&row.try_get::<String, _>("library_id")?)?;
            if libraries.last().map(|library| library.library_id) != Some(library_id) {
                libraries.push(LibraryRequestKinds {
                    library_id,
                    job_kinds: Vec::new(),
                });
            }
            // One row for each worker that could take the kind, or one row
            // without a worker, or without a kind, where there is none.
            let (Some(kind), Some(worker)) = (
                row.try_get::<Option<String>, _>("kind")?,
                row.try_get::<Option<String>, _>("worker_id")?,
            ) else {
                continue;
            };
            if !workers_on || !OFFERED_JOB_KINDS.contains(&kind.as_str()) {
                continue;
            }
            let online = self
                .workers_heard
                .heard_since(parse_id(&worker)?, heard_since);
            let Some(library) = libraries.last_mut() else {
                continue;
            };
            match library.job_kinds.last_mut() {
                Some(listed) if listed.kind == kind => listed.worker_online |= online,
                _ => library.job_kinds.push(RequestableKind {
                    kind,
                    worker_online: online,
                }),
            }
        }
        Ok(RequestCapabilities { libraries })
    }
}

#[cfg(test)]
mod tests;
