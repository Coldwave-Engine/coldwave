//! A frame that is the whole of a phone's screen (`[window] safe = "under"`, the phone
//! profile's), and the insets that keep a HUD clear of the notch and the home bar: input,
//! as the frame is. `fixtures/bleed` was recorded with an iPhone's on its side.

use std::path::{Path, PathBuf};

use frost_remote::Session;

fn bleed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bleed/game.toml")
}

#[test]
fn the_insets_are_input_written_at_the_head_of_a_recording_and_played_again_with_it() {
    let mut session = Session::load(&bleed()).unwrap();
    assert!(session.under(), "the phone profile runs under the screen's edges");
    assert_eq!(session.fit_insets(), [0; 4], "so the frame is fitted to the whole window");
    assert_eq!(session.frame_safe(), [62.0, 62.0, 0.0, 21.0], "the recording's own");
    session.step().unwrap();
    assert!(session.recording().starts_with("safe = [62, 62, 0, 21]\n"), "{}", session.recording());
    // Another run's insets are another run: what the scripts and the anchors see moves.
    let recorded = session.checksum();
    session.set_safe([0.0; 4]).unwrap();
    session.step().unwrap();
    assert_eq!(session.frame_safe(), [0.0; 4]);
    assert_ne!(session.checksum(), recorded, "the plate is placed by the frame's corner now");
    assert!(!session.recording().contains("safe ="), "none are written when there are none");
}

#[test]
fn a_screen_s_insets_are_the_frame_s_in_its_units() {
    let session = Session::load(&bleed()).unwrap();
    // An iPhone 17 Pro on its side at 3 pixels a point, 2622 by 1206, the island's 186
    // pixels at each side and the home bar's 63 at the bottom, shows the 1434 by 660 frame
    // at 1.827 pixels a unit with a pixel's bar beside it: 101 and 34 of its units.
    let safe = session.insets_in_frame((2622, 1206), [186, 0, 186, 63]);
    assert_eq!(safe.map(f32::round), [101.0, 101.0, 0.0, 34.0]);
    // A frame of the screen's shape, as a filling player makes it: one unit a pixel.
    let tall = Session::load(&bleed()).unwrap();
    let wide = tall.insets_in_frame((1434, 660), [62, 0, 62, 21]);
    assert_eq!(wide, [62.0, 62.0, 0.0, 21.0]);
    // A frame with bars beside it: the bars take their share of an inset first.
    assert_eq!(tall.insets_in_frame((1534, 660), [62, 0, 62, 21]), [12.0, 12.0, 0.0, 21.0]);
    assert_eq!(tall.insets_in_frame((0, 0), [62, 0, 62, 21]), [0.0; 4]);
}

#[test]
fn a_script_sets_the_background_behind_everything() {
    let project =
        "scene = \"s.toml\"\nscripts = [\"b.luau\"]\n[window]\nsize = [8, 8]\nbackground = 0xff00ff\n";
    let script = "function step(dt)\n  frame.background(0x102030)\nend\n";
    let files = [
        ("g.toml".to_owned(), project.to_owned()),
        ("s.toml".to_owned(), String::new()),
        ("b.luau".to_owned(), script.to_owned()),
    ];
    let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
    let before = session.checksum();
    session.step().unwrap();
    assert_ne!(session.checksum(), before, "kept in the world, as a snapshot keeps it");
    let Ok((_, _, rgba)) = session.pixels() else { return }; // no graphics adapter
    assert_eq!(&rgba[..3], &[0x10, 0x20, 0x30]);
}

#[test]
fn a_game_started_again_with_late_insets_records_only_the_run_with_them() {
    // A player that started without insets (they came after the deadline) and then had
    // them: the run it writes starts from the final insets, with nothing of the first try.
    let mut session = Session::load(&bleed()).unwrap();
    session.set_safe([0.0; 4]).unwrap();
    for _ in 0..20 {
        session.step().unwrap();
    }
    session.set_safe([77.0, 0.0, 0.0, 38.5]).unwrap();
    assert_eq!(session.steps(), 0, "started again from its first step");
    for _ in 0..5 {
        session.step().unwrap();
    }
    let recording = session.recording();
    assert!(recording.starts_with("safe = [77, 0, 0, 38.5]\n"), "{recording}");
    assert!(recording.contains("{ steps = 5 }"), "five steps, not twenty-five: {recording}");
    assert!(!recording.contains("steps = 2"), "{recording}");
}
