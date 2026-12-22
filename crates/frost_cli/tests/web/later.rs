//! A page that starts on its first scene's files and fetches the rest while the game plays
//! (docs/design/web-loading.md), in a browser: names that must be escaped in an address,
//! a held step that waits for every file and fails aloud when one does not come, and a
//! sound that is not the file exported, which never reaches the page's audio.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::browser::*;

/// Bytes of noise, larger deflated than a round trip carries (`frost_remote::SMALL`).
fn noise(count: usize, mut seed: u32) -> Vec<u8> {
    (0..count)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect()
}

/// A WAV file of 16-bit mono noise at 22,050 moments a second.
fn wav(samples: &[u8]) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].iter().flat_map(|half| half.to_le_bytes()));
    file.extend([22_050u32, 44_100].iter().flat_map(|word| word.to_le_bytes()));
    file.extend([2u16, 16].iter().flat_map(|half| half.to_le_bytes()));
    file.extend(b"data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    file
}

/// A game whose scene shows `art/level #2.png` and that lists a large picture and a large
/// sound it does not show or play, exported for the web: the folder written.
fn exported(name: &str) -> (PathBuf, PathBuf) {
    let folder = scratch(name);
    let game = folder.join("game");
    fs::create_dir_all(game.join("art")).unwrap();
    fs::create_dir_all(game.join("sounds")).unwrap();
    fs::write(game.join("art/level #2.png"), frost_assets::image::encode(2, 2, &[255; 16])).unwrap();
    fs::write(game.join("art/far #3.png"), frost_assets::image::encode(160, 160, &noise(160 * 160 * 4, 7)))
        .unwrap();
    fs::write(game.join("sounds/big.wav"), wav(&noise(80_000, 11))).unwrap();
    fs::write(
        game.join("scene.toml"),
        "[shown]\nTransform = { x = 0.0, y = 0.0 }\nSprite = { image = \"art/level #2.png\", w = 16, h = 16 }\n",
    )
    .unwrap();
    fs::write(
        game.join("game.toml"),
        "scene = \"scene.toml\"\nimages = [\"art/level #2.png\", \"art/far #3.png\"]\nsounds = [\"sounds/big.wav\"]\n\n[window]\nsize = [64, 64]\nsplash = false\n",
    )
    .unwrap();
    let out = folder.join("site");
    let export =
        frost().args(["export", "web"]).arg(game.join("game.toml")).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    assert_eq!(later_files(&out), ["art/far #3.png", "sounds/big.wav"]);
    (folder, out)
}

/// The page held at step 2: its report, or None when it made none in `wait`, and every
/// line its console said meanwhile.
fn held(out: &Path, folder: &Path, wait: Duration) -> (Option<Report>, Vec<String>) {
    let (port, reports) = serve(out.to_owned());
    let url = format!("http://127.0.0.1:{port}/?backend=gl&size=64x64&hold=2&report=/report");
    let mut browser = Browser::open(&url, folder.join("chrome"));
    let console = browser.console();
    let report = reports.recv_timeout(wait).ok();
    (report, console.try_iter().collect())
}

#[test]
fn files_with_names_an_address_escapes_are_fetched_first_and_later_and_a_held_step_waits_for_them() {
    let test =
        "files_with_names_an_address_escapes_are_fetched_first_and_later_and_a_held_step_waits_for_them";
    if !web_allowed(test) {
        return;
    }
    let (folder, out) = exported("web_later_names");
    let (report, said) = held(&out, &folder, Duration::from_secs(60));
    let report = report.unwrap_or_else(|| panic!("the page never reported a picture:\n{}", said.join("\n")));
    assert!(report.lines.contains("holding at step 2"), "{}", report.lines);
    assert!(!said.iter().any(|line| line.contains("did not arrive")), "{}", said.join("\n"));
}

#[test]
fn a_held_step_with_a_file_that_did_not_arrive_says_so_and_holds_no_picture() {
    let test = "a_held_step_with_a_file_that_did_not_arrive_says_so_and_holds_no_picture";
    if !web_allowed(test) {
        return;
    }
    let (folder, out) = exported("web_later_missing");
    fs::remove_file(out.join("game/art/far #3.png")).unwrap();
    let (report, said) = held(&out, &folder, Duration::from_secs(20));
    assert!(report.is_none(), "a held picture without one of the game's files was reported");
    assert!(
        said.iter().any(|line| line.contains("of the game's files did not arrive")),
        "{}",
        said.join("\n")
    );
}

#[test]
fn a_sound_that_is_not_the_file_exported_is_refused_and_never_played() {
    let test = "a_sound_that_is_not_the_file_exported_is_refused_and_never_played";
    if !web_allowed(test) {
        return;
    }
    let (folder, out) = exported("web_later_substituted");
    fs::write(out.join("game/sounds/big.wav"), wav(&noise(80_000, 13))).unwrap();
    let (report, said) = held(&out, &folder, Duration::from_secs(20));
    assert!(report.is_none(), "a game with a substituted sound started");
    assert!(said.iter().any(|line| line.contains("SHA-256")), "{}", said.join("\n"));
}

#[test]
fn a_picture_in_blocks_is_fetched_later_as_its_ktx2_file_and_drawn_once_here() {
    let test = "a_picture_in_blocks_is_fetched_later_as_its_ktx2_file_and_drawn_once_here";
    if !web_allowed(test) {
        return;
    }
    // A painted picture of 512 by 512, in blocks by default, that a script shows from step
    // 1 and so the first scene does not need: the page fetches its KTX2 file later, and the
    // step held at 2, once every file is here, draws it over the whole frame.
    let folder = scratch("web_later_blocks");
    let game = folder.join("game");
    fs::create_dir_all(game.join("art")).unwrap();
    let side = 512u32;
    let grain = noise((side * side) as usize, 5);
    let painted: Vec<u8> = (0..side * side)
        .flat_map(|at| {
            let (x, y, grain) = (at % side, at / side, grain[at as usize] % 9);
            [(x / 3) as u8 + grain, (y / 3) as u8 + grain, 200 + grain, 255]
        })
        .collect();
    fs::write(game.join("art/far.png"), frost_assets::image::encode(side, side, &painted)).unwrap();
    fs::write(game.join("scene.toml"), "[mark]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(
        game.join("main.luau"),
        "function step(dt)\n    if not find(\"far\") then\n        spawn({ name = \"far\", Transform = { x = 32, y = 32 }, Sprite = { image = \"art/far.png\", w = 64, h = 64 } })\n    end\nend\n",
    )
    .unwrap();
    fs::write(
        game.join("game.toml"),
        "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\nimages = [\"art/far.png\"]\n\n[window]\nsize = [64, 64]\nsplash = false\n",
    )
    .unwrap();
    let out = folder.join("site");
    let export =
        frost().args(["export", "web"]).arg(game.join("game.toml")).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    assert_eq!(later_files(&out), ["art/far.png"]);
    let shipped = fs::read(out.join("game/art/far.png")).unwrap();
    assert!(frost_assets::ktx2::is(&shipped), "shipped as its KTX2 file");

    let (report, said) = held(&out, &folder, Duration::from_secs(60));
    let report = report.unwrap_or_else(|| panic!("the page never reported a picture:\n{}", said.join("\n")));
    assert!(
        !said.iter().any(|line| line.contains("did not arrive") || line.contains("SHA-256")),
        "{}",
        said.join("\n")
    );
    // The middle of the frame is the picture's middle, blue under its grain, not the background.
    let (width, height, rgba) = frost_assets::image::decode(&report.png).unwrap();
    let middle = ((height / 2 * width + width / 2) * 4) as usize;
    assert!(rgba[middle + 2] >= 190, "the frame's middle is {:?}", &rgba[middle..middle + 4]);
}
