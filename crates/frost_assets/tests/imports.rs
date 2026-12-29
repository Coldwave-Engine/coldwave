//! A model brought from a modelling program loses nothing silently: each file of
//! `fixtures/imports/art` (written by its `make.py`) exercises one thing a glTF export
//! carries, and the cooked model is held to what the file says: its bounds and so its
//! scale and every node's transform, its bones and clips, its vertex colours and each of
//! its material's factors, a factor of 0 drawn as 0. What the cook does not carry over is
//! said by `model_omissions`, and held here to be said.
#![cfg(feature = "cook")]
use frost_assets::mesh::{AlphaMode, Material};
use frost_assets::{cook_uncached, model_omissions, Model};
use std::path::{Path, PathBuf};

fn art() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/imports/art")
}

/// The model cooked from `name.gltf`, and what the file loses.
fn cooked(name: &str) -> (Model, Vec<String>) {
    let bytes = std::fs::read(art().join(format!("{name}.gltf"))).unwrap();
    let beside = |file: &str| std::fs::read(art().join(file)).map_err(|error| error.to_string());
    let blob = cook_uncached("model.gltf", &bytes, "desktop", &beside).unwrap().unwrap();
    (Model::from_bytes(&blob).unwrap(), model_omissions(&bytes, &beside))
}

/// The box round every part of a model, as the cook placed it.
fn bounds(model: &Model) -> ([f32; 3], [f32; 3]) {
    let parts = model.meshes.iter().flat_map(|mesh| &mesh.primitives);
    parts.fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), part| {
        (
            std::array::from_fn(|at| low[at].min(part.min[at])),
            std::array::from_fn(|at| high[at].max(part.max[at])),
        )
    })
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

fn material(name: &str) -> Material {
    let (model, _) = cooked(name);
    model.materials.into_iter().next().unwrap()
}

#[test]
fn every_factor_is_what_the_file_says_at_0_at_1_and_absent() {
    // Base colour, metal and roughness: glTF's defaults are 1 when the file says nothing.
    assert_eq!(material("base_zero").base_colour, [0.0, 0.0, 0.0, 1.0]);
    let bare = material("base_absent");
    assert_eq!((bare.base_colour, bare.metallic, bare.roughness), ([1.0; 4], 1.0, 1.0));
    for (name, metal) in
        [("metal_zero", 0.0), ("metal_one", 1.0), ("metal_absent", 1.0), ("metal_zero_picture", 0.0)]
    {
        assert_eq!(material(name).metallic, metal, "{name}");
    }
    assert_eq!((material("rough_zero").roughness, material("rough_absent").roughness), (0.0, 1.0));
    // Glow and its strength.
    let glow = |name: &str| {
        let material = material(name);
        material.emissive.map(|c| c * material.emissive_strength)
    };
    assert_eq!(glow("glow_zero"), [0.0; 3]);
    assert_eq!(glow("glow_one"), [1.0, 0.5, 0.0]);
    assert_eq!(glow("glow_strength_zero"), [0.0; 3]);
    assert_eq!(glow("glow_strength_five"), [5.0, 2.5, 0.0]);
    assert_eq!(glow("ext_emissive_strength"), [3.0, 1.5, 0.0]);
    // The pictures' strengths.
    assert_eq!(material("bumps_zero").normal_scale, 0.0);
    assert_eq!(material("shade_zero").occlusion_strength, 0.0);
    // Alpha: a cutoff of 0 is 0, none is 0.5; opaque stays opaque whatever its alpha.
    let mask = |name: &str| {
        let material = material(name);
        (material.alpha_mode, material.alpha_cutoff)
    };
    assert_eq!(mask("mask_zero"), (AlphaMode::Mask, 0.0));
    assert_eq!(mask("mask_absent"), (AlphaMode::Mask, 0.5));
    assert_eq!(mask("opaque_half").0, AlphaMode::Opaque);
    assert_eq!(mask("blend_half").0, AlphaMode::Blend);
    assert_eq!((material("one_sided").double_sided, material("two_sided").double_sided), (false, true));
}

#[test]
fn vertex_colours_in_every_form_are_kept() {
    for name in ["colour_float3", "colour_byte4", "colour_short4", "colour_two"] {
        let (model, _) = cooked(name);
        let part = &model.meshes[0].primitives[0];
        let colours = part.extras.iter().find(|extra| extra.name == "COLOR_0").expect(name);
        // The top of the ball is blue, its bottom red: the paint is not flat.
        let (top, bottom) = (&colours.values[..4], &colours.values[colours.values.len() - 4..]);
        assert!(near([top[0], top[1], top[2]], [0.0, 0.2, 1.0]), "{name}: {top:?}");
        assert!(near([bottom[0], bottom[1], bottom[2]], [1.0, 0.2, 0.0]), "{name}: {bottom:?}");
    }
}

#[test]
fn node_transforms_place_the_model_as_the_file_does() {
    let at = |name: &str| bounds(&cooked(name).0);
    assert_eq!(at("stretched"), ([-0.4, -0.8, -0.4], [0.4, 0.8, 0.4]), "a node scaled 1, 2, 1");
    // Centimetres under a root scaled 0.01: 0.8 m tall, standing on 0.
    let (low, high) = at("centimetres");
    assert!(near(low, [-0.4, 0.0, -0.4]) && near(high, [0.4, 0.8, 0.4]), "{low:?} {high:?}");
    // A tool held in a hand turned a quarter about z, the tool turned a quarter about x:
    // it points along +z, one metre out.
    let (low, high) = at("held");
    assert!(near([low[2], high[2], high[1]], [-0.15, 1.0, 0.65]), "{low:?} {high:?}");
    // By a matrix: the tool along -x, moved half a metre along x.
    let (low, high) = at("matrix");
    assert!(near(low, [-0.5, -0.05, -0.1]) && near(high, [0.5, 0.05, 0.1]), "{low:?} {high:?}");
    // Mirrored and turned an eighth about z: placed as the file says (that a mirror keeps
    // its faces facing out is `model.rs`'s own test).
    let (low, high) = at("mirrored");
    assert!(near([high[0], high[1], high[2]], [0.742_462, 0.742_462, 0.1]), "{low:?} {high:?}");
}

#[test]
fn a_skin_under_a_scaled_armature_keeps_its_size_bones_and_clip() {
    let (model, lost) = cooked("skinned");
    let (low, high) = bounds(&model);
    assert!(near([low[1], high[1], 0.0], [0.0, 1.0, 0.0]), "one metre tall: {low:?} {high:?}");
    let rig = model.rig.as_ref().expect("a rig");
    assert_eq!(rig.bones().len(), 2);
    assert_eq!(
        rig.clips.iter().map(|clip| (clip.name.as_str(), clip.seconds)).collect::<Vec<_>>(),
        [("bend", 1.0)]
    );
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn a_shape_is_kept_as_the_corners_it_moves_from_the_weight_it_has_at_rest() {
    let (model, _) = cooked("morph");
    let rig = model.rig.as_ref().expect("a rig, for its shapes");
    assert_eq!(rig.shapes.len(), 1);
    let clip = rig.clips.iter().find(|clip| !clip.name.starts_with("face.")).expect("the file's clip");
    let weight = |time| rig.posed_mixed(Some((clip, time)), None, 1.0).shapes[0];
    // At rest it is at 1, which the corners have; a clip that takes it off goes to -1.
    assert_eq!(rig.posed_mixed(None, None, 1.0).shapes, [0.0]);
    assert_eq!([weight(0.0), weight(0.5), weight(clip.seconds)], [0.0, -0.5, -1.0]);
    assert!(!model.meshes[0].primitives[0].shapes[0].corners.is_empty());
    // Drawn at rest as wide as the weight at rest makes it: half again.
    assert!(near(bounds(&model).1, [0.6, 0.4, 0.4]), "{:?}", bounds(&model));
}

#[test]
fn what_is_not_carried_over_is_said_and_what_is_is_not() {
    for (name, said) in [
        ("colour_two", "the attribute COLOR_1 is not read"),
        ("lines", "lines (mode 1) is not read"),
        ("second_uv", "the occlusionTexture reads TEXCOORD_1"),
        ("ext_texture_transform", "the normalTexture's own KHR_texture_transform"),
        ("ext_transmission", "KHR_materials_transmission is not read: it is drawn opaque"),
        ("ext_specular", "KHR_materials_specular is not read"),
        ("ext_ior", "KHR_materials_ior is not read"),
        ("ext_clearcoat", "KHR_materials_clearcoat is not read"),
        ("ext_unlit", "KHR_materials_unlit is not read"),
        ("ext_sheen", "KHR_materials_sheen is not read"),
        ("ext_volume", "KHR_materials_volume is not read"),
    ] {
        let (_, lost) = cooked(name);
        assert!(lost.iter().any(|line| line.contains(said)), "{name}: {lost:?}");
    }
    for name in [
        "base_zero",
        "metal_zero_picture",
        "glow_strength_five",
        "mask_zero",
        "colour_byte4",
        "held",
        "centimetres",
        "ext_emissive_strength",
        "morph",
    ] {
        assert_eq!(cooked(name).1, Vec::<String>::new(), "{name} is read whole");
    }
}
