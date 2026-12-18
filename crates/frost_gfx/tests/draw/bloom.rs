//! The bloom's three effects on this machine's device, held byte for byte to the whole
//! numbers of `frost_gfx::bloom`: a device whose shader compiler, sampler or target
//! rounds anything its own way fails here by itself, with no other device to compare.

use frost_gfx::bloom::{self, Levels};
use frost_gfx::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};

use super::*;

/// A picture of every level in no order: bytes from a fixed sequence, opaque.
fn noise(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    let mut rgba = Vec::new();
    for at in 0..width * height {
        // A third of it flat and bright, as a sprite is, the rest any level.
        let flat = (at / 7) % 3 == 0;
        let pixel = if flat { [255, 127, 171] } else { [next(), next(), next()] };
        rgba.extend(pixel);
        rgba.push(255);
    }
    rgba
}

/// Draws the picture `seed` makes over a frame `width` by `height`, one of its pixels to
/// a pixel of the frame, through the graph in use, and reads the frame.
fn drawn(gfx: &mut Gfx, width: u32, height: u32, seed: u32) -> Vec<u8> {
    let target = gfx.target(width, height).unwrap();
    let image = gfx.image(width, height, &noise(width, height, seed), Filter::Nearest).unwrap();
    let (w, h) = (width as f32, height as f32);
    let quads = [Quad { image: Some(0), ..quad(w / 2.0, h / 2.0, w, h, Color::rgb(0xffffff)) }];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(w, h), &quads), &[image], &[]);
    gfx.read(&target).unwrap()
}

/// The first pixel two pictures differ at, said for a failed test.
fn same(name: &str, device: &[u8], whole: &[u8], width: u32) {
    assert_eq!(device.len(), whole.len(), "{name}");
    let differing = pixels(device).iter().zip(pixels(whole)).filter(|(a, b)| a != b).count();
    if let Some(at) = pixels(device).iter().zip(pixels(whole)).position(|(a, b)| a != b) {
        let (x, y) = (at as u32 % width, at as u32 / width);
        panic!(
            "{name}: {differing} pixels of the device's differ from the whole numbers', the first at \
             {x}, {y}: {:?} drawn, {:?} worked out",
            pixels(device)[at],
            pixels(whole)[at]
        );
    }
}

#[test]
fn the_engine_s_bloom_is_the_whole_numbers_worked_out_on_the_cpu_byte_for_byte() {
    let Some(mut gfx) = gfx("the_engine_s_bloom_is_the_whole_numbers_worked_out_on_the_cpu_byte_for_byte")
    else {
        return;
    };
    // Frames four divides and frames it does not, and numbers a float does not hold whole.
    let sizes = [(64, 36), (480, 270), (30, 17), (101, 7), (5, 3)];
    let numbers = [
        (0.5, 1.0),
        (0.5, 2.0),
        (0.6, 1.0),
        (0.85, 1.5),
        (0.8, 0.8),
        (0.0, 0.37),
        (0.999, 64.0),
        (0.3, -0.7),
    ];
    for (at, (width, height)) in sizes.into_iter().enumerate() {
        for (threshold, strength) in numbers {
            gfx.use_graph(&Graph::implicit().bloomed(threshold, strength, true)).unwrap();
            let frame = drawn(&mut gfx, width, height, at as u32);
            let (_, _, scene) = gfx.read_target("scene").unwrap();
            let mut levels: Vec<u8> = scene.clone();
            levels.sort_unstable();
            levels.dedup();
            assert!(
                levels.len() > 200 || width * height < 1000,
                "the scene holds most levels: {}",
                levels.len()
            );
            let name = format!("{width} by {height}, threshold {threshold}, strength {strength}");
            let scene = Levels { width, height, rgba: &scene };
            let (small, low) = (width.div_ceil(4), height.div_ceil(4));
            let glow = bloom::bright(scene, small, low, threshold);
            same(&format!("bright, {name}"), &gfx.read_target("glow").unwrap().2, &glow, small);
            let soft = bloom::blur(Levels { width: small, height: low, rgba: &glow }, small, low);
            same(&format!("blur, {name}"), &gfx.read_target("soft").unwrap().2, &soft, small);
            same(&format!("add, {name}"), &frame, &bloom::bloom(scene, threshold, strength), width);
        }
    }
}

/// A game's own graph of the same effects: a glow the frame's size, softened twice, and
/// one a third of it, between 8-bit targets all.
#[test]
fn a_game_s_own_graph_of_the_three_effects_is_the_whole_numbers_too() {
    let Some(mut gfx) = gfx("a_game_s_own_graph_of_the_three_effects_is_the_whole_numbers_too") else {
        return;
    };
    let target = |name: &str, size| TargetSpec { name: name.to_owned(), format: Format::Rgba8, size };
    let pass = |name: &str, work: Work, into: &str, read: &[&str]| PassSpec {
        name: name.to_owned(),
        work,
        into: into.to_owned(),
        read: read.iter().map(|read| (*read).to_owned()).collect(),
        depth: None,
    };
    let effect = |name: &str| Work::Effect { name: name.to_owned(), threshold: 0.75, strength: 1.25 };
    for (divided, small) in [(1, (50, 26)), (3, (17, 9))] {
        let size = if divided == 1 { Size::Frame } else { Size::Divided(divided) };
        let graph = Graph {
            targets: vec![
                target("scene", Size::Frame),
                target("glow", size),
                target("soft", size),
                target("wide", size),
            ],
            passes: vec![
                pass("world", Work::Layers { from: i32::MIN, to: i32::MAX }, "scene", &[]),
                pass("bright", effect("bright"), "glow", &["scene"]),
                pass("soften", effect("blur"), "soft", &["glow"]),
                pass("widen", effect("blur"), "wide", &["soft"]),
                pass("bloom", effect("add"), FRAME, &["scene", "wide"]),
            ],
            materials: Vec::new(),
            effects: Vec::new(),
            raster: Default::default(),
        };
        gfx.use_graph(&graph).unwrap();
        let (width, height) = (50, 26);
        let frame = drawn(&mut gfx, width, height, 9);
        let (_, _, picture) = gfx.read_target("scene").unwrap();
        let scene = Levels { width, height, rgba: &picture };
        fn of(small: (u32, u32), rgba: &[u8]) -> Levels<'_> {
            Levels { width: small.0, height: small.1, rgba }
        }
        let levels = |rgba| of(small, rgba);
        let glow = bloom::bright(scene, small.0, small.1, 0.75);
        let soft = bloom::blur(levels(&glow), small.0, small.1);
        let wide = bloom::blur(levels(&soft), small.0, small.1);
        let whole = bloom::add(scene, levels(&wide), width, height, 1.25);
        same(&format!("a glow 1/{divided} of the frame"), &frame, &whole, width);
    }
}
