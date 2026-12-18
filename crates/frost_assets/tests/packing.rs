//! A model's picture packed for the web and phone (VTEX format 2: level 0 as a PNG file,
//! the levels made again on reading) is the same texture as one cooked unpacked, every level
//! byte for byte; and a model cooked before packing came (kept in tests/data) still reads.

use std::path::Path;

use frost_assets::Model;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)).unwrap()
}

fn cooked(profile: &str) -> Model {
    let none = |uri: &str| Err(format!("no {uri}"));
    let blob = frost_assets::cook_uncached("tile.glb", &data("tile.glb"), profile, &none).unwrap().unwrap();
    Model::from_blob(blob).unwrap()
}

#[test]
fn a_packed_picture_is_the_texture_an_unpacked_one_is_and_an_old_file_still_reads() {
    let (web, desktop) = (cooked("web"), cooked("desktop"));
    assert_eq!((web.images[0].cooked[20], desktop.images[0].cooked[20]), (2, 1), "packed on the web only");
    let packed = web.picture(0).unwrap().unwrap();
    assert_eq!(packed.mips.len(), 3, "8 by 8: levels down to 1 by 1");
    assert_eq!(packed, desktop.picture(0).unwrap().unwrap(), "every level, byte for byte");

    // Cooked for the web by the engine before packing came: format 1, and the same picture.
    let old = Model::from_bytes(&data("tile.web.before-packing.vmsh")).unwrap();
    assert_eq!(old.images[0].cooked[20], 1);
    assert_eq!(old.picture(0).unwrap().unwrap(), packed);
}
