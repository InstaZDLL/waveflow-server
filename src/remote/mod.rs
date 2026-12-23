//! Everything that talks to another host: the outbound HTTP client, metadata
//! enrichment and the portraits it fetches, LRCLIB lyrics, podcast feeds and
//! the scrobbling adapters, the update check's manifest (RFC-028), the
//! radio-browser.info directory, and MusicBrainz (RFC-032).

pub mod enrichment;
pub mod lrclib;
pub mod musicbrainz;
pub mod outbound;
pub mod podcast;
pub mod podcast_directory;
pub mod portrait;
pub mod radio_browser;
pub mod scrobblers;
pub mod update_check;
