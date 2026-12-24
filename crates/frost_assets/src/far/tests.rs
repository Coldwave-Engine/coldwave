use super::*;
use crate::texture::Texture;

/// The copse fixture's art folder.
fn art() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/copse/art")
}

fn beside(name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(art().join(name)).map_err(|error| format!("{name}: {error}"))
}

fn pine() -> Impostor {
    bake(("pine.gltf", &beside("pine.gltf").unwrap()), &beside).unwrap()
}

/// The impostor of a glTF file with one square a metre across, seen from +z, whose material
/// is `material` (JSON; none: a part with no material), and what the cook reads beside it.
fn square(material: Option<&str>, picture: [u8; 4]) -> (Impostor, Vec<String>) {
    leaf(material, picture, [0.0, 0.0, 1.0])
}

/// [`square`] whose corners' normals all are `normal`.
fn leaf(material: Option<&str>, picture: [u8; 4], normal: [f32; 3]) -> (Impostor, Vec<String>) {
    let mut corners = Vec::new();
    for [x, y] in [[-0.5, 0.0], [0.5, 0.0], [0.5, 1.0], [-0.5, 1.0f32]] {
        corners.extend([x, y, 0.0].map(f32::to_le_bytes).concat());
    }
    corners.extend([0u16, 1, 2, 0, 2, 3].map(u16::to_le_bytes).concat());
    corners.extend([normal; 4].concat().iter().flat_map(|n| n.to_le_bytes()));
    let painted = if material.is_some() { ", \"material\": 0" } else { "" };
    let file = format!(
        r#"{{"asset": {{"version": "2.0"}}, "scene": 0, "scenes": [{{"nodes": [0]}}], "nodes": [{{"mesh": 0}}],
        "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0, "NORMAL": 2}}, "indices": 1{painted}}}]}}],
        "accessors": [
            {{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.5, 0, 0], "max": [0.5, 1, 0]}},
            {{"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"}},
            {{"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC3"}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 48}}, {{"buffer": 0, "byteOffset": 48, "byteLength": 12}}, {{"buffer": 0, "byteOffset": 60, "byteLength": 48}}],
        "buffers": [{{"uri": "square.bin", "byteLength": 108}}],
        "images": [{{"uri": "surface.png"}}], "textures": [{{"source": 0}}], "materials": [{}]}}"#,
        material.unwrap_or(r#"{"name": "none of it"}"#)
    );
    let picture = crate::image::encode(4, 4, &picture.repeat(16));
    let given = |name: &str| match name {
        "square.bin" => Ok(corners.clone()),
        "surface.png" => Ok(picture.clone()),
        other => Err(format!("{other} is not beside it")),
    };
    (bake(("square.gltf", file.as_bytes()), &given).unwrap(), files(file.as_bytes()))
}

#[test]
fn a_frame_s_way_is_one_long_above_the_ground_and_its_axes_are_square_to_it() {
    for j in 0..FRAMES {
        for i in 0..FRAMES {
            let seen = towards(i, j, FRAMES);
            let (right, up) = axes(seen);
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            assert!((dot(seen, seen) - 1.0).abs() < 1e-5 && seen[1] >= 0.0, "{seen:?}");
            assert!(
                dot(right, seen).abs() < 1e-5 && dot(up, seen).abs() < 1e-5 && dot(right, up).abs() < 1e-5
            );
            assert!((dot(right, right) - 1.0).abs() < 1e-5 && up[1] > 0.0);
        }
    }
    // The outer frames see it from the ground's level.
    assert!((0..FRAMES).all(|i| [(i, 0), (0, i)].iter().all(|(i, j)| towards(*i, *j, FRAMES)[1] < 1e-6)));
    // Seen from +z, right is +x.
    let (right, _) = axes([0.0, 0.6, 0.8]);
    assert!(right[0] > 0.99);
}

#[test]
fn a_pine_s_impostor_is_the_same_bytes_every_time_and_holds_it_in_every_frame() {
    let made = pine();
    assert_eq!(made, pine());
    let colour = Texture::from_bytes(&made.colour).unwrap();
    let normal = Texture::from_bytes(&made.normal).unwrap();
    let side = FRAMES * FRAME;
    assert_eq!((colour.width, colour.height, normal.width, normal.height), (side, side, side, side));
    assert!(colour.colour && !normal.colour && colour.mips.len() == 9 && normal.mips.len() == 9);
    assert!(made.high[1] > made.low[1] && made.reach > (made.high[1] - made.low[1]) / 2.0);
    for j in 0..FRAMES {
        for i in 0..FRAMES {
            let alpha =
                |x: u32, y: u32| colour.rgba[(((j * FRAME + y) * side + i * FRAME + x) * 4 + 3) as usize];
            // Its middle is the tree; its rim is nothing, so no frame is read into the next.
            assert!(alpha(FRAME / 2, FRAME / 2) >= CUTOFF, "frame {i}, {j}");
            let rim =
                (0..FRAME).flat_map(|n| [alpha(n, 0), alpha(n, FRAME - 1), alpha(0, n), alpha(FRAME - 1, n)]);
            assert_eq!(rim.max(), Some(0), "frame {i}, {j}");
            let held = (0..FRAME * FRAME).filter(|n| alpha(n % FRAME, n / FRAME) >= CUTOFF).count();
            assert!(held > 150, "frame {i}, {j} holds {held} pixels");
        }
    }
    // A normal is at most one long, to a byte's rounding, and says a way.
    for pixel in normal.rgba.as_chunks::<4>().0.iter().step_by(97) {
        let n = [pixel[0], pixel[1], pixel[2]].map(|byte| f32::from(byte) / 127.5 - 1.0);
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((0.01..1.1).contains(&long), "{pixel:?}");
    }
    // The pine has no second uvs: its normal picture's alpha is its first's v, and so not
    // one number everywhere. A card for its shadow as wide as it is, widest low down.
    let seconds: std::collections::BTreeSet<u8> =
        normal.rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
    assert!(seconds.len() > 1);
    assert!(made.card.iter().all(|wide| *wide > 0.0 && *wide < made.reach), "{:?}", made.card);
    assert!(made.card[1] > made.card[4], "{:?}", made.card);
    assert!((0.0..=1.0).contains(&made.surface[0]) && (0.0..=1.0).contains(&made.surface[1]));
    // A pine of solid cones lets the sun to most of what faces it, and shows no back.
    assert!((0.0..2.0).contains(&made.dense), "{}", made.dense);
    assert_eq!(made.away, 0.0);
}

/// Leaves have their crown's normals often, whichever way a leaf itself is turned. One seen
/// from its back is lit from behind, as its model is: it takes next to nothing of a sun on
/// the eye's side, and how many there are is what of the sky's light comes from behind.
#[test]
fn a_leaf_seen_from_its_back_faces_away_and_counts_for_little() {
    let both = Some(r#"{"name": "leaf", "doubleSided": true}"#);
    // Its own two faces each face who sees them.
    assert_eq!(square(both, [255; 4]).0.away, 0.0);
    // Its normals along -z: from +z it is seen from its front and lit from behind.
    let (made, _) = leaf(both, [255; 4], [0.0, 0.0, -1.0]);
    assert_eq!(made.away, 1.0);
    let normal = Texture::from_bytes(&made.normal).unwrap();
    let side = (FRAMES * FRAME) as usize;
    for (i, j) in [(7, 0), (0, 7), (6, 1)] {
        let at = ((j * FRAME as usize + 32) * side + i * FRAME as usize + 32) * 4;
        let long = normal.rgba[at..at + 3].iter().map(|n| (f32::from(*n) / 127.5 - 1.0).powi(2)).sum::<f32>();
        assert!(long < 0.04, "frame {i}, {j}: {long}");
    }
}

/// These bytes are what every machine cooks: a different one here is a change of how the
/// cook draws, or arithmetic that is not the same everywhere.
#[test]
fn a_pine_s_impostor_is_the_bytes_every_machine_makes() {
    assert_eq!(
        crate::sha256::sha256(&pine().to_bytes()),
        "sha256:4fb66bb8e845694f362020d76fa2c8252a68b13df7bade7c587c458d401a2447"
    );
}

/// A glTF file, one whose skin binds its mesh a hundredth the size its node has it, and a
/// shape with levels of detail: each is drawn as tall as the model cooked of it stands.
#[test]
fn an_impostor_stands_as_its_model_does_whatever_kind_of_file_it_is() {
    let skinned = art().join("../../imports/art/skinned.gltf");
    let shape = "triangles = 600\n[part.ball]\nsphere = 0.5\n[part.horn]\ncone = [0.2, 0, 0.6]\nat = [0, 0.6, 0]\nblend = 0.1\n";
    for (path, source, levels) in [
        ("pine.gltf", beside("pine.gltf").unwrap(), 1),
        ("skinned.gltf", std::fs::read(skinned).unwrap(), 1),
        ("horn.shape.toml", shape.as_bytes().to_vec(), 3),
    ] {
        let made = bake((path, &source), &beside).unwrap();
        let cooked = crate::model::cook_as((path, &source), (0, false, false), None, &beside).unwrap();
        let model = crate::Model::from_bytes(&cooked).unwrap();
        let parts = || model.meshes.iter().flat_map(|mesh| &mesh.primitives);
        assert!(parts().all(|part| part.levels.len() == levels), "{path}");
        for axis in 0..3 {
            let low = parts().fold(f32::MAX, |low, part| low.min(part.min[axis]));
            let high = parts().fold(f32::MIN, |high, part| high.max(part.max[axis]));
            let near = |a: f32, b: f32| (a - b).abs() < 1e-3 * (high - low);
            let (l, h) = (made.low[axis], made.high[axis]);
            assert!(near(l, low) && near(h, high), "{path}: {l} to {h}, its model {low} to {high}");
        }
    }
}

#[test]
fn a_far_place_is_as_rough_and_as_much_of_a_metal_as_its_model_s_pictures_say() {
    // Its picture's green times its roughness, its blue times its metal, whose factors are 1
    // where a file says none.
    let pictured =
        r#"{"pbrMetallicRoughness": {"roughnessFactor": 0.5, "metallicRoughnessTexture": {"index": 0}}}"#;
    let (made, read) = square(Some(pictured), [255, 204, 0, 255]);
    assert_eq!(read, ["square.bin", "surface.png"], "and its picture is read, so a change to it cooks again");
    assert_eq!(made.surface[0], 0.0);
    assert!((made.surface[1] - 0.4).abs() < 0.003, "{:?}", made.surface);
    let (made, read) = square(Some(r#"{"pbrMetallicRoughness": {"metallicFactor": 0.2}}"#), [0; 4]);
    assert!((made.surface[0] - 0.2).abs() < 0.003 && made.surface[1] == 1.0, "{:?}", made.surface);
    assert_eq!(read, ["square.bin"]);
    // A part with no material is no metal, as the renderer draws one.
    assert_eq!(square(None, [0; 4]).0.surface, [0.0, 1.0]);
}

/// Far pictures are cooked beside their model from the same source, through the cache like
/// it: read back as written, and cooked again when a picture the model is painted by changes.
#[test]
fn far_pictures_are_a_cooked_file_of_their_own_and_follow_what_the_model_is_painted_by() {
    let made = pine();
    let bytes = made.to_bytes();
    assert_eq!(Impostor::from_bytes(&bytes), Ok(made));
    assert!(
        Impostor::from_bytes(&bytes[..bytes.len() - 1]).is_err() && Impostor::from_bytes(b"VFAR").is_err()
    );
    let folder = frost_platform::test_folder().join(format!("frost_assets_far_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let cache = crate::Cache::at(&folder);
    let source = beside("pine.gltf").unwrap();
    let cook =
        |profile: &str| crate::cook_beside(&cache, "pine.gltf", &source, profile, &beside).unwrap().unwrap();
    let far = cook(&crate::profile_far());
    assert_eq!((far.blob, far.fresh), (bytes, true));
    assert!(!cook(&crate::profile_far()).fresh);
    assert!(crate::Model::from_bytes(&cook("desktop").blob).is_ok(), "the model's own blob is another");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A shadow map draws no picture, so a model casts what is cut out of it too, and so does
/// the card a far one casts from.
#[test]
fn what_is_cut_out_of_a_leaf_casts_with_it_as_its_model_s_does() {
    let leaf = |alpha: u8| {
        let cut = r#"{"alphaMode": "MASK", "doubleSided": true, "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}"#;
        square(Some(cut), [90, 160, 60, alpha]).0
    };
    let (whole, gone) = (leaf(255), leaf(0));
    let seen = |made: &Impostor| {
        let colour = Texture::from_bytes(&made.colour).unwrap().rgba;
        colour.as_chunks::<4>().0.iter().any(|pixel| pixel[3] >= CUTOFF)
    };
    assert!(seen(&whole) && !seen(&gone));
    assert!(whole.card.iter().all(|wide| *wide > 0.1), "{:?}", whole.card);
    assert_eq!(gone.card, whole.card);
}
