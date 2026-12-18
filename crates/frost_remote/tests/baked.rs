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
