//! A model with shapes (glTF morph targets) cooked and read back: `fixtures/smiles`' Mia, whose
//! 28 shapes are sparse accessors with no normals and the names of face capture.
#![cfg(feature = "cook")]
use frost_assets::rig::Rig;
use frost_assets::{cook_uncached, model_omissions, Model};
use std::path::Path;

fn mia(rig_file: Option<&str>) -> Result<Model, String> {
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/smiles/art");
    let bytes = std::fs::read(art.join("mia.glb")).unwrap();
    let beside = |file: &str| match (file, rig_file) {
        ("mia.rig.toml", Some(text)) => Ok(text.as_bytes().to_vec()),
        _ => Err("no such file".to_owned()),
    };
    let cooked = cook_uncached("mia.glb", &bytes, "desktop", &beside).expect("a model")?;
    Ok(Model::from_bytes(&cooked).unwrap())
}

/// The weights of the face `name` at its full, each by its shape's name.
fn weighed(rig: &Rig, name: &str) -> Vec<(String, f32)> {
    let clip = rig.clips.iter().find(|clip| clip.name == name).unwrap_or_else(|| panic!("no {name}"));
    let weights = rig.posed_mixed(Some((clip, clip.seconds)), None, 1.0).shapes;
    let named = rig.shapes.iter().map(|shape| shape.name.clone()).zip(weights);
    named.filter(|(_, weight)| *weight != 0.0).collect()
}

#[test]
fn only_the_corners_a_shape_moves_are_kept_each_with_a_normal_that_turns() {
    let model = mia(None).unwrap();
    let rig = model.rig.as_ref().unwrap();
    assert_eq!(rig.shapes.len(), 28);
    assert!(rig.shapes.iter().all(|shape| rig.nodes[shape.node].name == "Head"), "all of them the head's");
    let named = |name: &str| rig.shapes.iter().position(|shape| shape.name == name).unwrap() as u32;
    let (blink, jaw) = (named("eyeBlinkLeft"), named("jawOpen"));
    let parts = || model.meshes.iter().flat_map(|mesh| &mesh.primitives);
    let (mut corners, mut moves) = (0, 0);
    let mut turned = false;
    for part in parts() {
        let at = |vertex: u32| -> [f32; 3] {
            let row = &part.vertices[vertex as usize * frost_assets::mesh::VERTEX..];
            std::array::from_fn(|c| f32::from_le_bytes(row[c * 4..c * 4 + 4].try_into().unwrap()))
        };
        corners += part.vertex_count();
        for shape in &part.shapes {
            moves += shape.corners.len();
            for (corner, place, normal) in shape.each() {
                let far = place.iter().map(|c| c * c).sum::<f32>().sqrt();
                assert!(far < 0.06, "no corner of her goes six centimetres: {far}");
                turned |= normal != [0.0; 3];
                if shape.shape == blink {
                    assert!(at(corner)[0] > 0.0, "her left is +x");
                }
                if shape.shape == jaw {
                    assert!(place[1] < 1e-4, "a jaw goes down");
                }
            }
        }
    }
    assert!(turned);
    assert!(moves < corners * 3, "{moves} moves over {corners} corners of 28 shapes: not all of them");
}

#[test]
fn it_has_the_faces_its_shapes_names_tell_and_a_rig_file_changes_one() {
    let model = mia(None).unwrap();
    let rig = model.rig.as_ref().unwrap();
    let both = |shape: &str, weight: f32| ["Left", "Right"].map(|side| (format!("{shape}{side}"), weight));
    assert_eq!(weighed(rig, "face.blink"), both("eyeBlink", 1.0));
    assert_eq!(weighed(rig, "face.jawOpen"), [("jawOpen".to_owned(), 1.0)]);
    assert!(!rig.clips.iter().any(|clip| clip.name == "face.lookLeft"), "her eyes are joints");
    let said = "[faces.smile]\nshapes = { mouthSmileLeft = 1 }\nbones.Head = { turn = { z = 6 } }\n";
    let model = mia(Some(said)).unwrap();
    let rig = model.rig.as_ref().unwrap();
    assert_eq!(weighed(rig, "face.smile"), [("mouthSmileLeft".to_owned(), 1.0)], "a smirk now");
    let clip = rig.clips.iter().find(|clip| clip.name == "face.smile").unwrap();
    assert_ne!(rig.pose(Some(clip), 1.0), rig.pose(None, 0.0), "and her head tips");
}

#[test]
fn a_face_wrongly_said_is_refused_with_how_to_say_it() {
    for (said, wrong) in [
        ("[faces.smile]\nshapes = { mouthSmile = 1 }", "weighs the shape \"mouthSmile\" in `faces.smile`"),
        ("[faces.smile]\nbones.Jaw = { turn = { x = 4 } }", "moves the joint \"Jaw\" in `faces.smile`"),
        (
            "[faces.smile]\nbones.Head = { turn = 4 }",
            "`faces.smile.bones.Head` that is not `{ turn = { x = 4 } }`",
        ),
        (
            "[faces.smile]\nshapes = { jawOpen = \"wide\" }",
            "`faces.smile.shapes.jawOpen` that is not a number",
        ),
        ("[faces.smile]\nmorphs = {}", "`faces.smile.morphs`, which a face does not: shapes or bones"),
        ("faces = 3", "`faces` that is not a table of faces"),
    ] {
        let told = mia(Some(said)).unwrap_err();
        assert!(told.contains(wrong), "{told}");
    }
}

#[test]
fn cooked_twice_it_is_the_same_model() {
    assert_eq!(mia(None).unwrap(), mia(None).unwrap());
}

/// A glTF whose nodes, meshes and clips are `text`, cooked; its accessors are `runs`, each its
/// type and its numbers.
fn cooked(text: &str, runs: &[(&str, &[f32])]) -> Model {
    cooked_and_said(text, runs).0
}

/// The same, with what of the file is not read.
fn cooked_and_said(text: &str, runs: &[(&str, &[f32])]) -> (Model, Vec<String>) {
    let (mut buffer, mut views, mut accessors) = (Vec::new(), Vec::new(), Vec::new());
    for (at, (kind, values)) in runs.iter().enumerate() {
        let count = values.len() / if *kind == "VEC3" { 3 } else { 1 };
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}}}"#,
            buffer.len(),
            values.len() * 4
        ));
        accessors
            .push(format!(r#"{{"bufferView":{at},"componentType":5126,"count":{count},"type":"{kind}"}}"#));
        buffer.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    }
    let file = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"uri":"all.bin","byteLength":{}}}],"bufferViews":[{}],"accessors":[{}],{text}}}"#,
        buffer.len(),
        views.join(","),
        accessors.join(",")
    );
    let beside = |name: &str| match name {
        "all.bin" => Ok(buffer.clone()),
        _ => Err("no such file".to_owned()),
    };
    let bytes = cook_uncached("square.gltf", file.as_bytes(), "desktop", &beside).expect("a model").unwrap();
    (Model::from_bytes(&bytes).unwrap(), model_omissions(file.as_bytes(), &beside))
}

/// Two triangles that are a square, and one that is it leant back to 45 degrees.
const SQUARE: [f32; 18] = [0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 0., 0., 1., 1., 0., 0., 1., 0.];
const LEANT: [f32; 18] = [0., 0., 0., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0., 0., 1., 0., 0., 0.];
const ONE: &str = r#""scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"#;

/// The normal of each vertex as it is packed.
fn normals(model: &Model) -> Vec<[i16; 2]> {
    let (rows, _) = model.meshes[0].primitives[0].vertices.as_chunks::<{ frost_assets::mesh::VERTEX }>();
    rows.iter().map(|row| [12, 14].map(|at| i16::from_le_bytes([row[at], row[at + 1]]))).collect()
}

#[test]
fn two_targets_of_one_name_in_a_mesh_are_one_shape_that_moves_a_corner_by_both() {
    let (mut late, mut early) = ([0.0; 18], [0.0; 18]);
    (late[14], late[17]) = (1.0, 1.0);
    (early[2], early[5], early[14]) = (0.5, 0.5, 0.25);
    let mesh = r#""meshes":[{"extras":{"targetNames":["a","a"]},"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":1},{"POSITION":2}]}]}]"#;
    let runs = [("VEC3", &SQUARE[..]), ("VEC3", &late[..]), ("VEC3", &early[..])];
    // With no node at all too: its shape is on none, and it is read back.
    for (nodes, on) in [(ONE, "a node"), ("", "none")] {
        let model = cooked(&format!("{nodes}{mesh}"), &runs);
        assert_eq!(model.rig.as_ref().unwrap().shapes.len(), 1, "on {on}");
        let [shape] = &model.meshes[0].primitives[0].shapes[..] else { panic!("one, on {on}") };
        assert!(shape.corners.windows(2).all(|two| two[0].at < two[1].at), "its corners in order");
        let mut up = [0.0; 6];
        shape.each().for_each(|(at, place, _)| up[at as usize] = place[2]);
        for (up, wanted) in up.into_iter().zip([0.5, 0.5, 0.0, 0.0, 1.25, 1.0]) {
            assert!((up - wanted).abs() < 1e-3, "{up} for {wanted}, on {on}");
        }
    }
}

#[test]
fn a_shape_stood_at_rest_is_lit_as_it_stands_though_its_target_says_no_normals() {
    let up: Vec<f32> = [0.0, 0.0, 1.0].repeat(6);
    let text = |more: &str| {
        format!(r#"{ONE}"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}}{more}]}}]"#)
    };
    let stood = text(r#","targets":[{"POSITION":2}]}],"weights":[1"#);
    let stood = cooked(&stood, &[("VEC3", &SQUARE[..]), ("VEC3", &up[..]), ("VEC3", &LEANT[..])]);
    // The same leant in its file, its normals with it.
    let leant: Vec<f32> = SQUARE.iter().zip(LEANT).map(|(a, b)| a + b).collect();
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let back: Vec<f32> = [-half, 0.0, half].repeat(6);
    let plain = cooked(&text("}"), &[("VEC3", &leant[..]), ("VEC3", &back[..])]);
    let (stood, plain) = (normals(&stood), normals(&plain));
    assert_eq!(stood.len(), plain.len());
    for (stood, plain) in stood.iter().flatten().zip(plain.iter().flatten()) {
        assert!(stood.abs_diff(*plain) <= 3, "{stood} for {plain}");
    }
}

#[test]
fn a_mesh_two_nodes_weigh_otherwise_stands_as_each_says() {
    let text = r#""scenes":[{"nodes":[0,1,2]}],
        "nodes":[{"mesh":0,"weights":[0]},{"mesh":0,"weights":[1]},{"mesh":0}],
        "animations":[{"name":"back","samplers":[{"input":2,"output":3}],
            "channels":[{"sampler":0,"target":{"node":1,"path":"weights"}}]}],
        "meshes":[{"extras":{"targetNames":["lean"]},"weights":[0.5],
            "primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":1}]}]}]"#;
    let runs: [(&str, &[f32]); 4] =
        [("VEC3", &SQUARE[..]), ("VEC3", &LEANT[..]), ("SCALAR", &[0.0, 1.0]), ("SCALAR", &[1.0, 0.0])];
    let model = cooked(text, &runs);
    let far: Vec<f32> = model.meshes.iter().map(|mesh| mesh.primitives[0].max[2]).collect();
    assert_eq!(far, [0.0, 1.0, 0.5]);
    // Each is a shape of its own, which moves its mesh alone; the one the mesh says is the first.
    let own = model.meshes.iter().map(|mesh| mesh.primitives[0].shapes[0].shape);
    assert_eq!(own.collect::<Vec<_>>(), [1, 2, 0]);
    let rig = model.rig.as_ref().unwrap();
    assert_eq!(rig.shapes.iter().map(|shape| shape.node).collect::<Vec<_>>(), [2, 0, 1]);
    let shown = |name: &str| {
        let clip = rig.clips.iter().find(|clip| clip.name == name).unwrap();
        rig.posed_mixed(Some((clip, clip.seconds)), None, 1.0).shapes
    };
    assert_eq!(shown("back"), [0.0, 0.0, -1.0], "the clip takes it off the node it moves");
    assert_eq!(shown("face.lean"), [0.5, 1.0, 0.0], "a face brings each to all of it, and none past");
}

#[test]
fn a_run_goes_round_by_its_joints_whatever_its_face_does() {
    let clip = |name: &str, output: usize| {
        format!(
            r#"{{"name":"{name}","samplers":[{{"input":2,"output":3}},{{"input":2,"output":{output}}}],
                "channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}},
                    {{"sampler":1,"target":{{"node":0,"path":"weights"}}}}]}}"#
        )
    };
    let text = format!(
        r#"{ONE}"animations":[{},{}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"targets":[{{"POSITION":1}}]}}]}}]"#,
        clip("near", 4),
        clip("shut", 5)
    );
    let runs: [(&str, &[f32]); 6] = [
        ("VEC3", &SQUARE[..]),
        ("VEC3", &LEANT[..]),
        ("SCALAR", &[0.0, 0.5, 1.0]),
        ("VEC3", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("SCALAR", &[0.0, 0.5, 0.02]),
        ("SCALAR", &[0.0, 0.0, 1.0]),
    ];
    let model = cooked(&text, &runs);
    let rig = model.rig.as_ref().unwrap();
    let at = |name: &str, time: f32| {
        let clip = rig.clips.iter().find(|clip| clip.name == name).unwrap();
        assert!(clip.loops && clip.miss().is_none(), "{name}");
        rig.posed_mixed(Some((clip, time)), None, 1.0).shapes[0]
    };
    // A small miss is bent away; a lid shut at the end is not made one that opens past open.
    assert!((at("near", 0.5) - 0.49).abs() < 1e-5 && at("near", 0.999).abs() < 0.01);
    assert!((at("shut", 0.75) - 0.5).abs() < 1e-5);
}

/// What a file says wrongly of its shapes is left out and said, and the model is drawn: it was
/// before shapes were read at all.
#[test]
fn shapes_that_do_not_read_are_left_out_and_said_and_the_model_is_whole() {
    let text = format!(
        r#"{ONE}"animations":[{{"name":"talk","samplers":[{{"input":3,"output":4}}],
            "channels":[{{"sampler":0,"target":{{"node":0,"path":"weights"}}}}]}}],
        "meshes":[{{"name":"head","extras":{{"targetNames":["good","short","dull"]}},
            "primitives":[{{"attributes":{{"POSITION":0}},"targets":[{{"POSITION":1}},{{"POSITION":2}},{{"POSITION":1,"NORMAL":9}}]}}]}}]"#
    );
    // The second target has two places for six corners, the third normals that are not there, and
    // the clip two numbers where three shapes want six.
    let runs: [(&str, &[f32]); 5] = [
        ("VEC3", &SQUARE[..]),
        ("VEC3", &LEANT[..]),
        ("VEC3", &LEANT[..6]),
        ("SCALAR", &[0.0, 1.0]),
        ("SCALAR", &[0.0, 1.0]),
    ];
    let (model, said) = cooked_and_said(&text, &runs);
    let moved: Vec<u32> = model.meshes[0].primitives[0].shapes.iter().map(|moves| moves.shape).collect();
    assert_eq!(moved, [0, 2], "the one with no places moves nothing");
    let rig = model.rig.as_ref().unwrap();
    let talk = rig.clips.iter().find(|clip| clip.name == "talk").unwrap();
    assert_eq!(rig.posed_mixed(Some((talk, 1.0)), None, 1.0).shapes, [0.0; 3]);
    for (said, wanted) in said.iter().zip([
        "mesh \"head\" part 0: the POSITION of morph target 1 is not read",
        "mesh \"head\" part 0: the NORMAL of morph target 2 is not read",
        "clip \"talk\": a channel of its shapes' weights is not read",
    ]) {
        assert!(said.starts_with(wanted), "{said}");
    }
    assert_eq!(said.len(), 3, "{said:?}");
}

#[test]
fn a_model_with_more_shapes_than_a_model_has_keeps_the_first_of_them() {
    let targets = [r#"{"POSITION":1}"#; 1030].join(",");
    let text = format!(
        r#"{ONE}"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"targets":[{targets}]}}]}}]"#
    );
    let (model, said) = cooked_and_said(&text, &[("VEC3", &SQUARE[..]), ("VEC3", &LEANT[..])]);
    assert_eq!(model.rig.as_ref().unwrap().shapes.len(), 1024);
    assert_eq!(model.meshes[0].primitives[0].shapes.len(), 1024);
    assert!(
        said.len() == 1 && said[0].contains("1030 shapes") && said[0].contains("the last 6 are not read"),
        "{said:?}"
    );
}

/// A VRM file's expressions are the model's faces by their own names, the preset ones and the
/// maker's: each brings the shapes it binds to the weight it says, a shape of two meshes once.
#[test]
fn a_vrm_file_s_expressions_are_faces_and_what_of_them_is_not_read_is_said() {
    let mesh = r#"{"extras":{"targetNames":["m1","m2"]},"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":1},{"POSITION":1}]}]}"#;
    let text = format!(
        r#""scenes":[{{"nodes":[0,1,2]}}],"nodes":[{{"mesh":0}},{{"mesh":1}},{{"name":"bare"}}],"meshes":[{mesh},{mesh}],
        "extensions":{{"VRMC_vrm":{{"expressions":{{
            "preset":{{
                "blink":{{"isBinary":true,"morphTargetBinds":[{{"node":0,"index":0}},{{"node":1,"index":0,"weight":0.5}}]}},
                "aa":{{"overrideBlink":"none","overrideMouth":"blend","morphTargetBinds":[{{"node":0,"index":1,"weight":0.5}}]}},
                "oh":{{"morphTargetBinds":[{{"node":2,"index":0}},{{"node":0,"index":7}}]}},
                "neutral":{{}}}},
            "custom":{{"smile":{{"morphTargetBinds":[{{"node":1,"index":0,"weight":0.25}},{{"node":0,"index":1}}]}}}}}}}}}}"#
    );
    let (model, said) = cooked_and_said(&text, &[("VEC3", &SQUARE[..]), ("VEC3", &LEANT[..])]);
    let rig = model.rig.as_ref().unwrap();
    let shape = |name: &str, weight: f32| (name.to_owned(), weight);
    assert_eq!(weighed(rig, "face.blink"), [shape("m1", 1.0)]);
    assert_eq!(weighed(rig, "face.aa"), [shape("m2", 0.5)]);
    assert_eq!(weighed(rig, "face.smile"), [shape("m1", 0.25), shape("m2", 1.0)]);
    let faces: Vec<&str> = rig.clips.iter().map(|clip| clip.name.as_str()).collect();
    assert!(!faces.contains(&"face.oh") && !faces.contains(&"face.neutral"), "they bind nothing: {faces:?}");
    for wanted in
        ["expression \"blink\": isBinary is not read", "expression \"aa\": overrideMouth is not read"]
    {
        assert!(said.iter().any(|said| said.starts_with(wanted)), "{wanted}: {said:?}");
    }
    assert_eq!(said.len(), 2, "{said:?}");
}
