//! The bytes of one download, from the host to a staging file.

use std::path::Path;

use super::download_progress::Running;
use crate::remote::podcast::{self, FetchPolicy};

/// Streams the answer at `url` into `staging`, at most `ceiling` bytes,
/// answering its size, its BLAKE3 and its first bytes. `running` is told
/// what has arrived as it arrives.
pub(super) async fn write_bounded(
    url: &url::Url,
    policy: FetchPolicy,
    staging: &Path,
    ceiling: u64,
    over: &'static str,
    running: &Running,
) -> Result<(u64, String, Vec<u8>), String> {
    use tokio::io::AsyncWriteExt;

    let mut response = podcast::open(url, policy)
        .await
        .map_err(podcast::FetchError::code)?;
    if response
        .content_length()
        .is_some_and(|length| length > ceiling)
    {
        return Err(over.to_owned());
    }
    let expected = response.content_length();
    running.report(0, expected);
    let mut file = tokio::fs::File::create(staging)
        .await
        .map_err(|_| "unavailable".to_owned())?;
    let mut hasher = blake3::Hasher::new();
    let mut head = Vec::with_capacity(16);
    let mut total: u64 = 0;
    while let Some(chunk) = response.chunk().await.map_err(|_| "unreached".to_owned())? {
        total += chunk.len() as u64;
        if total > ceiling {
            return Err(over.to_owned());
        }
        if head.len() < 16 {
            let take = (16 - head.len()).min(chunk.len());
            head.extend_from_slice(&chunk[..take]);
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|_| "unavailable".to_owned())?;
        running.report(total, expected);
    }
    file.flush().await.map_err(|_| "unavailable".to_owned())?;
    file.sync_all()
        .await
        .map_err(|_| "unavailable".to_owned())?;
    if total == 0 {
        return Err("not_audio".to_owned());
    }
    Ok((total, hasher.finalize().to_hex().to_string(), head))
}
