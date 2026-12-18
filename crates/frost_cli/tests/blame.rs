//! `frost blame` from the outside: a field's writers and a pixel's entities, as text and
//! as the protocol's answer.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> String {
    let file: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
    file.to_str().unwrap().to_owned()
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn said(output: &Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_field_is_answered_with_its_value_and_one_line_a_run_of_writes() {
    let cinder = fixture("platformer");
    let text = said(&frost(&["blame", &cinder, "--step", "400", "hero.Transform.x", "--history", "2"]));
    // Each run of writes is a line, with the functions that called its line under it.
    let lines: Vec<&str> = text.lines().filter(|line| !line.starts_with("    called from ")).collect();
    assert_eq!((lines.len(), text.lines().count()), (3, 7), "{text}");
    assert!(text.lines().nth(2).unwrap().starts_with("    called from main.luau:"), "{text}");
    assert!(text.lines().nth(3).unwrap().ends_with(" in turn"), "{text}");
    assert!(lines[0].starts_with("hero.Transform.x is ") && lines[0].ends_with(" at step 400"), "{text}");
    assert!(lines[1].starts_with("  script main.luau:") && lines[1].contains(" in "), "{text}");
    assert!(lines[1].contains(": steps 1 to 400, 400 writes, from "), "{text}");
    // Without --history, the last run alone; with --json, what blame.value answers.
    let one = said(&frost(&["blame", &cinder, "--step", "400", "hero.Transform.x"]));
    assert_eq!(one.lines().collect::<Vec<_>>(), text.lines().take(4).collect::<Vec<_>>());
    let json = said(&frost(&["blame", &cinder, "--step", "400", "hero.Transform.x", "--json"]));
    let answer: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
    assert_eq!((&answer["step"], &answer["writer"]["kind"]), (&400.into(), &"script".into()), "{json}");
    // Physics says what a mover stood on; an interface's layout is the interface's.
    let hero = said(&frost(&["blame", &fixture("ballast"), "--step", "60", "hero.Transform.y"]));
    assert!(hero.lines().nth(1).unwrap().starts_with("  physics, standing on room (e"), "{hero}");
    // A write through a library's helper names the script that used the helper.
    let frame = said(&frost(&["blame", &fixture("ballast"), "--step", "60", "hero.Sprite.src_x"]));
    let lines: Vec<&str> = frame.lines().collect();
    assert!(lines[1].starts_with("  script kit.luau:") && lines[1].contains(" in kit.frame: "), "{frame}");
    assert!(lines[2].starts_with("    called from main.luau:") && lines[2].ends_with(" in walk"), "{frame}");
    // An entity that is not there is refused with the scene the game is in.
    let missing = frost(&["blame", &fixture("ballast"), "--step", "60", "boss.Transform.x"]);
    let error = String::from_utf8_lossy(&missing.stderr).into_owned();
    assert!(error.contains("E0414") && error.contains("at step 60, in the scene room1.toml."), "{error}");
    // No --step: the steps of the project's replay.
    let button = said(&frost(&["blame", &fixture("menu"), "play.Transform.y"]));
    assert!(button.contains(" at step 150\n  ui: step 0, 1 write, from "), "{button}");
}

#[test]
fn a_field_is_answered_on_the_recording_input_names_not_the_project_s() {
    // The project's own recording runs the hero to the right; one that holds nothing
    // leaves it where the scene put it. A seek would load the project's again.
    let cinder = fixture("platformer");
    let rest = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blame-rest.toml");
    std::fs::write(&rest, "recording = [ { steps = 400 } ]\n").unwrap();
    let rest = rest.to_str().unwrap();
    let start = said(&frost(&["blame", &cinder, "--step", "0", "hero.Transform.x"]));
    let resting = said(&frost(&["blame", &cinder, "--input", rest, "--step", "400", "hero.Transform.x"]));
    let played = said(&frost(&["blame", &cinder, "--step", "400", "hero.Transform.x"]));
    let value = |text: &str| {
        text.lines().next().unwrap().split(" is ").nth(1).unwrap().split(' ').next().unwrap().to_owned()
    };
    assert_eq!(value(&resting), value(&start), "{resting}");
    assert_ne!(value(&played), value(&start), "{played}");
}

#[test]
fn a_pixel_is_answered_with_what_is_drawn_there_and_who_put_it_there() {
    let ballast = fixture("ballast");
    let text = said(&frost(&["blame", &ballast, "--step", "60", "--pixel", "240,484"]));
    let expected = "\
pixel 240,484 at step 60: 1 drawn there
  hold (e14.0): Sprite, layer -10, covers 255 of 255
    made by scene common.toml:13 in step 0
    Transform.x is 240.0: scene common.toml:14: step 0, 1 write, from 0.0
    Transform.y is 135.0: scene common.toml:14: step 0, 1 write, from 0.0
    Sprite.layer is -10: scene common.toml:15: step 0, 1 write, from 0
";
    assert_eq!(text, expected);
    let json = said(&frost(&["blame", &ballast, "--step", "60", "--pixel", "240,484", "--json"]));
    let answer: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
    assert_eq!(answer["hits"][0]["name"], "hold", "{json}");
}

#[test]
fn a_question_that_cannot_be_asked_is_refused_with_what_to_write() {
    let ballast = fixture("ballast");
    for (args, problem) in [
        (vec!["blame", &ballast], "what about? Name a field as ENTITY.COMPONENT.FIELD"),
        (vec!["blame", &ballast, "hero.Transform"], "`hero.Transform` is not ENTITY.COMPONENT.FIELD"),
        (vec!["blame", &ballast, "hero.Transform.x", "--pixel", "1,1"], "a field or `--pixel`, not both"),
        (vec!["blame", &ballast, "--pixel", "1"], "`--pixel` is X,Y, and `1` is not"),
        (vec!["blame", &ballast, "--pixel", "1,1", "--history", "2"], "`--history` goes with a field"),
        (vec!["blame", &ballast, "nobody.Transform.x"], "E0414"),
        (vec!["blame", &ballast, "--pixel", "100000,1"], "E0413"),
        (vec!["blame", "hero.Transform.x", "--frames"], "`--frames` is not an option of `frost blame`"),
    ] {
        let output = frost(&args);
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(2), "{args:?}: {error}");
        assert!(error.contains(problem), "{args:?}: {error}");
    }
    let help = said(&frost(&["help", "blame"]));
    assert!(help.starts_with("frost blame: why a value is what it is") && help.contains("--pixel X,Y"));
    assert_eq!(help, said(&frost(&["blame", "--help"])));
}
