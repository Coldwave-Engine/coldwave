//! A frame that fills the screen (`[window] fit = "fill"`): a run at another shape than
//! the project's writes that shape at the head of its recording, and a recording replays
//! in the frame it says, or at `[window] size` when it says none.

use std::path::Path;

use frost_remote::Session;

fn files(input: &str) -> Vec<(String, String)> {
    let project = format!(
        "scene = \"s.toml\"\nscripts = [\"w.luau\"]\n[window]\nsize = [320, 180]\nfit = \"fill\"\n[input]\nactions = [\"go\"]\n{input}"
    );
    let script = "function step(dt)\n    state.width, state.height = frame.size()\n    state.t = (state.t or 0) + state.width\nend\n";
    vec![
        ("g.toml".to_owned(), project),
        ("s.toml".to_owned(), String::new()),
        ("w.luau".to_owned(), script.to_owned()),
    ]
}

#[test]
fn a_run_at_another_shape_records_its_frame_and_replays_in_it() {
    let mut live = Session::from_files(Path::new("g.toml"), files("")).unwrap();
    assert_eq!(live.frame_size(), (320, 180), "the frame the project writes, until a player fills");
    // A player on a phone on its side: the height kept, the width the screen's.
    live.resize(390, 180).unwrap();
    for _ in 0..30 {
        live.step().unwrap();
    }
    let recording = live.recording();
    assert!(recording.starts_with("frame = [390, 180]\n"), "{recording}");

    let mut replayed = Session::from_files(Path::new("g.toml"), files(&recording)).unwrap();
    assert_eq!(replayed.frame_size(), (390, 180), "replayed in the frame it was made in");
    for _ in 0..30 {
        replayed.step_recorded().unwrap();
    }
    assert_eq!(replayed.checksum(), live.checksum());

    // A recording made before, with no frame, replays at the window's written size, and
    // a run at that size writes none.
    let old = Session::from_files(Path::new("g.toml"), files("recording = [{ steps = 30 }]\n")).unwrap();
    assert_eq!(old.frame_size(), (320, 180));
    assert!(!old.recording().contains("frame"), "{}", old.recording());
}

#[test]
fn fit_and_frame_are_checked_where_they_are_written() {
    let refused = |text: &str| {
        Session::from_files(Path::new("g.toml"), files(text)).err().map(|error| error.to_string())
    };
    let wrong = |window: &str| {
        let project = format!("scene = \"s.toml\"\n[window]\n{window}\n");
        let files = vec![("g.toml".to_owned(), project), ("s.toml".to_owned(), String::new())];
        Session::from_files(Path::new("g.toml"), files)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default()
    };
    assert!(wrong("fit = \"stretch\"").contains("window.fit"), "{}", wrong("fit = \"stretch\""));
    assert_eq!(wrong("fit = \"letterbox\""), "", "the default, said");
    let bad = refused("frame = [390]\n").unwrap_or_default();
    assert!(bad.contains("input.frame"), "{bad}");
}

#[test]
fn a_recording_made_at_another_shape_does_not_turn_the_phone() {
    // A wide game whose recording was made in a tall frame: the game replays tall, and
    // its app is still held on its side, as `[window] size` says.
    let game = Session::from_files(Path::new("g.toml"), files("frame = [180, 320]\n")).unwrap();
    assert_eq!(game.frame_size(), (180, 320), "replayed in the frame its recording says");
    assert!(game.landscape(), "the export's orientation is the written frame's");
}

#[test]
fn a_recording_head_keeps_both_its_frame_and_its_starting_saves() {
    let mut live = Session::from_files(
        Path::new("g.toml"),
        files("frame = [390, 180]\nsaves = { profile = { best = 7 } }\n"),
    )
    .unwrap();
    for _ in 0..30 {
        live.step().unwrap();
    }
    let recording = live.recording();
    assert!(recording.starts_with("frame = [390, 180]\nsaves = "), "{recording}");
    // Loading an external recording must keep its input through the reload for its
    // frame and the reload for its saves.
    let mut replayed = Session::from_files(Path::new("g.toml"), files("")).unwrap();
    replayed.play_recording(Path::new("phone.toml"), &recording).unwrap();
    assert_eq!(replayed.frame_size(), (390, 180));
    assert_eq!(replayed.saves(), live.saves());
    for _ in 0..30 {
        replayed.step_recorded().unwrap();
    }
    assert_eq!(replayed.checksum(), live.checksum());
    assert_eq!(replayed.recording(), recording);
}
