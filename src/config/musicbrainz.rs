//! Completing the library from MusicBrainz (RFC-032 decision 2): whether the
//! instance allows it, which fields it fills, and how long one request may
//! take.

use std::time::Duration;

use super::env::{parse_bool_env, parse_positive_env};

/// The MusicBrainz enrichment.
///
/// **Off by default, and an upgrade leaves it off**: a pass sends a library's
/// album titles and artist names to a third party, one request a second, for
/// as long as the library takes, and nothing of the kind happens until an
/// operator says so — the rule the metadata, lyrics and radio settings follow.
/// The switch allows the feature on the instance; whether a library's titles
/// are sent is still its owner's call (`library.enrich`, off by default).
///
/// It is its own switch rather than a provider in
/// `WAVEFLOW_METADATA_PROVIDERS`: that list orders sources for one artist's
/// page, asked when someone opens it, while this walks the whole library on
/// its own. Agreeing to one is not agreeing to the other.
#[derive(Debug, Clone, Copy)]
pub struct MusicBrainzSettings {
    /// `WAVEFLOW_MUSICBRAINZ`, off by default.
    pub enabled: bool,
    /// `WAVEFLOW_MUSICBRAINZ_FIELDS`: which fields are filled. All four by
    /// default.
    pub fields: MusicBrainzFields,
    /// `WAVEFLOW_MUSICBRAINZ_AUTO_APPLY`: whether a match that leaves no doubt
    /// is applied without asking. Off by default: it then waits for an owner or
    /// a manager of the library, as a doubtful one does.
    pub auto_apply: bool,
    /// `WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS`: how long one request may
    /// take, fifteen seconds by default and at most
    /// [`Self::MAX_REQUEST_TIMEOUT`].
    pub request_timeout: Duration,
}

/// Which fields a match may fill, read from `WAVEFLOW_MUSICBRAINZ_FIELDS`, a
/// comma-separated subset of `genres,dates,covers,credits`. A field left out
/// is never written, by a pass or by a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicBrainzFields {
    pub genres: bool,
    pub dates: bool,
    pub covers: bool,
    pub credits: bool,
}

impl MusicBrainzFields {
    /// Every field: the default.
    pub const ALL: Self = Self {
        genres: true,
        dates: true,
        covers: true,
        credits: true,
    };

    /// Reads the list. Unset or empty is every field, as the setting's
    /// default; an unknown name and a name given twice refuse to boot, since
    /// a server enriching other fields than its operator wrote is the silent
    /// failure a setting must not have. Turning every field off is turning
    /// the switch off, which `WAVEFLOW_MUSICBRAINZ` already does.
    pub(super) fn parse(list: &str) -> anyhow::Result<Self> {
        let names: Vec<&str> = list
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        if names.is_empty() {
            return Ok(Self::ALL);
        }
        let mut fields = Self {
            genres: false,
            dates: false,
            covers: false,
            credits: false,
        };
        for name in names {
            let field = match name {
                "genres" => &mut fields.genres,
                "dates" => &mut fields.dates,
                "covers" => &mut fields.covers,
                "credits" => &mut fields.credits,
                _ => anyhow::bail!("invalid WAVEFLOW_MUSICBRAINZ_FIELDS entry {name:?}"),
            };
            if *field {
                anyhow::bail!("WAVEFLOW_MUSICBRAINZ_FIELDS names {name:?} twice");
            }
            *field = true;
        }
        Ok(fields)
    }

    /// The variable as the environment gave it. Unset is the default; a value
    /// that is not UTF-8 is refused rather than read as unset, which would
    /// widen an operator's narrowed list to every field.
    pub(super) fn from_env(value: Result<String, std::env::VarError>) -> anyhow::Result<Self> {
        match value {
            Ok(list) => Self::parse(&list),
            Err(std::env::VarError::NotPresent) => Ok(Self::ALL),
            Err(std::env::VarError::NotUnicode(_)) => {
                anyhow::bail!("invalid WAVEFLOW_MUSICBRAINZ_FIELDS: not UTF-8")
            }
        }
    }
}

impl MusicBrainzSettings {
    /// The longest [`Self::request_timeout`] accepted: two minutes, the bound
    /// the radio directory's timeout has, for the same reason.
    pub const MAX_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

    /// The enrichment switched off — what a server that is merely upgraded
    /// runs.
    pub fn off() -> Self {
        Self {
            enabled: false,
            fields: MusicBrainzFields::ALL,
            auto_apply: false,
            request_timeout: Duration::from_secs(15),
        }
    }

    /// Refuses a request timeout of zero or past [`Self::MAX_REQUEST_TIMEOUT`].
    /// Asked of the environment at boot and of any settings the client is
    /// built from.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.request_timeout.is_zero() && self.request_timeout <= Self::MAX_REQUEST_TIMEOUT,
            "invalid WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS: between 1 and {} seconds",
            Self::MAX_REQUEST_TIMEOUT.as_secs()
        );
        Ok(())
    }
}

/// Reads the enrichment's settings.
pub(super) fn parse_musicbrainz_settings() -> anyhow::Result<MusicBrainzSettings> {
    let defaults = MusicBrainzSettings::off();
    let settings = MusicBrainzSettings {
        enabled: parse_bool_env("WAVEFLOW_MUSICBRAINZ", defaults.enabled)?,
        fields: MusicBrainzFields::from_env(std::env::var("WAVEFLOW_MUSICBRAINZ_FIELDS"))?,
        auto_apply: parse_bool_env("WAVEFLOW_MUSICBRAINZ_AUTO_APPLY", defaults.auto_apply)?,
        request_timeout: Duration::from_secs(parse_positive_env(
            "WAVEFLOW_MUSICBRAINZ_REQUEST_TIMEOUT_SECS",
            defaults.request_timeout.as_secs(),
        )?),
    };
    settings.validate()?;
    Ok(settings)
}

impl super::Config {
    /// The client the server builds: on whenever `WAVEFLOW_MUSICBRAINZ` or
    /// `WAVEFLOW_WORKERS` is, since approving a worker's job reads its edition
    /// from MusicBrainz (RFC-033, step 3). RFC-032's pass answers to
    /// [`Self::musicbrainz`]'s own switch, never to this one.
    pub fn musicbrainz_client(&self) -> MusicBrainzSettings {
        MusicBrainzSettings {
            enabled: self.musicbrainz.enabled || self.workers.enabled,
            ..self.musicbrainz
        }
    }
}
