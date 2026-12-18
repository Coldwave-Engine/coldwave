//! Outline passes (`draw = "outline"`, `fixtures/rings`): a game that rings two ranges of
//! layers draws, with its rings off, the frame of the game with no outline at all, byte
//! for byte; on, they are drawn. A script turns them off by their `Pass` numbers.

mod common;

use std::fs;
use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

/// `fixtures/rings` as it is, or with no outline at all: its `[render]` table, the things
/// that give the rings their numbers and the script's lines that set them taken out.
fn rings(outlined: bool) -> Session {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rings");
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
    let (mut project, mut scene, mut script) = (read("game.toml"), read("scene.toml"), read("rings.luau"));
    if !outlined {
        project.truncate(project.find("[render]").expect("the fixture has a [render] table"));
        scene.truncate(scene.find("[robot_contrast]").expect("the scene gives the rings their numbers"));
        script = script.lines().filter(|line| !line.contains("\"Pass\"")).collect::<Vec<_>>().join("\n");
    }
    let files = [("game.toml", project), ("scene.toml", scene), ("rings.luau", script)]
        .map(|(name, text)| (name.to_owned(), text));
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

#[test]
fn rings_off_leave_the_frame_as_with_none_and_on_are_drawn() {
    let test = "rings_off_leave_the_frame_as_with_none_and_on_are_drawn";
    let (mut ringed, mut plain) = (rings(true), rings(false));
    for step in 1..=80 {
        ringed.step().unwrap();
        plain.step().unwrap();
        if ![40, 80].contains(&step) {
            continue;
        }
        let picture = match ringed.pixels() {
            Err(error) if no_adapter(test, &json!(error.code())) => return,
            picture => picture.unwrap(),
        };
        let without = plain.pixels().unwrap();
        if step == 40 {
            assert_ne!(picture, without, "on at step 40: the robot, the bomb and the shot are ringed");
        } else {
            assert_eq!(picture, without, "off at step 80: the frame with no outline, byte for byte");
        }
    }
}
