//! An outline pass: a ring round what a range of layers draws, under those layers, with
//! nothing of the frame changed when it is off.

use frost_gfx::graph::{Graph, PassSpec, Ring, Work, FRAME};

use super::*;

fn pass(name: &str, work: Work) -> PassSpec {
    PassSpec { name: name.to_owned(), work, into: FRAME.to_owned(), read: Vec::new(), depth: None }
}

/// Layers below 10 as ever, a ring round layers 10 to 19, then layers 10 and up over it.
fn ringed(strength: f32) -> Graph {
    let ring = Work::Outline { from: 10, to: 19, ring: Ring::default(), threshold: 0.55, strength };
    Graph {
        passes: vec![
            pass("floor", Work::Layers { from: i32::MIN, to: 9 }),
            pass("rings", ring),
            pass("world", Work::Layers { from: 10, to: i32::MAX }),
        ],
        ..Graph::implicit()
    }
}

/// A square on the floor (layer 5), a solid square, a faint one and one just past the
/// frame's left edge on layer 10, and a bar on layer 30.
const SIZE: (u32, u32) = (64, 40);
fn quads() -> Vec<Quad> {
    vec![
        quad(8.0, 32.0, 6.0, 6.0, SAND),
        quad(25.0, 15.0, 10.0, 10.0, RED),
        Quad { color: Color { a: 100, ..SAND }, ..quad(50.0, 32.0, 6.0, 6.0, SAND) },
        quad(-2.0, 15.0, 4.0, 4.0, RED),
        quad(48.0, 10.0, 6.0, 2.0, Color::rgb(0x3060c0)),
    ]
}

fn draw(gfx: &mut Gfx, target: &frost_gfx::Target, tuned: &[(&str, [f32; 2])]) -> Vec<u8> {
    let tuned: Vec<(&str, [f32; 10])> = tuned
        .iter()
        .map(|(name, [a, b])| (*name, [*a, *b, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]))
        .collect();
    let tuned = &tuned[..];
    let quads = quads();
    let marks = [(5, 0), (10, 1), (30, 4)];
    let camera = Camera::pixels(SIZE.0 as f32, SIZE.1 as f32);
    let batch = Batch { layers: &marks, tuned, ..Batch::new(BACKGROUND, camera, &quads) };
    gfx.render(target, &batch, &[], &[]);
    gfx.read(target).unwrap()
}

/// The alpha layers 10 to 19 draw at a pixel of the frame (outside it too), 0 to 255.
fn alpha(x: i32, y: i32) -> i32 {
    let inside = |(left, top, w, h): (i32, i32, i32, i32)| {
        (left..left + w).contains(&x) && (top..top + h).contains(&y)
    };
    if inside((20, 10, 10, 10)) || inside((-4, 13, 4, 4)) {
        255
    } else if inside((47, 29, 6, 6)) {
        100
    } else {
        0
    }
}

/// `effects/outline.wgsl` on the CPU: the ring at a pixel, premultiplied, in levels.
fn ring_at(x: i32, y: i32, [ink, rim]: [f32; 2], low: f32) -> [i32; 4] {
    let between = |p: (i32, i32)| {
        let (lx, ly) = (p.0 >> 8, p.1 >> 8);
        let (fx, fy) = (p.0 - lx * 256, p.1 - ly * 256);
        let above = alpha(lx, ly) * (256 - fx) + alpha(lx + 1, ly) * fx;
        let below = alpha(lx, ly + 1) * (256 - fx) + alpha(lx + 1, ly + 1) * fx;
        above * (256 - fy) + below * fy
    };
    let most = |reach: i32| {
        let (a, b, c) = (reach, (reach * 56756 + 32768) >> 16, (reach + 1) >> 1);
        let ways = [
            (a, 0),
            (b, c),
            (c, b),
            (0, a),
            (-c, b),
            (-b, c),
            (-a, 0),
            (-b, -c),
            (-c, -b),
            (0, -a),
            (c, -b),
            (b, -c),
        ];
        ways.iter().map(|(dx, dy)| between((x * 256 + dx, y * 256 + dy))).max().unwrap()
    };
    let eased = |found: i32| {
        let (high, low) = (58752, ((low * 65280.0 + 0.5) as i32).min(58751));
        let v = (found + 128) >> 8;
        let t = ((v - low) * 4096 / (high - low)).clamp(0, 4096);
        let square = (t * t + 2048) >> 12;
        (square * (12288 - 2 * t) + 2048) >> 12
    };
    let (ink, rim) = (eased(most((ink * 256.0 + 0.5) as i32)), eased(most((rim * 256.0 + 0.5) as i32)));
    let rim_colour = [
        (255 * rim + 2048) >> 12,
        (255 * rim + 2048) >> 12,
        (255 * rim + 2048) >> 12,
        (255 * rim + 2048) >> 12,
    ];
    let ink_colour = [0x14, 0x15, 0x1c, 255];
    let mut ring = [0; 4];
    for at in 0..4 {
        ring[at] = (rim_colour[at] * (4096 - ink) + ink_colour[at] * ink + 2048) >> 12;
    }
    ring
}

#[test]
fn an_outline_rings_its_layers_under_them_and_off_draws_the_frame_without_it() {
    let Some(mut gfx) = gfx("an_outline_rings_its_layers_under_them_and_off_draws_the_frame_without_it")
    else {
        return;
    };
    let target = gfx.target(SIZE.0, SIZE.1).unwrap();
    let plain = draw(&mut gfx, &target, &[]);

    // Off, by its own number or by a `Pass`'s strength: the frame without it, byte for
    // byte, and no draw.
    gfx.use_graph(&ringed(0.0)).unwrap();
    assert_eq!(pixels(&draw(&mut gfx, &target, &[])), pixels(&plain), "off by its own strength");
    assert_eq!(gfx.pass_draws()[1], 0);
    gfx.use_graph(&ringed(1.0)).unwrap();
    let ringed = draw(&mut gfx, &target, &[]);
    assert_eq!(gfx.pass_draws()[1], 2, "its layers' alpha (one run) and the ring");
    assert_eq!(pixels(&draw(&mut gfx, &target, &[("rings", [0.6, 0.0])])), pixels(&plain), "off by a Pass");
    assert_eq!(pixels(&draw(&mut gfx, &target, &[("rings", [0.6, 1.0])])), pixels(&ringed), "on again");

    // Every pixel is the ring worked out on the CPU in whole levels, laid over what is
    // under it, and the layers drawn over that: the shapes themselves as ever. Exact.
    for y in 0..SIZE.1 as i32 {
        for x in 0..SIZE.0 as i32 {
            let (got, under) =
                (pixel(&ringed, SIZE.0, x as u32, y as u32), pixel(&plain, SIZE.0, x as u32, y as u32));
            if alpha(x, y) == 255 || (45..51).contains(&x) && (9..11).contains(&y) {
                assert_eq!(got, under, "a shape at ({x}, {y}) is drawn over its ring");
                continue;
            }
            let ring = ring_at(x, y, [2.5, 4.0], 0.55);
            let floor = pixel(&plain, SIZE.0, x as u32, y as u32);
            for at in 0..3 {
                let over = ring[at] + (i32::from(floor[at]) * (255 - ring[3]) + 127) / 255;
                let expected = if alpha(x, y) == 0 { over } else { i32::from(under[at]) };
                assert_eq!(i32::from(got[at]), expected, "({x}, {y}) channel {at}");
            }
        }
    }
    // Where the ring is whole, no blending rounds: exact.
    assert_eq!(pixel(&ringed, SIZE.0, 31, 15), [0x14, 0x15, 0x1c, 255], "the ink just outside the square");
    assert_eq!(pixel(&ringed, SIZE.0, 33, 15), [255; 4], "the rim beyond the ink");
    assert_eq!(pixel(&ringed, SIZE.0, 37, 15), bytes(BACKGROUND), "nothing past the rim");
    assert_eq!(
        pixel(&ringed, SIZE.0, 0, 15),
        [0x14, 0x15, 0x1c, 255],
        "a shape past the edge keeps its ring"
    );
    // The faint square has none, nor what is below the range or above it (the bar).
    assert_eq!(pixel(&ringed, SIZE.0, 46, 32), pixel(&plain, SIZE.0, 46, 32), "too faint to ring");
    assert_eq!(pixel(&ringed, SIZE.0, 12, 32), pixel(&plain, SIZE.0, 12, 32), "below the range");
    assert_eq!(pixel(&ringed, SIZE.0, 44, 10), pixel(&plain, SIZE.0, 44, 10), "above the range");
}

#[test]
fn an_outline_s_numbers_are_checked_when_the_graph_compiles() {
    let refused = |ring: Ring, threshold: f32, strength: f32| {
        let work = Work::Outline { from: 0, to: 0, ring, threshold, strength };
        let graph = Graph {
            passes: vec![pass("rings", work), pass("world", Work::Layers { from: 0, to: 0 })],
            ..Graph::implicit()
        };
        graph.compile().err().map(|error| error.to_string())
    };
    assert_eq!(refused(Ring::default(), 0.55, 1.0), None);
    let wide = Ring { widths: [2.0, 17.0], ..Ring::default() };
    assert!(refused(wide, 0.55, 1.0).unwrap().contains("at most 16"));
    assert!(refused(Ring::default(), 0.95, 1.0).unwrap().contains("threshold from 0 to under 0.9"));
    assert!(refused(Ring { ink: 0x1000000, ..Ring::default() }, 0.5, 1.0).unwrap().contains("0xRRGGBB"));
}

/// A thing in a mask is ringed where the mask shows it, and nowhere else: the red square
/// cut to its left half by a mask is ringed as a square of that half drawn alone, every
/// pixel the same (its ring hugs the cut, not the square the mask hides).
#[cfg(feature = "masks")]
#[test]
fn an_outline_rings_what_a_mask_shows_of_a_thing_and_not_what_it_hides() {
    let Some(mut gfx) = gfx("an_outline_rings_what_a_mask_shows_of_a_thing_and_not_what_it_hides") else {
        return;
    };
    let target = gfx.target(SIZE.0, SIZE.1).unwrap();
    gfx.use_graph(&ringed(1.0)).unwrap();
    let marks = [(5, 0), (10, 1), (30, 4)];
    let camera = Camera::pixels(SIZE.0 as f32, SIZE.1 as f32);
    // The mask's own quad, the left half of the square (x 20 to 25); the square, quad 1,
    // in it.
    let cut = [quad(22.5, 15.0, 5.0, 10.0, SAND)];
    let masks = frost_gfx::Masks { quads: &cut, cuts: &[[0, 1]], chains: &[0], runs: &[[1, 2, 0, 1]] };
    let all = quads();
    let batch = Batch { layers: &marks, masks, ..Batch::new(BACKGROUND, camera, &all) };
    gfx.render(&target, &batch, &[], &[]);
    let masked = gfx.read(&target).unwrap();
    // The same frame with the square's left half in its place and no mask.
    let mut half = quads();
    half[1] = quad(22.5, 15.0, 5.0, 10.0, RED);
    let batch = Batch { layers: &marks, ..Batch::new(BACKGROUND, camera, &half) };
    gfx.render(&target, &batch, &[], &[]);
    assert_eq!(pixels(&masked), pixels(&gfx.read(&target).unwrap()));
}
