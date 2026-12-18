//! `frost run --safe`: a frame that runs under a phone's notch and home bar, drawn with no
//! phone. `fixtures/bleed`'s backdrop fills the whole frame (no magenta background shows
//! anywhere) and its plate anchored top left keeps clear of the island by the insets its
//! recording says, or by those `--safe` gives in their place.

use std::path::Path;
use std::process::Command;

/// The picture after two steps of the fixture with these more arguments: its width and
/// its pixels, RGBA. `None` on a machine with no graphics adapter.
fn picture(more: &[&str], name: &str) -> Option<(u32, Vec<u8>)> {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bleed/game.toml");
    let shot = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("bleed-{name}.png"));
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "2", "--shot"])
        .arg(&shot)
        .args(more)
        .arg(&game)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("E0201") {
        return None;
    }
    assert!(run.status.success(), "{said}");
    let (width, _, rgba) = frost_assets::image::decode(&std::fs::read(&shot).unwrap()).unwrap();
    Some((width, rgba))
}

#[test]
fn a_frame_under_the_notch_has_no_bars_and_its_plate_keeps_clear_of_the_island() {
    let Some((width, recorded)) = picture(&[], "recorded") else { return };
    let pixel = |rgba: &[u8], x: u32, y: u32| {
        let at = ((y * width + x) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    };
    let (plate, back, magenta) = ([0xff, 0xec, 0x27], [0x1d, 0x2b, 0x53], [0xff, 0x00, 0xff]);
    assert!(recorded.chunks(4).all(|rgba| rgba[..3] != magenta), "the backdrop runs under every edge");
    // The island covers 62 units at the left: the plate is 8 in from there, not from the edge.
    assert_eq!(pixel(&recorded, 72, 12), plate, "eight units in from the safe part's corner");
    assert_eq!(pixel(&recorded, 40, 12), back, "nothing of it under the island");
    // The same game with no insets: the plate at the frame's own corner.
    let Some((_, flat)) = picture(&["--safe", "0,0,0,0"], "flat") else { return };
    assert_eq!(pixel(&flat, 12, 12), plate);
}

#[test]
fn a_run_turns_the_phone_at_a_step_and_its_plate_follows() {
    // On its side with the cutout at the left, turned over at step 2: from then the plate
    // is 8 units from the frame's own corner, and the script hears it once.
    let turn = ["--safe", "80,0,0,21", "--safe", "0,80,0,21@2"];
    let Some((width, turned)) = picture(&turn, "turned") else { return };
    let pixel = |x: u32, y: u32| {
        let at = ((y * width + x) * 4) as usize;
        [turned[at], turned[at + 1], turned[at + 2]]
    };
    assert_eq!(pixel(12, 12), [0xff, 0xec, 0x27], "the plate, clear of nothing at the left now");
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bleed/game.toml");
    let frost = || Command::new(env!("CARGO_BIN_EXE_frost"));
    let said = frost()
        .args(["run", "--headless", "--steps", "3", "--state"])
        .args(turn)
        .arg(&game)
        .output()
        .unwrap();
    let (out, err) = (String::from_utf8_lossy(&said.stdout), String::from_utf8_lossy(&said.stderr));
    assert!(said.status.success(), "{err}");
    assert_eq!(err.matches("reshaped 0 80 0 21").count(), 1, "{err}");
    assert!(out.contains("\"safe\":[0.0,80.0,0.0,21.0]") || out.contains("\"safe\":[0,80,0,21]"), "{out}");
    // A step that is none is refused in words.
    let refused =
        frost().args(["run", "--headless", "--steps", "3", "--safe", "0,80,0,21@0"]).arg(&game).output();
    let refused = refused.unwrap();
    assert!(String::from_utf8_lossy(&refused.stderr).contains("@STEP"), "{refused:?}");
}
