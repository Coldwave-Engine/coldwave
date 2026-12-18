//! The engine's bloom (`[render] bloom`) in a browser, held two ways: to the native
//! picture, pixel for pixel, as every 2D fixture is; and to the whole numbers themselves
//! (`frost_gfx::bloom`, the three effects worked out on the CPU in `i32`), so that a
//! device which rounds a step of the bloom its own way is named by itself, natively or in
//! either web build, and a picture that differs with the bloom exact is known to differ
//! in what was drawn under it.
//!
//! Before the bloom counted in whole levels its last step read the quarter-size glow
//! between pixels, and WebGPU drew Breaker at step 3600 one level off in up to 593 pixels
//! and, on an M5 Max, Vigil at step 2600 in 30.

use std::fs;
use std::path::{Path, PathBuf};

use frost_gfx::bloom::{bloom, Levels};

use super::bound::copy_folder;
use super::browser::*;

/// The picture of step `step` of the game at `game`, whose project file has a `bloom`
/// line of `threshold` and `strength`, as the whole numbers make it: the game is copied
/// into `folder` with the bloom's strength 0, which draws what is under the bloom alone,
/// that is drawn natively, and the bloom is worked out over it on the CPU. Red, green,
/// blue of each pixel.
pub(crate) fn whole(game: &Path, folder: &Path, step: &str, (threshold, strength): (f32, f32)) -> Vec<u8> {
    let project = fs::read_to_string(game).unwrap();
    let line = project.lines().find(|line| line.starts_with("bloom = ")).expect("the game has a bloom line");
    let copy = folder.join("under-the-bloom");
    copy_folder(game.parent().unwrap(), &copy);
    let under = copy.join(game.file_name().unwrap());
    let none = format!("bloom = {{ threshold = {threshold}, strength = 0 }}");
    fs::write(&under, project.replace(line, &none)).unwrap();
    let shot = folder.join("native-under-the-bloom.png");
    let run = frost()
        .args(["run", "--headless", "--steps", step, "--shot"])
        .arg(&shot)
        .arg(&under)
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (width, height, scene) = rgb(&fs::read(&shot).unwrap());
    let rgba: Vec<u8> = scene.chunks(3).flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255]).collect();
    let made = bloom(Levels { width, height, rgba: &rgba }, threshold, strength);
    made.chunks(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
}

/// Says how a picture stands to the whole numbers', and is an error when it is not theirs.
pub(crate) fn held(who: &str, picture: &[u8], whole: &[u8]) -> Result<(), String> {
    let pairs = || picture.as_chunks::<3>().0.iter().zip(whole.as_chunks::<3>().0);
    let differing = pairs().filter(|(a, b)| a != b).count();
    let largest = pairs().flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c]))).max().unwrap_or(0);
    println!(
        "{who}: {differing} of {} pixels differ from the bloom in whole numbers, by at most {largest}",
        whole.len() / 3
    );
    if differing == 0 {
        return Ok(());
    }
    Err(format!(
        "the {who} picture is not the bloom in whole numbers ({differing} pixels, by up to {largest})"
    ))
}

/// Breaker as it was when its bloom was measured: the template with the engine's own bloom in
/// place of its `bloom.wgsl`, in a folder of its own.
fn breaker_with_the_engine_s_bloom() -> PathBuf {
    let folder = scratch("web_breaker_bloom");
    copy_folder(&fixture("breaker"), &folder);
    let game = folder.join("game.toml");
    let project = fs::read_to_string(&game).unwrap();
    let from = project.find("\n[render]\n").expect("Breaker has a [render] table") + 1;
    assert!(!project[from + 1..].contains("\n["), "its [render] table is the file's last");
    let render = "[render]\nbloom = { threshold = 0.75, strength = 1 }\n";
    fs::write(&game, format!("{}{render}", &project[..from])).unwrap();
    game
}

/// Step 3600 of Breaker's recorded game, in its second level, through the engine's bloom.
#[test]
fn the_brick_breaker_through_the_engine_s_bloom_is_the_same_picture_natively_and_in_both_web_builds() {
    let test =
        "the_brick_breaker_through_the_engine_s_bloom_is_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    let game = breaker_with_the_engine_s_bloom();
    let exported = ["game/common.toml", "game/level2.toml", "game/run.toml", "game/art/bricks.png"];
    super::pictures_held("breaker-bloom", &game, 3600, (960, 540), &exported, false, Some((0.75, 1.0)));
}
