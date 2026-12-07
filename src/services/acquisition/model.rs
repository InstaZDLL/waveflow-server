//! The public shapes of an acquisition request and its queue.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::config::AcquisitionQuality;

/// Where a request is in its life. The worker may move an approved request to
/// `acquiring`, `importing`, `completed`, `not_found` or `failed`; only an
/// owner/manager or administrator moves it to `approved` or `refused`, and
/// only the requester (or one of them) cancels it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AcquisitionStatus {
    Pending,
    Approved,
    Acquiring,
    Importing,
    Completed,
    NotFound,
    Failed,
    Refused,
    Cancelled,
}

impl AcquisitionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Acquiring => "acquiring",
            Self::Importing => "importing",
            Self::Completed => "completed",
            Self::NotFound => "not_found",
            Self::Failed => "failed",
            Self::Refused => "refused",
            Self::Cancelled => "cancelled",
        }
    }

    /// Whether a second request for the same release in the same library is a
    /// duplicate rather than a new intention.
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Pending | Self::Approved | Self::Acquiring | Self::Importing
        )
    }

    pub fn is_decided(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::NotFound | Self::Failed | Self::Refused | Self::Cancelled
        )
    }
}

impl std::str::FromStr for AcquisitionStatus {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "acquiring" => Ok(Self::Acquiring),
            "importing" => Ok(Self::Importing),
            "completed" => Ok(Self::Completed),
            "not_found" => Ok(Self::NotFound),
            "failed" => Ok(Self::Failed),
            "refused" => Ok(Self::Refused),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(()),
        }
    }
}

/// One release group as the search returns it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AcquisitionReleaseGroup {
    pub mbid: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    /// A short-lived, signed path the browser can load without a bearer.
    pub cover_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AcquisitionTrack {
    pub position: i32,
    pub title: String,
    pub length_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AcquisitionReleaseDetail {
    pub mbid: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub kind: Option<String>,
    pub tracks: Vec<AcquisitionTrack>,
    /// Filled by the server; the worker does not sign cover links.
    #[serde(default)]
    pub cover_url: String,
}

/// A request as its owner, a library's managers and an administrator see it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AcquisitionRequestItem {
    pub id: Uuid,
    pub library_id: Uuid,
    pub library_name: String,
    pub requested_by: String,
    pub decided_by: Option<String>,
    pub release_group_mbid: Option<String>,
    pub artist: String,
    pub title: String,
    pub year: Option<i32>,
    pub requested_quality: AcquisitionQuality,
    pub quality: Option<AcquisitionQuality>,
    pub status: AcquisitionStatus,
    pub error_code: Option<String>,
    pub error_detail: Option<String>,
    pub progress_bytes: Option<i64>,
    pub total_bytes: Option<i64>,
    pub scan_id: Option<Uuid>,
    pub created_at: i64,
    pub updated_at: i64,
    pub decided_at: Option<i64>,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AcquisitionRequests {
    pub total: i64,
    pub requests: Vec<AcquisitionRequestItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateAcquisitionRequest {
    pub library_id: Uuid,
    /// The MusicBrainz release group the search returned.
    pub mbid: String,
    /// The quality the requester would like. Omitted, the deployment's
    /// default is used; a locked deployment refuses anything else.
    #[serde(default)]
    pub requested_quality: Option<AcquisitionQuality>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ApproveAcquisitionRequest {
    /// The quality the approver chooses. Omitted, the requester's choice is
    /// accepted.
    #[serde(default)]
    pub quality: Option<AcquisitionQuality>,
}

#[derive(Debug, Deserialize)]
pub struct AcquisitionQuery {
    #[serde(default)]
    pub status: Option<AcquisitionStatus>,
    #[serde(default)]
    pub library_id: Option<Uuid>,
    /// Every library's queue, for an instance administrator. Without it the
    /// answer is the caller's own rows, even for an administrator.
    #[serde(default)]
    pub all: bool,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AcquisitionQualityState {
    pub default_quality: AcquisitionQuality,
    pub quality_locked: bool,
    pub enabled: bool,
    pub profiles: [AcquisitionQuality; 4],
}
