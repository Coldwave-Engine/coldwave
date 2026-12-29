//! Levels of detail and the far cut (`fixtures/lods`), the picture's alone: a picture read back has
//! each thing whole at the level its size asks for, whatever was drawn before it, and `frame.at`
//! names the level a pixel shows; in pictures that follow one another a thing goes from level to
//! level in sixteen steps and is then whole, shadows and the distance pass (ambient occlusion)
//! drawing it whole all the while; and a far thing and what it holds are cut from the picture
//! while the world reads every joint as before.

mod common;

use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

fn lods() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lods")
}

/// The fixture's files, the project file's text changed by `change`, without the files
/// `leaving` names.
fn files(change: &dyn Fn(String) -> String, leaving: &[&str]) -> Vec<(String, Vec<u8>)> {
    let read = |name: &str| std::fs::read(lods().join(name)).unwrap();
    let project = change(String::from_utf8(read("game.toml")).unwrap());
    let mut files = vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("scene.toml".to_owned(), read("scene.toml")),
        ("road.luau".to_owned(), read("road.luau")),
    ];
    for art in ["post.gltf", "post.lod1.gltf", "post.lod2.gltf", "lamp.gltf", "lamp.lod1.gltf"] {
        if !leaving.contains(&art) {
            files.push((format!("art/{art}"), read(&format!("art/{art}"))));
        }
    }
    files
}

fn served(files: Vec<(String, Vec<u8>)>) -> Server {
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn pixels(answer: &Value) -> Vec<u8> {
    common::decode(&common::unbase64(answer["result"]["png"].as_str().unwrap())).2
}

/// The pixels of `picture` from `left` to `right` that show a lamp's level 0, which is yellow, and
/// those that show its level 1, purple.
fn lamp(picture: &[u8], left: u32, right: u32) -> [Vec<(u32, u32)>; 2] {
    let mut seen = [Vec::new(), Vec::new()];
    for (x, y) in (140..200).flat_map(|y| (left..right).map(move |x| (x, y))) {
        let c = &picture[(y * 640 + x) as usize * 4..][..3];
        if c[0] > 190 && c[1] > 180 && c[2] < 150 {
            seen[0].push((x, y));
        } else if c[2] > c[1].saturating_add(30) {
            seen[1].push((x, y));
        }
    }
    seen
}

#[test]
fn a_picture_read_back_has_each_thing_at_one_level_which_frame_at_names() {
    let mut server =
        Server::new(Session::load(&lods().join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let first = ask(&mut server, "frame.capture", json!({}));
    if common::no_adapter("lods", &first["error"]["data"]["code"]) {
        return;
    }
    let lod_at = |server: &mut Server, (x, y): (u32, u32)| {
        let at = ask(server, "frame.at", json!({"x": x, "y": y}));
        (at["result"]["drawn"]["lod"].as_u64(), at["result"]["drawn"]["name"].clone())
    };
    // The nearest lamp is within the band of its first size and a little larger than it (0.32 of
    // the picture for 0.3), the next is smaller: each is one level's, every pixel of it.
    let picture = pixels(&first);
    let (near, next) = (lamp(&picture, 386, 432), lamp(&picture, 364, 382));
    assert!(near[0].len() > 500 && near[1].is_empty(), "{near:?}");
    assert!(next[0].is_empty() && next[1].len() > 200, "{next:?}");
    assert_eq!(lod_at(&mut server, near[0][300]), (Some(0), json!("lamp0")));
    assert_eq!(lod_at(&mut server, next[1][100]), (Some(1), json!("lamp1")));
    // Down the road (step 60) and back to the same place (step 300): the same picture.
    ask(&mut server, "game.step", json!({"steps": 60}));
    let going = pixels(&ask(&mut server, "frame.capture", json!({})));
    ask(&mut server, "game.step", json!({"steps": 240}));
    let back = pixels(&ask(&mut server, "frame.capture", json!({})));
    assert_eq!(going, back, "a level depends on this picture alone");
}

/// The eye walks off and stands. Once the nearest lamp is a tenth smaller than its first size it goes
/// to its level 1 in sixteen pictures, more of it in each, both levels through one screen door;
/// then it is whole, nothing in the picture is half way however long the eye stands, and it is the
/// picture read back alone.
#[test]
fn a_level_changes_in_sixteen_steps_and_a_still_eye_s_picture_has_nothing_half_faded() {
    let mut files = files(&|text| text, &[]);
    let walk = "local n = 0\nfunction step()\n n += 1\n set(find(\"camera\"), \"Transform\", \"z\", 6 + math.min(n, 25) * 0.1)\nend\n";
    files.iter_mut().find(|(name, _)| name == "road.luau").unwrap().1 = walk.as_bytes().to_vec();
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    if let Err(error) = session.pixels() {
        assert!(common::no_adapter("lods", &json!(error.code())), "{error}");
        return;
    }
    session.frames_follow(true);
    let pictures: Vec<Vec<u8>> = (0..60)
        .map(|_| {
            session.step().unwrap();
            session.pixels().unwrap().2
        })
        .collect();
    // 3 metres tall, 10 metres off at first: 0.27 of the picture at 11.9, in the twentieth step.
    let shown: Vec<[usize; 2]> =
        pictures.iter().map(|picture| lamp(picture, 386, 432).map(|seen| seen.len())).collect();
    let half: Vec<usize> = (1..=60).filter(|step| shown[step - 1].iter().all(|seen| *seen > 0)).collect();
    assert_eq!(half, (20..35).collect::<Vec<_>>(), "{shown:?}");
    assert!((20..34).all(|step| shown[step - 1][1] < shown[step][1]), "more of it in each: {shown:?}");
    assert!(shown[..19].iter().all(|seen| seen[1] == 0) && shown[34..].iter().all(|seen| seen[0] == 0));
    assert!(pictures[34..].iter().all(|picture| *picture == pictures[59]), "nothing changes any more");
    session.frames_follow(false);
    assert!(session.pixels().unwrap().2 == pictures[59], "read back alone");
}

#[test]
fn shadows_and_the_distance_pass_draw_a_thing_that_changes_whole() {
    // With ambient occlusion: its distance pass, and the sun's shadow map, against the same
    // road whose models have no levels (each finer level holds the coarser inside it).
    let ao = |text: String| text.replace("\n[lods]\n", "\n[render]\nao = {}\n\n[lods]\n");
    // Levels of the very shape of their models, only painted darker: whatever level a thing
    // is drawn at, or two through a door, its shadow and its distance are its model's.
    let mut same = files(&ao, &[]);
    let model = |name: &str| same.iter().find(|(known, _)| known == name).unwrap().1.clone();
    let darker = |bytes: Vec<u8>| {
        let text = String::from_utf8(bytes).unwrap();
        let at = text.find("baseColorFactor").unwrap();
        let (head, tail) = text.split_at(at);
        format!("{head}{}", tail.replacen("0.", "0.0", 1)).into_bytes()
    };
    let (post, lamp) = (model("art/post.gltf"), model("art/lamp.gltf"));
    for (name, bytes) in &mut same {
        if name.starts_with("art/post.lod") {
            *bytes = darker(post.clone());
        } else if name.starts_with("art/lamp.lod") {
            *bytes = darker(lamp.clone());
        }
    }
    let mut levelled = served(same);
    let mut plain = served(files(&ao, &["post.lod1.gltf", "post.lod2.gltf", "lamp.lod1.gltf"]));
    let probe = ask(&mut levelled, "frame.capture", json!({}));
    if common::no_adapter("lods", &probe["error"]["data"]["code"]) {
        return;
    }
    // A strip of the eye walking, in pictures that follow one another, as posts and lamps go from one
    // level to a finer: the distance target the same, and every pixel the two pictures differ
    // at a pixel of a post or a lamp (its screen door).
    for server in [&mut levelled, &mut plain] {
        ask(server, "game.step", json!({"steps": 40}));
        server.session().frames_follow(true);
        ask(server, "frame.capture", json!({}));
    }
    let mut changing = Vec::new();
    for _ in 0..5 {
        for server in [&mut levelled, &mut plain] {
            ask(server, "game.step", json!({"steps": 10}));
        }
        let target =
            |server: &mut Server| pixels(&ask(server, "frame.capture", json!({"target": "ao_distance"})));
        assert_eq!(target(&mut levelled), target(&mut plain), "no hole of a door in the distance pass");
        let (a, b) = (
            pixels(&ask(&mut levelled, "frame.capture", json!({}))),
            pixels(&ask(&mut plain, "frame.capture", json!({}))),
        );
        let differing: Vec<(u32, u32)> = (0..640 * 360)
            .filter(|at| a[at * 4..at * 4 + 3] != b[at * 4..at * 4 + 3])
            .map(|at| ((at % 640) as u32, (at / 640) as u32))
            .collect();
        assert!(!differing.is_empty(), "the levels are drawn");
        // While the game stands a change goes on, a step a picture.
        changing.push(a != pixels(&ask(&mut levelled, "frame.capture", json!({}))));
        for (x, y) in differing.iter().step_by(differing.len().div_ceil(40)) {
            let at = ask(&mut levelled, "frame.at", json!({"x": x, "y": y}));
            let name = at["result"]["drawn"]["name"].as_str().unwrap_or("").to_owned();
            assert!(
                name.starts_with("post") || name.starts_with("lamp"),
                "a floor pixel moved at {x},{y}: {at}"
            );
        }
    }
    assert_eq!(changing, [false, true, false, true, true], "a post, then another, then a lamp");
}

#[test]
fn a_far_thing_and_what_it_holds_are_cut_from_the_picture_and_the_world_reads_its_joints_as_before() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art");
    let game = |far: &str, held: bool| {
        let project = format!("space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"hand.luau\"]\n[window]\nsize = [320, 180]\n{far}");
        let mut scene = String::from(concat!(
            "[camera]\nTransform = { y = 1.5, z = 4 }\nCamera = { fov = 50 }\n",
            "[sun]\nTransform = { turn = { y = -30, x = -50 } }\nLight = { kind = \"sun\", color = 0xffffff, energy = 1, shadows = true, range = 40 }\n",
            "[floor]\nTransform = { y = -0.05, z = -10, sx = 20, sy = 0.1, sz = 40 }\nMesh = { file = \"box\" }\n",
        ));
        if held {
            scene += concat!(
                "[walker]\nTransform = { z = -20 }\nMesh = { file = \"figure.gltf\" }\nPose = { clip = \"walk\" }\n",
                "[sword]\nTransform = { y = -0.3, sx = 0.05, sy = 0.6, sz = 0.05 }\nParent = { of = \"walker\", joint = \"elbow_r\" }\nMesh = { file = \"box\" }\n",
            );
        }
        let script = "function step(dt)\n local w = find(\"walker\")\n if w then local x, y, z = bone(w, \"elbow_r\") state.hand = {x, y, z} local a, b, c = placed(find(\"sword\")) state.sword = {a, b, c} end\nend\n";
        let files = vec![
            ("game.toml".to_owned(), project.into_bytes()),
            ("scene.toml".to_owned(), scene.into_bytes()),
            ("hand.luau".to_owned(), script.as_bytes().to_vec()),
            ("figure.gltf".to_owned(), std::fs::read(figure.join("figure.gltf")).unwrap()),
        ];
        served(files)
    };
    let (mut cut, mut whole, mut empty) =
        (game("[lods]\nfar = 10\n", true), game("", true), game("[lods]\nfar = 10\n", false));
    let probe = ask(&mut cut, "frame.capture", json!({}));
    if common::no_adapter("lods", &probe["error"]["data"]["code"]) {
        return;
    }
    for server in [&mut cut, &mut whole, &mut empty] {
        ask(server, "game.step", json!({"steps": 30}));
    }
    let read = |server: &mut Server| {
        let sum = ask(server, "world.checksum", json!({}))["result"]["checksum"].clone();
        (sum, ask(server, "script.state", json!({}))["result"].clone())
    };
    let (cut_read, whole_read) = (read(&mut cut), read(&mut whole));
    assert_eq!(cut_read, whole_read, "the world, its joints and what it holds are as they were");
    assert!(cut_read.1.to_string().contains("hand"), "{}", cut_read.1);
    let picture = |server: &mut Server| pixels(&ask(server, "frame.capture", json!({})));
    assert_eq!(picture(&mut cut), picture(&mut empty), "the figure, its sword and their shadows are cut");
    assert_ne!(picture(&mut whole), picture(&mut empty), "and drawn with no cut");
}

#[test]
fn a_level_painted_otherwise_is_said_by_frost_check_and_one_left_out_is_drawn_by_the_nearest() {
    let repaint = |text: String| text;
    let mut files = files(&repaint, &[]);
    let lamp = files.iter_mut().find(|(name, _)| name == "art/lamp.lod1.gltf").unwrap();
    lamp.1 = String::from_utf8(lamp.1.clone()).unwrap().replace("\"paint\"", "\"glass\"").into_bytes();
    // And a third level, which there is not.
    files.push(("art/lamp.lod3.gltf".to_owned(), Vec::new()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let problems = session.problems();
    let of = |code: &str| -> Vec<String> {
        problems.iter().filter(|p| p.code == code).map(|p| p.message.clone()).collect()
    };
    let unread = of("W0469");
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert!(
        unread[0].starts_with("W0469 art/lamp.lod3.gltf: never read") && unread[0].contains("lamp.lod1.gltf"),
        "{}",
        unread[0]
    );
    let said = of("W0462");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("art/lamp.lod1.gltf: level 1 of art/lamp.gltf is painted with glass, and art/lamp.gltf with paint"), "{}", said[0]);
    // The lamp has no level 2: far off, it is drawn by its level 1.
    let mut server =
        served(self::files(&|text| text.replace("sizes = [0.3, 0.12]", "sizes = [0.9, 0.8]"), &[]));
    let probe = ask(&mut server, "frame.capture", json!({}));
    if common::no_adapter("lods", &probe["error"]["data"]["code"]) {
        return;
    }
    let picture = pixels(&probe);
    let purple = (0..640 * 360).find(|at| {
        let c = &picture[at * 4..at * 4 + 3];
        c[2] > c[1] + 30
    });
    let at = purple.expect("a lamp drawn at its level 1");
    let hit = ask(&mut server, "frame.at", json!({"x": at % 640, "y": at / 640}));
    assert_eq!(hit["result"]["drawn"]["lod"], json!(1), "level 2 is drawn by the lamp's level 1: {hit}");
}

#[test]
fn a_rigged_level_not_bent_by_its_model_s_joints_is_refused() {
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let read = |path: &str| std::fs::read(art.join(path)).unwrap();
    let game = |level: Vec<u8>| {
        let files = vec![
            ("game.toml".to_owned(), b"space = \"3d\"\nscene = \"scene.toml\"\n".to_vec()),
            (
                "scene.toml".to_owned(),
                b"[walker]\nMesh = { file = \"figure.gltf\" }\nPose = { clip = \"walk\" }\n".to_vec(),
            ),
            ("figure.gltf".to_owned(), read("figure/art/figure.gltf")),
            ("figure.lod1.gltf".to_owned(), level),
        ];
        Session::from_files(Path::new("game.toml"), files)
    };
    assert!(game(read("figure/art/figure.gltf")).is_ok(), "a level with the model's own skin");
    let said = game(read("arm/art/arm.gltf")).err().expect("refused").to_string();
    assert!(said.starts_with("E0491"), "{said}");
    assert!(said.contains("figure.lod1.gltf is a level of detail of figure.gltf"), "{said}");
}

/// A person far off has no face: a level with no shape keys (what a simplifier leaves) is one
/// of a model with them; one whose keys are others is drawn with none, and `frost check` says so.
#[test]
fn a_level_of_a_model_with_shapes_may_have_none_or_others() {
    let mia = std::fs::read(lods().join("../smiles/art/mia.glb")).unwrap();
    // The file with one word of its text for another as long: no byte of it moves.
    let but = |from: &str, to: &str| {
        let (from, to, mut file) = (from.as_bytes(), to.as_bytes(), mia.clone());
        assert_eq!(from.len(), to.len());
        let mut found = 0;
        for at in 0..file.len() - from.len() {
            if file[at..].starts_with(from) {
                file[at..at + to.len()].copy_from_slice(to);
                found += 1;
            }
        }
        assert!(found > 0);
        file
    };
    let game = |level: Vec<u8>| {
        let files = vec![
            ("game.toml".to_owned(), b"space = \"3d\"\nscene = \"scene.toml\"\n".to_vec()),
            ("scene.toml".to_owned(), b"[mia]\nMesh = { file = \"mia.glb\" }\nGaze = {}\n".to_vec()),
            ("mia.glb".to_owned(), mia.clone()),
            ("mia.lod1.glb".to_owned(), level),
        ];
        Session::from_files(Path::new("game.toml"), files)
    };
    let said = |level: Vec<u8>| -> Vec<String> {
        let game = game(level).unwrap_or_else(|error| panic!("{error}"));
        game.problems().into_iter().filter(|p| p.code == "W0460").map(|p| p.message).collect()
    };
    assert_eq!(said(mia.clone()), [""; 0], "her own again");
    assert_eq!(said(but("\"targets\"", "\"targetz\"")), [""; 0]);
    let other = said(but("jawOpen", "jawShut"));
    assert_eq!(other.len(), 1, "{other:?}");
    assert!(other[0].starts_with("W0460 mia.lod1.glb: its shape keys are not those of mia.glb"), "{other:?}");
}

#[test]
fn a_thing_s_own_far_cut_leaves_it_out_of_the_picture() {
    let mut whole = served(files(&|text| text, &[]));
    let probe = ask(&mut whole, "frame.capture", json!({}));
    if common::no_adapter("lods", &probe["error"]["data"]["code"]) {
        return;
    }
    // The nearest post, about 6 m off, is in the middle of the left of the picture.
    let at = |server: &mut Server| {
        ask(server, "frame.at", json!({"x": 140, "y": 220}))["result"]["drawn"]["name"].clone()
    };
    assert_eq!(at(&mut whole), json!("post0"));
    let mut files = files(&|text| text, &[]);
    let scene = files.iter_mut().find(|(name, _)| name == "scene.toml").unwrap();
    let text = String::from_utf8(scene.1.clone()).unwrap();
    let cut = text.replacen(
        "[post0]\nTransform = { x = -1.2, z = 0.0 }\nMesh = { file = \"art/post.gltf\" }",
        "[post0]\nTransform = { x = -1.2, z = 0.0 }\nMesh = { file = \"art/post.gltf\", far = 3 }",
        1,
    );
    assert_ne!(cut, text, "the scene names post0 so");
    scene.1 = cut.into_bytes();
    let mut near = served(files);
    ask(&mut near, "frame.capture", json!({}));
    assert_ne!(at(&mut near), json!("post0"), "cut at its own 3 m");
}
