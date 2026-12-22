//! `frost run --splash SECONDS`: "Made with Coldwave" drawn headless at moments of its
//! length, over a picture of a phone's shape and of a screen's: the dark ground first, then
//! the ring and the words, then the cross-fade into the game's first frame, and after its
//! length nothing of it. The run's checksums are those of a run with no splash.
//!
//! Its ground is a gradient under a faint grain, so the pictures are read as dark (the
//! ground) and bright (the mark's ice) rather than as one colour.

use std::path::Path;
use std::process::Command;

/// The world and run checksum lines of `fixtures/2d`'s recorded run with these more
/// arguments, and its picture at step 0, `size` pixels: RGBA. `None` on a machine with no
/// graphics adapter.
fn run(more: &[&str], size: &str, name: &str) -> Option<(Vec<String>, Vec<u8>)> {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml");
    let shot = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("splash-{name}.png"));
    let mut picture = std::ffi::OsString::from("0=");
    picture.push(&shot);
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "150", "--size", size, "--shot"])
        .arg(picture)
        .args(more)
        .arg(&game)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return None;
    }
    assert!(run.status.success(), "{said}");
    let out = String::from_utf8_lossy(&run.stdout);
    let sums = out.lines().filter(|line| line.contains("checksum: ")).map(str::to_owned).collect();
    let (_, _, rgba) = frost_assets::image::decode(&std::fs::read(&shot).unwrap()).unwrap();
    Some((sums, rgba))
}

/// How many pixels of `rgba` are dark (the splash's ground: every channel under 0x30) and
/// how many bright (the mark's ice: every channel over 0xc0).
fn count(rgba: &[u8]) -> (usize, usize) {
    let pixels = || rgba.chunks(4).map(|pixel| &pixel[..3]);
    (
        pixels().filter(|rgb| rgb.iter().all(|&c| c < 0x30)).count(),
        pixels().filter(|rgb| rgb.iter().all(|&c| c > 0xc0)).count(),
    )
}

#[test]
fn the_splash_draws_in_comes_up_and_fades_into_the_game_at_any_shape() {
    for size in ["2340x1080", "1920x1080", "1080x2340"] {
        let Some((plain_sums, plain)) = run(&[], size, &format!("{size}-none")) else { return };
        let all = plain.len() / 4;
        let at = |seconds: &str| {
            let (sums, rgba) = run(&["--splash", seconds], size, &format!("{size}-{seconds}")).unwrap();
            assert_eq!(sums, plain_sums, "{size} at {seconds}: the run is the same");
            rgba
        };
        // At the start: the ground, and at most the first of the line.
        let start = at("0.05");
        let (ground, ice) = count(&start);
        assert!(start != plain && ground * 1000 >= all * 995 && ice == 0, "{size}: {ground} of {all}");
        // In the middle: the blade and part of the ring are out, on the ground.
        let middle = at("0.6");
        let (ground, ice) = count(&middle);
        assert!(ground * 10 >= all * 8 && ice * 400 >= all, "{size}: ground {ground}, ice {ice} of {all}");
        // Held whole, the ring closed and the words in: more of it is out than in the middle.
        let whole = at("1.6");
        assert!(count(&whole).1 > ice, "{size}");
        // Fading: neither the splash nor the game.
        let fading = at("2.0");
        assert!(fading != whole && fading != plain, "{size}");
        // Gone: the game's first frame as it is.
        assert!(at("2.2") == plain, "{size}: after its length nothing of it is drawn");
    }
}

#[test]
fn a_splash_that_is_not_a_number_of_seconds_is_refused() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml");
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "1", "--splash", "soon"])
        .arg(&game)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && said.contains("`--splash soon` is not a number of seconds"), "{said}");
}
