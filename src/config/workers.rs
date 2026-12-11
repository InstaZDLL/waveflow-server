//! External workers (RFC-033): programs an operator runs beside the server,
//! which call it for work it does not do itself.

use super::env::parse_bool_env;

/// The worker contract.
///
/// **Off by default, and an upgrade leaves it off** (RFC-033 decision 10).
/// Off, the routes a worker calls are not mounted, so they answer the JSON
/// `404` of an unknown path. The registry an administrator keeps stays
/// readable and editable either way: registering a worker before turning the
/// contract on is preparing it, and lets nothing in.
#[derive(Debug, Clone, Copy)]
pub struct WorkerSettings {
    /// `WAVEFLOW_WORKERS`, off by default.
    pub enabled: bool,
}

impl WorkerSettings {
    /// The contract switched off — what a server that is merely upgraded runs.
    pub fn off() -> Self {
        Self { enabled: false }
    }
}

/// Reads the worker settings.
pub(super) fn parse_worker_settings() -> anyhow::Result<WorkerSettings> {
    Ok(WorkerSettings {
        enabled: parse_bool_env("WAVEFLOW_WORKERS", WorkerSettings::off().enabled)?,
    })
}
