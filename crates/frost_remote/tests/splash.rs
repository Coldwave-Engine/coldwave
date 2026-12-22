//! "Made with Coldwave" is no part of the game: a game shown under the splash for its whole
//! length, and then played, comes to the checksums of the same game with none, step for
//! step, and to the run checksum its project file records. The splash is drawn over the
//! pictures only while it is asked for, and the project file says whether a player shows it.

use std::path::{Path, PathBuf};

use frost_remote::{RunSum, Session, SplashClock};

fn two_d() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml")
}

/// The world checksum after each step of the recorded game and the run's, with the splash
/// drawn over the picture every tenth of a second of its length first when `splash`, as a
/// player shows it before step 0. `None` on a machine with no graphics adapter.
fn played(splash: bool) -> Option<(Vec<u64>, u64)> {
    let mut session = Session::load(&two_d()).unwrap();
    if splash {
        let (mut clock, mut seconds) = (SplashClock::new(), 0.0);
        while let Some(now) = clock.now(seconds, false) {
            session.show_splash(Some(now));
            if let Err(error) = session.pixels() {
                assert_eq!(error.code(), "E0201", "{error}");
                println!("SKIPPED: this machine has no graphics adapter (E0201)");
                return None;
            }
            seconds += 0.1;
        }
        session.show_splash(None);
    }
    let steps = session.replay().expect("the fixture records a replay").steps;
    let (mut sums, mut run) = (vec![session.checksum()], RunSum::new());
    run.add(session.checksum());
    for _ in 0..steps {
        session.step_recorded().unwrap();
        sums.push(session.checksum());
        run.add(session.checksum());
    }
    Some((sums, run.get()))
}

#[test]
fn a_recorded_run_comes_to_the_same_checksums_with_the_splash_and_without() {
    let Some((shown, shown_run)) = played(true) else { return };
    let (plain, plain_run) = played(false).unwrap();
    assert_eq!(shown, plain, "every step's world");
    assert_eq!(shown_run, plain_run);
    let recorded = Session::load(&two_d()).unwrap().replay().unwrap().checksum;
    assert_eq!(shown_run, recorded, "the run the project file records");
}

#[test]
fn the_splash_is_over_the_picture_only_while_it_is_asked_for() {
    let mut session = Session::load(&two_d()).unwrap();
    let plain = match session.pixels() {
        Ok(picture) => picture,
        Err(error) if error.code() == "E0201" => return println!("SKIPPED: no graphics adapter"),
        Err(error) => panic!("{error}"),
    };
    // Held whole, the ring closed.
    session.show_splash(Some((1.6, 1.0)));
    let (width, height, covered) = session.pixels().unwrap();
    assert_ne!(covered, plain.2);
    // Its ground at a corner: dark, a cold gradient under grain.
    assert!(covered[..3].iter().all(|&c| c < 0x30), "{:?}", &covered[..4]);
    // The mark's ice somewhere above the middle.
    let bright = |at: usize| covered[at..at + 3].iter().all(|&c| c > 0xc0);
    let ice = (0..height / 2).any(|y| bright(((y * width + width / 2) * 4) as usize));
    assert!(ice, "the ring's crest is drawn");
    session.show_splash(None);
    assert_eq!(session.pixels().unwrap(), plain, "gone, the game's own picture");
    assert_eq!(session.steps(), 0, "nothing stepped");
}

#[test]
fn the_project_file_says_whether_an_exported_game_shows_it() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-splash-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let with = |window: &str| {
        let game = folder.join("game.toml");
        std::fs::write(folder.join("level.toml"), "").unwrap();
        std::fs::write(&game, format!("scene = \"level.toml\"\n\n[window]\nsize = [320, 180]\n{window}\n"))
            .unwrap();
        Session::load(&game)
    };
    assert!(with("").unwrap().splash(), "left out, it shows");
    assert!(with("splash = true").unwrap().splash());
    assert!(!with("splash = false").unwrap().splash());
    let wrong = with("splash = \"no\"").err().unwrap().to_string();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(wrong.contains("window.splash") && wrong.contains("true or false"), "{wrong}");
}
