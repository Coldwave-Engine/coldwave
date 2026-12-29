//! Clips fitted to other bodies, in `fixtures/rigs`: three people and two animals walk and
//! run, two of the people and one animal on a library's clips their rig files give them
//! (`frost_assets`' `rig/fit.rs`). The game's `measure.luau` adds up, as drawn, how far each
//! standing foot went across and how far each walker went; the slide is said in
//! centimetres a metre, a foot's mean. Played as it is, and with the same clips borrowed
//! joint by joint as `[poses]` `from` and `[rigs]` do (turns alone, the hips' height by
//! their rest's): what fitting adds is the legs bent to where the clip's feet are, and
//! the ground a round covers. And once more with every foot a `Foot` (the game as it is),
//! which holds what the blend between gaits still lets slide.
//!
//!   cargo test -p frost_remote --test rigs -- --nocapture

mod common;

use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn files(folder: &Path, under: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, under, out);
        } else {
            let name = path.strip_prefix(under).unwrap().to_string_lossy().replace('\\', "/");
            out.push((name, std::fs::read(&path).unwrap()));
        }
    }
}

/// The fixture's files but those `left_out` names, its project file changed by `change`.
fn game(left_out: &[&str], change: impl Fn(String) -> String) -> Result<Session, String> {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rigs");
    let mut all = Vec::new();
    files(&folder, &folder, &mut all);
    all.retain(|(name, _)| !left_out.contains(&name.as_str()) && !name.starts_with("shots/"));
    let all = all.into_iter().map(|(name, bytes)| match name.as_str() {
        "game.toml" => (name, change(String::from_utf8(bytes).unwrap()).into_bytes()),
        // Left out, the feet are where the clips put them.
        "feet.toml" if left_out.contains(&"Foot") => (name, Vec::new()),
        _ => (name, bytes),
    });
    Session::from_files(Path::new("game.toml"), all).map_err(|error| error.to_string())
}

const WALKERS: [(&str, f64); 5] =
    [("mover", 2.0), ("tall", 2.0), ("stout", 2.0), ("dog", 4.0), ("pony", 4.0)];

/// Each walker's slide, in centimetres a metre a foot, after the four seconds.
fn slides(session: Session) -> [f64; 5] {
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let ask = |server: &mut Server, method: &str, params: Value| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        common::send(server, &line)
    };
    let stepped = ask(&mut server, "game.step", json!({"steps": 240}));
    assert!(stepped.get("error").is_none(), "{stepped}");
    WALKERS.map(|(name, feet)| {
        let got = ask(&mut server, "world.get", json!({"entity": name, "component": "Slide"}));
        let slide = &got["result"]["components"]["Slide"];
        let (slid, went) = (slide["slide"].as_f64().unwrap(), slide["metres"].as_f64().unwrap());
        assert!(went > 4.0, "{name} went {went} m");
        100.0 * slid / went / feet
    })
}

/// The project file with the libraries' clips borrowed by name: the tall person's and the
/// pony's joints paired with the libraries' by hand, as `[rigs]` has them.
fn borrowed(project: String) -> String {
    let mut project = project;
    for clip in ["idle", "walk", "run", "strike"] {
        project = project
            .replace(&format!("\n{clip} = {{ "), &format!("\n{clip} = {{ from = \"art/mover.gltf\", "));
    }
    for clip in ["stand", "amble", "trot"] {
        project =
            project.replace(&format!("\n{clip} = {{ "), &format!("\n{clip} = {{ from = \"art/dog.gltf\", "));
    }
    let mut pairs = String::from("\n[rigs.\"art/mover.gltf\"]\nhips = \"mixamorig:Hips\"\nspine = \"mixamorig:Spine\"\nchest = \"mixamorig:Spine2\"\nhead = \"mixamorig:Head\"\n");
    for (side, theirs) in [("l", "Left"), ("r", "Right")] {
        for (own, their) in [
            ("upperarm", "Arm"),
            ("lowerarm", "ForeArm"),
            ("hand", "Hand"),
            ("upperleg", "UpLeg"),
            ("lowerleg", "Leg"),
            ("foot", "Foot"),
            ("toes", "ToeBase"),
        ] {
            pairs += &format!("\"{own}.{side}\" = \"mixamorig:{theirs}{their}\"\n");
        }
    }
    pairs += "\n[rigs.\"art/dog.gltf\"]\nhips = \"Rump\"\nchest = \"Chest\"\nhead = \"Head\"\ntail = \"Tail.01\"\n";
    for (corner, leg, side) in
        [("bl", "Hind", "L"), ("br", "Hind", "R"), ("fl", "Front", "L"), ("fr", "Front", "R")]
    {
        for (at, part) in ["thigh", "shin", "foot"].iter().enumerate() {
            pairs += &format!("{part}_{corner} = \"{leg}Leg.0{}.{side}\"\n", at + 1);
        }
    }
    project + &pairs
}

#[test]
fn clips_fitted_to_another_body_keep_its_feet_to_the_ground() {
    let clips = ["Foot"];
    let borrowed_clips = ["art/tall.rig.toml", "art/pony.rig.toml", "Foot"];
    let before = slides(game(&borrowed_clips, borrowed).unwrap());
    let fitted = slides(game(&clips, |project| project).unwrap());
    let held = slides(game(&[], |project| project).unwrap());
    println!("slide while standing, cm a metre a foot:");
    println!("                 mover   tall  stout    dog   pony");
    for (said, row) in [("borrowed", before), ("fitted", fitted), ("fitted, `Foot`s", held)] {
        let row: Vec<String> = row.iter().map(|slide| format!("{slide:>6.2}")).collect();
        println!("{said:>15} {}", row.join(" "));
    }
    // A body the clips were fitted to slides as little as the body they were made for
    // (what is left is the blend's own, between its gaits); borrowed joint by joint, the
    // longer legs slide several times as far.
    for (walker, library) in [(1, 0), (2, 0), (4, 3)] {
        let name = WALKERS[walker].0;
        assert!(fitted[walker] < fitted[library] + 1.5, "{name}: {fitted:?}");
    }
    for walker in [1, 4] {
        assert!(before[walker] > 3.0 * fitted[walker], "{}: {before:?}", WALKERS[walker].0);
    }
    // And the game as it is, each foot a `Foot`: the foot lock holds a fitted body's feet
    // as it holds those of the body the clips were made for.
    for (walker, (name, _)) in WALKERS.iter().enumerate() {
        assert!(held[walker] < fitted[walker], "{name}: {held:?} against {fitted:?}");
    }
    for (walker, library) in [(1, 0), (2, 0), (4, 3)] {
        assert!(held[walker] < held[library] + 1.5, "{}: {held:?}", WALKERS[walker].0);
    }
}

/// The fixture with `text` as the tall person's rig file.
fn with_rig(text: &str) -> Result<Session, String> {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rigs");
    let mut all = Vec::new();
    files(&folder, &folder, &mut all);
    all.retain(|(name, _)| !name.starts_with("shots/"));
    for (name, bytes) in &mut all {
        if name == "art/tall.rig.toml" {
            *bytes = text.as_bytes().to_vec();
        }
    }
    Session::from_files(Path::new("game.toml"), all).map_err(|error| error.to_string())
}

#[test]
fn a_rig_file_that_is_wrong_is_refused_by_its_code_with_what_to_write() {
    let refused = |text: &str| with_rig(text).err().expect("it is refused");
    let said = refused("clips = \"mover.gltf\"\nhips = \"Pelvis\"\n");
    assert!(
        said.starts_with("E0609: ")
            && said.contains("art/tall.gltf cannot be drawn as a model: the rig file tall.rig.toml says `hips` is \"Pelvis\", and the model has no joint of that name. Its joints by role, as guessed:\nfamily = \"humanoid\"\nhips = \"mixamorig:Hips\"\n"),
        "{said}"
    );
    let said = refused("clips = \"nobody.gltf\"\n");
    assert!(
        said.starts_with("E0609: ")
            && said.contains(
                "the rig file tall.rig.toml takes its clips from \"nobody.gltf\", which cannot be read"
            ),
        "{said}"
    );
    // A model with no clips is no library.
    let said = refused("clips = \"stout.gltf\"\n");
    assert!(said.contains("takes its clips from \"stout.gltf\", which has none"), "{said}");
    let said = refused("clips = \"mover.gltf\"\nlegs = 2\n");
    assert!(
        said.starts_with("E0609: ")
            && said.contains("the rig file tall.rig.toml has `legs`, which a rig file does not: clips, rig, family, hands, faces, or a role (root, hips, head, spine, neck, tail, left_shoulder, "),
        "{said}"
    );
}

#[test]
fn check_says_which_joints_a_library_moves_that_the_model_has_not_and_what_was_guessed() {
    let problems = |session: Session| {
        let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "game.check", "params": {}}).to_string();
        let checked = common::send(&mut server, &line);
        let problems = checked["result"]["problems"].as_array().expect("problems").clone();
        problems
            .into_iter()
            .map(|problem| problem["message"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // The fixture as it is: every role the libraries move is found in each body.
    let quiet = problems(game(&[], |project| project).unwrap());
    assert!(quiet.iter().all(|problem| !problem.contains("W0464")), "{quiet:?}");
    // The tall person with no head said: the library's head has nothing to move.
    let said = problems(with_rig("clips = \"mover.gltf\"\nhead = \"\"\n").unwrap());
    let warned: Vec<&String> = said.iter().filter(|problem| problem.starts_with("W0464 ")).collect();
    assert_eq!(warned.len(), 1, "{said:?}");
    assert!(
        warned[0].starts_with(
            "W0464 art/tall.gltf: its clips are those of mover.gltf, which move joints this model has none for: head. Each is passed over (what hangs from it still moves as it does in the clip). If the model has such a joint, say which in tall.rig.toml, as `head = \"JOINT\"`. Its joints by role, as guessed: family = \"humanoid\"; hips = \"mixamorig:Hips\"; left_shoulder = \"mixamorig:LeftShoulder\"; "
        ),
        "{}",
        warned[0]
    );
    // A model written as text is told the same: a fox whose head's joint no convention names.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sculpt");
    let mut all = Vec::new();
    files(&folder, &folder, &mut all);
    let (_, fox) = all.iter_mut().find(|(name, _)| name == "art/fox.shape.toml").unwrap();
    *fox = String::from_utf8(std::mem::take(fox)).unwrap().replace("Head", "Mask").into_bytes();
    let said = problems(Session::from_files(Path::new("game.toml"), all).unwrap());
    let lacks = "W0464 art/fox.shape.toml: its clips are those of dog.gltf, which move joints this model has none for: head.";
    assert!(said.iter().any(|problem| problem.starts_with(lacks)), "{said:?}");
}

#[test]
fn what_only_the_cook_reads_is_not_the_exported_game_s() {
    let session = game(&[], |project| project).unwrap();
    let mut only: Vec<String> =
        session.cook_only().iter().map(|file| file.to_string_lossy().replace('\\', "/")).collect();
    only.sort();
    // The libraries are drawn by the game too, so they stay; the rig files do not.
    assert_eq!(only, ["art/pony.rig.toml", "art/stout.rig.toml", "art/tall.rig.toml"]);
    let watched: Vec<String> =
        session.files().iter().map(|file| file.to_string_lossy().replace('\\', "/")).collect();
    assert!(only.iter().all(|file| watched.contains(file)), "{watched:?}");
}

/// Where the tall walker's `joints` are after 100 steps, with `more` added to the scene.
fn tall_joints(more: &str, joints: &[&str]) -> Vec<[f64; 3]> {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rigs");
    let mut all = Vec::new();
    files(&folder, &folder, &mut all);
    all.retain(|(name, _)| !name.starts_with("shots/"));
    for (name, bytes) in &mut all {
        if name == "scene.toml" {
            bytes.extend_from_slice(more.as_bytes());
        }
    }
    let session = Session::from_files(Path::new("game.toml"), all).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut ask = |method: &str, params: Value| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        common::send(&mut server, &line)
    };
    let stepped = ask("game.step", json!({"steps": 100}));
    assert!(stepped.get("error").is_none(), "{stepped}");
    joints
        .iter()
        .map(|joint| {
            let got = ask("world.bone", json!({"entity": "tall", "joint": joint}));
            let at = got["result"]["at"].as_array().unwrap_or_else(|| panic!("{got}"));
            [0, 1, 2].map(|c| at[c].as_f64().unwrap())
        })
        .collect()
}

#[test]
fn a_fitted_clip_laid_over_from_a_joint_up_strikes_while_the_legs_walk() {
    // A second thing with a `Pose` and a `Layer` plays the library's strike, fitted to the
    // tall body like its walk, over that body's joints from its lowest back joint up.
    let layer = "\n[tall_strike]\nPose = { clip = \"strike\", time = 0.35 }\nLayer = { of = \"tall\", from = \"mixamorig:Spine\" }\nParent = { of = \"tall\" }\n";
    let joints = ["mixamorig:LeftFoot", "mixamorig:RightFoot", "mixamorig:Hips", "mixamorig:RightHand"];
    let (walks, strikes) = (tall_joints("", &joints), tall_joints(layer, &joints));
    // The legs and the hips walk on as they did, to the bit.
    assert_eq!(walks[..3], strikes[..3]);
    // The arm strikes: the hand is raised over where the walk swings it.
    let far = (0..3).map(|c| (walks[3][c] - strikes[3][c]).powi(2)).sum::<f64>().sqrt();
    println!("the hand of a body that walks: {:?}; that walks and strikes: {:?}", walks[3], strikes[3]);
    assert!(far > 0.3 && strikes[3][1] > walks[3][1] + 0.2, "{:?} against {:?}", strikes[3], walks[3]);
}
