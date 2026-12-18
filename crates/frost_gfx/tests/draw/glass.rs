//! Frosted glass (`Graph::glassed`, `Shape::glass`): what is drawn under the glass layer,
//! blurred in whole levels, shown under a glass box's fill, held byte for byte to the same
//! arithmetic on the CPU. Every step counts whole levels and rounds once, so the device's
//! picture is the CPU's exactly, not within a bound.

use frost_gfx::graph::Graph;

use super::*;

type Picture = (usize, usize, Vec<[i32; 3]>);

fn pattern(x: usize, y: usize) -> i32 {
    let (px, py) = (x & 3, y & 3);
    let xx = px ^ py;
    (((xx & 1) << 3) | ((py & 1) << 2) | (xx & 2) | ((py & 2) >> 1)) as i32
}

fn at((w, h, pixels): &Picture, x: i32, y: i32) -> [i32; 3] {
    pixels[y.clamp(0, *h as i32 - 1) as usize * w + x.clamp(0, *w as i32 - 1) as usize]
}

/// `glass_down`: half the size (rounded up), each pixel a 4 by 4 tent of the pixels under it.
fn down(from: &Picture) -> Picture {
    let (w, h) = (from.0.div_ceil(2), from.1.div_ceil(2));
    let parts = [1, 3, 3, 1];
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut total = [0; 3];
            for (dy, wy) in parts.iter().enumerate() {
                for (dx, wx) in parts.iter().enumerate() {
                    let p = at(from, 2 * x as i32 - 1 + dx as i32, 2 * y as i32 - 1 + dy as i32);
                    for c in 0..3 {
                        total[c] += p[c] * wx * wy;
                    }
                }
            }
            out.push(total.map(|t| (t + pattern(x, y) * 4 + 2) >> 6));
        }
    }
    (w, h, out)
}

/// The four nearest pixels of `deeper` (half the size) under the pixel (x, y), weighted 9,
/// 3, 3 and 1 sixteenths.
fn brought_up(deeper: &Picture, x: usize, y: usize) -> [i32; 3] {
    let near = |p: i32| if p & 1 == 0 { [1, 3] } else { [3, 1] };
    let (bx, by) = ((x as i32 - 1) >> 1, (y as i32 - 1) >> 1);
    let mut sum = [0; 3];
    for (dy, wy) in near(y as i32).iter().enumerate() {
        for (dx, wx) in near(x as i32).iter().enumerate() {
            let p = at(deeper, bx + dx as i32, by + dy as i32);
            for c in 0..3 {
                sum[c] += p[c] * wx * wy;
            }
        }
    }
    sum.map(|s| (s + 8) >> 4)
}

/// `glass_up` at full strength: the deeper level brought up and mixed all of the way.
fn up(own: &Picture, deeper: &Picture, k: i32) -> Picture {
    let mut out = Vec::with_capacity(own.0 * own.1);
    for y in 0..own.1 {
        for x in 0..own.0 {
            let (mine, up) = (own.2[y * own.0 + x], brought_up(deeper, x, y));
            out.push(std::array::from_fn(|c| {
                (mine[c] * (256 - k) + up[c] * k + pattern(x, y) * 16 + 8) >> 8
            }));
        }
    }
    (own.0, own.1, out)
}

/// What a glass box shows at (x, y): the backdrop brought up, saturated, the fill over it.
fn frosted(backdrop: &Picture, (x, y): (usize, usize), saturate: f32, fill: Color) -> [u8; 3] {
    let rgb = brought_up(backdrop, x, y);
    let s = (saturate * 256.0).round() as i32;
    let lum = (54 * rgb[0] + 183 * rgb[1] + 19 * rgb[2] + 128) >> 8;
    let a = i32::from(fill.a);
    let over = [fill.r, fill.g, fill.b].map(|c| (i32::from(c) * a + 127) / 255);
    std::array::from_fn(|c| {
        let vivid = (lum + (((rgb[c] - lum) * s + 128) >> 8)).clamp(0, 255);
        ((over[c] * 255 + vivid * (255 - a) + pattern(x, y) * 16 + 7) / 255) as u8
    })
}

#[test]
fn a_glass_box_shows_what_is_under_its_layer_blurred_in_whole_levels_exactly() {
    let Some(mut gfx) = gfx("a_glass_box_shows_what_is_under_its_layer_blurred_in_whole_levels_exactly")
    else {
        return;
    };
    let (w, h) = (96u32, 64u32);
    let target = gfx.target(w, h).unwrap();
    gfx.use_graph(&Graph::implicit().glassed(5)).unwrap();
    // Under the glass: stripes of strong colours on whole pixels, which a blur mixes.
    let mut quads: Vec<Quad> = (0..12)
        .map(|at| {
            let colors = [RED, SAND, Color::rgb(0x2050f0), Color::rgb(0x30d080)];
            quad(4.0 + 8.0 * at as f32, 32.0, 8.0, 64.0, colors[at % 4])
        })
        .collect();
    quads.push(quad(48.0, 10.0, 96.0, 4.0, Color::rgb(0xffffff)));
    let first_glass = quads.len() as u32;
    // The glass: a sheet of white at a tenth, square, on whole pixels, saturated 1.5 times.
    let fill = Color { a: 26, ..Color::rgb(0xffffff) };
    let pane = Shape { glass: 1.5, ..Shape::plain(ShapeKind::Box, 0.0, 0.0, 0.0, 0.0) };
    quads.push(Quad { shape: Some(pane), ..quad(48.0, 32.0, 64.0, 40.0, fill) });
    let layers = [(0, 0), (5, first_glass)];
    let batch =
        Batch { layers: &layers, ..Batch::new(BACKGROUND, Camera::pixels(w as f32, h as f32), &quads) };
    gfx.render(&target, &batch, &[], &[]);
    let got = gfx.read(&target).unwrap();

    // The same on the CPU: what is under the glass, then its blur, then the pane.
    let under: Vec<[i32; 3]> = pixels(&got)
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
            let hit = quads[..first_glass as usize]
                .iter()
                .rev()
                .find(|q| (x - q.x).abs() < q.w / 2.0 && (y - q.y).abs() < q.h / 2.0);
            let c = hit.map_or(BACKGROUND, |q| q.color);
            [c.r, c.g, c.b].map(i32::from)
        })
        .collect();
    let scene = (w as usize, h as usize, under);
    let d2 = down(&scene);
    let d4 = down(&d2);
    let d8 = down(&d4);
    let d16 = down(&d8);
    let d32 = down(&d16);
    let d64 = down(&d32);
    let deep = up(&d16, &up(&d32, &d64, 256), 256);
    let backdrop = up(&d2, &up(&d4, &up(&d8, &deep, 256), 256), 256);
    let mut differ = 0;
    for y in 13..51usize {
        for x in 17..79usize {
            let want = frosted(&backdrop, (x, y), 1.5, fill);
            let have = pixel(&got, w, x as u32, y as u32);
            differ += usize::from(have[..3] != want);
        }
    }
    assert_eq!(differ, 0, "every pixel inside the pane is the CPU's, byte for byte");
    // Outside the pane the stripes are as they were drawn: the glass graph moved nothing.
    assert_eq!(pixel(&got, w, 2, 60)[..3], [RED.r, RED.g, RED.b]);
}

#[test]
fn a_glass_box_with_no_backdrop_is_its_fill_alone() {
    let Some(mut gfx) = gfx("a_glass_box_with_no_backdrop_is_its_fill_alone") else { return };
    let target = gfx.target(16, 16).unwrap();
    let fill = Color { a: 128, ..Color::rgb(0xffffff) };
    let pane = Shape { glass: 1.5, ..Shape::plain(ShapeKind::Box, 0.0, 0.0, 0.0, 0.0) };
    let quads = [Quad { shape: Some(pane), ..quad(8.0, 8.0, 16.0, 16.0, fill) }];
    gfx.render(&target, &Batch::new(Color::rgb(0), Camera::pixels(16.0, 16.0), &quads), &[], &[]);
    let got = gfx.read(&target).unwrap();
    assert_eq!(pixel(&got, 16, 8, 8)[..3], [128, 128, 128], "a graph with no glass: the white sheet at half");
}

/// What a glass box shows is what is right behind it, not moved, scaled or turned over:
/// under a pane over four flat quarters of colour (a camera with y up, as a game's frame
/// is) each quarter of the pane, away from the seams by more than the blur reaches, shows
/// its own colour; and a bright dot's blur is brightest where the dot is.
#[test]
fn a_glass_box_shows_what_is_right_behind_it() {
    let Some(mut gfx) = gfx("a_glass_box_shows_what_is_right_behind_it") else { return };
    let (w, h) = (128u32, 96u32);
    // A blur that goes three levels down, to an eighth: the deeper levels are not taken.
    let tuned = [("glass_up_32", [0.0, 0.0]), ("glass_up_16", [0.0, 0.0]), ("glass_up_8", [0.0, 0.0])];
    let target = gfx.target(w, h).unwrap();
    gfx.use_graph(&Graph::implicit().glassed(5)).unwrap();
    let camera = Camera { left: 0.0, right: w as f32, bottom: 0.0, top: h as f32 };
    let colors = [Color::rgb(0xff0000), Color::rgb(0x00ff00), Color::rgb(0x0000ff), Color::rgb(0xffff00)];
    // Bottom left red, bottom right green, top left blue, top right yellow (y up).
    let mut quads = vec![
        quad(32.0, 24.0, 64.0, 48.0, colors[0]),
        quad(96.0, 24.0, 64.0, 48.0, colors[1]),
        quad(32.0, 72.0, 64.0, 48.0, colors[2]),
        quad(96.0, 72.0, 64.0, 48.0, colors[3]),
    ];
    let pane = Shape { glass: 1.0, ..Shape::plain(ShapeKind::Box, 0.0, 0.0, 0.0, 0.0) };
    let clear = Color { a: 0, ..Color::rgb(0) };
    quads.push(Quad { shape: Some(pane), ..quad(64.0, 48.0, 128.0, 96.0, clear) });
    let layers = [(0, 0), (5, 4)];
    gfx.render(
        &target,
        &Batch { layers: &layers, tuned: &tuned, ..Batch::new(Color::rgb(0), camera, &quads) },
        &[],
        &[],
    );
    let got = gfx.read(&target).unwrap();
    // Rows of the picture run from the top: its top left is the blue quarter.
    let at = |x, y| pixel(&got, w, x, y);
    assert_eq!(at(16, 16)[..3], [0, 0, 255], "top left: blue");
    assert_eq!(at(112, 16)[..3], [255, 255, 0], "top right: yellow");
    assert_eq!(at(16, 80)[..3], [255, 0, 0], "bottom left: red");
    assert_eq!(at(112, 80)[..3], [0, 255, 0], "bottom right: green");

    // A dot of white 4 by 4 at (40, 70) in the camera's units (y up), on black.
    let dot = quad(40.0, 70.0, 4.0, 4.0, Color::rgb(0xffffff));
    let quads = [dot, Quad { shape: Some(pane), ..quad(64.0, 48.0, 128.0, 96.0, clear) }];
    let layers = [(0, 0), (5, 1)];
    gfx.render(
        &target,
        &Batch { layers: &layers, tuned: &tuned, ..Batch::new(Color::rgb(0), camera, &quads) },
        &[],
        &[],
    );
    let got = gfx.read(&target).unwrap();
    // The middle of its light, every pixel weighted by its red: where the dot's middle is,
    // pixel 39.5 across and, from the top, 96 - 70 = 26 less a half, 25.5, down.
    let (mut sum, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64);
    for at in 0..w * h {
        let light = f64::from(pixel(&got, w, at % w, at / w)[0]);
        sum += light;
        sx += light * f64::from(at % w);
        sy += light * f64::from(at / w);
    }
    let (x, y) = (sx / sum, sy / sum);
    assert!((x - 39.5).abs() < 0.75 && (y - 25.5).abs() < 0.75, "the blur's middle is at ({x:.2}, {y:.2})");
    // And its blur is about it each way: as much light a few pixels left as right, above as below.
    let light = |x: u32, y: u32| u32::from(pixel(&got, w, x, y)[0]);
    let (l, r, u, d) = (light(32, 26), light(47, 26), light(40, 18), light(40, 33));
    assert!(l.abs_diff(r) <= l.max(r) / 4 + 2 && u.abs_diff(d) <= u.max(d) / 4 + 2, "{l} {r} {u} {d}");
}
