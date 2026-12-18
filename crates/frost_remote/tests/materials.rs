//! What a glTF material says is drawn (`fixtures/materials`, a row of models, one a feature):
//! each feature is held by drawing the fixture twice, once with the thing that shows the
//! feature changed, and requiring the part of the picture where the feature is to change
//! with it, or not. A see-through pane shows what is behind it; a double-sided pane seen
//! from its back is lit as its front is; an occlusion picture of its own darkens what it
//! covers; a texture transform moves the picture across its model.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::Session;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/materials")
}

/// The fixture's files by their names in the game.
fn files() -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in ["game.toml", "scene.toml"] {
        files.push((name.to_owned(), fs::read(fixture().join(name)).unwrap()));
    }
    for entry in fs::read_dir(fixture().join("art")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".gltf") || name.ends_with(".png") {
            files.push((format!("art/{name}"), fs::read(entry.path()).unwrap()));
        }
    }
    files
}

/// The fixture's first frame with `change` made to its files, or None with no adapter.
fn frame(change: impl FnOnce(&mut Vec<(String, Vec<u8>)>)) -> Option<(u32, Vec<u8>)> {
    let mut files = files();
    change(&mut files);
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step_recorded().unwrap();
    match session.capture() {
        Ok(frame) => {
            let (width, _, pixels) = common::decode(&frame.png);
            Some((width, pixels))
        }
        Err(error) => {
            println!("SKIPPED: {error}");
            None
        }
    }
}

/// How far apart two frames are in a box of `half` pixels each way about (x, y): the sum
/// of every channel's difference.
fn apart((width, a): &(u32, Vec<u8>), (_, b): &(u32, Vec<u8>), (x, y): (u32, u32), half: u32) -> u64 {
    let mut sum = 0;
    for row in y - half..=y + half {
        for column in x - half..=x + half {
            let at = ((row * width + column) * 4) as usize;
            sum += (0..3).map(|c| u64::from(a[at + c].abs_diff(b[at + c]))).sum::<u64>();
        }
    }
    sum
}

fn text(files: &mut [(String, Vec<u8>)], name: &str, edit: impl FnOnce(String) -> String) {
    let file = files.iter_mut().find(|(known, _)| known == name).expect(name);
    file.1 = edit(String::from_utf8(file.1.clone()).unwrap()).into_bytes();
}

/// The scene without the entity `name` (its table, to the next).
fn without(scene: String, name: &str) -> String {
    let start = scene.find(&format!("\n[{name}]\n")).expect(name);
    let end = scene[start + 1..].find("\n[").map_or(scene.len(), |at| start + 1 + at);
    format!("{}{}", &scene[..start], &scene[end..])
}

/// Where the fixture's pane and balls are in its 640 by 360 frame.
const GLASS: (u32, u32) = (363, 212);
const SHEET: (u32, u32) = (447, 212);
const SHADED: (u32, u32) = (109, 212);
const TILED: (u32, u32) = (531, 212);
const PLAIN: (u32, u32) = (65, 118);

#[test]
fn a_see_through_pane_shows_what_is_behind_it() {
    let Some(with) = frame(|_| {}) else { return };
    let Some(alone) = frame(|files| text(files, "scene.toml", |scene| without(scene, "behind"))) else {
        return;
    };
    assert!(apart(&with, &alone, GLASS, 6) > 2_000, "the ball behind the glass shows through it");
    // And the rest of the picture is as it was.
    assert_eq!(apart(&with, &alone, PLAIN, 6), 0);
}

#[test]
fn a_double_sided_pane_seen_from_its_back_is_lit() {
    let Some(lit) = frame(|_| {}) else { return };
    let Some(dark) = frame(|files| {
        text(files, "scene.toml", |scene| without(without(scene, "sun"), "lamp"));
    }) else {
        return;
    };
    assert!(apart(&lit, &dark, SHEET, 6) > 2_000, "the sun and the lamp light its back as its front");
}

#[test]
fn an_occlusion_picture_of_its_own_darkens_what_it_covers() {
    let Some(shaded) = frame(|_| {}) else { return };
    let Some(open) = frame(|files| {
        // No occlusion picture: nothing is in shade.
        text(files, "art/shaded.gltf", |model| model.replace("\"occlusionTexture\"", "\"unusedTexture\""));
    }) else {
        return;
    };
    assert!(apart(&shaded, &open, SHADED, 10) > 2_000, "its rings are in shade");
}

#[test]
fn a_texture_transform_moves_the_picture_across_its_model() {
    let Some(tiled) = frame(|_| {}) else { return };
    let Some(once) = frame(|files| {
        text(files, "art/tiled.gltf", |model| model.replace("\"KHR_texture_transform\"", "\"KHR_unknown\""));
    }) else {
        return;
    };
    assert!(apart(&tiled, &once, TILED, 10) > 2_000, "four times across, not once");
}

/// The average of each channel in a box of `half` pixels each way about (x, y).
fn average((width, pixels): &(u32, Vec<u8>), (x, y): (u32, u32), half: u32) -> [u32; 3] {
    let mut sum = [0; 3];
    for row in y - half..=y + half {
        for column in x - half..=x + half {
            let at = ((row * width + column) * 4) as usize;
            (0..3).for_each(|c| sum[c] += u32::from(pixels[at + c]));
        }
    }
    sum.map(|channel| channel / ((2 * half + 1) * (2 * half + 1)))
}

#[test]
fn under_a_sky_a_metal_ball_mirrors_it_and_without_one_it_does_not() {
    // The gold ball's top looks up, and mirrors what is above it: under a sky its blue,
    // in a game with none nothing (its gold, as before).
    const TOP: (u32, u32) = (320, 99);
    let Some(under) = frame(|files| {
        text(files, "scene.toml", |scene| format!("[sky]\nSky = {{ time = 15 }}\n\n{scene}"));
    }) else {
        return;
    };
    let Some(bare) = frame(|_| {}) else { return };
    let [r, _, b] = average(&under, TOP, 2);
    assert!(b > r + 20, "the sky's blue in its top: {:?}", average(&under, TOP, 2));
    let [r, _, b] = average(&bare, TOP, 2);
    assert!(r > b, "no sky, no blue: {:?}", average(&bare, TOP, 2));
}
