//! How far a browser's picture of a lit 3D fixture may be from the native one.
//!
//! The lit bound: at most one level in any channel, on at most 0.01% of the pixels.
//!
//! A fixture drawn with `[render] msaa = 4` has one more rule, for WebGL2 alone. The four
//! samples of a pixel on an edge are averaged by the graphics API, not by the engine:
//! natively and with WebGPU by the device's own resolve, in WebGL2 by `blitFramebuffer`,
//! which is all WebGL2 has (a shader there cannot read a sample), and the two round their
//! own way. Measured on an Apple M4 Max in Chrome (ANGLE on Metal): four samples whose sum
//! leaves a half, say two of 24 and two of 255, are 140 natively and 139 in WebGL2, and a
//! float target's resolve differs in its last bit, which the tone map then rounds either
//! way. So a pixel the resolve mixed may be one level off in WebGL2, and nothing else may:
//! - a mixed pixel is one whose native picture with four samples differs from the native
//!   picture of the same fixture with one, both taken by the test;
//! - at a mixed pixel WebGL2 may differ by at most one level, on at most a quarter of the
//!   mixed pixels (measured: 181 of 1,816 in fixtures/edges, 116 of 1,815 with a float
//!   target, 120 of 2,123 with a float target and ACES; how many sums leave a half depends
//!   on the scene's colours, so the quarter is two and a half times the most measured, and
//!   a resolve that is wrong, which moves most of them or any by two levels, is still
//!   caught);
//! - everywhere else, and for WebGPU everywhere, the lit bound as it was (WebGPU measured
//!   0 pixels on both).
//!
//! A meadow of blades with four samples (`fixtures/sward/game.toml`) has a check of its own in
//! WebGL2, [`rounded_held`]: nearly every pixel of it is an edge, and at some hundreds the mean
//! of the samples is the number one sample gives, so the two native pictures do not tell that
//! they were mixed. It says what a rounding is and a wrong sum is not: one level, and down.
//!
//! A lit fixture that exports a `.ktx2` has a bound of its own, [`blocks_held`], in place of
//! the above: its pictures are made into the device's blocks as the game loads (ASTC, BC7,
//! ETC2, or RGBA where there are none), a browser's device need not read the kind the native
//! one does, and each decodes its blocks its own way. Measured on an Apple M4 Max in Chrome,
//! fixtures/packed at 480 by 270 (129,600 pixels): WebGL2 against native 4,857 pixels by up
//! to 3 levels, WebGPU 4,045 by up to 3. Native ETC2 was up to 10 from the browsers, so
//! another device needs its own measurement before it is judged by these numbers. The
//! owner set this bound on 3 Dec 2026: at most 4 levels in any channel, on at most 5% of the
//! pixels, both at once, and only for these pictures. A KTX2 picture that is not lit (a
//! sprite) is RGBA everywhere and is held to the pixel.
//!
//! None of these is widened without the maintainers.
use super::browser::*;

/// The most levels a channel of a lit picture with KTX2 pictures in it may be from native.
const BLOCK_LEVELS: u8 = 4;
/// The share of such a picture's pixels that may differ at all: 1 in 20, which is 5%.
const BLOCK_SHARE: usize = 20;

/// The share of the pixels a resolve mixed that WebGL2 may have one level off: 1 in 4.
const MIXED_SHARE: usize = 4;

/// Whether `web`, a browser's picture by `backend` ("gl" or "gpu"), is within the bound of
/// `native`, both RGB bytes of `pixels` pixels. `single` is the native picture of the
/// same fixture with one sample, for a fixture drawn with four; None for any other.
pub(crate) fn held(backend: &str, native: &[u8], web: &[u8], single: Option<&[u8]>) -> Result<(), String> {
    let pixels = native.len() / 3;
    let most = pixels / 10_000;
    let triples = |bytes: &'_ [u8]| bytes.as_chunks::<3>().0.to_vec();
    let (native, web) = (triples(native), triples(web));
    let mixed: Vec<bool> = match single {
        Some(single) if backend == "gl" => native.iter().zip(triples(single)).map(|(a, b)| *a != b).collect(),
        _ => vec![false; pixels],
    };
    // Differing pixels and the largest difference: at mixed pixels, then at the others.
    let mut found = [(0usize, 0u8); 2];
    for ((a, b), mixed) in native.iter().zip(&web).zip(&mixed) {
        if a != b {
            let (count, largest) = &mut found[usize::from(!*mixed)];
            *count += 1;
            *largest = (0..3).map(|c| a[c].abs_diff(b[c])).fold(*largest, u8::max);
        }
    }
    let [(edge, edge_by), (rest, rest_by)] = found;
    if rest_by > 1 || rest > most {
        return Err(format!(
            "the {backend} picture is past the lit bound: {rest} pixels differ (at most {most}), by up to {rest_by} (at most 1)"
        ));
    }
    let edges = mixed.iter().filter(|mixed| **mixed).count();
    if edge_by > 1 || edge > edges / MIXED_SHARE {
        return Err(format!(
            "the {backend} picture is past the bound for edges four samples made: {edge} of {edges} such pixels differ (at most {}), by up to {edge_by} (at most 1)",
            edges / MIXED_SHARE
        ));
    }
    Ok(())
}

/// Of 100 channels that WebGL2's resolve rounded otherwise, how many at least are a level down.
const DOWN_SHARE: usize = 99;

/// Whether `web`, WebGL2's picture of a meadow with four samples a pixel, differs from `native`
/// by the rounding of its resolve and by nothing else: no channel by more than one level, of
/// those that differ at least [`DOWN_SHARE`] in 100 a level down (it rounds a half down, the
/// device's own resolve up), and no more pixels than one in [`MIXED_SHARE`] of those the resolve
/// is seen to have mixed. `single` is the native picture with one sample. A sum that is wrong
/// goes up as often as down, or by more than one level, or moves the whole picture.
///
/// Measured on an Apple M4 Max in Chrome, `fixtures/sward/game.toml` at its five steps: 8,406
/// channels a level down and 11 up, none by two, on at most 2.8% of the mixed pixels.
pub(crate) fn rounded_held(native: &[u8], web: &[u8], single: &[u8]) -> Result<(), String> {
    let (mut down, mut up, mut most) = (0, 0, 0);
    for (a, b) in native.iter().zip(web).filter(|(a, b)| a != b) {
        *(if b < a { &mut down } else { &mut up }) += 1;
        most = most.max(a.abs_diff(*b));
    }
    let apart = |other: &[u8]| {
        native.as_chunks::<3>().0.iter().zip(other.as_chunks::<3>().0).filter(|(a, b)| a != b).count()
    };
    let (pixels, mixed) = (apart(web), apart(single));
    if native.len() != web.len()
        || most > 1
        || down * 100 < (down + up) * DOWN_SHARE
        || pixels > mixed / MIXED_SHARE
    {
        return Err(format!(
            "the gl picture differs by more than its resolve's rounding: {down} channels are down and {up} up (at least {DOWN_SHARE} in 100 down), by up to {most} (at most 1), on {pixels} pixels (at most {} of the {mixed} mixed)",
            mixed / MIXED_SHARE
        ));
    }
    Ok(())
}

/// Whether `web`, a browser's picture by `backend` of a lit fixture that exports a `.ktx2`,
/// is within that fixture's bound of `native`, both RGB bytes: no channel more than
/// [`BLOCK_LEVELS`] off, and no more than one pixel in [`BLOCK_SHARE`] differing. Both must
/// hold; see the top of this file for where the numbers are from.
pub(crate) fn blocks_held(backend: &str, native: &[u8], web: &[u8]) -> Result<(), String> {
    let pixels = native.len() / 3;
    let most = pixels / BLOCK_SHARE;
    let pairs = || native.as_chunks::<3>().0.iter().zip(web.as_chunks::<3>().0);
    let differing = pairs().filter(|(a, b)| a != b).count();
    let largest = pairs().flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c]))).max().unwrap_or(0);
    if native.len() != web.len() || largest > BLOCK_LEVELS || differing > most {
        return Err(format!(
            "the {backend} picture is past the bound for pictures in blocks: {differing} of {pixels} pixels differ (at most {most}), by up to {largest} (at most {BLOCK_LEVELS})"
        ));
    }
    Ok(())
}

/// The native picture of step `step` of the game at `game` as it is with one sample a
/// pixel, when its project file asks for four (`msaa = 4`); None when it does not. The
/// fixture is copied into `folder` with that one line changed, and drawn from there; with
/// `processor`, its live light traced on the processor (`FROST_LIVE_ON_PROCESSOR`), as WebGL2
/// traces it.
pub(crate) fn single_sample(game: &Path, folder: &Path, step: &str, processor: bool) -> Option<Vec<u8>> {
    let project = fs::read_to_string(game).unwrap();
    if !project.lines().any(|line| line.trim() == "msaa = 4") {
        return None;
    }
    let copy = folder.join("one-sample");
    copy_folder(game.parent().unwrap(), &copy);
    let single = copy.join(game.file_name().unwrap());
    fs::write(&single, project.replace("\nmsaa = 4\n", "\nmsaa = 1\n")).unwrap();
    let (_, (.., picture)) = native(&single, &folder.join("native-one-sample.png"), step, processor);
    Some(picture)
}

/// `frost run --headless --steps STEP --shot SHOT GAME`, with its view projection printed,
/// and live light traced on the processor when `processor`, as WebGL2 traces it
/// (`FROST_LIVE_ON_PROCESSOR`): what it printed and the picture.
pub(crate) fn native(game: &Path, shot: &Path, step: &str, processor: bool) -> (String, (u32, u32, Vec<u8>)) {
    let run = frost()
        .args(["run", "--headless", "--steps", step, "--shot"])
        .arg(shot)
        .arg(game)
        .env("FROST_VIEW_PROJECTION", "1")
        .env("FROST_LIVE_ON_PROCESSOR", if processor { "1" } else { "0" })
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    (String::from_utf8(run.stdout).unwrap(), rgb(&fs::read(shot).unwrap()))
}

/// Copies a fixture's files, but nothing a tool left in it (`.frost`).
pub(crate) fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
        let (path, name) = (entry.path(), entry.file_name());
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            copy_folder(&path, &to.join(&name));
        } else {
            fs::copy(&path, to.join(&name)).unwrap();
        }
    }
}

/// A picture of 40,000 pixels, grey 100, with `changes` (pixel, red) written over it.
#[cfg(test)]
fn picture(changes: &[(usize, u8)]) -> Vec<u8> {
    let mut bytes = vec![100; 40_000 * 3];
    for &(pixel, red) in changes {
        bytes[pixel * 3] = red;
    }
    bytes
}

#[test]
fn an_edge_four_samples_made_may_be_one_level_off_in_webgl2_and_nothing_else_may() {
    // Eight pixels the resolve mixed: with four samples they are 140 where one gives 255.
    let edge: Vec<(usize, u8)> = (0..8).map(|pixel| (pixel, 140)).collect();
    let (native, single) =
        (picture(&edge), picture(&edge.iter().map(|&(p, _)| (p, 255)).collect::<Vec<_>>()));
    let with = |more: &[(usize, u8)]| picture(&[&edge[..], more].concat());

    // Two of the eight a level down, as WebGL2 rounds a half: held there, with the fixture's
    // one-sample picture to say where the edges are.
    let rounded = with(&[(0, 139), (5, 139)]);
    held("gl", &native, &rounded, Some(&single)).unwrap();
    // Not without it (a fixture with one sample), and never for WebGPU: the lit bound, which
    // for 40,000 pixels is 4.
    let five = with(&[(0, 139), (1, 139), (2, 139), (3, 139), (4, 139)]);
    held("gl", &native, &five, Some(&single)).unwrap_err();
    assert!(held("gl", &native, &five, None).unwrap_err().contains("5 pixels differ (at most 4)"));
    assert!(held("gpu", &native, &five, Some(&single)).unwrap_err().contains("5 pixels differ (at most 4)"));
    held("gpu", &native, &rounded, Some(&single)).unwrap();

    // More than a quarter of the edge, or one of its pixels by two levels: a resolve that
    // is wrong, not one that rounds.
    let three = with(&[(0, 139), (1, 139), (2, 139)]);
    assert!(held("gl", &native, &three, Some(&single))
        .unwrap_err()
        .contains("3 of 8 such pixels differ (at most 2)"));
    assert!(held("gl", &native, &with(&[(0, 138)]), Some(&single)).unwrap_err().contains("by up to 2"));

    // Away from the edge the lit bound is what it was: four pixels by one level, no more.
    let off = |count: usize| with(&(100..100 + count).map(|pixel| (pixel, 101)).collect::<Vec<_>>());
    held("gl", &native, &off(4), Some(&single)).unwrap();
    assert!(held("gl", &native, &off(5), Some(&single)).unwrap_err().contains("past the lit bound"));
    assert!(held("gl", &native, &with(&[(100, 102)]), Some(&single))
        .unwrap_err()
        .contains("past the lit bound"));
    // And what differs off the edge is not counted against the edge, nor the other way.
    held("gl", &native, &with(&[(0, 139), (5, 139), (100, 101), (101, 101)]), Some(&single)).unwrap();
}

#[test]
fn a_meadow_s_resolve_may_round_down_and_a_wrong_sum_is_told_from_it() {
    // 800 pixels the resolve mixed: with four samples they are 140 where one gives 255.
    let edge = |red: u8| (0..800).map(|pixel| (pixel, red)).collect::<Vec<_>>();
    let (native, single) = (picture(&edge(140)), picture(&edge(255)));
    let with = |more: &[(usize, u8)]| picture(&[&edge(140)[..], more].concat());
    let held = |more: &[(usize, u8)]| rounded_held(&native, &with(more), &single);
    // A level down on a hundred of them, and on a hundred more where one sample gives the same.
    let down: Vec<(usize, u8)> = (0..100).map(|p| (p, 139)).chain((900..999).map(|p| (p, 99))).collect();
    held(&[]).unwrap();
    held(&down).unwrap();
    held(&[&down[..], &[(2_000, 101)]].concat()).unwrap();
    // Three of some two hundred up, one by two levels, and the whole picture a level down.
    let up = held(&[&down[..], &[(2_000, 101), (2_001, 101), (2_002, 101)]].concat()).unwrap_err();
    assert!(up.contains("199 channels are down and 3 up (at least 99 in 100 down)"), "{up}");
    let two = held(&[&down[..], &[(2_000, 98)]].concat()).unwrap_err();
    assert!(two.contains("by up to 2 (at most 1)"), "{two}");
    let dark: Vec<u8> = native.iter().map(|v| v - 1).collect();
    let dark = rounded_held(&native, &dark, &single).unwrap_err();
    assert!(dark.contains("on 40000 pixels (at most 200 of the 800 mixed)"), "{dark}");
}

#[test]
fn a_picture_in_blocks_may_be_four_levels_off_on_a_twentieth_of_its_pixels_and_no_more() {
    // 40,000 pixels: a twentieth is 2,000.
    let native = picture(&[]);
    let off = |count: usize, red: u8| picture(&(0..count).map(|pixel| (pixel, red)).collect::<Vec<_>>());
    for backend in ["gl", "gpu"] {
        blocks_held(backend, &native, &native).unwrap();
        // What was measured, and the bound's own edge: 2,000 pixels by four levels, up or down.
        blocks_held(backend, &native, &off(1_500, 103)).unwrap();
        blocks_held(backend, &native, &off(2_000, 104)).unwrap();
        blocks_held(backend, &native, &off(2_000, 96)).unwrap();
        // One pixel by five levels, with every other the same: the largest difference alone.
        let far = blocks_held(backend, &native, &off(1, 105)).unwrap_err();
        assert!(far.contains("1 of 40000 pixels differ (at most 2000), by up to 5 (at most 4)"), "{far}");
        blocks_held(backend, &native, &off(1, 95)).unwrap_err();
        // One pixel more than a twentieth, each by one level: the share alone.
        let many = blocks_held(backend, &native, &off(2_001, 101)).unwrap_err();
        assert!(
            many.contains("2001 of 40000 pixels differ (at most 2000), by up to 1 (at most 4)"),
            "{many}"
        );
        // A picture with red and blue changed over, as a wrong decoder would give.
        let swapped: Vec<u8> =
            off(40_000, 180).as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*b, *g, *r]).collect();
        blocks_held(backend, &off(40_000, 180), &swapped).unwrap_err();
    }
    // The lit bound is not this one: what this lets through, that does not.
    held("gpu", &native, &off(2_000, 104), None).unwrap_err();
}
