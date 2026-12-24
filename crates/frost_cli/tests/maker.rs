//! What a maker without the engine's source meets: a check that finds a game that
//! cannot start, a test of every recording in a folder, types for a game whose scripts
//! are broken, and the list of changes from the binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A fresh folder with a small game: one scene, one script.
fn game(name: &str, script: &str, more: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("maker").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let project = format!(
        "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n{more}\n[components]\nHero = {{ hp = 3 }}\n"
    );
    fs::write(folder.join("game.toml"), project).unwrap();
    fs::write(folder.join("scene.toml"), "[hero]\nTransform = { x = 1, y = 2 }\nHero = {}\n").unwrap();
    fs::write(folder.join("main.luau"), script).unwrap();
    folder
}

/// The templates of before `on_scene` was called for the first scene filled `state` in
/// a first-step branch of `step` and read it in `on_scene`. Such a game stops as it is
/// loaded, and a check that said "no problems" was wrong about it.
#[test]
fn a_check_finds_a_game_whose_on_scene_fails_for_the_scene_it_starts_in() {
    let old = "function on_scene(name)
    state.level.name = name
end

function step(dt)
    if not state.level then
        state.level = { name = \"\" }
    end
end
";
    let folder = game("on_scene", old, "");
    let path = folder.join("game.toml");
    let run = frost(&["run", "--headless", "--steps", "0", path.to_str().unwrap()]);
    let stopped = text(&run.stderr);
    assert!(!run.status.success() && stopped.contains("E0302 main.luau line 2"), "{stopped}");

    let checked = frost(&["check", path.to_str().unwrap()]);
    let said = text(&checked.stdout);
    assert_eq!(checked.status.code(), Some(1), "{said}");
    assert!(said.contains("main.luau:2: E0302: ") && said.contains("1 error"), "{said}");
    // The protocol's check says the same, as `frost serve` prints it for a game it refuses.
    let served = frost(&["serve", path.to_str().unwrap()]);
    let report = text(&served.stderr);
    assert_eq!(served.status.code(), Some(2));
    assert!(
        report.starts_with("frost serve: E0302 main.luau line 2") && report.contains("\"line\":2"),
        "{report}"
    );

    // Filled where the change note says, the game starts. A check plays the game's first
    // second, so a `step` that fails is found too, with its step.
    let new = "state.level = { name = \"\" }
function on_scene(name)
    state.level.name = name
end

function step(dt)
    error(\"only a step finds this\")
end
";
    fs::write(folder.join("main.luau"), new).unwrap();
    let checked = frost(&["check", path.to_str().unwrap()]);
    let said = text(&checked.stdout);
    assert_eq!(checked.status.code(), Some(1), "{said}");
    assert!(
        said.contains("main.luau:7: E0302: only a step finds this (found by `frost check`, which plays the game's first second: it failed in step 1.)"),
        "{said}"
    );
    // `frost run` says the step, and where, as a place a terminal or an editor opens.
    let run = frost(&["run", "--headless", "--steps", "3", path.to_str().unwrap()]);
    let said = text(&run.stderr);
    let place = format!("{}:7:5: step 1 failed here.", slashed(&folder.join("main.luau")));
    assert!(said.lines().nth(1).is_some_and(|line| line.starts_with(&place)), "{said}");
    // Nothing was written beside the game.
    let mut files: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["game.toml", "main.luau", "scene.toml"]);
}

/// One game with three recordings is three project files in one folder. A folder is
/// tested for all of them, and a scene or any other file is left alone.
#[test]
fn a_folder_is_tested_for_every_project_file_that_has_a_replay() {
    let script = "function step(dt)\n    local hero = find(\"hero\")\n    set(hero, \"Transform\", \"x\", get(hero, \"Transform\", \"x\") + input.get(\"go\"))\nend\n";
    let folder = game("recordings", script, "");
    let project = |steps: u32, replay: &str| {
        format!("scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n{replay}\n[components]\nHero = {{ hp = 3 }}\n\n[input]\nactions = [\"go\"]\nrecording = [\n    {{ steps = {steps}, go = 1 }},\n]\n")
    };
    fs::write(folder.join("game.toml"), project(4, "")).unwrap();
    for (name, steps) in [("game-pad.toml", 6), ("game-pointer.toml", 9)] {
        let file = folder.join(name);
        fs::write(
            &file,
            project(steps, &format!("replay = {{ steps = {steps}, checksum = \"0000000000000000\" }}")),
        )
        .unwrap();
        let written = frost(&["test", "--write", file.to_str().unwrap()]);
        assert!(written.status.success(), "{}", text(&written.stdout));
    }
    // A project file with no replay, and one that is not valid, are not games to find.
    fs::write(folder.join("notes.toml"), project(3, "")).unwrap();
    fs::write(folder.join("broken.toml"), "scene = \nreplay = {").unwrap();

    let tested = frost(&["test", folder.to_str().unwrap()]);
    let said = text(&tested.stdout);
    assert!(tested.status.success(), "{said}");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 4, "{said}");
    // The folder's game.toml, by a path that works from where the test ran.
    let next = format!("next: frost dev {}/game.toml\n", slashed(&folder));
    assert!(text(&tested.stderr).ends_with(&next), "{}", text(&tested.stderr));
    assert!(lines[0].contains("/game-pad.toml: ok: 6 steps to run checksum "), "{said}");
    assert!(lines[1].contains("/game-pointer.toml: ok: 9 steps to run checksum "), "{said}");
    assert!(
        lines[2].ends_with("/game.toml: no recorded run: nothing to replay (no `replay` in the project)"),
        "{said}"
    );
    assert_eq!(lines[3], "tested 3 games: 2 pass, 1 has no recorded run");

    // What `frost run` calls the run checksum is the number `replay` holds.
    let pad = fs::read_to_string(folder.join("game-pad.toml")).unwrap();
    let ran = text(
        &frost(&["run", "--headless", "--steps", "6", folder.join("game-pad.toml").to_str().unwrap()]).stdout,
    );
    let run = ran.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap();
    let world = ran.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap();
    assert!(
        pad.contains(&format!("replay = {{ steps = 6, checksum = \"{run}\", engine = \"")) && run != world,
        "{pad}{ran}"
    );
}

/// Completion is wanted most while a script is half written.
#[test]
fn types_are_written_for_a_game_whose_scripts_and_libraries_do_not_load() {
    let folder = game("types", "function step(dt\n", "libraries = [\"kit.luau\", \"bad.luau\"]");
    fs::write(
        folder.join("kit.luau"),
        "local kit = {}\nfunction kit.twice(n) return n * 2 end\nreturn kit\n",
    )
    .unwrap();
    fs::write(folder.join("bad.luau"), "return {\n").unwrap();
    let path = folder.join("game.toml");
    let checked = frost(&["check", path.to_str().unwrap()]);
    assert_eq!(checked.status.code(), Some(1), "the game does not load: {checked:?}");

    let printed = frost(&["reference", "--types", path.to_str().unwrap()]);
    assert!(printed.status.success(), "{}", text(&printed.stderr));
    let types = text(&printed.stdout);
    frost_script::check_definitions(&types).unwrap();
    for line in [
        "export type Hero = { hp: number? }",
        "    & ((entity: Entity, component: \"Hero\", field: \"hp\") -> number)",
        "    twice: (n: any) -> ...any,",
        "--- Not typed, so `any`: `bad.luau`. It could not be read or run when these types were written, or",
        "declare library: ((name: \"kit.luau\") -> Library1_kit_luau)",
    ] {
        assert!(types.lines().any(|found| found == line), "missing `{line}` in:\n{types}");
    }

    // A project file that is itself wrong has no components to list, and says why.
    fs::write(&path, "scene = \"scene.toml\"\nscripts = 3\n").unwrap();
    let refused = frost(&["reference", "--types", path.to_str().unwrap()]);
    assert!(!refused.status.success() && text(&refused.stderr).contains("E0403"), "{refused:?}");
}

#[test]
fn changes_prints_the_change_notes_the_binary_was_built_with() {
    let printed = frost(&["changes"]);
    assert!(printed.status.success());
    let notes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGES.md");
    assert_eq!(text(&printed.stdout), fs::read_to_string(notes).unwrap());
    assert!(text(&frost(&["help", "--all"]).stdout).contains("\n  frost changes [REVISION]  "));
}

/// An editor's completion and hover show what a component and a field are: the types
/// carry the engine's sentences and the comments of the game's own declarations.
#[test]
fn the_types_say_what_a_component_and_a_field_are() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("maker").join("about");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let project = "scene = \"scene.toml\"\n\n[components]\n# A wall the hero cannot pass.\nWall = { thick = 2 }\n\n# Something to pick up.\n[components.Coin]\n# How many points\n# it is worth.\nworth = 1\nspin = 0.0\n";
    fs::write(folder.join("game.toml"), project).unwrap();
    fs::write(folder.join("scene.toml"), "").unwrap();
    let printed = frost(&["reference", "--types", folder.join("game.toml").to_str().unwrap()]);
    assert!(printed.status.success(), "{}", text(&printed.stderr));
    let types = text(&printed.stdout);
    frost_script::check_definitions(&types).unwrap();
    let coin = "--- Something to pick up.\nexport type Coin = {\n    spin: number?,\n    --- How many points it is worth.\n    worth: number?,\n}\n";
    assert!(types.contains(coin), "{types}");
    // A component written on one line has a sentence, and its fields have none.
    assert!(
        types.contains("--- A wall the hero cannot pass.\nexport type Wall = { thick: number? }\n"),
        "{types}"
    );
    let x = "--- Gives the entity its place in the world, which it needs to be drawn\nexport type Transform = {\n    --- The centre of what is drawn, in world units from the left edge\n    x: number?,";
    assert!(types.contains(x), "{types}");
}
