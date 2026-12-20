//! Covers from the Cover Art Archive (RFC-032 decision 7).
//!
//! The archive answers a cover with a redirect to `archive.org`, which the
//! outbound client does not follow. So the image goes through
//! [`crate::remote::portrait::fetch_among`]: https only, each redirect
//! followed by hand, every hop's host on the allowlist below and its address
//! checked and pinned, and what comes back an image the artwork store knows,
//! under its size ceiling.
//!
//! One request is one slot of the pacer MusicBrainz's own requests wait on,
//! and names this server as those do (decision 3): the two services are run
//! by the same people, and count as one.

use std::{sync::Arc, time::Duration};

use waveflow_core::metadata::musicbrainz::{is_mbid, Pacer};

use crate::remote::podcast::FetchPolicy;
use crate::remote::portrait::{fetch_among, AddressPolicy, Portrait, Refusal};

/// The archive's address. A constant: [`super::MusicBrainz::with_base`] is the
/// test suite's seam, and nothing else names another.
pub const COVER_ART_URL: &str = "https://coverartarchive.org";

/// Where a cover's redirects may lead, besides the archive itself: the
/// Internet Archive, which keeps the files, and its storage hosts.
const FILE_HOST: &str = "archive.org";

/// The side asked for, in pixels: what a grid and a player page show.
const SIZE: &str = "front-500";

/// The archive could not be asked, or did not say: the cover may be there,
/// and is asked for again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the cover art archive did not answer")]
pub struct CoverUnanswered;

pub(super) struct CoverArt {
    base: url::Url,
    policy: FetchPolicy,
    pacer: Arc<Pacer>,
}

impl CoverArt {
    pub(super) fn new(
        base: &str,
        addresses: AddressPolicy,
        timeout: Duration,
        pacer: Arc<Pacer>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            base: url::Url::parse(base)
                .map_err(|_| anyhow::anyhow!("the cover art archive's address is not a URL"))?,
            policy: FetchPolicy {
                addresses,
                // Loopback in clear is the test suite's, and the address
                // policy alone opens it.
                allow_http: false,
                timeout,
            },
            pacer,
        })
    }

    pub(super) fn admits(&self, host: &str) -> bool {
        Some(host) == self.base.host_str()
            || host == FILE_HOST
            || host
                .strip_suffix(FILE_HOST)
                .is_some_and(|rest| rest.ends_with('.'))
    }

    /// The front cover of `release`, or its release group's when the pressing
    /// has none. `Ok(None)` when neither has one this server can keep: the
    /// archive knows none, or what it has is no image the artwork store takes.
    pub(super) async fn front(
        &self,
        release: &str,
        group: Option<&str>,
    ) -> Result<Option<Portrait>, CoverUnanswered> {
        if let Some(cover) = self.of("release", release).await? {
            return Ok(Some(cover));
        }
        match group {
            Some(group) => self.of("release-group", group).await,
            None => Ok(None),
        }
    }

    async fn of(&self, kind: &str, id: &str) -> Result<Option<Portrait>, CoverUnanswered> {
        // Into a path: an identifier and nothing else.
        if !is_mbid(id) {
            return Ok(None);
        }
        let url = self
            .base
            .join(&format!("/{kind}/{id}/{SIZE}"))
            .map_err(|_| CoverUnanswered)?;
        self.pacer.wait().await;
        match fetch_among(
            &url,
            self.policy,
            &|host| self.admits(host),
            super::USER_AGENT,
        )
        .await
        {
            Ok(cover) => Ok(Some(cover)),
            // The archive has no such cover, or one this server does not keep.
            Err(Refusal::Status(404) | Refusal::NotAnImage | Refusal::TooLarge) => Ok(None),
            // Anything else is about the way there, and says nothing of it.
            Err(_) => Err(CoverUnanswered),
        }
    }
}
