//! A step checks what it wrote, not the whole world again: a game that goes wrong after
//! clean steps is told so all the same, after a restore and a reload too, and of two
//! things wrong it is told the one it always was.
use std::path::Path;

use frost_remote::Session;

/// A game of a skinned arm with two things under it, whose step 3 does `wrong`.
fn game(wrong: &str) -> Session {
    let arm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let scene = r#"
[arm]
Transform = { x = 3 }
Mesh = { file = "arm.gltf" }
[one]
Transform = {}
Mesh = {}
Parent = { of = "arm" }
[two]
Transform = {}
Mesh = {}
Parent = { of = "arm" }
[camera]
Transform = { z = 8 }
Camera = { fov = 60 }
"#;
    let script = format!(
        "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 3 then\n{wrong}\n    end\nend\n"
    );
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"wrong.luau\"]\n";
    Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            ("wrong.luau".to_owned(), script.into_bytes()),
            ("arm.gltf".to_owned(), std::fs::read(arm).unwrap()),
        ],
    )
    .unwrap()
}

const MODEL: &str = r#"set(find("one"), "Mesh", "file", "first.glb")"#;
const JOINT: &str = r#"set(find("one"), "Parent", "joint", "wing")"#;

/// What step 3 fails with, after two that did not.
fn third(game: &mut Session) -> String {
    game.step().unwrap();
    game.step().unwrap();
    game.step().unwrap_err().to_string()
}

#[test]
fn of_two_things_wrong_the_first_told_is_the_one_it_always_was() {
    // The texts are what the engine said when it looked at everything each step: the first
    // thing held, not the first written, and a joint before a model.
    let models = format!("set(find(\"two\"), \"Mesh\", \"file\", \"later.glb\")\n{MODEL}");
    let said = third(&mut game(&models));
    assert!(
        said.starts_with("E0438: the Mesh of entity e2.0 names the model \"first.glb\", which was not loaded with the game. Loaded: arm.gltf."),
        "{said}"
    );
    let both = format!(
        "set(find(\"two\"), \"Mesh\", \"file\", \"later.glb\")\nset(find(\"two\"), \"Parent\", \"joint\", \"tail\")\n{JOINT}"
    );
    let said = third(&mut game(&both));
    assert!(said.starts_with("E0574: the running game: joint `wing` is missing or ambiguous;"), "{said}");
}

#[test]
fn a_game_restored_fails_again_where_it_failed() {
    for wrong in [MODEL, JOINT] {
        let mut game = game(wrong);
        game.step().unwrap();
        let kept = game.snapshot().unwrap().0;
        game.step().unwrap();
        let said = game.step().unwrap_err().to_string();
        game.restore(kept).unwrap();
        game.step().unwrap();
        assert_eq!(game.step().unwrap_err().to_string(), said);
        // Put back to before it, the game is well again.
        game.restore(kept).unwrap();
        game.step().unwrap();
    }
}

#[test]
fn a_script_reloaded_into_a_wrong_one_is_told() {
    for (wrong, code) in [(MODEL, "E0438"), (JOINT, "E0574")] {
        let mut game = game("");
        game.step().unwrap();
        game.step().unwrap();
        game.reload("wrong.luau", &format!("function step(dt)\n{wrong}\nend\n")).unwrap();
        assert_eq!(game.step().unwrap_err().code(), code);
    }
}

#[test]
fn a_whole_game_loaded_again_is_checked_by_what_it_loads_now() {
    let mut game = game(r#"set(find("one"), "Mesh", "file", "more.gltf")"#);
    let arm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"wrong.luau\"]\n";
    game.put_file("more.gltf", std::fs::read(arm).unwrap());
    // Loaded with the model its third step names, then without it.
    game.put_file("game.toml", format!("{project}models = [\"more.gltf\"]\n"));
    game.reset().unwrap();
    for _ in 0..5 {
        game.step().unwrap();
    }
    game.put_file("game.toml", project);
    game.reset().unwrap();
    assert!(third(&mut game).starts_with("E0438: the Mesh of entity e2.0 names the model \"more.gltf\""));
}
