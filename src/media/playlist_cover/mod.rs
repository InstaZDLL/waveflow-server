//! A playlist's cover: one image composed from the covers of its first
//! albums, as the desktop application makes one.
//!
//! **The compositor is a port.** `waveflow_core::smart_playlists::cover` holds
//! the original, behind the core's `sqlite` feature, which this server does
//! not turn on: it would compile the desktop's whole SQLite repository to
//! reach five functions. So the layouts, the canvas, the fit and the gradient
//! below are the core's, copied at `v2.5.0`, and a change there is carried
//! here by hand. What differs is everything around them, because a server is
//! not one person's library:
//!
//! - **Nothing is stored on the playlist.** The desktop writes a `cover_hash`
//!   and regenerates it after every change. Here a public playlist is read by
//!   each account through its own libraries, so the same playlist has as many
//!   covers as it has kinds of reader: one image kept on the row would show a
//!   guest the sleeves of a library it is not a member of. The cover is
//!   composed for the reader who asks, from the covers that reader is shown.
//! - **It is composed when asked for, and kept in the media cache** under a
//!   key made of the covers it holds, so two readers shown the same four share
//!   one file, a playlist whose first tracks change asks for another, and
//!   nothing has to be invalidated. The cache prunes it like an encode; a
//!   cover pruned is composed again.
//! - **A cover is a file somebody put in a library**, of any size: each is
//!   decoded under limits and cut down before the next is opened (`reduce`),
//!   where the desktop decodes its own user's four at once.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use axum::{
    extract::{Path as AxumPath, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use fast_image_resize::{images::Image as FirImage, PixelType, ResizeOptions, Resizer};
use image::{ImageBuffer, ImageReader, Rgb, RgbImage};
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::{artwork::if_none_match_hits, bearer_principal, MediaError, MediaService};
use crate::services::{playlist_cover_version, ServiceError};
use crate::AppState;

/// The canvas side in pixels. The desktop's: a comfortable size for a tile and
/// for the head of a playlist's page, and under 80 kB as a JPEG.
const CANVAS_PX: u32 = 640;

/// The JPEG quality of the encoded cover, the desktop's.
const JPEG_QUALITY: u8 = 85;

/// The colour under the tiles, which shows only if one fails to cover its
/// cell.
const GROUND: Rgb<u8> = Rgb([18, 18, 18]);

/// The most a source cover may measure, a side: past it the file is refused
/// before a pixel is decoded.
const MAX_SOURCE_SIDE: u32 = 10_000;

/// The most decoding one source cover may allocate. A sleeve scanned at 6,000
/// pixels a side fits; a file made to decode into gigabytes does not.
const MAX_SOURCE_ALLOC: u64 = 128 * 1024 * 1024;

/// How many times its width a reduced cover may be tall: one more than the
/// narrowest cell, a third of the canvas, can show.
const TALLEST: u32 = 4;

/// How long ago a cached file must have been written for a cover's pruning
/// to remove it. A cover shares the cache and its ceiling with the encodes,
/// and must not be what takes an encode from under the listener it was just
/// made for: see `prune_cache_sparing`. Far longer than the moment between an
/// encode's publication and its opening. What it costs is a cache that may
/// sit above its ceiling by what the last half minute wrote, until the next
/// cover composed or the next encode prunes again.
const FRESH: std::time::Duration = std::time::Duration::from_secs(30);

/// What a cover composed while a source could not be read is answered with:
/// it is not the image its version names, so nothing may keep it as that.
const PARTIAL_COVER_CACHE: &str = "private, no-store";

/// The cover resolves what the playlist holds *now*, for this reader: the
/// address stays and the image moves, so it is revalidated each time, against
/// a validator that makes an unchanged cover a 304.
const COVER_CACHE: &str = "private, no-cache";

/// How many covers are composed at once. Composing one decodes up to four
/// images of any size and is all CPU: a page of fifty playlists asked for at
/// once would otherwise take every core from the streams being served. An
/// account composes one at a time (`MediaInner::cover_turns`), so the two
/// slots are never one account's.
static COMPOSING: Semaphore = Semaphore::const_new(2);

/// Lays `tiles` out on the canvas, by how many there are:
///
/// - one fills the canvas;
/// - two are halves and three are strips, side by side;
/// - four or more are a 2×2 grid of the first four, in reading order.
///
/// `None` when there is nothing to lay out, or a tile could not be fitted.
pub(super) fn compose(tiles: &[RgbImage]) -> Option<RgbImage> {
    let mut canvas = match tiles.len() {
        0 => return None,
        1..=3 => strips(tiles)?,
        _ => grid(&tiles[..4])?,
    };
    darken_bottom(&mut canvas);
    Some(canvas)
}

/// Equal vertical strips, each source centre-cropped to fill its own.
fn strips(tiles: &[RgbImage]) -> Option<RgbImage> {
    let count = u32::try_from(tiles.len()).ok()?;
    let width = CANVAS_PX / count;
    let mut canvas = ImageBuffer::from_pixel(CANVAS_PX, CANVAS_PX, GROUND);
    for (index, tile) in tiles.iter().enumerate() {
        let left = u32::try_from(index).ok()? * width;
        // The last strip takes what the division left over: three strips of
        // 213 would leave a dark pixel down the right edge.
        let strip = if index + 1 == tiles.len() {
            CANVAS_PX - left
        } else {
            width
        };
        paint(&mut canvas, &fit(tile, strip, CANVAS_PX)?, left, 0);
    }
    Some(canvas)
}

/// A 2×2 grid of exactly four tiles: top left, top right, bottom left, bottom
/// right, so the grid reads in the playlist's order.
fn grid(tiles: &[RgbImage]) -> Option<RgbImage> {
    if tiles.len() != 4 {
        return None;
    }
    let cell = CANVAS_PX / 2;
    let mut canvas = ImageBuffer::from_pixel(CANVAS_PX, CANVAS_PX, GROUND);
    for (tile, (left, top)) in tiles
        .iter()
        .zip([(0, 0), (cell, 0), (0, cell), (cell, cell)])
    {
        paint(&mut canvas, &fit(tile, cell, cell)?, left, top);
    }
    Some(canvas)
}

fn paint(canvas: &mut RgbImage, tile: &RgbImage, left: u32, top: u32) {
    for (x, y, pixel) in tile.enumerate_pixels() {
        canvas.put_pixel(left + x, top + y, *pixel);
    }
}

/// `source` centre-cropped to the shape of `width × height` and resized to
/// it: what CSS calls `object-fit: cover`.
pub(super) fn fit(source: &RgbImage, width: u32, height: u32) -> Option<RgbImage> {
    let (source_width, source_height) = source.dimensions();
    if source_width == 0 || source_height == 0 {
        return None;
    }
    let source_ratio = source_width as f32 / source_height as f32;
    let target_ratio = width as f32 / height as f32;
    // The largest centred rectangle of the target's shape.
    let (crop_width, crop_height) = if source_ratio > target_ratio {
        ((source_height as f32 * target_ratio) as u32, source_height)
    } else {
        (source_width, (source_width as f32 / target_ratio) as u32)
    };
    let crop_width = crop_width.clamp(1, source_width);
    let crop_height = crop_height.clamp(1, source_height);
    let cropped = image::imageops::crop_imm(
        source,
        (source_width - crop_width) / 2,
        (source_height - crop_height) / 2,
        crop_width,
        crop_height,
    )
    .to_image();
    let from =
        FirImage::from_vec_u8(crop_width, crop_height, cropped.into_raw(), PixelType::U8x3).ok()?;
    let mut to = FirImage::new(width, height, PixelType::U8x3);
    Resizer::new()
        .resize(&from, &mut to, &ResizeOptions::default())
        .ok()?;
    ImageBuffer::from_raw(width, height, to.into_vec())
}

/// Darkens the bottom two fifths, more towards the edge, on a squared curve
/// so the top of the shade has no line. The desktop's covers carry it, and a
/// cover without it would not be the same cover.
pub(super) fn darken_bottom(canvas: &mut RgbImage) {
    let height = canvas.height() as f32;
    let start = height * 0.6;
    for y in (start as u32)..canvas.height() {
        let along = ((y as f32 - start) / (height - start)).clamp(0.0, 1.0);
        let kept = 1.0 - (along * along * 0.55).min(0.55);
        for x in 0..canvas.width() {
            let pixel = canvas.get_pixel_mut(x, y);
            for channel in &mut pixel.0 {
                *channel = (f32::from(*channel) * kept) as u8;
            }
        }
    }
}

/// One source cover, decoded and already cut down to what a layout can show.
///
/// The format is read from the bytes, not from the file's name. `None` for a
/// file that is missing, is not an image, or is larger than
/// [`MAX_SOURCE_SIDE`] a side or [`MAX_SOURCE_ALLOC`] to decode: a cover is
/// whatever picture a library's file carries, so its size is not this
/// server's to trust.
fn tile(path: &Path) -> Option<RgbImage> {
    tile_within(path, MAX_SOURCE_SIDE, MAX_SOURCE_ALLOC)
}

/// [`tile`] under limits of the caller's: no more than `side` pixels a side,
/// and no more than `alloc` bytes to decode.
pub(super) fn tile_within(path: &Path, side: u32, alloc: u64) -> Option<RgbImage> {
    let mut reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    limits.max_alloc = Some(alloc);
    reader.limits(limits);
    match reader.decode() {
        Ok(image) => reduce(image.into_rgb8()),
        Err(error) => {
            tracing::warn!(error = %error, "playlist cover: a source cover does not decode");
            None
        }
    }
}

/// The part of a decoded cover a layout can show, no larger than the canvas
/// needs it.
///
/// A cover is decoded at the size its file has, which for an embedded picture
/// may be thousands of pixels a side, and four of them held at once to be
/// composed were gigabytes. Each is cut down as soon as it is decoded, so what
/// is held while the others decode is at most the canvas's width by
/// [`TALLEST`] times it.
///
/// Nothing a layout would have drawn is lost. Every cell is at most as wide as
/// it is tall, so a layout takes from a wide source no more than its centred
/// square, and from a tall one its whole width over at most three times it —
/// the narrowest strip. The middle kept here covers both.
pub(super) fn reduce(source: RgbImage) -> Option<RgbImage> {
    let (width, height) = source.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    let kept_width = width.min(height);
    let kept_height = height.min(kept_width.saturating_mul(TALLEST));
    let reduced_width = kept_width.min(CANVAS_PX);
    if (kept_width, kept_height, reduced_width) == (width, height, width) {
        return Some(source);
    }
    let reduced_height = u64::from(kept_height) * u64::from(reduced_width) / u64::from(kept_width);
    fit(
        &source,
        reduced_width,
        u32::try_from(reduced_height).ok()?.max(1),
    )
}

/// The cover of the images at `sources`, as JPEG bytes, and how many of them
/// are in it.
///
/// A source that cannot be read is left out, and the layout is that of the
/// ones that are left: a cover of three sleeves rather than none because the
/// fourth file is gone. The count says so, for a caller that must not keep
/// such a cover as the cover of all four. `None` when none could be read.
pub(super) fn compose_jpeg(sources: &[PathBuf]) -> Option<(Vec<u8>, usize)> {
    // One at a time: each is decoded, cut down and its decoded form dropped
    // before the next is opened.
    let tiles = sources
        .iter()
        .filter_map(|path| tile(path.as_path()))
        .collect::<Vec<_>>();
    let canvas = compose(&tiles)?;
    let mut bytes = Vec::with_capacity(96 * 1024);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
    canvas.write_with_encoder(encoder).ok()?;
    Some((bytes, tiles.len()))
}

/// Writes a composed cover into the cache, through a staging name the pruning
/// pass skips, so a reader never opens half a cover. A cover that cannot be
/// kept is still served: the failure is logged and the staging file removed.
fn keep(path: &Path, bytes: &[u8]) {
    let staging = path.with_extension(format!("jpg.part-{}", Uuid::new_v4()));
    let kept = std::fs::write(&staging, bytes).and_then(|()| std::fs::rename(&staging, path));
    if let Err(error) = kept {
        tracing::warn!(error = %error, "playlist cover could not be kept in the cache");
        let _ = std::fs::remove_file(&staging);
    }
}

/// A cover as the route answers it.
pub(crate) struct ComposedCover {
    pub bytes: Vec<u8>,
    /// Every cover the version names is in the image. `false` for one made
    /// while a source could not be read: served, since it is the best there
    /// is, and neither kept nor named, since it is not the cover the version
    /// stands for.
    pub whole: bool,
}

impl MediaService {
    /// The cover whose key is `version`, from the cache, or composed from
    /// `sources` into it. `named` is how many covers the version stands
    /// for, which is more than `sources` when one of them has no file.
    ///
    /// `version` is this server's own digest of the covers composed, never
    /// text from a request, so the name it makes cannot leave the cache.
    pub(crate) async fn playlist_cover(
        &self,
        user_id: Uuid,
        version: &str,
        sources: Vec<PathBuf>,
        named: usize,
    ) -> Option<ComposedCover> {
        let path = self.playlist_cover_path(version);
        if let Some(bytes) = self.cached_playlist_cover(&path).await {
            return Some(ComposedCover { bytes, whole: true });
        }
        // One cover an account at a time, waited for rather than refused:
        // a page of tiles asks for all of its covers at once, and a 429
        // would leave most of them blank. Taken before a slot, so an account
        // asking for many holds one of the slots and waits for it again,
        // while another account's request takes the other.
        let turn = self
            .inner
            .cover_turns
            .entry(user_id)
            .or_insert_with(|| Arc::new(Semaphore::new(1)))
            .clone();
        let turn = turn.acquire_owned().await.ok()?;
        let slot = COMPOSING.acquire().await.ok()?;
        // Asked again once the slot is held: the request that held it may
        // have been composing this very cover.
        if let Some(bytes) = self.cached_playlist_cover(&path).await {
            return Some(ComposedCover { bytes, whole: true });
        }
        // The work is a task of its own, which this request only waits for:
        // a client that hangs up drops this future, and the decoding it
        // started runs on. So everything that must follow the decoding goes
        // with it. The turn and the slot: free again while that work was
        // not, requests abandoned one after the other would compose without
        // any bound. The writing of the cover: done from here, a request
        // dropped between the staging file and its renaming would leave the
        // staging file for good, since the pruning pass skips those. And the
        // pruning itself: a cover kept for a request that is gone would
        // otherwise sit above the cache's ceiling until something else
        // pruned, and a page of covers left while it loads is many of them.
        // That pruning spares what was just written, an encode above all.
        let inner = Arc::clone(&self.inner);
        let (bytes, whole) = tokio::spawn(async move {
            let kept = path.clone();
            let composed = tokio::task::spawn_blocking(move || {
                let _held = (turn, slot);
                let (bytes, used) = compose_jpeg(&sources)?;
                // Short of a source, it is not the cover the version names:
                // kept, it would be served as that for as long as the cache
                // held it, and confirmed to whoever held a copy.
                let whole = used >= named;
                if whole {
                    keep(&kept, &bytes);
                }
                Some((bytes, whole))
            })
            .await
            .ok()??;
            if composed.1 {
                inner.cache_access.insert(path, SystemTime::now());
                super::transcode::prune_cache_sparing(&inner, FRESH).await;
            }
            Some(composed)
        })
        .await
        .ok()??;
        Some(ComposedCover { bytes, whole })
    }

    fn playlist_cover_path(&self, version: &str) -> PathBuf {
        self.inner
            .cache_dir
            .join(format!("playlist-cover-{version}.jpg"))
    }

    async fn cached_playlist_cover(&self, path: &Path) -> Option<Vec<u8>> {
        let bytes = tokio::fs::read(path).await.ok()?;
        self.inner
            .cache_access
            .insert(path.to_path_buf(), SystemTime::now());
        Some(bytes)
    }
}

#[utoipa::path(
    get,
    path = "/api/v2/playlists/{playlist_id}/cover",
    tag = "media",
    params(("playlist_id" = Uuid, Path)),
    responses(
        (status = 200, description = "The playlist's cover, a 640×640 JPEG", content_type = "image/jpeg"),
        (status = 304, description = "The cover the caller holds is still this one"),
        (status = 401),
        (status = 404, description = "No such playlist for this account, or nothing to compose a cover from")
    )
)]
/// Serves a playlist's cover: the covers of its first four albums in one
/// image, as the desktop application composes it.
///
/// One cover fills the image, two and three stand side by side, four make a
/// 2×2 grid. They are the first distinct covers among the entries **this
/// account** is shown, in the playlist's order, so another account's public
/// playlist never shows a sleeve from a library the reader is not a member of.
/// A playlist the reader may not see, one that is empty and one whose tracks
/// carry no cover all answer 404 alike.
///
/// The `ETag` is the playlist's `cover_version`, the value every playlist
/// payload carries: a client that holds the cover of that version need not ask.
///
/// A cover whose file cannot be read is left out of the image, which is then
/// answered with no `ETag` and `no-store`: it is the best there is, and not
/// the cover the version stands for. When none can be read the answer is 404,
/// though the payloads name a version.
pub async fn playlist_cover(
    State(state): State<AppState>,
    AxumPath(playlist_id): AxumPath<Uuid>,
    headers: HeaderMap,
) -> Result<Response, MediaError> {
    let user = bearer_principal(&state, &headers).await?;
    let sources = state
        .services
        .playlist_cover_sources(user.id, playlist_id)
        .await
        .map_err(|error| match error {
            ServiceError::NotFound | ServiceError::Forbidden => MediaError::NotFound,
            error => {
                tracing::error!(error = %error, "playlist cover lookup failed");
                MediaError::Internal
            }
        })?;
    let version = playlist_cover_version(sources.iter().map(|(hash, _)| hash.as_str()))
        .ok_or(MediaError::NotFound)?;
    let etag = format!("\"{version}\"");
    if if_none_match_hits(&headers, &etag) {
        return Ok((
            StatusCode::NOT_MODIFIED,
            [
                (header::CACHE_CONTROL, COVER_CACHE.to_owned()),
                (header::ETAG, etag),
            ],
        )
            .into_response());
    }
    // A cover with no row in `artwork` has no file to read: left out here, as
    // one that does not decode is left out by the composer.
    let named = sources.len();
    let files = sources
        .into_iter()
        .filter_map(|(hash, format)| Some(state.artwork_dir.join(format!("{hash}.{}", format?))))
        .collect();
    let cover = state
        .media
        .playlist_cover(user.id, &version, files, named)
        .await
        .ok_or(MediaError::NotFound)?;
    let mut response = (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/jpeg")],
        cover.bytes,
    )
        .into_response();
    let headers = response.headers_mut();
    if cover.whole {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(COVER_CACHE));
        if let Ok(etag) = HeaderValue::from_str(&etag) {
            headers.insert(header::ETAG, etag);
        }
    } else {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(PARTIAL_COVER_CACHE),
        );
    }
    Ok(response)
}

#[cfg(test)]
mod tests;
