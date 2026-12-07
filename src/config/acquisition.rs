//! Acquisition requests (RFC-032).
//!
//! **Off by default.** The server owns the request queue and the client API;
//! an operator-provided worker does the searching, downloading and importing.
//! The worker is reached with a token of its own, never a user's bearer, and
//! the stream of a request is stored in SQLite beside the library it targets.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::env::{parse_bool_env, parse_env, parse_positive_env};

/// What an acquired file should become. The worker's vocabulary, kept small
/// and validated here rather than accepting a free-form string.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(non_camel_case_types)]
pub enum AcquisitionQuality {
    /// Keep the downloaded format.
    #[default]
    Source,
    /// Lossless, whatever the source was.
    Flac,
    #[serde(rename = "mp3-320")]
    Mp3_320,
    #[serde(rename = "opus-160")]
    Opus_160,
}

impl AcquisitionQuality {
    pub const ALL: [Self; 4] = [Self::Source, Self::Flac, Self::Mp3_320, Self::Opus_160];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Flac => "flac",
            Self::Mp3_320 => "mp3-320",
            Self::Opus_160 => "opus-160",
        }
    }
}

impl FromStr for AcquisitionQuality {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "source" => Ok(Self::Source),
            "flac" => Ok(Self::Flac),
            "mp3-320" => Ok(Self::Mp3_320),
            "opus-160" => Ok(Self::Opus_160),
            other => anyhow::bail!(
                "invalid acquisition quality {other:?}: expected source, flac, mp3-320 or opus-160"
            ),
        }
    }
}

/// Acquisition settings.
#[derive(Debug, Clone)]
pub struct AcquisitionSettings {
    /// `WAVEFLOW_ACQUISITION_ENABLED`, off by default. The client capability
    /// and every route read this; off, nothing is offered and nothing is
    /// called.
    pub enabled: bool,
    /// `WAVEFLOW_ACQUISITION_WORKER_URL`: the operator's worker origin. Plain
    /// http is accepted only on loopback, since the worker is a local sidecar;
    /// https is accepted anywhere.
    pub worker_url: Option<String>,
    /// `WAVEFLOW_ACQUISITION_WORKER_TOKEN`: the token the server sends to the
    /// worker, and the one the worker presents when it claims and reports a
    /// job. Not a user's bearer and never logged.
    pub worker_token: Option<String>,
    /// `WAVEFLOW_ACQUISITION_QUALITY`, `source` by default: what an approval
    /// uses when it does not choose another quality.
    pub default_quality: AcquisitionQuality,
    /// `WAVEFLOW_ACQUISITION_QUALITY_LOCKED`, off by default: when on, a
    /// request and an approval may not choose a quality other than the default.
    pub quality_locked: bool,
    /// One call to the worker, bounded.
    pub worker_timeout: std::time::Duration,
    /// How long a claimed job stays with a worker before another may take it.
    pub lease: std::time::Duration,
}

impl Default for AcquisitionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            worker_url: None,
            worker_token: None,
            default_quality: AcquisitionQuality::Source,
            quality_locked: false,
            worker_timeout: std::time::Duration::from_secs(30),
            lease: std::time::Duration::from_secs(300),
        }
    }
}

pub(super) fn parse_acquisition_settings() -> anyhow::Result<AcquisitionSettings> {
    let enabled = parse_bool_env("WAVEFLOW_ACQUISITION_ENABLED", false)?;
    let worker_url = std::env::var("WAVEFLOW_ACQUISITION_WORKER_URL")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let worker_token = match std::env::var("WAVEFLOW_ACQUISITION_WORKER_TOKEN")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    {
        Some(token) => Some(token),
        None => match std::env::var("WAVEFLOW_ACQUISITION_WORKER_TOKEN_FILE")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
        {
            Some(path) => {
                let token = std::fs::read_to_string(&path).map_err(|error| {
                    anyhow::anyhow!(
                        "could not read WAVEFLOW_ACQUISITION_WORKER_TOKEN_FILE {path:?}: {error}"
                    )
                })?;
                let token = token.trim().to_owned();
                if token.is_empty() {
                    anyhow::bail!("WAVEFLOW_ACQUISITION_WORKER_TOKEN_FILE {path:?} is empty");
                }
                Some(token)
            }
            None => None,
        },
    };
    let default_quality =
        parse_env::<AcquisitionQuality>("WAVEFLOW_ACQUISITION_QUALITY", "source")?;
    let quality_locked = parse_bool_env("WAVEFLOW_ACQUISITION_QUALITY_LOCKED", false)?;

    let worker_url = match worker_url {
        Some(raw) => {
            let parsed = url::Url::parse(&raw).map_err(|error| {
                anyhow::anyhow!("invalid WAVEFLOW_ACQUISITION_WORKER_URL: {error}")
            })?;
            if !matches!(parsed.scheme(), "http" | "https")
                || !parsed.username().is_empty()
                || parsed.password().is_some()
                || parsed.query().is_some()
                || parsed.fragment().is_some()
                || !matches!(parsed.path(), "" | "/")
            {
                anyhow::bail!(
                    "WAVEFLOW_ACQUISITION_WORKER_URL must be an http(s) origin without credentials, path, query or fragment"
                );
            }
            if parsed.scheme() == "http" && !super::is_loopback(&parsed) {
                anyhow::bail!(
                    "WAVEFLOW_ACQUISITION_WORKER_URL may be plain http only on loopback; use https for a remote worker"
                );
            }
            Some(parsed.origin().ascii_serialization())
        }
        None => None,
    };

    if enabled && (worker_url.is_none() || worker_token.is_none()) {
        anyhow::bail!(
            "WAVEFLOW_ACQUISITION_ENABLED needs WAVEFLOW_ACQUISITION_WORKER_URL and WAVEFLOW_ACQUISITION_WORKER_TOKEN"
        );
    }

    Ok(AcquisitionSettings {
        enabled,
        worker_url,
        worker_token,
        default_quality,
        quality_locked,
        worker_timeout: std::time::Duration::from_secs(parse_positive_env(
            "WAVEFLOW_ACQUISITION_TIMEOUT_SECS",
            30u64,
        )?),
        lease: std::time::Duration::from_secs(parse_positive_env(
            "WAVEFLOW_ACQUISITION_LEASE_SECS",
            300u64,
        )?),
    })
}
