//! A step checks what it wrote, not the whole world again: a game that goes wrong after
//! clean steps is told so all the same, after a restore and a reload too, and of two
//! things wrong it is told the one it always was. A model that was not loaded stops it; a
//! joint that is not there is left out, and the game warns (`W0474`).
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
    // thing held, not the first written.
    let models = format!("set(find(\"two\"), \"Mesh\", \"file\", \"later.glb\")\n{MODEL}");
    let said = third(&mut game(&models));
    assert!(
        said.starts_with("E0438: the Mesh of entity e2.0 names the model \"first.glb\", which was not loaded with the game. Loaded: arm.gltf."),
        "{said}"
    );
    let mut both = game(&format!("set(find(\"two\"), \"Parent\", \"joint\", \"tail\")\n{JOINT}"));
    (0..5).for_each(|_| both.step().unwrap());
    let said = left_out(&both);
    assert!(
        said.len() == 2 && said[0].starts_with("W0474 joint `wing` is missing or ambiguous;"),
        "{said:?}"
    );
    assert!(said[1].starts_with("W0474 joint `tail` is missing or ambiguous;"), "{said:?}");
}

/// What the game says it leaves out.
fn left_out(game: &Session) -> Vec<String> {
    game.warnings().into_iter().filter(|said| said.starts_with("W0474 ")).collect()
}

#[test]
fn a_joint_that_is_not_there_is_told_until_the_world_is_put_back_and_again_after() {
    // It hangs from the arm itself then, which stands at 3: the script stops the game if not.
    let then = "end\nif state.n == 4 then\nassert((placed(find(\"one\"))) == 3)";
    let mut game = game(&format!("{JOINT}\n{then}"));
    game.step().unwrap();
    let kept = game.snapshot().unwrap().0;
    for _ in 0..2 {
        game.step().unwrap();
        assert_eq!(left_out(&game), [] as [String; 0]);
        game.step().unwrap();
        assert_eq!(left_out(&game).len(), 1);
        game.step().unwrap();
        game.restore(kept).unwrap();
    }
}

#[test]
fn a_game_restored_fails_again_where_it_failed() {
    let mut game = game(MODEL);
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

#[test]
fn a_script_reloaded_into_a_wrong_one_is_told() {
    for wrong in [MODEL, JOINT] {
        let mut game = game("");
        game.step().unwrap();
        game.step().unwrap();
        game.reload("wrong.luau", &format!("function step(dt)\n{wrong}\nend\n")).unwrap();
        match game.step() {
            Err(error) => assert_eq!((wrong, error.code()), (MODEL, "E0438")),
            Ok(()) => assert_eq!((wrong, left_out(&game).len()), (JOINT, 1)),
        }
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
