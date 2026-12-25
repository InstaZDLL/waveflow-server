use super::*;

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
    let (_, used) = compose_jpeg(&[vast.clone(), red]).unwrap();
    assert_eq!(used, 1);
    assert!(compose_jpeg(&[vast]).is_none());
}
