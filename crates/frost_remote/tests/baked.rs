//! Baked light for every scene (`[render.baked]`): a scene a script loads is lit by its own
//! bake, and `Session::baked_scenes` (what `frost export` writes beside each scene) gives one
//! grid a scene, each of the room it lights; and an open floor under the sky is lit by the
//! bake as with none.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::json;

const PROJECT: &str = "space = \"3d\"\nscene = \"one.toml\"\nscenes = [\"two.toml\"]\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [160, 90]\n\n[render]\nbaked = { spacing = 1, rays = 32, bounces = 1 }\n";

/// A floor and a crate under a light; the second scene's light is red.
fn scene(color: &str) -> String {
    format!(
        "[cam]\nTransform = {{ x = 0, y = 3, z = 6, turn = {{ x = -20 }} }}\nCamera = {{ fov = 45 }}\n\n[floor]\nTransform = {{ y = -0.1, sx = 6, sy = 0.1, sz = 6 }}\nMesh = {{ file = \"art/crate.gltf\" }}\n\n[box]\nTransform = {{}}\nMesh = {{ file = \"art/crate.gltf\" }}\n\n[lamp]\nTransform = {{ x = 1, y = 2, z = 1 }}\nLight = {{ kind = \"point\", color = {color}, energy = 3, range = 6 }}\n"
    )
}

#[test]
fn each_scene_is_baked_with_its_own_light() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let files = [
        ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
        ("one.toml".to_owned(), scene("0xffffff").into_bytes()),
        ("two.toml".to_owned(), scene("0xff0000").into_bytes()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let baked = session.baked_scenes().unwrap();
    let names: Vec<String> = baked.iter().map(|(file, _)| frost_platform::slashed(file)).collect();
    assert_eq!(names, ["one.toml", "two.toml"]);
    assert_ne!(baked[0].1, baked[1].1, "a red lamp bakes another grid");
    // Each is a grid a player reads back.
    for (_, bytes) in &baked {
        assert!(frost_gfx::Baked::from_bytes(bytes).is_ok());
    }
}

/// The white furnace: one wide floor under the physical sky, nothing else. With nothing
/// standing round it, a floor lit by the bake is lit as with none, at noon, at the golden
/// hour and at dusk: the bake's share of the sky is all of it, and the sky's light itself
/// is the realtime pass's. Held on the twin's colour of a pixel of the floor.
#[test]
fn an_open_floor_under_the_sky_is_lit_as_with_no_bake() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for time in [12.0, 17.4, 19.0] {
        let scene = format!(
            "[cam]\nTransform = {{ x = 0, y = 4, z = 8, turn = {{ x = -30 }} }}\nCamera = {{ fov = 45 }}\n\n[floor]\nTransform = {{ y = -0.5, sx = 200, sy = 0.5, sz = 200 }}\nMesh = {{ file = \"art/crate.gltf\" }}\n\n[sky]\nSky = {{ model = \"physical\", look = \"clear\", time = {time} }}\n"
        );
        let color = |project: &str| -> Vec<i64> {
            let files = [
                ("game.toml".to_owned(), project.as_bytes().to_vec()),
                ("s.toml".to_owned(), scene.as_bytes().to_vec()),
                ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
            ];
            let session = Session::from_files(Path::new("game.toml"), files).unwrap();
            let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
            let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.at", "params": {"x": 80, "y": 70}});
            let answer = common::send(&mut server, &ask.to_string());
            let drawn = &answer["result"]["drawn"];
            drawn["color"]
                .as_array()
                .unwrap_or_else(|| panic!("{answer}"))
                .iter()
                .map(|c| c.as_i64().unwrap())
                .collect()
        };
        let plain = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [160, 90]\n";
        let baked = format!("{plain}\n[render]\nbaked = {{ spacing = 2, rays = 256, bounces = 1, from = [-4, 0, -4], to = [4, 4, 4] }}\n");
        let (without, with) = (color(plain), color(&baked));
        let apart = without.iter().zip(&with).map(|(a, b)| (a - b).abs()).max().unwrap();
        assert!(apart <= 4, "at {time}: {without:?} with no bake, {with:?} baked");
    }
}

/// A model packed for shipping (its corners quantized and meshopt-compressed, its picture a
/// KTX2 file inside it: `fixtures/packed/art/crate.glb`) bakes the light of the model it was
/// packed from (`fixtures/jpeg/art/crate.glb`): the bake reads its corners as the renderer
/// draws them and its picture as the device is given it, not white where a picture is kept
/// in blocks.
#[test]
fn a_packed_model_bakes_as_the_model_it_was_packed_from() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let probes = |model: &str| -> Vec<[f32; 4]> {
        let files = [
            ("game.toml".to_owned(), PROJECT.replace(".gltf", ".glb").into_bytes()),
            ("one.toml".to_owned(), scene("0xffffff").replace(".gltf", ".glb").into_bytes()),
            ("two.toml".to_owned(), scene("0xff0000").replace(".gltf", ".glb").into_bytes()),
            ("art/crate.glb".to_owned(), std::fs::read(fixtures.join(model)).unwrap()),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let baked = session.baked_scenes().unwrap();
        let grid = frost_gfx::Baked::from_bytes(&baked[0].1).unwrap();
        grid.grids.iter().flat_map(|g| g.probes.iter().flat_map(|p| p.sh)).collect()
    };
    let (plain, packed) = (probes("jpeg/art/crate.glb"), probes("packed/art/crate.glb"));
    assert_eq!(plain.len(), packed.len());
    let most = plain.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
    let apart =
        plain.iter().flatten().zip(packed.iter().flatten()).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    // The KTX2 picture is the plain one made into blocks: a few levels apart, no more.
    assert!(apart <= 0.03 * most, "{apart} of {most}");
}

/// The bake reads a model's pictures wherever they are: a scene baked before anything is
/// drawn and baked again after a frame has handed the pictures to the renderer is the same
/// bytes. Before, the bake found a picture's bytes only among those still waiting to be
/// handed over, so after a frame its surface baked white, and what a scene baked depended
/// on what had been drawn before it.
#[test]
fn a_scene_bakes_the_same_after_a_frame_has_been_drawn() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let files = [
        ("game.toml".to_owned(), PROJECT.replace(".gltf", ".glb").into_bytes()),
        ("one.toml".to_owned(), scene("0xffffff").replace(".gltf", ".glb").into_bytes()),
        ("two.toml".to_owned(), scene("0xff0000").replace(".gltf", ".glb").into_bytes()),
        ("art/crate.glb".to_owned(), std::fs::read(fixtures.join("jpeg/art/crate.glb")).unwrap()),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let before = session.baked_scenes().unwrap();
    session.draw().unwrap();
    let after = session.baked_scenes().unwrap();
    assert_eq!(before.len(), 2);
    for ((name, was), (_, now)) in before.iter().zip(&after) {
        assert!(was == now, "{} baked other bytes after a frame was drawn", name.display());
    }
}

/// Live light (`[render.baked] live`): a lamp a script carries to the other side of the room
/// moves the light bounced round it as the game plays, towards what a bake with the lamp
/// there from the start gives, and the game plays the same steps to the same checksum: the
/// light is the renderer's alone.
#[test]
fn live_light_follows_a_lamp_the_game_moves() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let walls = "[back]\nTransform = { z = -3, sx = 6, sy = 3, sz = 0.1 }\nMesh = { file = \"art/crate.gltf\" }\n\n[left]\nTransform = { x = -3, sx = 0.1, sy = 3, sz = 6 }\nMesh = { file = \"art/crate.gltf\" }\n\n[right]\nTransform = { x = 3, sx = 0.1, sy = 3, sz = 6 }\nMesh = { file = \"art/crate.gltf\" }\n";
    let scene = |x: f32| {
        format!(
            "{}\n{walls}",
            scene("0xffffff").replace("x = 1, y = 2, z = 1", &format!("x = {x}, y = 1.5, z = -1"))
        )
    };
    // (checksum, colour at three points of the floor and the walls) after 40 steps.
    let played = |live: &str, scene: String, moves: bool| -> (u64, Vec<i64>) {
        let project = PROJECT
            .replace(
                "scene = \"one.toml\"\nscenes = [\"two.toml\"]",
                "scene = \"s.toml\"\nscripts = [\"move.luau\"]",
            )
            .replace("bounces = 1 }", &format!("bounces = 1, moving = [\"lamp\"]{live} }}"));
        let script = if moves {
            "function step()\n    set(find(\"lamp\"), \"Transform\", \"x\", 2.5)\nend\n"
        } else {
            ""
        };
        let files = [
            ("game.toml".to_owned(), project.into_bytes()),
            ("s.toml".to_owned(), scene.into_bytes()),
            ("move.luau".to_owned(), script.as_bytes().to_vec()),
            ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        for _ in 0..40 {
            session.step().unwrap();
        }
        let checksum = session.checksum();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
        let mut colors = Vec::new();
        for (x, y) in [(20, 60), (140, 60), (80, 30)] {
            let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.at", "params": {"x": x, "y": y}});
            let answer = common::send(&mut server, &ask.to_string());
            let color = answer["result"]["drawn"]["color"].as_array().unwrap_or_else(|| panic!("{answer}"));
            colors.extend(color.iter().take(3).map(|c| c.as_i64().unwrap()));
        }
        (checksum, colors)
    };
    let (still, baked_once) = played("", scene(-2.5), true);
    let (live, kept_live) = played(", live = { probes = 64, rays = 64 }", scene(-2.5), true);
    let (_, there) = played("", scene(2.5), false);
    assert_eq!(still, live, "live light moved the game's checksum");
    let apart = |a: &[i64], b: &[i64]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<i64>();
    let (before, after) = (apart(&baked_once, &there), apart(&kept_live, &there));
    assert!(before > 6, "the lamp's move changes the picture: {baked_once:?} against {there:?}");
    assert!(
        after * 3 < before,
        "live light came {after} from a bake of the lamp where it went, the first bake {before}: {kept_live:?}, {baked_once:?}, {there:?}"
    );
}

/// `render.reflections` traces the reflection probes again in the next frame drawn where the
/// light is kept live, and changes nothing of the game; where it is not, it says so.
#[test]
fn reflections_are_traced_again_on_request() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/relight/game.toml");
    let mut session = Session::load(&fixture).unwrap();
    for _ in 0..30 {
        session.step().unwrap();
    }
    let checksum = session.checksum();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let ask = |method: &str, params: serde_json::Value| {
        json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
    };
    let answer = common::send(&mut server, &ask("render.reflections", json!({})));
    assert_eq!(answer["result"]["live"], json!(true), "{answer}");
    assert_eq!(answer["result"]["probes"], json!(2), "{answer}");
    let drawn = common::send(&mut server, &ask("frame.at", json!({"x": 320, "y": 200})));
    assert!(drawn["result"]["drawn"]["color"].is_array(), "{drawn}");
    let after = common::send(&mut server, &ask("world.checksum", json!({})));
    assert_eq!(after["result"]["checksum"], json!(format!("{checksum:016x}")), "{after}");
    // A game whose light is baked once.
    let files = [
        ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
        ("one.toml".to_owned(), scene("0xffffff").into_bytes()),
        ("two.toml".to_owned(), scene("0xff0000").into_bytes()),
        (
            "art/crate.gltf".to_owned(),
            std::fs::read(fixture.parent().unwrap().join("../lens/art/crate.gltf")).unwrap(),
        ),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let answer = common::send(&mut server, &ask("render.reflections", json!({})));
    assert_eq!(answer["result"], json!({"step": 0, "live": false, "probes": 0}), "{answer}");
}

/// `fixtures/relight/wall.toml`: a wall 5 cm thick with an opening between the lamp and the
/// camera. With `visibility` the far side of the wall is lit by what comes through the
/// opening alone, not by the lamp's side through the wall: a point on it is given a small
/// part of the light it is given without, the opening's light stays, and the game plays
/// the same steps to the same checksum either way.
#[test]
fn with_visibility_a_thin_wall_keeps_the_lamp_s_light_on_its_side() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/relight");
    let played = |visibility: bool| -> (u64, Vec<i64>) {
        let project = std::fs::read_to_string(folder.join("wall.toml")).unwrap();
        let project = if visibility { project } else { project.replace(", visibility = true }", " }") };
        let mut files = vec![("wall.toml".to_owned(), project.into_bytes())];
        for file in ["wall.scene.toml", "wall.luau", "art/room.gltf", "art/wall.gltf", "art/door.gltf"] {
            files.push((file.to_owned(), std::fs::read(folder.join(file)).unwrap()));
        }
        let mut session = Session::from_files(Path::new("wall.toml"), files).unwrap();
        for _ in 0..30 {
            session.step().unwrap();
        }
        let checksum = session.checksum();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
        // The wall's far side, and the floor past the opening.
        let mut sums = Vec::new();
        for (x, y) in [(120, 150), (360, 230)] {
            let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.at", "params": {"x": x, "y": y}});
            let answer = common::send(&mut server, &ask.to_string());
            let color = answer["result"]["drawn"]["color"].as_array().unwrap_or_else(|| panic!("{answer}"));
            sums.push(color.iter().take(3).map(|c| c.as_i64().unwrap()).sum());
        }
        (checksum, sums)
    };
    let ((seeing, seen), (blind, leaked)) = (played(true), played(false));
    assert_eq!(seeing, blind, "visibility moved the game's checksum");
    assert!(seen[0] * 4 < leaked[0], "the wall's far side: {seen:?} with visibility, {leaked:?} without");
    assert!(seen[1] * 2 > leaked[1], "the floor past the opening keeps its light: {seen:?}, {leaked:?}");
}
