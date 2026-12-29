//! Corners held by eight joints in a browser: a tube of cloth whose every corner has a part of
//! all eight joints of a chain, bent hard. The skin shader reads the second four from the right
//! half of the model's picture of its corners, twice as wide, which WebGPU's own code makes and
//! WebGL2 has for the first time: held to the native picture in both by the lit bound.

use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use super::browser::*;
use super::pictures_of_game;

const JOINTS: usize = 8;
const RINGS: usize = 48;
const SIDES: usize = 24;

/// The tube, 2 m tall, its joints one above the other: `tube.gltf` and its bytes.
fn tube(folder: &Path) {
    let place = |ring: usize| 2.0 * ring as f32 / RINGS as f32;
    let corners: Vec<(usize, usize)> =
        (0..=RINGS).flat_map(|ring| (0..=SIDES).map(move |side| (ring, side))).collect();
    let round = |side: usize| (side as f32 / SIDES as f32 * TAU).sin_cos();
    // As much of a joint as it is near, every one of them some.
    let held = |ring: usize| {
        let near: [f32; JOINTS] = std::array::from_fn(|joint| {
            let apart = place(ring) - (joint as f32 + 0.5) * 2.0 / JOINTS as f32;
            (-3.0 * apart * apart).exp()
        });
        let all: f32 = near.iter().sum();
        near.map(|weight| weight / all)
    };
    let mut bytes: Vec<u8> = Vec::new();
    let (mut views, mut accessors) = (Vec::new(), Vec::new());
    let mut add = |kind: &str, component: u32, count: usize, data: Vec<u8>| {
        views.push(serde_json::json!({ "buffer": 0, "byteOffset": bytes.len(), "byteLength": data.len() }));
        accessors.push(serde_json::json!({
            "bufferView": views.len() - 1, "componentType": component, "count": count, "type": kind
        }));
        bytes.extend(data);
        accessors.len() - 1
    };
    let floats = |values: Vec<f32>| values.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
    let positions = corners.iter().flat_map(|(ring, side)| {
        let (sin, cos) = round(*side);
        [0.25 * sin, place(*ring), 0.25 * cos]
    });
    let positions = add("VEC3", 5126, corners.len(), floats(positions.collect()));
    let normals = corners.iter().flat_map(|(_, side)| [round(*side).0, 0.0, round(*side).1]);
    let normals = add("VEC3", 5126, corners.len(), floats(normals.collect()));
    let [joints_0, joints_1] = [0u8, 4].map(|first| {
        let four = corners.iter().flat_map(|_| [first, first + 1, first + 2, first + 3]);
        add("VEC4", 5121, corners.len(), four.collect())
    });
    let [weights_0, weights_1] = [0, 4].map(|first| {
        let four = corners.iter().flat_map(|(ring, _)| held(*ring)[first..first + 4].to_vec());
        add("VEC4", 5126, corners.len(), floats(four.collect()))
    });
    let wide = SIDES + 1;
    let faces: Vec<usize> = (0..RINGS)
        .flat_map(|ring| (0..SIDES).map(move |side| ring * wide + side))
        .flat_map(|at| [at, at + 1, at + wide, at + 1, at + wide + 1, at + wide])
        .collect();
    let indices = faces.iter().flat_map(|at| (*at as u16).to_le_bytes()).collect();
    let indices = add("SCALAR", 5123, faces.len(), indices);
    let binds = (0..JOINTS).flat_map(|joint| {
        let down = -(joint as f32) * 2.0 / JOINTS as f32;
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, down, 0.0, 1.0]
    });
    let binds = add("MAT4", 5126, JOINTS, floats(binds.collect()));
    let mut nodes: Vec<serde_json::Value> = (0..JOINTS)
        .map(|joint| {
            let up = if joint == 0 { 0.0 } else { 2.0 / JOINTS as f32 };
            let below: Vec<usize> = (joint + 1..JOINTS).take(1).collect();
            let mut node = serde_json::json!({ "name": format!("j{joint}"), "translation": [0.0, up, 0.0] });
            if !below.is_empty() {
                node["children"] = below.into();
            }
            node
        })
        .collect();
    nodes.push(serde_json::json!({ "name": "tube", "mesh": 0, "skin": 0 }));
    let model = serde_json::json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": "tube.bin", "byteLength": bytes.len() }],
        "bufferViews": views,
        "accessors": accessors,
        "materials": [{ "doubleSided": true, "pbrMetallicRoughness": {
            "baseColorFactor": [0.7, 0.25, 0.12, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.8 } }],
        "meshes": [{ "name": "tube", "primitives": [{
            "attributes": {
                "POSITION": positions, "NORMAL": normals, "JOINTS_0": joints_0, "JOINTS_1": joints_1,
                "WEIGHTS_0": weights_0, "WEIGHTS_1": weights_1 },
            "indices": indices, "material": 0 }] }],
        "skins": [{ "joints": (0..JOINTS).collect::<Vec<_>>(), "inverseBindMatrices": binds }],
        "nodes": nodes,
        "scenes": [{ "nodes": [0, JOINTS] }],
        "scene": 0
    });
    fs::write(folder.join("tube.bin"), bytes).unwrap();
    fs::write(folder.join("tube.gltf"), model.to_string()).unwrap();
}

#[test]
fn corners_of_eight_joints_bend_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "corners_of_eight_joints_bend_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    let folder = scratch("web_held_scene");
    tube(&folder);
    let bent = (1..JOINTS).map(|joint| {
        format!(
            "[bend{joint}]\nBone = {{ of = \"tube\", joint = \"j{joint}\", turn = {{ z = 20, y = 12 }} }}\n"
        )
    });
    let scene = "[camera]\nTransform = { x = -0.5, y = 0.9, z = 4 }\nCamera = { fov = 40 }\n\
        [air]\nLight = { kind = \"ambient\", energy = 0.4 }\n\
        [sun]\nTransform = { turn = { y = -35, x = -45 } }\nLight = { kind = \"sun\", shadows = true, range = 6 }\n\
        [floor]\nTransform = { y = -0.05, sx = 8, sy = 0.1, sz = 8 }\nMesh = { file = \"box\", tint = 0x8a9080 }\n\
        [tube]\nTransform = {}\nMesh = { file = \"tube.gltf\" }\n"
        .to_owned()
        + &bent.collect::<String>();
    fs::write(folder.join("scene.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    let project =
        "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [640, 360]\nbackground = 0x8fa6b8\n";
    fs::write(&game, project).unwrap();
    pictures_of_game("held_by_eight", &game, 2, (640, 360), &["game/tube.gltf.vmsh"], true);
}
