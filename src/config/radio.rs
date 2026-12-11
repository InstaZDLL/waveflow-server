//! The internet radio directory: stations found on radio-browser.info rather
//! than typed.

use std::time::Duration;

use super::env::{parse_bool_env, parse_positive_env};

/// The radio directory.
///
/// **Off by default, and an upgrade leaves it off**: browsing it is the server
/// contacting a host nobody here runs, with what a member searched for, and
/// nothing of the kind happens until an operator says so — the rule the
/// metadata, lyrics and podcast settings follow. Off, the directory's routes
/// answer that it is off and nothing is asked; the stations already added stay
/// in their accounts' lists, since they are ordinary stations.
#[derive(Debug, Clone, Copy)]
pub struct RadioDirectorySettings {
    /// `WAVEFLOW_RADIO_DIRECTORY`, off by default.
    pub enabled: bool,
    /// `WAVEFLOW_RADIO_DIRECTORY_CACHE_MINUTES`: how long an answer is kept,
    /// so a list scrolled back and forth asks nothing again. Thirty minutes by
    /// default.
    pub cache_ttl: Duration,
    /// `WAVEFLOW_RADIO_DIRECTORY_REQUEST_TIMEOUT_SECS`: how long one request
    /// may take, ten seconds by default.
    pub request_timeout: Duration,
}

impl RadioDirectorySettings {
    /// The directory switched off — what a server that is merely upgraded runs.
    pub fn off() -> Self {
        Self {
            enabled: false,
            cache_ttl: Duration::from_secs(30 * 60),
            request_timeout: Duration::from_secs(10),
        }
    }

    /// The longest one question to the directory may take, every host tried
    /// and the wait for a turn included: twice [`Self::request_timeout`]. A
    /// route that asks the directory allows this much on top of its ordinary
    /// budget, so the last host is not cut off while it answers.
    pub fn ask_budget(&self) -> Duration {
        self.request_timeout.saturating_mul(2)
    }
}

/// Reads the directory's settings. A bound of zero refuses to start, as the
/// other bounds do.
pub(super) fn parse_radio_directory_settings() -> anyhow::Result<RadioDirectorySettings> {
    let defaults = RadioDirectorySettings::off();
    let minutes: u64 = parse_positive_env(
        "WAVEFLOW_RADIO_DIRECTORY_CACHE_MINUTES",
        defaults.cache_ttl.as_secs() / 60,
    )?;
    let minutes = minutes.checked_mul(60).ok_or_else(|| {
        anyhow::anyhow!("invalid WAVEFLOW_RADIO_DIRECTORY_CACHE_MINUTES: too large")
    })?;
    Ok(RadioDirectorySettings {
        enabled: parse_bool_env("WAVEFLOW_RADIO_DIRECTORY", defaults.enabled)?,
        cache_ttl: Duration::from_secs(minutes),
        request_timeout: Duration::from_secs(parse_positive_env(
            "WAVEFLOW_RADIO_DIRECTORY_REQUEST_TIMEOUT_SECS",
            defaults.request_timeout.as_secs(),
        )?),
    })
}
