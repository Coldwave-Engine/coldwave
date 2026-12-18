//! Boxes, their shadows and rounded clips (`ShapeKind::Box`, `Shadow`, `Inset`), drawn on
//! the device and held to the same formulas worked on the CPU here, pixel by pixel: the
//! reference picture is `quad.wgsl`'s arithmetic in `f32`, blended as the target blends.

use super::*;

/// One shape's numbers as the shader reads them, for the reference.
#[derive(Clone, Copy)]
struct Drawn {
    quad: Quad,
    shape: Shape,
    /// The clip's rectangle and radius, if any.
    clip: Option<([f32; 4], f32)>,
}

fn rounded(p: [f32; 2], half: [f32; 2], r: [f32; 4]) -> f32 {
    let (left, right) = if p[1] > 0.0 { (r[0], r[1]) } else { (r[3], r[2]) };
    let radius = if p[0] > 0.0 { right } else { left };
    let q = [p[0].abs() - half[0] + radius, p[1].abs() - half[1] + radius];
    let outside = q[0].max(0.0).hypot(q[1].max(0.0));
    q[0].max(q[1]).min(0.0) + outside - radius
}

fn covered(distance: f32, pixel: f32) -> f32 {
    (0.5 - distance / pixel).clamp(0.0, 1.0)
}

/// A coverage to the nearest 256th, a half up, as `quad.wgsl`'s `stepped`.
fn stepped(cover: f32) -> f32 {
    (cover * 256.0 + 0.5).floor() / 256.0
}

fn blurred(distance: f32, sigma: f32) -> f32 {
    let x = distance.abs() / (sigma * std::f32::consts::SQRT_2);
    let s = 1.0 + x * (0.278_393 + x * (0.230_389 + x * (0.000_972 + x * 0.078_108)));
    let s2 = s * s;
    let sign = if distance > 0.0 {
        1.0
    } else if distance < 0.0 {
        -1.0
    } else {
        0.0
    };
    0.5 - 0.5 * sign * (1.0 - 1.0 / (s2 * s2))
}

fn soft(distance: f32, blur: f32, pixel: f32) -> f32 {
    if blur < pixel {
        covered(distance, pixel)
    } else {
        blurred(distance, blur * 0.5)
    }
}

fn dither(x: u32, y: u32) -> f32 {
    let (px, py) = (x & 3, y & 3);
    let xx = px ^ py;
    let level = ((xx & 1) << 3) | ((py & 1) << 2) | (xx & 2) | ((py & 2) >> 1);
    ((level as f32 + 0.5) / 16.0 - 0.5) / 255.0
}

fn pattern(x: u32, y: u32) -> u32 {
    let (px, py) = (x & 3, y & 3);
    let xx = px ^ py;
    ((xx & 1) << 3) | ((py & 1) << 2) | (xx & 2) | ((py & 2) >> 1)
}

/// A colour's whole levels, its alpha multiplied in and rounded once.
fn levels(color: Color) -> [u32; 4] {
    let a = u32::from(color.a);
    let times = |c: u8| (u32::from(c) * a + 127) / 255;
    [times(color.r), times(color.g), times(color.b), a]
}

/// The shader's `graded`: the gradient in whole levels, the pattern rounding it.
fn graded(first: Color, middle: Color, last: Color, stops: u32, k: u32, (x, y): (u32, u32)) -> [f32; 4] {
    let (mut from, mut to, mut j) = (levels(first), levels(last), k);
    if stops >= 3 {
        if k < 128 {
            (to, j) = (levels(middle), k * 2);
        } else {
            (from, j) = (levels(middle), k * 2 - 256);
        }
    }
    let sum: [u32; 4] = std::array::from_fn(|i| from[i] * (256 - j) + to[i] * j);
    let alpha = (sum[3] + 128) >> 8;
    let rgb = |c: u32| ((c + pattern(x, y) * 16 + 8) >> 8).min(alpha);
    [rgb(sum[0]), rgb(sum[1]), rgb(sum[2]), alpha].map(|v| v as f32 / 255.0)
}

fn straight(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.a].map(|c| f32::from(c) / 255.0)
}

fn times_alpha([r, g, b, a]: [f32; 4]) -> [f32; 4] {
    [r * a, g * a, b * a, a]
}

/// What the shader gives at the pixel (x, y) of a camera of pixels, `pixel` of the
/// quad's units to a pixel of the frame: the colour multiplied by its alpha.
fn shaded(drawn: &Drawn, x: u32, y: u32, pixel: f32) -> [f32; 4] {
    let Drawn { quad, shape, clip } = *drawn;
    let (wx, wy) = ((x as f32 + 0.5) * pixel, (y as f32 + 0.5) * pixel);
    let p = [wx - quad.x, wy - quad.y];
    let half = [quad.w.abs() / 2.0, quad.h.abs() / 2.0];
    let r = shape.corners;
    let grain = dither(x, y);
    let mut out = match shape.kind {
        ShapeKind::Box => {
            let outer = stepped(covered(rounded(p, half, r), pixel));
            let thick = shape.width;
            let mut inner = outer;
            if thick > 0.0 {
                let within = half.map(|h| (h - thick).max(0.0));
                inner =
                    stepped(covered(rounded(p, within, r.map(|r| (r - thick).max(0.0))), pixel)).min(outer);
            }
            let mut fill = times_alpha(straight(quad.color));
            let stops = (shape.dash + 0.5) as u32;
            if stops >= 2 {
                let along = [shape.from, shape.to];
                let reach = along[0].abs() * half[0] + along[1].abs() * half[1];
                let t = (0.5 + (p[0] * along[0] + p[1] * along[1]) / (2.0 * reach).max(1e-6)).clamp(0.0, 1.0);
                let k = ((t * 256.0 + 0.015625) as u32).min(256);
                fill = graded(quad.color, shape.paint[2], shape.paint[1], stops, k, (x, y));
            }
            let border = times_alpha(straight(shape.paint[0]));
            std::array::from_fn(|i| border[i] * (outer - inner) + fill[i] * inner)
        }
        ShapeKind::Shadow | ShapeKind::Inset => {
            let mut alpha;
            if shape.kind == ShapeKind::Shadow {
                let shadow = half.map(|h| (h - shape.to).max(0.0));
                let spread = shape.from;
                let grown = r.map(|r| if r > 0.0 { r + spread } else { 0.0 }.max(0.0));
                alpha = soft(rounded(p, shadow, grown), shape.width, pixel);
                let cast = shadow.map(|h| (h - spread).max(0.0));
                let moved = [p[0] + shape.offset[0], p[1] + shape.offset[1]];
                alpha *= 1.0 - covered(rounded(moved, cast, r), pixel);
            } else {
                let within = half.map(|h| (h - shape.to).max(0.0));
                let inner = r.map(|r| (r - shape.to).max(0.0));
                let inside = covered(rounded(p, within, inner), pixel);
                let hole = within.map(|h| (h - shape.from).max(0.0));
                let moved = [p[0] - shape.offset[0], p[1] - shape.offset[1]];
                let lit =
                    soft(rounded(moved, hole, inner.map(|r| (r - shape.from).max(0.0))), shape.width, pixel);
                alpha = inside * (1.0 - lit);
            }
            alpha *= f32::from(quad.color.a) / 255.0;
            if alpha > 0.0 && alpha < 1.0 {
                alpha = (alpha + grain).clamp(0.0, 1.0);
            }
            let c = straight(quad.color);
            [c[0] * alpha, c[1] * alpha, c[2] * alpha, alpha]
        }
        _ => unreachable!("the reference draws boxes and their shadows"),
    };
    if let Some((rect, radius)) = clip {
        let middle = [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0];
        let half = [(rect[2] - rect[0]).abs() / 2.0, (rect[3] - rect[1]).abs() / 2.0];
        let kept = covered(rounded([wx - middle[0], wy - middle[1]], half, [radius; 4]), pixel);
        out = out.map(|c| c * kept);
    }
    // A box leaves the shader in whole levels (`quad.wgsl`), so its blend never meets a half.
    out.map(|c| (c * 255.0 + 0.5).floor() / 255.0)
}

/// The picture of `drawn` over `clear`, `pixel` quad units a pixel, as the target blends:
/// colour plus what is behind times one less alpha, rounded once to 8 bits.
fn reference(drawn: &[Drawn], clear: Color, (w, h): (u32, u32), pixel: f32) -> Vec<[f32; 4]> {
    let mut picture = vec![straight(clear); (w * h) as usize];
    for one in drawn {
        for y in 0..h {
            for x in 0..w {
                let src = shaded(one, x, y, pixel);
                let dst = &mut picture[(y * w + x) as usize];
                *dst = std::array::from_fn(|i| src[i] + dst[i] * (1.0 - src[3]));
                // The target holds 8 bits between draws.
                *dst = dst.map(|c| (c * 255.0).round() / 255.0);
            }
        }
    }
    picture
}

/// The largest difference between the device's picture and the reference, in levels, and
/// how many pixels differ at all.
fn apart(device: &[u8], reference: &[[f32; 4]]) -> (u8, usize) {
    let mut most = 0u8;
    let mut differ = 0;
    for (at, (got, want)) in pixels(device).iter().zip(reference).enumerate() {
        let want = want.map(|c| (c * 255.0).round() as u8);
        let off = (0..4).map(|i| got[i].abs_diff(want[i])).max().unwrap_or(0);
        if off > 1 && std::env::var("BOXES_DEBUG").is_ok() {
            eprintln!("pixel {at}: got {got:?} want {want:?}");
        }
        most = most.max(off);
        differ += usize::from(off > 0);
    }
    (most, differ)
}

fn boxed(x: f32, y: f32, w: f32, h: f32, color: Color, shape: Shape) -> Quad {
    Quad { shape: Some(shape), ..quad(x, y, w, h, color) }
}

fn box_shape(corners: [f32; 4], border: f32, border_color: Color) -> Shape {
    Shape {
        corners,
        paint: [border_color, BACKGROUND, BACKGROUND],
        ..Shape::plain(ShapeKind::Box, border, 0.0, 0.0, 0.0)
    }
}

/// A box with rounded corners, one of them its own, and a border inside its edge, at
/// fractional places and from half to four times its size, is the reference's within a
/// level: its edges are one pixel soft at every scale.
#[test]
fn a_rounded_box_with_a_border_is_its_formula_at_every_scale() {
    let Some(mut gfx) = gfx("a_rounded_box_with_a_border_is_its_formula_at_every_scale") else { return };
    // A box 32 by 20 units, its corners 4, 1.5, 0 and 7, a border 1 thick, its middle off
    // the grid; drawn at `scale` pixels a unit into a frame 40 by 28 units.
    let shape = box_shape([4.0, 1.5, 0.0, 7.0], 1.0, SAND);
    let quad = boxed(20.3, 14.15, 32.0, 20.0, RED, shape);
    for scale in [0.5f32, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0] {
        let (w, h) = ((40.0 * scale).ceil() as u32, (28.0 * scale).ceil() as u32);
        let target = gfx.target(w, h).unwrap();
        let pixel = 1.0 / scale;
        let camera = Camera::pixels(w as f32 * pixel, h as f32 * pixel);
        gfx.render(&target, &Batch::new(BACKGROUND, camera, &[quad]), &[], &[]);
        let got = gfx.read(&target).unwrap();
        let want = reference(&[Drawn { quad, shape, clip: None }], BACKGROUND, (w, h), pixel);
        let (most, differ) = apart(&got, &want);
        assert!(most <= 1, "at {scale}x a pixel is {most} levels from the reference ({differ} differ)");
    }
}

/// A border the colour of the fill leaves no seam where they meet, and a see-through white
/// box over white is white everywhere, its edge too: no dark fringe.
#[test]
fn a_border_meets_its_fill_with_no_seam_and_an_edge_has_no_dark_fringe() {
    let Some(mut gfx) = gfx("a_border_meets_its_fill_with_no_seam_and_an_edge_has_no_dark_fringe") else {
        return;
    };
    let (w, h) = (64, 48);
    let target = gfx.target(w, h).unwrap();
    let camera = Camera::pixels(w as f32, h as f32);
    let corners = [9.5, 9.5, 9.5, 9.5];
    let mut draw = |quads: &[Quad], clear| {
        gfx.render(&target, &Batch::new(clear, camera, quads), &[], &[]);
        gfx.read(&target).unwrap()
    };
    let bare = draw(&[boxed(32.2, 24.4, 50.0, 30.0, SAND, box_shape(corners, 0.0, SAND))], BACKGROUND);
    let bordered = draw(&[boxed(32.2, 24.4, 50.0, 30.0, SAND, box_shape(corners, 3.3, SAND))], BACKGROUND);
    let most = pixels(&bare)
        .iter()
        .zip(pixels(&bordered))
        .map(|(a, b)| (0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap())
        .max()
        .unwrap();
    assert!(most <= 1, "a border the fill's colour is {most} levels off the bare box");
    let white = Color { a: 128, ..Color::rgb(0xffffff) };
    let over_white =
        draw(&[boxed(32.2, 24.4, 50.0, 30.0, white, box_shape(corners, 2.0, white))], Color::rgb(0xffffff));
    assert!(pixels(&over_white).iter().all(|p| p[..3] == [255, 255, 255]), "white over white stays white");
}

/// A soft shadow, a glow and an inset shadow are their formulas within a level, and a long
/// soft edge shows no bands: averaged over the 4 by 4 pattern, each block is within half a
/// level of the exact shadow.
#[test]
fn shadows_glows_and_inset_shadows_are_their_formulas_with_no_bands() {
    let Some(mut gfx) = gfx("shadows_glows_and_inset_shadows_are_their_formulas_with_no_bands") else {
        return;
    };
    let (w, h) = (160, 120);
    let target = gfx.target(w, h).unwrap();
    let camera = Camera::pixels(w as f32, h as f32);
    let corners = [12.0, 12.0, 4.0, 4.0];
    // A box 70 by 50 at (80, 60): its shadow 6 below and right, blurred 24, spread 2; the
    // shadow's quad reaches past it by 3 sigmas.
    let (blur, spread, offset) = (24.0f32, 2.0f32, [6.0f32, 6.0]);
    let margin = blur * 1.5;
    let shadow = Shape { corners, offset, ..Shape::plain(ShapeKind::Shadow, blur, spread, margin, 0.0) };
    let ink = Color { a: 200, ..Color::rgb(0x000000) };
    let shadow_quad = boxed(
        80.0 + offset[0],
        60.0 + offset[1],
        70.0 + 2.0 * (spread + margin),
        50.0 + 2.0 * (spread + margin),
        ink,
        shadow,
    );
    let fill = box_shape(corners, 1.0, Color::rgb(0x3a4050));
    let body = boxed(80.0, 60.0, 70.0, 50.0, Color::rgb(0x2c313c), fill);
    let inset = Shape { corners, offset: [0.0, 4.0], ..Shape::plain(ShapeKind::Inset, 8.0, 0.0, 1.0, 0.0) };
    let inner = boxed(80.0, 60.0, 70.0, 50.0, Color { a: 160, ..Color::rgb(0x000000) }, inset);
    let glow_shape = Shape { corners: [6.0; 4], ..Shape::plain(ShapeKind::Shadow, 10.0, 3.0, 15.0, 0.0) };
    let glow = boxed(25.0, 25.0, 20.0 + 36.0, 14.0 + 36.0, Color::rgb(0xf2a53b), glow_shape);
    let quads = [shadow_quad, body, inner, glow];
    gfx.render(&target, &Batch::new(BACKGROUND, camera, &quads), &[], &[]);
    let got = gfx.read(&target).unwrap();
    let drawn: Vec<Drawn> =
        quads.iter().map(|quad| Drawn { quad: *quad, shape: quad.shape.unwrap(), clip: None }).collect();
    let want = reference(&drawn, BACKGROUND, (w, h), 1.0);
    let (most, differ) = apart(&got, &want);
    assert!(most <= 1, "a pixel is {most} levels from the reference ({differ} differ)");

    // A long, faint shadow alone, of a box 60 by 20 in the middle: its 4 by 4 blocks hold
    // its exact level on average.
    let faint = Color { a: 60, ..Color::rgb(0x000000) };
    let long = Shape { corners: [0.0; 4], ..Shape::plain(ShapeKind::Shadow, 120.0, 0.0, 50.0, 0.0) };
    let ramp = boxed(80.0, 60.0, 160.0, 120.0, faint, long);
    gfx.render(&target, &Batch::new(Color::rgb(0xffffff), camera, &[ramp]), &[], &[]);
    let got = gfx.read(&target).unwrap();
    for by in (0..h).step_by(4) {
        for bx in (0..w).step_by(4) {
            let (mut sum, mut exact) = (0.0, 0.0);
            for y in by..by + 4 {
                for x in bx..bx + 4 {
                    sum += f32::from(pixel(&got, w, x, y)[0]);
                    let p = [x as f32 + 0.5 - 80.0, y as f32 + 0.5 - 60.0];
                    let distance = rounded(p, [30.0, 10.0], [0.0; 4]);
                    let alpha = blurred(distance, 60.0) * (1.0 - covered(distance, 1.0)) * 60.0 / 255.0;
                    exact += 255.0 * (1.0 - alpha);
                }
            }
            let off = (sum - exact).abs() / 16.0;
            assert!(off <= 0.5, "the block at ({bx}, {by}) is {off} levels from the exact shadow: a band");
        }
    }
}

/// A gradient of two colours and of three at an angle is its formula: whole levels, the
/// ordered pattern rounding each pixel, the same arithmetic as the shader's in `u32`.
#[test]
fn gradients_of_two_and_three_colours_are_their_formula() {
    let Some(mut gfx) = gfx("gradients_of_two_and_three_colours_are_their_formula") else { return };
    let (w, h) = (128, 64);
    let target = gfx.target(w, h).unwrap();
    let camera = Camera::pixels(w as f32, h as f32);
    let (sin, cos) = 0.5f32.sin_cos();
    let two = Shape {
        corners: [10.0; 4],
        paint: [SAND, Color::rgb(0x2050f0), BACKGROUND],
        ..Shape::plain(ShapeKind::Box, 0.0, 1.0, 0.0, 2.0)
    };
    let three = Shape {
        corners: [0.0, 20.0, 0.0, 20.0],
        paint: [SAND, Color { a: 90, ..Color::rgb(0x20f050) }, Color::rgb(0xffffff)],
        ..Shape::plain(ShapeKind::Box, 2.0, cos, sin, 3.0)
    };
    let quads = [boxed(32.0, 32.0, 56.0, 56.0, RED, two), boxed(96.0, 32.0, 56.0, 56.0, RED, three)];
    gfx.render(&target, &Batch::new(BACKGROUND, camera, &quads), &[], &[]);
    let got = gfx.read(&target).unwrap();
    let drawn: Vec<Drawn> =
        quads.iter().map(|quad| Drawn { quad: *quad, shape: quad.shape.unwrap(), clip: None }).collect();
    let (most, differ) = apart(&got, &reference(&drawn, BACKGROUND, (w, h), 1.0));
    // A pixel whose place along the gradient falls on a 256th within the rounding of a
    // float takes the step next to it: a level, two in a gradient of three colours.
    assert!(most <= 2, "a pixel is {most} levels from the reference ({differ} differ)");
}

/// Quads in a clip whose corners are rounded are cut by them as a box's edge is: a plain
/// rectangle and a shape alike, in one draw with the box that holds them.
#[test]
fn a_rounded_clip_cuts_plain_quads_and_shapes_at_its_corners() {
    let Some(mut gfx) = gfx("a_rounded_clip_cuts_plain_quads_and_shapes_at_its_corners") else { return };
    let (w, h) = (80, 60);
    let target = gfx.target(w, h).unwrap();
    let camera = Camera::pixels(w as f32, h as f32);
    let rect = [10.0, 10.0, 70.0, 50.0];
    let inside = quad(40.0, 30.0, 70.0, 50.0, SAND);
    let clips = [(0, 1, rect, 12.0)];
    gfx.render(&target, &Batch { clips: &clips, ..Batch::new(BACKGROUND, camera, &[inside]) }, &[], &[]);
    let got = gfx.read(&target).unwrap();
    let as_box = Shape::plain(ShapeKind::Box, 0.0, 0.0, 0.0, 0.0);
    let drawn = Drawn { quad: inside, shape: as_box, clip: Some((rect, 12.0)) };
    let mut want = reference(&[drawn], BACKGROUND, (w, h), 1.0);
    // The scissor keeps the rectangle's whole pixels.
    for (at, pixel) in want.iter_mut().enumerate() {
        let (x, y) = ((at as u32 % w) as f32, (at as u32 / w) as f32);
        if x < rect[0] || x >= rect[2] || y < rect[1] || y >= rect[3] {
            *pixel = straight(BACKGROUND);
        }
    }
    let (most, differ) = apart(&got, &want);
    assert!(most <= 1, "a pixel is {most} levels from the reference ({differ} differ)");
    assert_eq!(pixel(&got, w, 10, 10), bytes(BACKGROUND), "the corner is cut");
    assert_eq!(pixel(&got, w, 40, 10), bytes(SAND), "the edge between corners is whole");
}
