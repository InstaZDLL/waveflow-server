//! Artwork fetched from another host: the cover a podcast feed names, and the
//! image an account gives a radio station (RFC-025, amended).
//!
//! The web client cannot show either from where it lives. RFC-019's
//! Content-Security-Policy keeps `img-src` to this origin, and an image loaded
//! from the feed's host would hand that host the address of every listener. So
//! the server fetches it once, through [`crate::remote::portrait::fetch_followed`],
//! stores the bytes in the artwork store beside the scanned covers, and every
//! surface hands out the hash — never the address it came from.
//!
//! **Network and file I/O never hold the writer gate.** The image is fetched
//! and written to the store first; the row naming it is written under the
//! gate, in the caller's transaction, by [`record_artwork`].
//!
//! **Nothing about a fetch is logged but a verdict.** A private feed's cover
//! can carry its subscriber's token as readily as the feed, and a station's
//! image is whatever an account typed.

use super::*;

/// How many station images one account may have fetched in an hour.
///
/// A station image is the one fetch any account can ask for, so it is the one
/// that needs a bound beyond "fetched once per address": without one, an
/// account editing a station in a loop with a new address each time would
/// have the server download up to 10 MiB per request. Ten an hour is far
/// above what a person setting up their stations does, and caps the worst
/// case at 100 MiB an hour per account, which the sweep then collects.
pub const STATION_IMAGE_FETCHES_PER_HOUR: u32 = 10;

const BUDGET_WINDOW_MS: i64 = 60 * 60 * 1000;

/// A budget of requests to another host, per account, over an hour or a
/// minute. In memory: a restart refills it, which costs at most one more
/// window's worth.
///
/// **The window slides.** Each request is counted for a window from its own
/// moment, so no stretch of that length ever holds more than the budget. A
/// window that started at the first request and emptied whole let twice the
/// budget through around its end.
#[derive(Clone)]
pub(super) struct FetchBudget {
    per_window: u32,
    window_ms: i64,
    spent: Arc<dashmap::DashMap<Uuid, std::collections::VecDeque<i64>>>,
}

impl Default for FetchBudget {
    /// The station images' budget.
    fn default() -> Self {
        Self::per_hour(STATION_IMAGE_FETCHES_PER_HOUR)
    }
}

impl FetchBudget {
    /// A budget of `per_hour` requests an hour for each account.
    pub(super) fn per_hour(per_hour: u32) -> Self {
        Self {
            per_window: per_hour,
            window_ms: BUDGET_WINDOW_MS,
            spent: Arc::default(),
        }
    }

    /// A budget of `per_minute` requests a minute for each account.
    pub(super) fn per_minute(per_minute: u32) -> Self {
        Self {
            per_window: per_minute,
            window_ms: 60 * 1000,
            spent: Arc::default(),
        }
    }

    /// Whether `account` may start one more fetch at `now`, counting it if so.
    pub(super) fn take(&self, account: Uuid, now: i64) -> bool {
        let mut spent = self.spent.entry(account).or_default();
        while spent
            .front()
            .is_some_and(|at| now.saturating_sub(*at) >= self.window_ms)
        {
            spent.pop_front();
        }
        if spent.len() >= self.per_window as usize {
            return false;
        }
        spent.push_back(now);
        true
    }

    /// Gives back the request `account` took at `at`: it was refused further
    /// on before anybody was contacted, so it is not one to count.
    ///
    /// The one taken at `at`, not the last one taken: of two requests of one
    /// account that overlap, the older may be the one refused, and taking
    /// the newer away would leave the request that did go out counted from
    /// the older's moment, and the window open again too soon. One whose
    /// window is over has left already, and nothing is taken away for it.
    pub(super) fn give_back(&self, account: Uuid, at: i64) {
        if let Some(mut spent) = self.spent.get_mut(&account) {
            if let Some(index) = spent.iter().position(|taken| *taken == at) {
                spent.remove(index);
            }
        }
    }
}

/// An image fetched and written to the store, not yet named by a row.
#[derive(Debug, Clone)]
pub(super) struct FetchedArtwork {
    pub(super) hash: String,
    pub(super) format: &'static str,
    pub(super) byte_size: i64,
}

impl DomainServices {
    /// Fetches the image at `url` and puts it in the artwork store.
    ///
    /// `None` when remote artwork is switched off, when the address is not one
    /// the rules admit, when the answer is not an image within the ceiling, or
    /// when the store cannot be written. Each is logged as a verdict, under
    /// `subject` (`podcast cover` or `station image`), and nothing is kept: the
    /// caller tries again on the next refresh or the next save.
    pub(super) async fn fetch_remote_artwork(
        &self,
        url: &str,
        allow_http: bool,
        subject: &'static str,
    ) -> Option<FetchedArtwork> {
        if !self.remote_artwork.enabled {
            return None;
        }
        let Ok(parsed) = url::Url::parse(url) else {
            tracing::warn!(subject, reason = "unparsable", "remote artwork not fetched");
            return None;
        };
        let policy = crate::remote::podcast::FetchPolicy {
            addresses: self.remote_artwork.addresses,
            allow_http,
            timeout: self.remote_artwork.timeout,
        };
        let image = match crate::remote::portrait::fetch_followed(&parsed, policy).await {
            Ok(image) => image,
            Err(refusal) => {
                tracing::warn!(subject, reason = %refusal, "remote artwork not fetched");
                return None;
            }
        };
        if let Err(error) = crate::remote::portrait::store(&self.artwork_dir, &image).await {
            tracing::warn!(subject, %error, "remote artwork could not be stored");
            return None;
        }
        Some(FetchedArtwork {
            byte_size: i64::try_from(image.bytes.len()).unwrap_or(i64::MAX),
            hash: image.hash,
            format: image.format,
        })
    }

    /// Whether the file behind an `artwork` row is in the store.
    ///
    /// Asked before an unchanged address is trusted to have its cover: the
    /// sweep's window (see `artwork.rs`) can carry off a file whose row was
    /// written an instant later, and a cover from another host, unlike a
    /// scanned one, has no scan to write it back. Re-fetching is the repair.
    pub(super) async fn artwork_file_present(&self, hash: &str) -> bool {
        let format: Option<String> = sqlx::query_scalar("SELECT format FROM artwork WHERE hash=?")
            .bind(hash)
            .fetch_optional(self.db.pool())
            .await
            .ok()
            .flatten();
        let Some(format) = format else {
            return false;
        };
        tokio::fs::try_exists(self.artwork_dir.join(format!("{hash}.{format}")))
            .await
            .unwrap_or(false)
    }
}

/// The `artwork` row for a fetched image, in the transaction that names it,
/// so the sweep never sees the row unreferenced.
pub(super) async fn record_artwork(
    tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
    artwork: &FetchedArtwork,
    source: &'static str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO artwork (hash, format, source, byte_size, created_at) \
         VALUES (?, ?, ?, ?, ?) ON CONFLICT (hash) DO NOTHING",
    )
    .bind(&artwork.hash)
    .bind(artwork.format)
    .bind(source)
    .bind(artwork.byte_size)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
