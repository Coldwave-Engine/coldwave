//! A recording kept in a file of its own: read only when the game is stepped on it.

use std::path::Path;

use frost_remote::Session;

fn game(with_file: bool) -> Vec<(String, String)> {
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n[input]\nactions = [\"move\"]\nrecording = \"run.toml\"\n";
    let script = "function step(dt)\n  local dot = find(\"dot\")\n  set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + input.get(\"move\"))\nend\n";
    let mut files = vec![
        ("game.toml".to_owned(), project.to_owned()),
        ("s.toml".to_owned(), "[dot]\nTransform = {}\n".to_owned()),
        ("go.luau".to_owned(), script.to_owned()),
    ];
    if with_file {
        files.push(("run.toml".to_owned(), "recording = [\n    { steps = 3, move = 1 },\n]\n".to_owned()));
    }
    files
}

/// What an exported game is: the files `Session::files` lists. The recording is not one
/// of them, and a player, which steps on live input, runs without it.
#[test]
fn a_player_never_reads_the_recording_file_and_an_export_does_not_carry_it() {
    let mut played = Session::from_files(Path::new("game.toml"), game(false)).unwrap();
    let listed: Vec<String> = played.files().iter().map(|file| file.to_string_lossy().into_owned()).collect();
    assert_eq!(listed, ["game.toml", "s.toml", "go.luau"]);
    (0..3).for_each(|_| played.step().unwrap());

    // Stepped on its recording, the same game needs the file, and says so when it is gone.
    let missing = played.step_recorded().unwrap_err().to_string();
    assert!(missing.starts_with("E0401: cannot read run.toml"), "{missing}");
    let mut replayed = Session::from_files(Path::new("game.toml"), game(true)).unwrap();
    (0..3).for_each(|_| replayed.step_recorded().unwrap());
    assert_ne!(replayed.checksum(), played.checksum(), "the recording moved the dot; live input was at rest");
    assert_eq!(replayed.recording(), "recording = [\n    { steps = 3, move = 1 },\n]\n");
}
