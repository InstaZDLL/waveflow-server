//! Completing the library from MusicBrainz (RFC-032): the client the
//! enrichment pass and the review actions will share.
//!
//! The first step of the RFC places the client and nothing else: no pass runs
//! and nothing is asked. The pass that uses it is the next step's.

use super::*;
use crate::remote::musicbrainz::MusicBrainz;

impl DomainServices {
    /// Places the client built from the operator's settings at boot. Until
    /// then the services hold a disabled one, so a test that never calls this
    /// sends nothing.
    pub fn use_musicbrainz(&self, client: MusicBrainz) {
        *self
            .musicbrainz
            .write()
            .unwrap_or_else(|poison| poison.into_inner()) = client;
    }

    /// The client in use: disabled unless the operator set
    /// `WAVEFLOW_MUSICBRAINZ`. Every caller shares its one pacer.
    pub fn musicbrainz(&self) -> MusicBrainz {
        self.musicbrainz
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
}
