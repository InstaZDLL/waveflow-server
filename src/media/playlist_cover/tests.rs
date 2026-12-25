use super::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use tokio::sync::Semaphore;
use uuid::Uuid;

fn solid(width: u32, height: u32, colour: [u8; 3]) -> RgbImage {
    ImageBuffer::from_pixel(width, height, Rgb(colour))
}

const RED: [u8; 3] = [200, 50, 50];
const GREEN: [u8; 3] = [50, 200, 50];
const BLUE: [u8; 3] = [50, 50, 200];
const YELLOW: [u8; 3] = [200, 200, 50];

/// The colour a tile of `colour` has at a point above the shade.
fn is(pixel: &Rgb<u8>, colour: [u8; 3]) -> bool {
    pixel
        .0
        .iter()
        .zip(colour)
        .all(|(got, want)| got.abs_diff(want) <= 2)
}

#[test]
fn nothing_composes_nothing() {
    assert!(compose(&[]).is_none());
}

#[test]
fn one_cover_fills_the_canvas() {
    let canvas = compose(&[solid(800, 800, RED)]).unwrap();
    assert_eq!(canvas.dimensions(), (CANVAS_PX, CANVAS_PX));
    for x in [0, CANVAS_PX / 2, CANVAS_PX - 1] {
        assert!(is(canvas.get_pixel(x, 10), RED), "at {x}");
    }
}

#[test]
fn two_covers_are_halves_side_by_side() {
    let canvas = compose(&[solid(800, 800, RED), solid(800, 800, GREEN)]).unwrap();
    assert!(is(canvas.get_pixel(CANVAS_PX / 2 - 1, 10), RED));
    assert!(is(canvas.get_pixel(CANVAS_PX / 2, 10), GREEN));
    // Halves from top to bottom, not a grid with an empty row.
    assert!(is(canvas.get_pixel(10, CANVAS_PX / 2), RED));
    assert!(is(canvas.get_pixel(CANVAS_PX - 10, CANVAS_PX / 2), GREEN));
}

#[test]
fn three_covers_are_strips_and_the_last_reaches_the_edge() {
    let canvas = compose(&[
        solid(800, 800, RED),
        solid(800, 800, GREEN),
        solid(800, 800, BLUE),
    ])
    .unwrap();
    assert!(is(canvas.get_pixel(CANVAS_PX / 6, 10), RED));
    assert!(is(canvas.get_pixel(CANVAS_PX / 2, 10), GREEN));
    assert!(is(canvas.get_pixel(5 * CANVAS_PX / 6, 10), BLUE));
    // 640 is not a multiple of three: the last strip takes the pixel left
    // over, or the ground would show down the right edge.
    assert!(is(canvas.get_pixel(CANVAS_PX - 1, 10), BLUE));
}

#[test]
fn four_covers_are_a_grid_in_reading_order() {
    let canvas = compose(&[
        solid(800, 800, RED),
        solid(800, 800, GREEN),
        solid(800, 800, BLUE),
        solid(800, 800, YELLOW),
    ])
    .unwrap();
    let quarter = CANVAS_PX / 4;
    assert!(is(canvas.get_pixel(quarter, quarter), RED), "top left");
    assert!(
        is(canvas.get_pixel(3 * quarter, quarter), GREEN),
        "top right"
    );
    // Sampled just under the middle, above where the shade begins.
    let bottom_left = canvas.get_pixel(quarter, CANVAS_PX / 2 + 10);
    assert!(is(bottom_left, BLUE), "bottom left: {bottom_left:?}");
    let bottom_right = canvas.get_pixel(3 * quarter, CANVAS_PX / 2 + 10);
    assert!(is(bottom_right, YELLOW), "bottom right: {bottom_right:?}");
}

#[test]
fn a_fifth_cover_is_left_out() {
    let four = [
        solid(8, 8, RED),
        solid(8, 8, GREEN),
        solid(8, 8, BLUE),
        solid(8, 8, YELLOW),
    ];
    let mut five = four.to_vec();
    five.push(solid(8, 8, [255, 255, 255]));
    assert_eq!(compose(&five).unwrap(), compose(&four).unwrap());
}

#[test]
fn a_wide_source_keeps_its_middle() {
    let mut source = solid(400, 100, [0, 0, 0]);
    for x in 150..250 {
        for y in 0..100 {
            source.put_pixel(x, y, Rgb([255, 255, 255]));
        }
    }
    let fitted = fit(&source, 100, 100).unwrap();
    assert_eq!(fitted.dimensions(), (100, 100));
    assert!(fitted.get_pixel(50, 50)[0] > 200);
}

#[test]
fn a_source_of_no_size_is_refused() {
    assert!(fit(&RgbImage::new(0, 0), 100, 100).is_none());
}

#[test]
fn the_shade_darkens_the_bottom_and_leaves_the_top() {
    let mut canvas = solid(CANVAS_PX, CANVAS_PX, [200, 200, 200]);
    darken_bottom(&mut canvas);
    assert_eq!(canvas.get_pixel(0, 0)[0], 200);
    assert_eq!(canvas.get_pixel(0, CANVAS_PX * 6 / 10 - 1)[0], 200);
    let bottom = canvas.get_pixel(0, CANVAS_PX - 1)[0];
    assert!((85..=95).contains(&bottom), "the edge keeps 45%: {bottom}");
}

/// From files, as the route composes: a cover that is missing and one that is
/// not an image are left out, and the layout is that of the ones left.
#[test]
fn a_source_that_cannot_be_read_is_left_out() {
    let directory = tempfile::tempdir().unwrap();
    let red = directory.path().join("red.png");
    solid(64, 64, RED).save(&red).unwrap();
    // Named as a JPEG and holding a PNG: the bytes say what it is.
    let green = directory.path().join("green.jpg");
    solid(64, 64, GREEN)
        .save_with_format(&green, image::ImageFormat::Png)
        .unwrap();
    let broken = directory.path().join("broken.jpg");
    std::fs::write(&broken, b"not an image").unwrap();
    let missing = directory.path().join("missing.jpg");

    let (bytes, used) =
        compose_jpeg(&[red.clone(), broken.clone(), green, missing.clone()]).unwrap();
    // Two of the four are in it, which is what keeps it out of the cache.
    assert_eq!(used, 2);
    let cover = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_eq!(cover.dimensions(), (CANVAS_PX, CANVAS_PX));
    // Two halves: red then green, as JPEG keeps them.
    let left = cover.get_pixel(CANVAS_PX / 4, 10);
    let right = cover.get_pixel(3 * CANVAS_PX / 4, 10);
    assert!(left[0] > 150 && left[1] < 100, "left is red: {left:?}");
    assert!(
        right[1] > 150 && right[0] < 100,
        "right is green: {right:?}"
    );

    assert!(compose_jpeg(&[broken, missing]).is_none());
}

/// A cover is cut down as it is decoded, to what a layout can show: never
/// wider than the canvas, never taller than the narrowest strip could use.
#[test]
fn a_decoded_cover_is_cut_down_to_what_a_layout_can_show() {
    // Small and square already: handed back as it is.
    assert_eq!(
        reduce(solid(100, 100, RED)).unwrap().dimensions(),
        (100, 100)
    );
    // Large: the canvas's width, the shape kept.
    assert_eq!(
        reduce(solid(3_000, 3_000, RED)).unwrap().dimensions(),
        (CANVAS_PX, CANVAS_PX)
    );
    // Wide: its centred square, which is all any cell takes of it.
    let mut wide = solid(2_000, 1_000, RED);
    for x in 500..1_500 {
        for y in 0..1_000 {
            wide.put_pixel(x, y, Rgb(GREEN));
        }
    }
    let reduced = reduce(wide).unwrap();
    assert_eq!(reduced.dimensions(), (CANVAS_PX, CANVAS_PX));
    assert!(is(reduced.get_pixel(2, 2), GREEN), "the sides are gone");
    // Tall: its whole width, over no more than four times it.
    assert_eq!(
        reduce(solid(100, 250, RED)).unwrap().dimensions(),
        (100, 250)
    );
    assert_eq!(
        reduce(solid(100, 1_000, RED)).unwrap().dimensions(),
        (100, 400)
    );
    assert_eq!(
        reduce(solid(1_280, 12_800, RED)).unwrap().dimensions(),
        (CANVAS_PX, 4 * CANVAS_PX)
    );
    assert!(reduce(RgbImage::new(0, 0)).is_none());
}

/// Cutting a cover down first changes nothing a layout draws: the part it
/// would have taken from the whole cover is the part it takes from the rest.
#[test]
fn a_reduced_cover_composes_as_the_whole_one_does() {
    // Three bands down a tall cover, and across a wide one.
    let mut tall = solid(300, 1_500, RED);
    let mut wide = solid(1_500, 300, RED);
    for along in 500..1_000 {
        for across in 0..300 {
            tall.put_pixel(across, along, Rgb(GREEN));
            wide.put_pixel(along, across, Rgb(GREEN));
        }
    }
    for source in [tall, wide] {
        for count in 1..=4 {
            let whole = compose(&vec![source.clone(); count]).unwrap();
            let reduced = compose(&vec![reduce(source.clone()).unwrap(); count]).unwrap();
            for (x, y) in [(40, 40), (320, 100), (600, 40), (100, 320), (500, 600)] {
                let (a, b) = (whole.get_pixel(x, y), reduced.get_pixel(x, y));
                assert!(
                    a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 3),
                    "{count} tiles at ({x}, {y}): {a:?} whole, {b:?} reduced"
                );
            }
        }
    }
}

/// A file that would decode into more than a cover may is refused before it
/// is decoded, and the cover is composed from the others.
#[test]
fn a_source_past_the_limits_is_left_out() {
    let directory = tempfile::tempdir().unwrap();
    let red = directory.path().join("red.png");
    solid(64, 64, RED).save(&red).unwrap();
    // One pixel wider than a side may be: small as a file, refused as a cover.
    let vast = directory.path().join("vast.png");
    solid(MAX_SOURCE_SIDE + 1, 1, GREEN).save(&vast).unwrap();
    let (_, used) = compose_jpeg(&[vast.clone(), red.clone()]).unwrap();
    assert_eq!(used, 1);
    assert!(compose_jpeg(&[vast]).is_none());

    // And the other limit, on its own: a cover well inside the sides that
    // would take more to decode than a cover may. Shown on a small file under
    // a small ceiling, so the test does not allocate what it proves refused:
    // 64×64 in three bytes a pixel is 12,288 bytes.
    assert!(tile_within(&red, MAX_SOURCE_SIDE, 12_288).is_some());
    assert!(tile_within(&red, MAX_SOURCE_SIDE, 12_287).is_none());
    assert!(tile_within(&red, 63, MAX_SOURCE_ALLOC).is_none());
    // The ceiling a cover is held to is the one below the sides: the largest
    // square the sides allow would take more than it to decode.
    assert!(u64::from(MAX_SOURCE_SIDE).pow(2) * 3 > MAX_SOURCE_ALLOC);
}

/// A media service over a directory of its own, and that directory.
async fn media() -> (tempfile::TempDir, MediaService) {
    let directory = tempfile::tempdir().unwrap();
    let config = crate::Config::for_data_dir(directory.path().join("data"));
    let media = MediaService::initialize(&config).await.unwrap();
    (directory, media)
}

/// A cover of `colour` as a file, large enough that composing it takes a
/// moment a test can act in.
fn source(directory: &Path, name: &str, colour: [u8; 3]) -> PathBuf {
    let path = directory.join(name);
    solid(1_600, 1_600, colour).save(&path).unwrap();
    path
}

/// An account composes one cover at a time, and waits its turn for the next:
/// the two slots are never one account's, so another account's cover is
/// composed while the first account's requests queue behind each other.
#[tokio::test]
async fn an_account_composes_one_cover_at_a_time() {
    let (directory, media) = media().await;
    let red = source(directory.path(), "red.png", RED);
    let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
    // The first account's turn is taken, as by a cover it is composing.
    let turn = media
        .inner
        .cover_turns
        .entry(first)
        .or_insert_with(|| Arc::new(Semaphore::new(1)))
        .clone();
    let held = turn.clone().acquire_owned().await.unwrap();

    let mut waiting = tokio::spawn({
        let (media, red) = (media.clone(), red.clone());
        async move { media.playlist_cover(first, "first", vec![red], 1).await }
    });
    // A second request of the same account, queued behind the first: were a
    // slot taken before the turn, the two would hold both slots while they
    // waited, and the other account's cover would wait with them.
    let queued = tokio::spawn({
        let (media, red) = (media.clone(), red.clone());
        async move { media.playlist_cover(first, "queued", vec![red], 1).await }
    });
    // Both parked before the other account asks.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    // The other account is not behind them.
    let other = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        media.playlist_cover(second, "second", vec![red], 1),
    )
    .await
    .expect("another account's cover waited on the first account's turn");
    assert!(other.unwrap().whole);
    // Given as long again as that cover took and more, the first account's
    // is still not composed: it is waiting, not merely slower.
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(3), &mut waiting)
            .await
            .is_err(),
        "an account composed a second cover while its turn was taken"
    );
    assert!(!media.playlist_cover_path("first").exists());

    // Its turn given back, the first account's cover is composed.
    drop(held);
    assert!(waiting.await.unwrap().unwrap().whole);
    assert!(media.playlist_cover_path("first").exists());
    assert!(queued.await.unwrap().unwrap().whole);
}

/// Asks for a cover and drops the request once its cover is being composed,
/// and answers the version that was asked for.
///
/// That the work had begun is told by the account's turn staying taken after
/// the request is gone: only the work can hold it then. A request dropped
/// too early composed nothing, and one dropped too late has nothing left to
/// show, so each attempt asks for a version of its own and waits a little
/// longer than the last before it lets go: neither a slow machine nor a fast
/// one ends the search, only a request caught in the act does.
async fn dropped_while_composing(
    media: &MediaService,
    account: Uuid,
    sources: &[PathBuf],
    // Run before each attempt: what the test watches is put back as it was,
    // so nothing an earlier attempt's work did is taken for the caught one's.
    before: impl Fn(),
) -> String {
    for attempt in 0..200u64 {
        before();
        let version = format!("dropped-{attempt}");
        let request = tokio::spawn({
            let (media, sources, version) = (media.clone(), sources.to_vec(), version.clone());
            async move { media.playlist_cover(account, &version, sources, 4).await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(attempt)).await;
        request.abort();
        let _ = request.await;
        let turn = media
            .inner
            .cover_turns
            .get(&account)
            .map(|turn| turn.clone());
        if turn.is_some_and(|turn| turn.available_permits() == 0) {
            return version;
        }
    }
    panic!("no request was dropped while its cover was composed");
}

/// Waits for `done`, for as long as a busy machine may take to compose.
async fn eventually(done: impl Fn() -> bool) -> bool {
    for _ in 0..600 {
        if done() {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    done()
}

fn four_sources(directory: &Path) -> Vec<PathBuf> {
    vec![
        source(directory, "a.png", RED),
        source(directory, "b.png", GREEN),
        source(directory, "c.png", BLUE),
        source(directory, "d.png", YELLOW),
    ]
}

/// A megabyte in the cache under `name`, written `age` seconds ago.
fn cached(cache: &Path, name: &str, age: u64) -> PathBuf {
    use std::io::Write;
    let path = cache.join(name);
    // Written and dated through the one handle: reopened by its name to be
    // dated, it could have been pruned in between by a pass still running.
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(&vec![0u8; 1024 * 1024]).unwrap();
    file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age))
        .unwrap();
    path
}

/// A cover shares the cache and its ceiling with the encodes, and its
/// pruning leaves what was just written: an encode is published a moment
/// before the listener it was made for opens it, and a cover composed in
/// that moment must not be what removes it. The encode's own producer prunes
/// with no such exception, after it has opened the file.
#[tokio::test]
async fn a_cover_does_not_prune_an_encode_just_published() {
    let directory = tempfile::tempdir().unwrap();
    let mut config = crate::Config::for_data_dir(directory.path().join("data"));
    // Room for a cover, and for neither of the encodes beside it.
    config.transcode_cache_max_bytes = 512 * 1024;
    let media = MediaService::initialize(&config).await.unwrap();
    let old = cached(&config.transcode_cache_dir, "an-old-encode.mp3", 3_600);
    let fresh = cached(&config.transcode_cache_dir, "a-fresh-encode.mp3", 0);

    let red = source(directory.path(), "red.png", RED);
    let cover = media
        .playlist_cover(Uuid::new_v4(), "beside-encodes", vec![red], 1)
        .await
        .unwrap();
    assert!(cover.whole);
    assert!(!old.exists(), "the cover's pruning removed nothing");
    assert!(
        fresh.exists(),
        "a cover's pruning removed an encode just published"
    );
    assert!(media.playlist_cover_path("beside-encodes").exists());

    // The ceiling is still the ceiling: the next pass of a producer's own
    // takes the encode, the least recently written of what is left.
    super::super::transcode::prune_cache(&media.inner).await;
    assert!(!fresh.exists());
}

/// A client that hangs up drops its request, and the cover it asked for is
/// composed and kept all the same, with no staging file left behind: the
/// pruning pass skips staging files, so one abandoned would stay for good.
#[tokio::test]
async fn a_cover_is_kept_though_its_request_is_dropped() {
    let (directory, media) = media().await;
    let sources = four_sources(directory.path());
    let version = dropped_while_composing(&media, Uuid::new_v4(), &sources, || {}).await;
    let kept = media.playlist_cover_path(&version);
    assert!(
        eventually(|| kept.exists()).await,
        "the cover of a dropped request was not kept"
    );
    let cover = image::open(&kept).unwrap().to_rgb8();
    assert_eq!(cover.dimensions(), (CANVAS_PX, CANVAS_PX));
    let left = std::fs::read_dir(kept.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".part-"))
        .collect::<Vec<_>>();
    assert!(left.is_empty(), "staging files left behind: {left:?}");
}

/// The cover of a dropped request is counted against the cache's ceiling as
/// any other: the pruning runs with the work, not with the request, or covers
/// kept for requests that are gone would pile up above the ceiling until
/// something else happened to prune.
#[tokio::test]
async fn a_dropped_request_still_prunes_the_cache() {
    let directory = tempfile::tempdir().unwrap();
    let mut config = crate::Config::for_data_dir(directory.path().join("data"));
    // Room for a cover, and not for what the cache already holds beside it.
    config.transcode_cache_max_bytes = 512 * 1024;
    let media = MediaService::initialize(&config).await.unwrap();
    let old = config.transcode_cache_dir.join("an-old-encode.mp3");

    let sources = four_sources(directory.path());
    // The old file is put back before each attempt. An attempt that ran to
    // its end pruned it, from its work or from its request alike, and had
    // done so by the time it answered: put back, it is there again for the
    // attempt that is caught, whose request is gone, to remove.
    let version = dropped_while_composing(&media, Uuid::new_v4(), &sources, || {
        cached(&config.transcode_cache_dir, "an-old-encode.mp3", 3_600);
    })
    .await;
    let kept = media.playlist_cover_path(&version);
    assert!(
        eventually(|| !old.exists()).await,
        "the cache was not pruned after a dropped request's cover was kept"
    );
    // The older file went, and the cover just made stayed. Waited for: an
    // earlier attempt whose work ran to its end prunes too, and may have
    // done so before this one's cover was written.
    assert!(eventually(|| kept.exists()).await);
}
