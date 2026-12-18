//! `fixtures/toonshadow`: a thing that casts no shadow (`Mesh.cast = false`). The
//! canopy over the road leaves the road under it lit, while the kart beside it, which
//! casts, has its banded shadow; the same canopy that casts puts the road in shade.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

/// The fixture's picture after a step, with the canopy as the fixture has it or casting.
fn picture(test: &str, casts: bool) -> Option<(u32, Vec<u8>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/toonshadow");
    let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let scene = String::from_utf8(read("scene.toml")).unwrap();
    let scene = if casts { scene.replace(", cast = false", "") } else { scene };
    assert_eq!(scene.contains("cast = false"), !casts);
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), read("game.toml")),
        ("scene.toml".into(), scene.into_bytes()),
        ("toon.wgsl".into(), read("toon.wgsl")),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => None,
        picture => picture.map(|(width, _, rgba)| (width, rgba)).ok(),
    }
}

#[test]
fn a_thing_that_casts_no_shadow_leaves_what_is_under_it_lit() {
    let test = "a_thing_that_casts_no_shadow_leaves_what_is_under_it_lit";
    let Some((width, quiet)) = picture(test, false) else { return };
    let (_, casting) = picture(test, true).unwrap();
    let at = |rgba: &[u8], x: u32, y: u32| {
        let pixel = ((y * width + x) * 4) as usize;
        [rgba[pixel], rgba[pixel + 1], rgba[pixel + 2]]
    };
    // The road in the sun, far from everything, and where the canopy's shadow would fall.
    let (road, under) = ((100, 180), (400, 180));
    let lit = at(&quiet, road.0, road.1);
    assert_eq!(at(&quiet, under.0, under.1), lit, "the canopy casts nothing: the road is lit");
    let shaded = at(&casting, under.0, under.1);
    assert!(shaded.iter().zip(lit).all(|(dark, lit)| *dark < lit), "{shaded:?} is the dark band of {lit:?}");
    assert_eq!(at(&casting, road.0, road.1), lit, "and nothing else moves");
    // The kart casts in both: its shadow on the road is the same dark band.
    assert_eq!(at(&quiet, 250, 190), shaded, "the kart's shadow is the canopy's dark band");
    assert_eq!(at(&casting, 250, 190), shaded);
}
