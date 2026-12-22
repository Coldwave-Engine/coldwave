//! `frost film` from the outside: a film of the recorded run with cuts, slow motion and a
//! hold holds the run's checksum and draws the same frames twice; a run that is not the
//! recording's is refused; a missing ffmpeg says how to get one; the sound is laid under.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml")
}

fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("film").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn said(output: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

const FLINT: &str = r#"
[camera.wide]
keys = [
  { step = 0, at = [0, 14, 22], look = "player", fov = 50 },
  { step = 30, at = [6, 10, 16], fov = 40 },
]

[camera.chase]
follow = { of = "player", back = 4, up = 2.2, side = 0.8, lag = 0.4 }
look = { of = "player", up = 1.2, lead = 0.25 }

[camera.ring]
orbit = { around = "player", radius = 9, height = 5, speed = 40 }

[[cut]]
camera = "wide"
steps = [0, 30]

[[cut]]
camera = "chase"
steps = [30, 40]
rate = 0.5

[[cut]]
camera = "ring"
hold = 40
seconds = 0.2
"#;

/// Copies the folder `from` into `to`, every file and folder under it.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let into = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &into);
        } else {
            fs::copy(&path, into).unwrap();
        }
    }
}

/// Each frame of a `--frames` folder, by name, with its bytes.
fn frames(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<(String, Vec<u8>)> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), fs::read(path).unwrap()))
        .collect();
    all.sort();
    all
}

#[test]
fn a_film_with_cuts_slow_motion_and_a_hold_is_of_the_recorded_run() {
    let work = folder("flint");
    let cameras = work.join("shots.toml");
    fs::write(&cameras, FLINT).unwrap();
    let game = fixture("flint");
    let replay = fs::read_to_string(&game).unwrap();
    let checksum = replay.split("checksum = \"").nth(1).unwrap()[..16].to_owned();
    let run = |out: &str| {
        let out = work.join(out);
        let args = [
            "film",
            game.to_str().unwrap(),
            "--cameras",
            cameras.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ];
        let output = frost(
            &[&args[..], &["--size", "160x90", "--fps", "30", "--shutter", "2", "--frames", "--takes"]]
                .concat(),
        );
        assert!(output.status.success(), "{}", said(&output));
        out
    };
    let first = run("first");
    let record = fs::read_to_string(first.join("film.txt")).unwrap();
    assert!(record.contains(&format!("run checksum: {checksum} at step 1380, the recording's")), "{record}");
    // 30 steps at 2 a frame, 10 steps at a half's rate, 0.2 s held: 15, 10 and 6 frames.
    let film = frames(&first.join("film"));
    assert_eq!(film.len(), 31);
    assert_eq!((film[0].0.as_str(), film[30].0.as_str()), ("frame_00001.png", "frame_00031.png"));
    // Each camera's take over its cuts; the ring's is its hold.
    assert_eq!(frames(&first.join("wide")).len(), 15);
    assert_eq!(frames(&first.join("chase")).len(), 5);
    assert_eq!(frames(&first.join("ring")).len(), 6);
    // The cut held still: the run does not move, the camera does.
    assert_ne!(film[25].1, film[30].1, "the camera goes on round a held step");
    // The same command draws the same frames, to the byte.
    let again = run("again");
    assert!(frames(&again.join("film")) == film, "a second film's frames differ");
}

#[test]
fn a_run_that_is_not_the_recording_is_not_filmed() {
    let work = folder("moved");
    let from = fixture("pong");
    copy(from.parent().unwrap(), &work);
    let game = work.join("game.toml");
    let text = fs::read_to_string(&game).unwrap();
    let checksum = text.split("checksum = \"").nth(1).unwrap()[..16].to_owned();
    fs::write(&game, text.replacen(&checksum, "0123456789abcdef", 1)).unwrap();
    fs::write(work.join("shots.toml"), "[camera.court]\nat = [480, 270]\n").unwrap();
    let output = frost(&[
        "film",
        game.to_str().unwrap(),
        "--cameras",
        work.join("shots.toml").to_str().unwrap(),
        "--check",
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", said(&output));
    assert!(said(&output).contains("E0593: the filmed run's checksum is"), "{}", said(&output));
    // A camera file's error is at its line and column.
    fs::write(&game, &text).unwrap();
    fs::write(work.join("shots.toml"), "[camera.court]\nfollow = { of = \"nobody\" }\n").unwrap();
    let output = frost(&[
        "film",
        game.to_str().unwrap(),
        "--cameras",
        work.join("shots.toml").to_str().unwrap(),
        "--check",
    ]);
    assert!(
        said(&output).contains("shots.toml:2:10: E0596: `nobody` names no thing in this run."),
        "{}",
        said(&output)
    );
}

#[test]
fn a_film_is_encoded_by_ffmpeg_with_the_games_sound_or_says_how_to_get_it() {
    let work = folder("sound");
    let cameras = work.join("shots.toml");
    fs::write(&cameras, "[camera.court]\nat = [480, 270]\n\n[[cut]]\ncamera = \"court\"\nsteps = [0, 60]\n")
        .unwrap();
    let game = fixture("pong");
    let out = work.join("out");
    let args = [
        "film",
        game.to_str().unwrap(),
        "--cameras",
        cameras.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--size",
        "160x90",
        "--shutter",
        "1",
    ];
    // With no ffmpeg anywhere, the refusal says how to get one, and --frames needs none.
    let none = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("PATH", "")
        .env_remove("FROST_FFMPEG")
        .output()
        .unwrap();
    assert_eq!(none.status.code(), Some(2), "{}", said(&none));
    assert!(
        said(&none).contains("E0592: `frost film` encodes with ffmpeg, and there is none on PATH."),
        "{}",
        said(&none)
    );
    assert!(said(&none).contains("brew install ffmpeg"), "{}", said(&none));
    let found = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path).map(|dir| dir.join("ffmpeg")).find(|file| file.is_file())
    });
    if found.is_none() {
        eprintln!("not run: ffmpeg is not on PATH, so only its refusal is tested here");
        return;
    }
    // An --out relative to where frost runs, holding a folder of the person's own named as
    // the encoder's: the film is made, and their folder is left as it was.
    fs::create_dir_all(out.join(".parts")).unwrap();
    fs::write(out.join(".parts/mine.txt"), "kept").unwrap();
    let relative = ["out", "--size", "160x90", "--shutter", "1"];
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args([&args[..4], &["--out"], &relative[..]].concat())
        .current_dir(&work)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(fs::read_to_string(out.join(".parts/mine.txt")).unwrap(), "kept");
    let left: Vec<_> = fs::read_dir(&out).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(left.iter().all(|name| !name.to_string_lossy().starts_with(".parts-")), "{left:?}");
    assert!(fs::metadata(out.join("film.mp4")).unwrap().len() > 1000);
    // 60 frames at 60 a second: one second of the tape, 48,000 moments of four bytes.
    assert_eq!(fs::read(out.join("film.wav")).unwrap().len(), 44 + 48_000 * 4);
    let record = fs::read_to_string(out.join("film.txt")).unwrap();
    assert!(record.lines().any(|line| line.starts_with("ffmpeg version ")), "{record}");
}

#[test]
fn a_game_with_no_recorded_run_is_filmed_for_an_hour_at_most() {
    let work = folder("unrecorded");
    let cameras = work.join("shots.toml");
    fs::write(&cameras, "[camera.a]\nat = [0, 0]\n\n[[cut]]\ncamera = \"a\"\nsteps = [0, 1e30]\n").unwrap();
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/empty/scene.toml");
    let output = frost(&["film", game.to_str().unwrap(), "--cameras", cameras.to_str().unwrap(), "--check"]);
    assert_eq!(output.status.code(), Some(2), "{}", said(&output));
    assert!(
        said(&output).contains("E0591: the game has no recorded run, and the camera file goes to step 1"),
        "{}",
        said(&output)
    );
}
