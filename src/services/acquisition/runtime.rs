//! The worker client: search, release details and covers, all through the
//! operator's worker. The client never learns the worker's address or token.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::body::Bytes;
use rand::{rngs::SysRng, TryRng};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{
    auth::authentication::now_ms,
    config::{AcquisitionQuality, AcquisitionSettings},
    remote::outbound,
    services::ServiceError,
};

use super::model::{AcquisitionQualityState, AcquisitionReleaseDetail, AcquisitionReleaseGroup};

/// Metadata calls a person may make in a minute. The worker caches its own
/// answers, but a client cannot use the cache as a reason to ask without end.
const METADATA_LIMIT: u32 = 30;
const WINDOW: Duration = Duration::from_secs(60);
const MAX_QUERY_CHARS: usize = 200;
const MAX_ANSWER_BYTES: usize = 4 * 1024 * 1024;
const MAX_COVER_BYTES: usize = 8 * 1024 * 1024;
/// A cover link is handed to an `<img>` in the search results; it has to
/// outlive a person reading the page, and little more.
const COVER_URL_TTL_MS: i64 = 15 * 60 * 1000;
const COVER_KEY_BYTES: usize = 32;
const SHA256_BLOCK_BYTES: usize = 64;

#[derive(Debug)]
struct Window {
    started: Instant,
    count: u32,
}

#[derive(Debug, Default)]
struct Rate {
    windows: HashMap<Uuid, Window>,
}

impl Rate {
    fn allow(&mut self, actor: Uuid) -> bool {
        let now = Instant::now();
        if self.windows.len() > 1024 {
            self.windows
                .retain(|_, window| now.duration_since(window.started) < WINDOW);
        }
        match self.windows.get_mut(&actor) {
            Some(window) if now.duration_since(window.started) < WINDOW => {
                if window.count >= METADATA_LIMIT {
                    false
                } else {
                    window.count += 1;
                    true
                }
            }
            Some(window) => {
                *window = Window {
                    started: now,
                    count: 1,
                };
                true
            }
            None => {
                self.windows.insert(
                    actor,
                    Window {
                        started: now,
                        count: 1,
                    },
                );
                true
            }
        }
    }
}

/// The worker-backed part of acquisition. Cheap to clone; every clone shares
/// the rate windows and the HTTP connection pool.
#[derive(Clone)]
pub struct AcquisitionRuntime {
    settings: Arc<AcquisitionSettings>,
    http: reqwest::Client,
    rate: Arc<Mutex<Rate>>,
    /// Signs the short-lived cover links the browser loads without a bearer.
    /// Regenerated on every start, so an old link dies with the process even
    /// before its own expiry.
    cover_key: [u8; COVER_KEY_BYTES],
}

#[derive(Debug, Deserialize)]
struct WorkerReleaseGroup {
    mbid: String,
    title: String,
    artist: String,
    #[serde(default)]
    year: Option<i32>,
    #[serde(default)]
    kind: Option<String>,
}

impl AcquisitionRuntime {
    pub fn new(settings: AcquisitionSettings) -> Self {
        let http = outbound::client(settings.worker_timeout)
            .expect("the outbound client accepts its own timeout");
        let mut cover_key = [0u8; COVER_KEY_BYTES];
        SysRng
            .try_fill_bytes(&mut cover_key)
            .expect("the system CSPRNG must answer for cover links");
        Self {
            settings: Arc::new(settings),
            http,
            rate: Arc::new(Mutex::new(Rate::default())),
            cover_key,
        }
    }

    /// The path an `<img>` can load without a bearer. It carries an expiry
    /// and a keyed digest, so it is not a public door to the worker.
    fn cover_path(&self, mbid: &str) -> String {
        let mbid = canonical_mbid(mbid).unwrap_or_else(|_| mbid.to_owned());
        let expires = now_ms().saturating_add(COVER_URL_TTL_MS);
        let signature = hex::encode(cover_mac(&self.cover_key, &mbid, expires));
        format!("/api/v2/acquisition/releases/{mbid}/cover?expires={expires}&signature={signature}")
    }

    pub fn cover_signature_valid(&self, mbid: &str, expires: i64, signature: &str) -> bool {
        if expires < now_ms() {
            return false;
        }
        let Ok(mbid) = canonical_mbid(mbid) else {
            return false;
        };
        let expected = hex::encode(cover_mac(&self.cover_key, &mbid, expires));
        expected.as_bytes().ct_eq(signature.as_bytes()).into()
    }

    pub fn settings(&self) -> &AcquisitionSettings {
        &self.settings
    }

    pub fn quality_state(&self) -> AcquisitionQualityState {
        AcquisitionQualityState {
            default_quality: self.settings.default_quality,
            quality_locked: self.settings.quality_locked,
            enabled: self.settings.enabled,
            profiles: AcquisitionQuality::ALL,
        }
    }

    fn worker(&self) -> Result<(&str, &str), ServiceError> {
        if !self.settings.enabled {
            return Err(ServiceError::Unavailable);
        }
        match (
            self.settings.worker_url.as_deref(),
            self.settings.worker_token.as_deref(),
        ) {
            (Some(url), Some(token)) => Ok((url, token)),
            _ => Err(ServiceError::Unavailable),
        }
    }

    async fn allow(&self, actor: Uuid) -> Result<(), ServiceError> {
        if self.rate.lock().await.allow(actor) {
            Ok(())
        } else {
            Err(ServiceError::Busy)
        }
    }

    pub async fn search(
        &self,
        actor: Uuid,
        query: &str,
    ) -> Result<Vec<AcquisitionReleaseGroup>, ServiceError> {
        let (base, token) = self.worker()?;
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(ServiceError::Invalid);
        }
        self.allow(actor).await?;

        let response = self
            .http
            .get(format!("{base}/search"))
            .query(&[("q", query)])
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        let status = response.status();
        if !status.is_success() {
            return match status.as_u16() {
                404 => Ok(Vec::new()),
                429 => Err(ServiceError::Busy),
                _ => Err(ServiceError::Unavailable),
            };
        }
        let body = outbound::read_bounded_body(response, MAX_ANSWER_BYTES)
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        let groups: Vec<WorkerReleaseGroup> =
            serde_json::from_slice(&body).map_err(|_| ServiceError::Unavailable)?;
        Ok(groups
            .into_iter()
            .map(|group| {
                let cover_url = self.cover_path(&group.mbid);
                AcquisitionReleaseGroup {
                    mbid: group.mbid,
                    title: group.title,
                    artist: group.artist,
                    year: group.year,
                    kind: group.kind,
                    cover_url,
                }
            })
            .collect())
    }

    pub async fn release(
        &self,
        actor: Uuid,
        mbid: &str,
    ) -> Result<AcquisitionReleaseDetail, ServiceError> {
        let (base, token) = self.worker()?;
        let mbid = canonical_mbid(mbid)?;
        self.allow(actor).await?;

        let response = self
            .http
            .get(format!("{base}/release"))
            .query(&[("mbid", mbid.as_str())])
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Err(ServiceError::NotFound);
        }
        if !status.is_success() {
            return match status.as_u16() {
                429 => Err(ServiceError::Busy),
                _ => Err(ServiceError::Unavailable),
            };
        }
        let body = outbound::read_bounded_body(response, MAX_ANSWER_BYTES)
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        let mut detail: AcquisitionReleaseDetail =
            serde_json::from_slice(&body).map_err(|_| ServiceError::Unavailable)?;
        detail.cover_url = self.cover_path(&detail.mbid);
        Ok(detail)
    }

    pub async fn cover(
        &self,
        mbid: &str,
        client_ip: Option<&str>,
    ) -> Result<(String, Bytes), ServiceError> {
        let (base, token) = self.worker()?;
        let mbid = canonical_mbid(mbid)?;
        let mut request = self
            .http
            .get(format!("{base}/cover"))
            .query(&[("mbid", mbid.as_str())])
            .bearer_auth(token);
        if let Some(ip) = client_ip {
            request = request.header("x-real-ip", ip);
        }
        let response = request
            .send()
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Err(ServiceError::NotFound);
        }
        if !status.is_success() {
            return match status.as_u16() {
                429 => Err(ServiceError::Busy),
                _ => Err(ServiceError::Unavailable),
            };
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_owned();
        let body = outbound::read_bounded_body(response, MAX_COVER_BYTES)
            .await
            .map_err(|_| ServiceError::Unavailable)?;
        Ok((content_type, Bytes::from(body)))
    }
}

/// HMAC-SHA256 over a release id and its expiry. `sha2` is already in the
/// tree and a keyed digest is all this needs; no second MAC dependency.
fn cover_mac(key: &[u8], mbid: &str, expires: i64) -> [u8; 32] {
    let mut block = [0u8; SHA256_BLOCK_BYTES];
    if key.len() > SHA256_BLOCK_BYTES {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Sha256::new();
    inner.update(block.map(|byte| byte ^ 0x36));
    inner.update(mbid.as_bytes());
    inner.update(b"\0");
    inner.update(expires.to_le_bytes());

    let mut outer = Sha256::new();
    outer.update(block.map(|byte| byte ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// A MusicBrainz id, in the canonical lower-case hyphenated form. The worker
/// builds a URL from it, so a string that is not a UUID never reaches it.
fn canonical_mbid(value: &str) -> Result<String, ServiceError> {
    Uuid::parse_str(value.trim())
        .map(|id| id.hyphenated().to_string())
        .map_err(|_| ServiceError::Invalid)
}
