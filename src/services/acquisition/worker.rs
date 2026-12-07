//! What the server hands a worker and what a worker reports back.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::config::AcquisitionQuality;

use super::model::AcquisitionStatus;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AcquisitionWorkerJob {
    pub id: Uuid,
    pub library_id: Uuid,
    /// Where the worker files the finished release. The server scans this
    /// library once the worker reports `completed`.
    pub library_root: String,
    pub release_group_mbid: Option<String>,
    pub artist: String,
    pub title: String,
    pub year: Option<i32>,
    pub quality: AcquisitionQuality,
    pub lease_seconds: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerClaim {
    pub worker_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerHeartbeat {
    /// The worker that claimed the job.
    pub worker_id: String,
    /// Bytes transferred so far, when the downloader reports them.
    #[serde(default)]
    pub progress_bytes: Option<i64>,
    /// The release's total size in bytes, when known.
    #[serde(default)]
    pub total_bytes: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerStatus {
    /// The worker that claimed the job.
    pub worker_id: String,
    /// `acquiring`, `importing`, `completed`, `not_found` or `failed`.
    pub status: AcquisitionStatus,
    #[serde(default)]
    pub progress_bytes: Option<i64>,
    #[serde(default)]
    pub total_bytes: Option<i64>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub error_detail: Option<String>,
    /// Paths relative to the library root, for the record. The server reads
    /// them back as a status trail, not as instructions.
    #[serde(default)]
    pub imported_paths: Vec<String>,
}
