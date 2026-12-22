//! Files an asset packer of ours (its commit 95133ab8) made of `fixtures/jpeg/art/crate.glb`, an engine fixture's own
//! model: `crate_packed.glb` whole (meshopt, quantized, KTX2), `crate.ktx2` its picture (ETC1S,
//! BasisLZ), and `crate_uastc.ktx2` the same picture named as a normal map, which the packer
//! writes as UASTC in Zstandard. Read, made into every kind of block, and damaged.

use frost_assets::ktx2::{self, Into};
use frost_assets::{Model, Texture};

const ETC1S: &[u8] = include_bytes!("data/crate.ktx2");
const UASTC: &[u8] = include_bytes!("data/crate_uastc.ktx2");
const PACKED: &[u8] = include_bytes!("data/crate_packed.glb");
const WHOLE: &[u8] = include_bytes!("../../../fixtures/jpeg/art/crate.glb");

fn cooked(file: &[u8], profile: &str) -> Result<Vec<u8>, String> {
    frost_assets::cook_uncached("crate.glb", file, profile, &|name| Err(format!("no {name}"))).unwrap()
}

/// How far on average a channel of `a` is from `b`'s.
fn apart(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / a.len() as f64
}

#[test]
fn both_kinds_are_the_picture_they_were_made_of_and_blocks_of_every_kind() {
    let model = Model::from_bytes(&cooked(WHOLE, "desktop").unwrap()).unwrap();
    let picture = Texture::from_bytes(&model.images[0].cooked).unwrap();
    for (name, file) in [("ETC1S", ETC1S), ("UASTC", UASTC)] {
        let head = ktx2::head(file).unwrap();
        assert_eq!((head.width, head.height, head.levels), (64, 64, 7), "{name}");
        let rgba = ktx2::made(file, 0, Into::Rgba8).unwrap();
        let off = apart(&rgba.levels[0], &picture.rgba);
        println!("{name}: {off:.2} of 255 from the picture it was made of");
        assert!(off < 8.0, "{name}: {off}");
        assert_eq!(ktx2::decode(file).unwrap(), (64, 64, rgba.levels[0].clone()), "{name}");
        for into in [Into::Astc, Into::Bc7, Into::Etc2] {
            let made = ktx2::made(file, 0, into).unwrap();
            let sizes: Vec<usize> = made.levels.iter().map(Vec::len).collect();
            assert_eq!((made.texels, sizes), (into, vec![4096, 1024, 256, 64, 16, 16, 16]), "{name}");
            assert!(made.levels[0].iter().any(|byte| *byte != made.levels[0][0]), "{name}: not one colour");
            let half = ktx2::made(file, 1, into).unwrap();
            assert_eq!((half.width, &half.levels[..]), (32, &made.levels[1..]), "{name}: the same levels");
        }
    }
}

#[test]
fn a_level_made_alone_is_the_level_the_whole_file_has() {
    for file in [ETC1S, UASTC] {
        for into in [Into::Rgba8, Into::Astc, Into::Bc7, Into::Etc2] {
            let whole = ktx2::made(file, 0, into).unwrap().levels;
            for (at, level) in whole.iter().enumerate() {
                assert!(ktx2::level(file, at as u32, into).unwrap() == *level, "{into:?}, level {at}");
            }
            assert!(ktx2::level(file, whole.len() as u32, into).is_err());
        }
    }
}

#[test]
fn a_damaged_or_cut_file_is_refused_with_its_code_or_read_and_never_more() {
    for file in [ETC1S, UASTC] {
        for cut in 0..file.len() {
            let said = ktx2::made(&file[..cut], 0, Into::Bc7).expect_err("a cut file");
            assert_eq!(frost_assets::refusal_code(&said), "E0538", "cut at {cut}: {said}");
        }
        for at in 0..file.len() {
            for change in [1, 128, 255] {
                let mut bad = file.to_vec();
                bad[at] ^= change;
                match ktx2::made(&bad, 0, Into::Rgba8) {
                    Ok(made) => assert!(made.levels[0].len() >= 4),
                    Err(said) => assert_eq!(frost_assets::refusal_code(&said), "E0538", "{at}: {said}"),
                }
            }
        }
    }
}

#[test]
fn a_model_packed_with_ktx2_pictures_is_the_model_it_was_made_of() {
    let whole = Model::from_bytes(&cooked(WHOLE, "desktop").unwrap()).unwrap();
    let packed = Model::from_bytes(&cooked(PACKED, "desktop").unwrap()).unwrap();
    let (a, b) = (&whole.meshes[0].primitives[0], &packed.meshes[0].primitives[0]);
    assert_eq!(a.indices.len(), b.indices.len(), "as many triangles");
    for axis in 0..3 {
        // Sixteen bits across the model: a thousandth of it is generous.
        let slack = (a.max[axis] - a.min[axis]) / 1000.0;
        assert!((a.min[axis] - b.min[axis]).abs() <= slack, "{:?} {:?}", a.min, b.min);
        assert!((a.max[axis] - b.max[axis]).abs() <= slack, "{:?} {:?}", a.max, b.max);
    }
    let (kept, skipped) = Texture::ktx2_in(&packed.images[0].cooked).expect("the KTX2 file, as it was");
    assert_eq!((kept, skipped), (ETC1S, 0));
    let texture = Texture::from_bytes(&packed.images[0].cooked).unwrap();
    assert_eq!((texture.width, texture.mips.len()), (64, 6));
}

#[test]
fn a_ktx2_file_is_cooked_as_a_picture_and_a_bad_one_says_why() {
    let cook = |file: &[u8]| {
        frost_assets::cook_uncached("art/crate.ktx2", file, "web", &|name| Err(name.to_owned())).unwrap()
    };
    assert_eq!(Texture::ktx2_in(&cook(ETC1S).unwrap()), Some((ETC1S, 0)));
    let said = cook(&ETC1S[..200]).unwrap_err();
    assert_eq!(frost_assets::refusal_code(&said), "E0538", "{said}");
}

/// A glTF of one triangle whose texture names `textures`, with the fixture's KTX2 picture
/// and a PNG of one pixel beside it.
fn painted(texture: &str) -> (Vec<u8>, impl Fn(&str) -> Result<Vec<u8>, String>) {
    let corners: Vec<u8> =
        [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let file = format!(
        r#"{{"asset": {{"version": "2.0"}}, "buffers": [{{"byteLength": 36, "uri": "tri.bin"}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}}],
        "images": [{{"uri": "crate.ktx2"}}, {{"uri": "dot.png"}}],
        "textures": [{texture}],
        "materials": [{{"pbrMetallicRoughness": {{"baseColorTexture": {{"index": 0}}}}}}],
        "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0}}, "material": 0}}]}}]}}"#
    );
    let beside = move |name: &str| match name {
        "tri.bin" => Ok(corners.clone()),
        other => Err(format!("{other} is read when it is drawn, never by the cook")),
    };
    (file.into_bytes(), beside)
}

#[test]
fn a_texture_that_names_two_pictures_is_cooked_with_the_plain_one_when_the_profile_asks() {
    let both = r#"{"source": 1, "extensions": {"KHR_texture_basisu": {"source": 0}}}"#;
    let (file, beside) = painted(both);
    let picture = |profile: &str| {
        let blob = frost_assets::cook_uncached("art/tri.gltf", &file, profile, &beside).unwrap().unwrap();
        let model = Model::from_bytes(&blob).unwrap();
        model.images[model.materials[0].pictures[0].unwrap() as usize].file.clone()
    };
    // Left to itself the KTX2 picture, as before there was a choice; asked, the PNG.
    assert_eq!(picture("desktop"), "crate.ktx2");
    assert_eq!(picture("web"), "crate.ktx2");
    assert_eq!(picture(&frost_assets::profile_with("desktop", true)), "dot.png");
    assert_eq!(picture(&frost_assets::profile_with("web", true)), "dot.png");
    assert_eq!(frost_assets::profile_with("phone", false), "phone");

    // The two are kept under keys of their own, and the one of before is as it was.
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_assets_plain_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let cache = frost_assets::Cache::at(&folder);
    let key = |profile: &str| {
        frost_assets::cook_beside(&cache, "art/tri.gltf", &file, profile, &beside).unwrap().unwrap().key
    };
    let plain = frost_assets::profile_with("desktop", true);
    assert_ne!(key("desktop"), key(&plain));
    assert_eq!(key(&plain), key(&plain));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_texture_with_a_ktx2_picture_alone_is_refused_where_plain_ones_are_asked_for() {
    let (file, beside) = painted(r#"{"extensions": {"KHR_texture_basisu": {"source": 0}}}"#);
    assert!(frost_assets::cook_uncached("art/tri.gltf", &file, "desktop", &beside).unwrap().is_ok());
    let plain = frost_assets::profile_with("desktop", true);
    let said = frost_assets::cook_uncached("art/tri.gltf", &file, &plain, &beside).unwrap().unwrap_err();
    assert_eq!(frost_assets::refusal_code(&said), "E0539", "{said}");
    assert!(said.starts_with("its picture crate.ktx2 is a KTX2 file only"), "{said}");
    assert!(
        said.contains("to `ktx2` under `[pictures]`") && said.contains(frost_assets::THIS_MODEL),
        "{said}"
    );
    // One inside the model: refused the same way, by its place.
    let said = cooked(PACKED, &plain).unwrap_err();
    assert!(said.starts_with("its picture 0 inside it is a KTX2 file only"), "{said}");
}
