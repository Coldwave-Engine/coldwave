//! A step played again with a late input is checked as one played first: the world it
//! starts from was put back, so nothing kept about the one before holds.

use std::path::Path;

use frost_core::PlayerId;

use crate::{Rollback, Session};

fn game(wrong: &str) -> Session {
    let arm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let project = "space = '3d'\nscene = 'scene.toml'\nscripts = ['main.luau']\n[input]\nplayers = 2\nactions = ['move']";
    let scene = "[arm]\nTransform = {}\nMesh = { file = 'arm.gltf' }\n[one]\nTransform = {}\nMesh = {}\nParent = { of = 'arm' }\n[camera]\nTransform = { z = 8 }\nCamera = {}\n";
    let script = format!("function step(dt)\n if input.get('move', 1) > 0 then {wrong} end\nend");
    Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            ("main.luau".to_owned(), script.into_bytes()),
            ("arm.gltf".to_owned(), std::fs::read(arm).unwrap()),
        ],
    )
    .unwrap()
}

#[test]
fn a_late_input_that_makes_a_step_wrong_is_told_when_it_is_played_again() {
    for (wrong, code) in [
        ("set(find('one'), 'Mesh', 'file', 'lost.glb')", "E0438"),
        ("set(find('one'), 'Parent', 'joint', 'wing')", "E0574"),
    ] {
        let mut late = game(wrong);
        let mut rollback = Rollback::new(&late, 8).unwrap();
        rollback.give(1, PlayerId(1), &[0.0, 0.0]).unwrap();
        // Three steps on the guess that the other player still holds nothing.
        for step in 1..=4 {
            rollback.give(step, PlayerId(0), &[0.0, 0.0]).unwrap();
            rollback.advance(&mut late).unwrap();
        }
        rollback.give(3, PlayerId(1), &[1.0, 0.0]).unwrap();
        assert_eq!(rollback.settle(&mut late).unwrap_err().code(), code);
        assert_eq!(rollback.counters().rollbacks, 1);
    }
}
