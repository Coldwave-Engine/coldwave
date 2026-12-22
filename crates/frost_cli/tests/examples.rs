//! Every reference entry's example is played: written into a fresh game that declares
//! the names the examples use (a `hero`, a `jump` action, `hit.wav`) and run for three
//! steps by `frost run`, so nothing an agent copies out of an entry is stale. An example
//! that cannot be played alone is marked so in `examples.tsv`, said so in its entry, and
//! counted here; `frost_remote`'s own test still compiles it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A call, a tab, its example, and after a tab how it is played: nothing (the 2D game),
/// `3d`, or `not run: WHY`.
const EXAMPLES: &str = include_str!("../../frost_remote/src/reference/examples.tsv");

const GAME: &str = r#"scene = "scene.toml"
scenes = ["level2.toml"]
scripts = ["example.luau"]
libraries = ["kit.luau"]
data = ["levels/one.toml"]
sounds = ["hit.wav", "hum.wav", "theme.ogg"]

[input]
actions = ["move", "jump", "look", "turn", "aim_x", "aim_y"]

[tuning]
jump = 280

[physics]
gravity = [0, -980]

[navigation]
cell = 8
radius = 8
budget = 4096

[ui]
accept = "jump"

[clips]
run = { image = "sheet.png", frame = [16, 16], count = 4, fps = 10 }

[fonts]
body = { files = ["Block.ttf"], size = 16 }
"#;

const SCENE: &str = r#"[hero]
Transform = { x = 40, y = 40 }
Sprite = { image = "sheet.png" }
Clip = {}
Rect = { w = 16, h = 16 }
Collider = { shape = "capsule", w = 12, h = 24 }
Mover = {}

[sparks]
Transform = {}
Emitter = {}

[crate]
Transform = { x = 120, y = 40 }
Collider = { w = 16, h = 16 }
Body = {}

[camera]
Transform = {}
Camera = {}

[foe]
Transform = {}
Tags = { list = "enemy" }

[start]
Node = { w = 80, h = 20 }
Button = {}
"#;

const GAME_3D: &str = r#"space = "3d"
scene = "scene.toml"
scripts = ["example.luau"]

[input]
actions = ["aim_x", "aim_y"]

[physics]
gravity = [0, -9.8, 0]
"#;

const SCENE_3D: &str = r#"[hero]
Transform = { x = 0, y = 1, z = 0 }

[car]
Transform = { x = 4, y = 1, z = 0 }

[camera]
Transform = { x = 0, y = 2, z = 8 }
Camera = {}
"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The two games, each in a folder of its own, in `name`, that is made again.
fn games(name: &str) -> (PathBuf, PathBuf) {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&base);
    let (flat, solid) = (base.join("2d"), base.join("3d"));
    fs::create_dir_all(flat.join("levels")).unwrap();
    fs::create_dir_all(&solid).unwrap();
    for (name, text) in [("game.toml", GAME), ("scene.toml", SCENE), ("level2.toml", SCENE)] {
        fs::write(flat.join(name), text).unwrap();
    }
    fs::write(flat.join("kit.luau"), "return { double = function(n) return n * 2 end }\n").unwrap();
    fs::write(flat.join("levels/one.toml"), "waves = [{ count = 3 }]\n").unwrap();
    // The pictures, sounds and font are the fixtures' own: small files made by their scripts.
    for (from, to) in [
        ("fixtures/pong/sounds/hit.wav", "hit.wav"),
        ("fixtures/pong/sounds/hit.wav", "hum.wav"),
        ("fixtures/music/theme.ogg", "theme.ogg"),
        ("fixtures/anim/sheet.png", "sheet.png"),
        ("fixtures/fonts/Block.ttf", "Block.ttf"),
    ] {
        fs::copy(root().join(from), flat.join(to)).unwrap();
    }
    fs::write(solid.join("game.toml"), GAME_3D).unwrap();
    fs::write(solid.join("scene.toml"), SCENE_3D).unwrap();
    (flat, solid)
}

/// The example as a whole script: one that defines a function or speaks at the top
/// level is the script; anything else is what `step` does.
fn script(example: &str) -> String {
    if example.starts_with("function ") {
        format!("{example}\n")
    } else if example.contains("at the script's top level") {
        format!("{example}\nfunction step(dt) end\n")
    } else {
        format!("function step(dt)\n{example}\nend\n")
    }
}

#[test]
fn every_entry_s_example_plays_in_a_fresh_game_or_says_why_not() {
    let (flat, solid) = games("reference-examples");
    let (mut played, mut marked, mut failed) = (0, Vec::new(), Vec::new());
    for line in EXAMPLES.lines() {
        let mut parts = line.splitn(3, '\t');
        let (name, example) = (parts.next().unwrap(), parts.next().expect(line));
        let folder = match parts.next().unwrap_or_default() {
            "" => &flat,
            "3d" => &solid,
            why => {
                assert!(why.starts_with("not run: ") && why.len() > 20, "{name}: `{why}` is no mark");
                marked.push(name);
                continue;
            }
        };
        fs::write(folder.join("example.luau"), script(example)).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["run", "--headless", "--steps", "3"])
            .arg(folder.join("game.toml"))
            .output()
            .unwrap();
        if run.status.success() && String::from_utf8_lossy(&run.stdout).starts_with("steps: 3\n") {
            played += 1;
        } else {
            failed.push(format!("{name}: {}", String::from_utf8_lossy(&run.stderr).trim()));
        }
    }
    assert!(failed.is_empty(), "examples that do not play:\n{}", failed.join("\n"));
    println!("{played} examples played, {} marked: {marked:?}", marked.len());
    // An example newly marked is a decision: say it here.
    assert_eq!(marked, ["bone", "stream.hold"]);
    assert_eq!(played + marked.len(), EXAMPLES.lines().count());
    fs::remove_dir_all(flat.parent().unwrap()).unwrap();
}

/// A pilot is no part of the game (`frost playtest`): whatever call of the reference it makes,
/// the call is refused or the game goes on to the world an idle pilot leaves.
#[test]
fn a_pilot_that_makes_an_example_s_call_is_refused_it_or_changes_nothing_in_the_game() {
    let (flat, solid) = games("pilot-examples");
    let table = "\n[playtest]\nwin = { state = \"never\", value = true }\npilot = \"pilot.luau\"\n";
    for folder in [&flat, &solid] {
        let game = folder.join("game.toml");
        fs::write(&game, fs::read_to_string(&game).unwrap() + table).unwrap();
        fs::write(folder.join("example.luau"), "function step(dt) state.roll = math.random(6) end\n")
            .unwrap();
    }
    let play = |folder: &Path, pilot: &str| {
        fs::write(folder.join("pilot.luau"), pilot).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["playtest", "--steps", "3"])
            .arg(folder.join("game.toml"))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&run.stdout).into_owned();
        let world = said.lines().find_map(|line| line.strip_prefix("checksum   ")).map(str::to_owned);
        world.ok_or_else(|| String::from_utf8_lossy(&run.stderr).trim().to_owned())
    };
    let idle = [&flat, &solid].map(|folder| play(folder, "function step() end\n").unwrap());
    let (mut refused, mut wrong) = (Vec::new(), Vec::new());
    for line in EXAMPLES.lines() {
        let mut parts = line.splitn(3, '\t');
        let (name, example) = (parts.next().unwrap(), parts.next().expect(line));
        let (folder, idle) = match parts.next().unwrap_or_default() {
            "" => (&flat, &idle[0]),
            "3d" => (&solid, &idle[1]),
            _ => continue,
        };
        match play(folder, &script(example)) {
            Ok(world) if world == *idle => {}
            Ok(world) => wrong.push(format!("{name}: {world}, and an idle pilot leaves {idle}")),
            Err(said) if said.contains("a pilot has no `") || said.contains("defines no `step`") => {
                refused.push(name)
            }
            Err(said) => wrong.push(format!("{name}: {said}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    println!("{} calls refused: {refused:?}", refused.len());
    assert!(refused.contains(&"set") && refused.contains(&"physics.impulse") && !refused.contains(&"get"));
    fs::remove_dir_all(flat.parent().unwrap()).unwrap();
}
