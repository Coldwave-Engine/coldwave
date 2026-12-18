//! Switches and pictures beside others, from the outside: `fixtures/switches` (two tuning
//! entries of 0 and 1, one changing what the game does and one how it looks) and
//! `fixtures/imports` (a model beside a reference picture).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml")
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// True after saying why, when the run failed only because this machine has no graphics
/// adapter. Any other failure panics.
fn skipped_for_no_adapter(test: &str, output: &Output) -> bool {
    if output.status.success() {
        return false;
    }
    let errors = text(&output.stderr);
    assert!(errors.contains("E0201"), "frost failed: {errors}{}", text(&output.stdout));
    eprintln!("SKIPPED {test}: {}", errors.trim_end());
    true
}

/// A PNG's width and height.
fn size(png: &[u8]) -> (u32, u32) {
    let word = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (word(16), word(20))
}

/// The text of a PNG's `tEXt` chunk `frost set`, if it has one.
fn said(png: &[u8]) -> Option<String> {
    let at = png.windows(14).position(|window| window == b"tEXtfrost set\0")?;
    let long = u32::from_be_bytes(png[at - 4..at].try_into().unwrap()) as usize;
    Some(String::from_utf8_lossy(&png[at + 14..at + 4 + long]).into_owned())
}

#[test]
fn check_lists_every_switch_with_its_default_range_and_line() {
    let game = fixture("switches");
    let output = frost(&["check", "--tuning", game.to_str().unwrap()]);
    let out = text(&output.stdout);
    assert!(output.status.success(), "{out}{}", text(&output.stderr));
    assert!(out.contains("tuning: 2 values, each set for a run by `--set NAME=VALUE`"), "{out}");
    assert!(out.contains("  fast_spin = 0 (0 to 1, step 1): the box turns twice as fast (1)\n"), "{out}");
    assert!(
        out.contains("  warm_light = 0 (0 to 1, step 1): a warm sun (1) in place of the white one\n"),
        "{out}"
    );
    let json = text(&frost(&["check", "--tuning", "--json", game.to_str().unwrap()]).stdout);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["tuning"][0]["about"], "the box turns twice as fast (1)");
}

#[test]
fn a_switch_set_for_a_run_is_said_by_its_picture_and_its_record() {
    let (game, folder) = (fixture("switches"), scratch("switch-said"));
    let (plain, set) = (folder.join("plain.png"), folder.join("set.png"));
    let record = folder.join("run.jsonl");
    let shot = |file: &Path, more: &[&str]| {
        let mut args = vec!["run", "--headless", "--steps", "60", "--shot", file.to_str().unwrap()];
        args.extend(more);
        args.push(game.to_str().unwrap());
        frost(&args)
    };
    let output = shot(&plain, &[]);
    if skipped_for_no_adapter("a_switch_set_for_a_run_is_said_by_its_picture_and_its_record", &output) {
        return;
    }
    let output =
        shot(&set, &["--set", "warm_light=1", "--set", "fast_spin=0", "--record", record.to_str().unwrap()]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(
        said(&fs::read(&plain).unwrap()),
        None,
        "the project as written: no text, the same bytes as ever"
    );
    assert_eq!(
        said(&fs::read(&set).unwrap()).as_deref(),
        Some("warm_light=1"),
        "only what is not at its default"
    );
    let header = fs::read_to_string(&record).unwrap();
    let header: serde_json::Value = serde_json::from_str(header.lines().next().unwrap()).unwrap();
    assert_eq!(header["tuning"]["warm_light"], 1.0, "{header}");
}

#[test]
fn compare_writes_both_frames_and_their_difference_and_says_whether_the_checksum_moved() {
    let (game, folder) = (fixture("switches"), scratch("switch-compare"));
    let file = folder.join("spin.png");
    let compare = |flip: &str| {
        frost(&[
            "run",
            "--headless",
            "--steps",
            "60",
            "--shot",
            file.to_str().unwrap(),
            "--compare",
            flip,
            game.to_str().unwrap(),
        ])
    };
    let output = compare("fast_spin=1");
    if skipped_for_no_adapter("compare_writes_both_frames", &output) {
        return;
    }
    let out = text(&output.stdout);
    assert!(output.status.success(), "{out}{}", text(&output.stderr));
    assert!(out.starts_with("as set:\n") && out.contains("\nwith fast_spin=1:\n"), "{out}");
    assert!(out.contains("compare: fast_spin=1 moves the run checksum ("), "{out}");
    let picture = fs::read(&file).unwrap();
    assert_eq!(size(&picture), (3 * 320 + 2 * 8, 180), "three frames side by side, 8 pixels apart");
    assert_eq!(said(&picture).as_deref(), Some(" | fast_spin=1"));
    // The same value as the project's: the same game, the same checksum, no difference.
    let out = text(&compare("fast_spin=0").stdout);
    assert!(out.contains("compare: fast_spin=0 leaves the run checksum as it was ("), "{out}");
    assert!(out.contains(": 0.00% of the frame differs"), "{out}");
}

#[test]
fn a_shot_beside_a_reference_is_one_picture_of_the_two() {
    let (game, folder) = (fixture("imports"), scratch("beside"));
    let reference = folder.join("sheet.png");
    // A reference half the frame's height: it is made the frame's height beside it.
    let first = folder.join("first.png");
    let output = frost(&[
        "run",
        "--headless",
        "--steps",
        "1",
        "--shot",
        first.to_str().unwrap(),
        game.to_str().unwrap(),
    ]);
    if skipped_for_no_adapter("a_shot_beside_a_reference_is_one_picture_of_the_two", &output) {
        return;
    }
    let output = frost(&[
        "run",
        "--headless",
        "--steps",
        "1",
        "--size",
        "480x270",
        "--shot",
        reference.to_str().unwrap(),
        game.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let file = folder.join("beside.png");
    let output = frost(&[
        "run",
        "--headless",
        "--steps",
        "1",
        "--shot",
        file.to_str().unwrap(),
        "--beside",
        reference.to_str().unwrap(),
        game.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(size(&fs::read(&file).unwrap()), (960 + 8 + 960, 540));
    let missing = frost(&[
        "run",
        "--headless",
        "--steps",
        "1",
        "--shot",
        file.to_str().unwrap(),
        "--beside",
        "nowhere.png",
        game.to_str().unwrap(),
    ]);
    assert!(
        !missing.status.success() && text(&missing.stderr).contains("nowhere.png"),
        "{}",
        text(&missing.stderr)
    );
}

#[test]
fn test_and_bench_take_a_switch_and_test_will_not_write_one() {
    let game = fixture("switches");
    let write = frost(&["test", "--write", "--set", "fast_spin=1", game.to_str().unwrap()]);
    assert!(
        text(&write.stderr).contains("`--write` would keep what it comes to as the project's own"),
        "{}",
        text(&write.stderr)
    );
    let bad = frost(&["bench", "--set", "fast_spin", game.to_str().unwrap()]);
    assert!(
        text(&bad.stderr).contains("`--set fast_spin` is not a tuning value and a number."),
        "{}",
        text(&bad.stderr)
    );
}
