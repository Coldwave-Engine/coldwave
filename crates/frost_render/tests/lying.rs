//! A speck lying on the ground (`Emitter.face = "ground"`) is drawn whole however near the eye
//! is: from a fifth of a metre above it is the picture of one ten times as large seen from two
//! metres. On a machine with no adapter the test says so and passes without drawing.
#![cfg(feature = "specks")]

use frost_core::{Value, World};
use frost_gfx::graph::Graph;
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData};
use frost_render::{Look, Renderer};

const SIDE: u32 = 128;

/// A dark floor with one white speck lying on it, half as wide as the eye is above it, seen
/// straight from above.
fn picture(gfx: &mut Gfx, above: f32) -> Vec<[u8; 4]> {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    let wide = 40.0;
    let floor = MeshData {
        positions: vec![[-wide, 0.0, -wide], [-wide, 0.0, wide], [wide, 0.0, wide], [wide, 0.0, -wide]],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        colors: vec![[40, 40, 40, 255]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..MeshData::default()
    };
    renderer.set_model("floor", vec![(floor, Look::default())]);
    // The engine's own square, unlit, as a game's specks are drawn (`frost_remote`'s `shapes.rs`).
    let square = MeshData {
        positions: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        colors: vec![[255; 4]; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..MeshData::default()
    };
    let unlit = Look { glow_factor: [1.0, 1.0, 1.0, -1.0], ..Look::default() };
    renderer.set_model("speck", vec![(square, unlit)]);
    let mut put = |parts: &[(&str, &str, Value)]| {
        let thing = world.spawn();
        for (part, field, value) in parts {
            let part = world.component(part).unwrap();
            if world.row(thing, part).is_none() {
                world.insert(thing, part).unwrap();
            }
            world.set(thing, part, field, value.clone()).unwrap();
        }
        thing
    };
    let number = Value::F32;
    let word = |word: &str| Value::Str(word.to_owned());
    let half = std::f32::consts::FRAC_1_SQRT_2;
    put(&[
        ("Transform", "y", number(above)),
        ("Transform", "qx", number(-half)),
        ("Transform", "qw", number(half)),
        ("Camera", "fov", number(60.0)),
    ]);
    put(&[("Transform", "y", number(0.0)), ("Mesh", "file", word("floor"))]);
    let source = put(&[
        ("Transform", "y", number(0.0)),
        ("Emitter", "face", word("ground")),
        ("Emitter", "size", number(above / 2.0)),
        ("Emitter", "size_end", number(above / 2.0)),
        ("Emitter", "speed", number(0.0)),
    ]);
    assert!(world.has(source, emitter));
    frost_core::emit(&mut world, source, 1.0).unwrap();
    frost_core::age(&mut world, 0.01).unwrap();
    let side = SIDE as f32;
    let target = gfx.target(SIDE, SIDE).unwrap();
    let frame = Camera { left: 0.0, right: side, bottom: 0.0, top: side };
    renderer.render(&world, gfx, &target, Color::rgb(0), frame).unwrap();
    gfx.read(&target).unwrap().as_chunks::<4>().0.to_vec()
}

#[test]
fn a_lying_speck_a_hand_from_the_eye_is_drawn_whole() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_lying_speck_a_hand_from_the_eye_is_drawn_whole: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let whole = picture(&mut gfx, 2.0);
    let bright = |picture: &[[u8; 4]]| picture.iter().filter(|pixel| pixel[0] > 150).count();
    assert!(bright(&whole) > 1000, "{} pixels of it seen from two metres", bright(&whole));
    for above in [0.2, 0.12] {
        let near = picture(&mut gfx, above);
        let off = near.iter().zip(&whole).filter(|(a, b)| a[0].abs_diff(b[0]) > 2).count();
        // Its rim alone may fall a pixel to one side.
        assert!(off < 80, "from {above}: {off} pixels off, {} of it seen", bright(&near));
    }
}
