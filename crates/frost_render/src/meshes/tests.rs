//! Particle ordering beside opaque, faded and material-blended meshes, without a device.

use super::view::{spot_shadow, sun_shadows, Sight};
use super::*;
use frost_core::Mat4;
use frost_gfx::SpotShadow;

/// What the one player of a game is shown.
fn eyes(world: &World) -> Eyes<'_> {
    world.eyes(frost_core::PlayerId(0))
}

/// What a frame's specks are drawn from when the renderer knows no picture.
macro_rules! nothing_shown {
    () => {
        crate::specks::Shown {
            known: crate::flipbook::Known {
                named: &std::collections::HashMap::new(),
                pictures: &[],
                frames: &Default::default(),
                flipbooks: &std::collections::HashMap::new(),
            },
            painted: &[],
            ribbons: &[],
            clock: 0.0,
        }
    };
}

#[test]
fn specks_follow_every_mesh_including_faded_and_blended_parts() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let opacity = world.declare(Schema::new("Opacity").field("alpha", Value::F32(1.0))).unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    // Deliberately spawn the near faded mesh before the far blended one.
    for (file, z, faded) in [("opaque", -2.0, false), ("faded", -3.0, true), ("glass", -5.0, false)] {
        let entity = world.spawn();
        world.insert(entity, transform).unwrap();
        world.set(entity, transform, "z", Value::F32(z)).unwrap();
        world.insert(entity, parts.mesh).unwrap();
        world.set(entity, parts.mesh, "file", Value::Str(file.to_owned())).unwrap();
        if faded {
            world.insert(entity, opacity).unwrap();
            world.set(entity, opacity, "alpha", Value::F32(0.5)).unwrap();
        }
    }
    let source = world.spawn();
    world.insert(source, transform).unwrap();
    world.insert(source, emitter).unwrap();
    let burst = frost_core::emit(&mut world, source, 2.0).unwrap();
    let mesh_of = |file: &str| match file {
        "opaque" => Some((0, 1)),
        "faded" => Some((1, 1)),
        "glass" => Some((2, 1)),
        "speck" => Some((3, 1)),
        _ => None,
    };
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 3.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|mesh| mesh == 2,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &nothing_shown!(),
    );
    assert_eq!(draws.iter().map(|draw| draw.mesh).collect::<Vec<_>>(), [0, 2, 1, 3, 3]);
    assert_eq!(draws[2].look[3], 0.5);
    for ((key, slot), draw) in placed[3..].iter().zip(&draws[3..]) {
        assert_eq!((*key, *slot), (u32::MAX, burst.index()));
        assert_eq!(draw.look, MeshDraw::MODEL_S);
        assert_eq!(draw.emission, [1.0, 0.0, 0.0, 0.0], "a glow of 1, no core, no halo");
        assert_eq!(draw.tile, None);
    }
}

/// A burst whose emitter names a `model` draws each speck as every part of it, its uv moved
/// to the cell of its sheet its life has come to; one with `soft` carries it as the draw's
/// first own number and its `depth_fade` as its last (`speck_fragment`); one with a picture
/// is the speck square painted with it (the model `Renderer::make_speck_faces` made), its uv
/// moved by whole cells; and a trail is drawn behind its speck, a plain square.
#[test]
fn a_speck_is_its_emitter_s_model_or_picture_shows_its_cell_and_carries_its_softness() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    for (model, soft) in [("", 0.5), ("leaf.gltf", 0.0)] {
        let source = world.spawn();
        world.insert(source, transform).unwrap();
        world.insert(source, emitter).unwrap();
        world.set(source, emitter, "model", Value::Str(model.to_owned())).unwrap();
        world.set(source, emitter, "soft", Value::F32(soft)).unwrap();
        world.set(source, emitter, "depth_fade", Value::F32(0.25)).unwrap();
        if !model.is_empty() {
            world.set(source, emitter, "cells_across", Value::I32(4)).unwrap();
            world.set(source, emitter, "cells_down", Value::I32(2)).unwrap();
        }
        frost_core::emit(&mut world, source, 1.0).unwrap();
    }
    // A third burst, painted with a sheet of two cells across, and trailed.
    let painted = world.spawn();
    world.insert(painted, transform).unwrap();
    world.insert(painted, emitter).unwrap();
    world.set(painted, emitter, "trail", Value::F32(0.5)).unwrap();
    world.set(painted, emitter, "image", Value::Str("art.png".to_owned())).unwrap();
    world.set(painted, emitter, "cells_across", Value::I32(2)).unwrap();
    frost_core::emit(&mut world, painted, 1.0).unwrap();
    // Six tenths of a life: the fifth of eight cells, the first of the second row; and the
    // second of two.
    frost_core::age(&mut world, 0.6).unwrap();
    assert_eq!(parts.files(&world).collect::<Vec<_>>(), ["", "leaf.gltf", ""]);
    let mesh_of = |file: &str| match file {
        "speck" => Some((3, 1)),
        "leaf.gltf" => Some((4, 2)),
        name if name.starts_with("speck art.png ") => Some((6, 1)),
        _ => None,
    };
    let named = [("art.png".to_owned(), 0)].into_iter().collect();
    let pictures = [crate::pictures::Picture {
        width: 8,
        height: 4,
        pixels: vec![255; 8 * 4 * 4],
        filter: Default::default(),
        fixed: false,
        levels: Vec::new(),
        model: false,
        texels: frost_gfx::Texels::Rgba8,
        alpha: Vec::new(),
        cooked: None,
    }];
    let (frames, flipbooks) = (Default::default(), Default::default());
    let known =
        crate::flipbook::Known { named: &named, pictures: &pictures, frames: &frames, flipbooks: &flipbooks };
    let size = [0.5f32.to_bits(), 1.0f32.to_bits()];
    let painted = [(0, size, "speck art.png 3f000000 3f800000".to_owned())];
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 3.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|_| false,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &crate::specks::Shown { known, painted: &painted, ribbons: &[], clock: 0.0 },
    );
    let drawn: Vec<_> = draws.iter().map(|draw| (draw.mesh, draw.own, draw.uv)).collect();
    let (trail, ends) = drawn.split_at(drawn.len() - 1);
    assert_eq!(
        drawn[..3],
        [
            (3, [0.5, 1.0, 0.0, 0.25], [0.0, 0.0]),
            (4, [0.0, 0.0, 0.0, 0.25], [0.0, 0.5]),
            (5, [0.0, 0.0, 0.0, 0.25], [0.0, 0.5])
        ],
        "the plain square, and a model's uv moved to the fifth cell"
    );
    assert_eq!(ends, [(6, [0.0, 0.0, 1.0, 0.0], [1.0, 0.0])], "the painted square, moved one cell across");
    assert!(
        trail.len() > 3 && trail[3..].iter().all(|(mesh, own, _)| *mesh == 3 && own[1] == 1.0),
        "its trail: the plain square"
    );
    assert!(placed.iter().all(|(key, _)| *key == u32::MAX));
}

/// A speck's glow, core and shade go in its draw's emission (no speck is lit) and how much
/// it is eroded where its roughness would be, below 0 for a picture of colour; a burst of
/// the engine's effect sheet is read as one whatever its emitter sets, and its trail never.
#[test]
fn a_speck_carries_its_material_and_how_it_lies_in_its_draw_and_the_effect_sheet_is_read_as_one() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    let look: [&[(&str, Value)]; 4] = [
        &[("glow", Value::F32(2.0))],
        &[
            ("face", Value::Str("ground".to_owned())),
            ("size", Value::F32(0.5)),
            ("size_end", Value::F32(0.5)),
            ("speed", Value::F32(0.0)),
        ],
        &[("core", Value::F32(1.0)), ("shade", Value::F32(0.5)), ("erode_end", Value::F32(1.0))],
        &[
            ("image", Value::Str("effects".to_owned())),
            ("trail", Value::F32(0.2)),
            ("speed", Value::F32(4.0)),
        ],
    ];
    for fields in look {
        let source = world.spawn();
        world.insert(source, transform).unwrap();
        world.insert(source, emitter).unwrap();
        for (field, value) in fields {
            world.set(source, emitter, field, value.clone()).unwrap();
        }
        frost_core::emit(&mut world, source, 1.0).unwrap();
    }
    frost_core::age(&mut world, 0.25).unwrap();
    let mesh_of = |file: &str| (file == "speck").then_some((3, 1));
    let (named, pictures, frames, flipbooks) =
        (Default::default(), Vec::new(), Default::default(), Default::default());
    let known =
        crate::flipbook::Known { named: &named, pictures: &pictures, frames: &frames, flipbooks: &flipbooks };
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 0.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|_| false,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &crate::specks::Shown { known, painted: &[], ribbons: &[], clock: 0.0 },
    );
    // One lying on the ground is drawn first, under the rest, and carries how it lies: its
    // turn's cosine over its size, and its sine.
    let ground = &draws[0];
    assert_eq!((ground.own[2], ground.own[3], ground.look[1]), (2.0, 0.0, 2.0), "lying first");
    // A dark halo covers what is behind it, so the rest are drawn farthest first: each is
    // found by what it carries.
    let drawn: Vec<_> = draws[1..].iter().map(|draw| (draw.emission, draw.look[0], draw.own[1])).collect();
    let count = |want: ([f32; 4], f32, f32)| drawn.iter().filter(|one| **one == want).count();
    assert_eq!(count(([2.0, 0.0, 0.0, 0.0], -1.0, 1.0)), 1, "glow alone: a picture of colour");
    assert_eq!(count(([1.0, 1.0, 0.5, 0.0], 0.25, 1.0)), 1, "a quarter of its life, a quarter eroded");
    assert_eq!(
        count(([1.0, 0.0, 0.0, 0.0], 0.0, 1.0)),
        1,
        "the effect sheet (not made here: the square), read as one"
    );
    let trail = count(([1.0, 0.0, 0.0, 0.0], -1.0, 1.0));
    assert_eq!(trail + 3, drawn.len(), "and its trail, never a sheet: {drawn:?}");
}

/// An effect sheet's speck covers what is behind it where it is as bright as white, even
/// one that only adds and has no halo: so specks are drawn farthest first, and the nearer
/// one, let go first, is not drawn over by the farther.
#[test]
fn bright_effect_sheet_specks_are_drawn_farthest_first() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    for (z, glow) in [(-2.0, 2.0), (-8.0, 3.0)] {
        let source = world.spawn();
        world.insert(source, transform).unwrap();
        world.insert(source, emitter).unwrap();
        world.set(source, transform, "z", Value::F32(z)).unwrap();
        for (field, value) in [
            ("image", Value::Str("effects".to_owned())),
            ("add", Value::F32(1.0)),
            ("speed", Value::F32(0.0)),
            ("glow", Value::F32(glow)),
        ] {
            world.set(source, emitter, field, value).unwrap();
        }
        frost_core::emit(&mut world, source, 1.0).unwrap();
    }
    frost_core::age(&mut world, 0.1).unwrap();
    let mesh_of = |file: &str| (file == "speck").then_some((3, 1));
    let (named, pictures, frames, flipbooks) =
        (Default::default(), Vec::new(), Default::default(), Default::default());
    let known =
        crate::flipbook::Known { named: &named, pictures: &pictures, frames: &frames, flipbooks: &flipbooks };
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 0.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|_| false,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &crate::specks::Shown { known, painted: &[], ribbons: &[], clock: 0.0 },
    );
    let glows: Vec<f32> = draws.iter().map(|draw| draw.emission[0]).collect();
    assert_eq!(glows, [3.0, 2.0], "the farther first");
}

/// A plain square is drawn by the run of the painted square before it, or else after it,
/// and never by a model's: the order is the same and only the mesh changes.
#[test]
fn plain_specks_ride_the_painted_run_beside_them_and_never_a_model_s() {
    let speck = |mesh: u32, plain: bool| MeshDraw {
        mesh,
        rows: [[0.0; 4]; 3],
        color: frost_gfx::Color::rgb(0xffffff),
        material: 0,
        own: [0.0, if plain { 1.0 } else { 0.0 }, 0.0, 0.0],
        look: MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    };
    // 3 the plain square, 6 and 7 painted squares, 4 a game's model.
    let mut specks = [
        speck(3, true),
        speck(6, false),
        speck(3, true),
        speck(4, false),
        speck(3, true),
        speck(7, false),
        speck(3, true),
    ];
    crate::specks::ride(&mut specks, &|mesh| mesh == 6 || mesh == 7);
    assert_eq!(specks.map(|draw| draw.mesh), [6, 6, 6, 4, 7, 7, 7]);
    // With no painted square, every plain one stays the plain square.
    let mut plain = [speck(3, true), speck(4, false), speck(3, true)];
    crate::specks::ride(&mut plain, &|mesh| mesh == 6);
    assert_eq!(plain.map(|draw| draw.mesh), [3, 4, 3]);
}

#[test]
fn torch_projection_covers_cone_and_reverses_near_far_depth() {
    let place =
        Place { at: [3.0, 2.0, 1.0], turn: frost_core::quat::turn(35.0, -20.0, 0.0), scale: [4.0; 3] };
    let shadow = spot_shadow(&place, 30.0, 20.0).unwrap();
    let projected = |local: [f64; 3]| {
        let rotated = frost_core::quat::rotate(place.turn, local);
        let p = [0, 1, 2].map(|k| (place.at[k] + rotated[k]) as f32);
        let m = shadow.clip;
        let row = |r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
        [0, 1, 2].map(|r| row(r) / row(3))
    };
    assert!((projected([0.0, 0.0, -0.2])[2] - 1.0).abs() < 0.0001, "near is a hundredth of the range");
    // A pixel and a half of the map, for each unit along the cone: 1024 across 2 tan 30.
    let pixel = 2.0 * 30.0_f64.to_radians().tan() / 1024.0;
    assert!((f64::from(shadow.lift) - 1.5 * pixel).abs() < 1e-9, "{}", shadow.lift);
    assert_eq!(shadow.bias, (0.00005_f64 * 0.2) as f32);
    assert!(projected([0.0, 0.0, -20.0])[2].abs() < 0.0001);
    let edge = projected([10.0 / 3.0_f64.sqrt(), 0.0, -10.0]);
    assert!((edge[0] - 1.0).abs() < 0.0001);
    for outer in [0.0, 90.0, 179.0, f32::NAN] {
        assert!(spot_shadow(&place, outer, 20.0).is_none());
    }
}

#[test]
fn torch_winner_is_lowest_eligible_slot_among_the_lit_lamps() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    // One more than are lit, all in one place: the lowest slots are lit.
    let lamps: Vec<_> = (0..=frost_gfx::LIGHTS).map(|_| world.spawn()).collect();
    // Insertion order differs from slot order.
    for &entity in lamps.iter().rev() {
        world.insert(entity, transform).unwrap();
        world.insert(entity, parts.light).unwrap();
        world.set(entity, parts.light, "kind", Value::Str("spot".into())).unwrap();
    }
    let view = |world: &World| {
        parts.build(
            &eyes(world),
            &crate::posed::Posing::default(),
            None,
            (1.0, 180.0, 3.0),
            (&|_| None, &|_| None),
            &|_| None,
            &|_| false,
            &|e| world.place(e),
            Materials::default(),
            &crate::tinted::Tinted::default(),
            (&mut Vec::new(), &mut Vec::new(), &mut Vec::new()),
            None,
            (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
            &nothing_shown!(),
        )
    };
    assert!(view(&world).spot_shadow.is_none());
    world.set(lamps[frost_gfx::LIGHTS], parts.light, "shadows", Value::Bool(true)).unwrap();
    assert!(view(&world).spot_shadow.is_none(), "the last lamp is not lit");
    for k in [5, 2] {
        world.set(lamps[k], parts.light, "shadows", Value::Bool(true)).unwrap();
    }
    assert_eq!(view(&world).spot_shadow.unwrap().light, 2);
    world.set(lamps[2], parts.light, "outer", Value::F32(100.0)).unwrap();
    assert_eq!(view(&world).spot_shadow.unwrap().light, 5);
    world.set(lamps[5], parts.light, "shadows", Value::Bool(false)).unwrap();
    assert!(view(&world).spot_shadow.is_none());
}

#[test]
fn a_frame_lights_the_strongest_then_more_up_to_the_game_s_cap() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let mut parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    // Thirty lamps in one place, in view of the eye at the origin.
    for _ in 0..30 {
        let lamp = world.spawn();
        world.insert(lamp, transform).unwrap();
        world.set(lamp, transform, "z", Value::F32(-4.0)).unwrap();
        world.insert(lamp, parts.light).unwrap();
        world.set(lamp, parts.light, "kind", Value::Str("point".into())).unwrap();
    }
    let view = |parts: &Components, world: &World| {
        parts.build(
            &eyes(world),
            &crate::posed::Posing::default(),
            None,
            (1.0, 180.0, 3.0),
            (&|_| None, &|_| None),
            &|_| None,
            &|_| false,
            &|e| world.place(e),
            Materials::default(),
            &crate::tinted::Tinted::default(),
            (&mut Vec::new(), &mut Vec::new(), &mut Vec::new()),
            None,
            (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
            &nothing_shown!(),
        )
    };
    // As many as it holds, and the game's caps: the strongest first, the rest past them.
    for (cap, strongest, more) in [(frost_gfx::MOST_LIGHTS, 16, 14), (20, 16, 4), (16, 16, 0), (8, 8, 0)] {
        parts.lights = cap;
        let drawn = view(&parts, &world);
        assert_eq!((drawn.count as usize, drawn.more.len()), (strongest, more), "a cap of {cap}");
    }
}

#[test]
fn torch_keeps_ground_chunks_outside_the_camera_as_casters() {
    let (ground, _) = crate::grounds::Tiled::of(129, [14.0, 12.0], &vec![0.0; 129 * 129]);
    let far_eye =
        Place { at: [0.0, 4.0, 100.0], turn: frost_core::quat::turn(180.0, 0.0, 0.0), scale: [1.0; 3] };
    let mut view =
        View3 { clip: Mat4::seen(&far_eye, Mat4::lens(55.0, 1.0, 0.1, 100.0)).0, ..View3::default() };
    let base = MeshDraw {
        mesh: 0,
        rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.0; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: frost_gfx::MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    };
    let mut draws = Vec::new();
    ground.draws(base, (&view, None), 360.0, crate::grounds::Rule::default(), &mut draws);
    assert!(draws.is_empty());
    let torch = Place { at: [0.0, 4.0, 2.0], turn: frost_core::quat::turn(0.0, -60.0, 0.0), scale: [1.0; 3] };
    view.spot_shadow = Some(SpotShadow { light: 0, shadow: spot_shadow(&torch, 32.0, 20.0).unwrap() });
    ground.draws(base, (&view, None), 360.0, crate::grounds::Rule::default(), &mut draws);
    assert!(!draws.is_empty(), "offscreen ground can block the torch");
    assert!(draws.iter().all(|draw| draw.tile.is_some_and(|tile| tile.casts && !tile.seen)));
}

#[test]
fn torch_projection_does_not_inherit_camera_fov_clamping() {
    for outer in [0.1_f32, 30.0, 89.9] {
        let [sine, _, _, cosine] = frost_core::quat::turn(0.0, f64::from(outer) * 2.0, 0.0);
        let shadow = spot_shadow(&Place::ORIGIN, outer, 20.0).unwrap();
        let projected = Mat4(shadow.clip).project([(sine / cosine) as f32, 0.0, -1.0]);
        assert!((projected[0] - 1.0).abs() < 1e-5, "outer {outer}: {projected:?}");
    }
}

#[test]
fn torch_cookie_is_an_added_field_so_default_and_reset_keep_the_old_checksum() {
    let mut world = World::new();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let lamp = world.spawn();
    world.insert(lamp, parts.light).unwrap();
    let before = world.checksum();
    world.set(lamp, parts.light, "cookie", Value::Str("mask.png".into())).unwrap();
    assert_ne!(world.checksum(), before);
    world.set(lamp, parts.light, "cookie", Value::Str(String::new())).unwrap();
    assert_eq!(world.checksum(), before);
}

#[test]
fn cookie_follows_shadow_winner_and_a_live_name_change_invalidates_image_checks() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    let transform = world.component("Transform").unwrap();
    let light = world.component("Light").unwrap();
    let lamps: Vec<_> = (0..2).map(|_| world.spawn()).collect();
    for (i, &lamp) in lamps.iter().enumerate() {
        world.insert(lamp, transform).unwrap();
        world.insert(lamp, light).unwrap();
        world.set(lamp, light, "kind", Value::Str("spot".into())).unwrap();
        world.set(lamp, light, "shadows", Value::Bool(true)).unwrap();
        world.set(lamp, light, "cookie", Value::Str(format!("{i}.png"))).unwrap();
        renderer.set_image(&format!("{i}.png"), 1, 1, vec![255; 4]).unwrap();
    }
    let camera = Camera::pixels(64.0, 64.0);
    assert_eq!(renderer.frame_lighting(&world, camera).unwrap().cookie, renderer.named.get("0.png").copied());
    world.set(lamps[0], light, "shadows", Value::Bool(false)).unwrap();
    assert_eq!(renderer.frame_lighting(&world, camera).unwrap().cookie, renderer.named.get("1.png").copied());
    world.set(lamps[1], light, "kind", Value::Str("point".into())).unwrap();
    assert_eq!(renderer.frame_lighting(&world, camera).unwrap().cookie, None);
    assert!(renderer.missing_image(&world).is_none());
    let stamp = renderer.named_versions(&world);
    world.set(lamps[0], light, "cookie", Value::Str("lost.png".into())).unwrap();
    assert_ne!(renderer.named_versions(&world), stamp);
    assert_eq!(renderer.missing_image(&world), Some((lamps[0], "lost.png", "light cookie")));
}

/// The draws of things one behind another along -z, each a `Mesh` of the model `plain`
/// (mesh 0) or `glass` (mesh 1, which its model says is see-through) with what `set` writes.
fn drawn(things: &[(&str, &[(&str, Value)])]) -> Vec<MeshDraw> {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    for (at, (file, set)) in things.iter().enumerate() {
        let entity = world.spawn();
        world.insert(entity, transform).unwrap();
        world.set(entity, transform, "z", Value::F32(-2.0 - at as f32)).unwrap();
        world.insert(entity, parts.mesh).unwrap();
        world.set(entity, parts.mesh, "file", Value::Str((*file).to_owned())).unwrap();
        for (field, value) in *set {
            world.set(entity, parts.mesh, field, value.clone()).unwrap();
        }
    }
    let mesh_of = |file: &str| match file {
        "plain" => Some((0, 1)),
        "glass" => Some((1, 1)),
        _ => None,
    };
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 3.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|mesh| mesh == 1,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &nothing_shown!(),
    );
    // In entity order, whatever order they are drawn in.
    let mut draws: Vec<_> = placed.into_iter().map(|(_, slot)| slot).zip(draws).collect();
    draws.sort_by_key(|(slot, _)| *slot);
    draws.into_iter().map(|(_, draw)| draw).collect()
}

#[test]
fn a_mesh_s_blend_word_says_how_its_draw_is_blended() {
    let word = |word: &str| [("blend", Value::Str(word.to_owned()))];
    let (blend, add, premultiplied, opaque) =
        (word("blend"), word("add"), word("premultiplied"), word("opaque"));
    let draws = drawn(&[
        ("plain", &[]),
        ("plain", &blend),
        ("plain", &add),
        ("plain", &premultiplied),
        ("glass", &opaque),
    ]);
    let looks: Vec<f32> = draws.iter().map(|draw| draw.look[2]).collect();
    assert_eq!(looks, [0.0, MeshDraw::BLEND, MeshDraw::ADD, MeshDraw::PREMULTIPLIED, -1.0]);
}

#[test]
fn a_see_through_part_writes_no_depth_unless_its_thing_says_so() {
    let text = |field: &'static str, word: &str| (field, Value::Str(word.to_owned()));
    let (add, writes) = ([text("blend", "add")], [text("blend", "add"), text("depth", "write")]);
    let (wrote, whole) = ([text("depth", "write")], [text("blend", "opaque"), text("depth", "write")]);
    let draws = drawn(&[
        // Its model says it is see-through: the draw says so itself, for its pipeline.
        ("glass", &[]),
        ("glass", &wrote),
        ("plain", &add),
        ("plain", &writes),
        // A whole thing writes depth whatever it says.
        ("plain", &wrote),
        ("glass", &whole),
    ]);
    let looks: Vec<f32> = draws.iter().map(|draw| draw.look[2]).collect();
    let depth = MeshDraw::WRITES_DEPTH;
    assert_eq!(
        looks,
        [MeshDraw::BLEND, MeshDraw::BLEND + depth, MeshDraw::ADD, MeshDraw::ADD + depth, 0.0, -1.0]
    );
}

/// A thing's `Outline` is its draws' width and colour (sRGB from 0 to 1), or the nearest
/// thing's it is under; a thing with none, or under none, draws none.
#[test]
fn an_outline_is_the_thing_s_own_or_the_nearest_thing_s_it_is_under() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let outline = world.component("Outline").unwrap();
    let thing = |world: &mut World, name: &str, under: &str, mesh: bool| {
        let entity = world.spawn();
        world.name(entity, name).unwrap();
        world.insert(entity, transform).unwrap();
        if mesh {
            world.insert(entity, parts.mesh).unwrap();
            world.set(entity, parts.mesh, "file", Value::Str("plain".to_owned())).unwrap();
        }
        if !under.is_empty() {
            world.insert(entity, parent).unwrap();
            world.set(entity, parent, "of", Value::Str(under.to_owned())).unwrap();
        }
        entity
    };
    let cart = thing(&mut world, "cart", "", false);
    world.insert(cart, outline).unwrap();
    world.set(cart, outline, "color", Value::I32(0xff8000)).unwrap();
    thing(&mut world, "wheel", "cart", true);
    let own = thing(&mut world, "flag", "cart", true);
    world.insert(own, outline).unwrap();
    world.set(own, outline, "width", Value::F32(4.0)).unwrap();
    thing(&mut world, "rock", "", true);
    let mesh_of = |file: &str| (file == "plain").then_some((0, 1));
    let (mut placed, mut draws) = (Vec::new(), Vec::new());
    parts.build(
        &eyes(&world),
        &crate::posed::Posing::default(),
        None,
        (1.0, 180.0, 3.0),
        (&mesh_of, &|_| None),
        &|_| None,
        &|_| false,
        &|entity| world.place(entity),
        Materials::default(),
        &crate::tinted::Tinted::default(),
        (&mut placed, &mut Vec::new(), &mut draws),
        None,
        (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
        &nothing_shown!(),
    );
    let mut by_slot: Vec<_> = placed.into_iter().map(|(_, slot)| slot).zip(draws).collect();
    by_slot.sort_by_key(|(slot, _)| *slot);
    let lines: Vec<[f32; 4]> = by_slot.iter().map(|(_, draw)| draw.outline).collect();
    assert_eq!(lines, [[2.0, 1.0, 128.0 / 255.0, 0.0], [4.0, 0.0, 0.0, 0.0], MeshDraw::NO_OUTLINE]);
}

/// What an eye at `at` turned by `turn` sees through a 60-degree lens at 16:9, from 0.1
/// with no far plane.
fn sight(at: [f64; 3], turn: [f64; 4]) -> Sight {
    let ahead = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
    Sight { at, ahead, lens: Mat4::lens(60.0, 16.0 / 9.0, 0.1, 0.0), near: 0.1, far: 0.0 }
}

/// Where `point` falls in a map drawn by `clip`, in clip space.
fn mapped(clip: &[f32; 16], point: [f64; 3]) -> [f64; 3] {
    let m = clip.map(f64::from);
    std::array::from_fn(|r| m[r] * point[0] + m[4 + r] * point[1] + m[8 + r] * point[2] + m[12 + r])
}

#[test]
fn one_cascade_is_the_one_map_it_always_was() {
    let turn = frost_core::quat::turn(-40.0, 30.0, 0.0);
    let eye = sight([3.0, 2.0, -5.0], frost_core::quat::turn(-10.0, 20.0, 0.0));
    let mut view = View3::default();
    sun_shadows(turn, &eye, 30.0, 1, &mut view);
    // As the map was made before there were cascades: the ball `reach` round the point
    // `reach` ahead, seen from twice `reach` back, four deep.
    let reach = 30.0_f64;
    let middle: [f64; 3] = std::array::from_fn(|k| eye.at[k] + eye.ahead[k] * reach);
    let shines = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
    let from: [f64; 3] = std::array::from_fn(|k| middle[k] - shines[k] * 2.0 * reach);
    let lens = super::flat_lens(2.0 * reach, 1.0, 0.0, 4.0 * reach);
    let clip = Mat4::seen(&Place { at: from, turn, scale: [1.0; 3] }, lens).0;
    let pixel = 2.0 * reach / f64::from(frost_gfx::SHADOW_SIDE);
    let was =
        frost_gfx::Shadow { clip, lift: (1.5 * pixel) as f32, bias: (0.5 * pixel / (4.0 * reach)) as f32 };
    assert_eq!(view.shadow, Some(was));
    assert_eq!(view.cascades, [None; frost_gfx::CASCADES]);
    // An eye with no perspective keeps the one map whatever it asks.
    let flat = Sight { lens: super::flat_lens(10.0, 1.0, 0.1, 100.0), ..eye };
    sun_shadows(turn, &flat, 30.0, 4, &mut view);
    assert_eq!(view.cascades, [None; frost_gfx::CASCADES]);
}

#[test]
fn four_cascades_split_the_reach_into_squares_of_the_map_finest_nearest() {
    let turn = frost_core::quat::turn(-35.0, 60.0, 0.0);
    let eye = sight([0.0, 1.7, 0.0], frost_core::quat::turn(-5.0, 0.0, 0.0));
    let mut view = View3::default();
    sun_shadows(turn, &eye, 150.0, 4, &mut view);
    let cascades: Vec<_> = view.cascades.iter().map(|c| c.unwrap()).collect();
    assert_eq!(view.shadow, Some(cascades[0].shadow), "the nearest is the sun's map");
    let corners: Vec<_> = cascades.iter().map(|c| (c.at, c.side)).collect();
    assert_eq!(corners, [([0, 0], 1024), ([1024, 0], 1024), ([0, 1024], 1024), ([1024, 1024], 1024)]);
    // Each pixel coarser than the one before; the nearest's over five times finer than one
    // map's of the same 300 m.
    let lifts: Vec<f32> = cascades.iter().map(|c| c.shadow.lift).collect();
    assert!(lifts.windows(2).all(|pair| pair[0] < pair[1]), "{lifts:?}");
    let one = 1.5 * 300.0 / 2048.0;
    assert!(lifts[0] < one / 5.0, "{} against {one}", lifts[0]);
    // A point on the ground 299 metres ahead is in the last, and none nearer holds it;
    // one two metres ahead is in the first.
    let held = |c: &frost_gfx::ShadowFace, p: [f64; 3]| {
        let q = mapped(&c.shadow.clip, p);
        q[0].abs() <= 1.0 && q[1].abs() <= 1.0 && (0.0..=1.0).contains(&q[2])
    };
    let far = [0.0, 0.0, -299.0];
    assert!(held(&cascades[3], far) && !held(&cascades[1], far));
    assert!(held(&cascades[0], [0.3, 0.0, -2.0]));
    // A tall thing 60 metres towards the sun from a near point is still in the near map's
    // depth, so it casts into it.
    let shines = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
    let near_point = [0.0, 0.0, -3.0];
    let caster: [f64; 3] = std::array::from_fn(|k| near_point[k] - shines[k] * 60.0);
    assert!((0.0..=1.0).contains(&mapped(&cascades[0].shadow.clip, caster)[2]));
}

#[test]
fn a_cascade_keeps_a_point_on_the_same_part_of_its_pixel_however_the_eye_moves_or_turns() {
    let turn = frost_core::quat::turn(-35.0, 60.0, 0.0);
    let point = [1.3, 0.0, -9.7];
    // Where the point falls in each cascade, in pixels of its square, past a whole pixel.
    let part = |eye: &Sight| {
        let mut view = View3::default();
        sun_shadows(turn, eye, 150.0, 4, &mut view);
        view.cascades.map(|c| {
            let c = c.unwrap();
            let q = mapped(&c.shadow.clip, point);
            [q[0], q[1]].map(|n| ((n * 0.5 + 0.5) * f64::from(c.side)).rem_euclid(1.0))
        })
    };
    let first = part(&sight([0.0, 1.7, 0.0], frost_core::quat::turn(-5.0, 0.0, 0.0)));
    for (at, turned) in [
        ([0.013, 1.7, -0.021], (-5.0, 0.0)),
        ([0.4, 1.9, -2.7], (-8.0, 7.5)),
        ([-1.0, 1.5, 3.0], (0.0, -20.0)),
    ] {
        let moved = part(&sight(at, frost_core::quat::turn(turned.0, turned.1, 0.0)));
        for (k, (a, b)) in first.iter().zip(&moved).enumerate() {
            for axis in 0..2 {
                let off = (a[axis] - b[axis]).abs();
                assert!(off.min(1.0 - off) < 1e-3, "cascade {k}: {a:?} then {b:?}");
            }
        }
    }
}

/// A world with a `Wind` draws each speck carried as far as it blew over the speck's age
/// (`frost_core::Wind::carried`), and nothing of the world moves.
#[test]
fn the_wind_carries_specks_where_they_are_drawn_and_nothing_else() {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let camera = world.declare(camera()).unwrap();
    let parts =
        Components::declare(&mut world, camera, frost_gfx::Three::new().expect("a test of 3D has 3D"))
            .unwrap();
    let emitter = world.declare(frost_core::emitter_schema()).unwrap();
    world.declare(frost_core::burst_schema()).unwrap();
    let source = world.spawn();
    world.insert(source, transform).unwrap();
    world.insert(source, emitter).unwrap();
    frost_core::emit(&mut world, source, 2.0).unwrap();
    frost_core::age(&mut world, 0.5).unwrap();
    let mesh_of = |file: &str| (file == "speck").then_some((0, 1));
    let drawn = |world: &World| {
        let (mut placed, mut draws) = (Vec::new(), Vec::new());
        parts.build(
            &eyes(world),
            &crate::posed::Posing::default(),
            None,
            (1.0, 180.0, 3.0),
            (&mesh_of, &|_| None),
            &|_| None,
            &|_| false,
            &|entity| world.place(entity),
            Materials::default(),
            &crate::tinted::Tinted::default(),
            (&mut placed, &mut Vec::new(), &mut draws),
            None,
            (&[], ([0.25, 0.08], 0.0, 0.1), &mut Default::default()),
            &crate::specks::Shown { clock: 3.0, ..nothing_shown!() },
        );
        draws.iter().map(|draw| [draw.rows[0][3], draw.rows[1][3], draw.rows[2][3]]).collect::<Vec<_>>()
    };
    let still = drawn(&world);
    let wind = world.component("Wind").expect("declared with the meshes' parts");
    let air = world.spawn();
    world.insert(air, wind).unwrap();
    // Toward -x at 4 metres a second, steady: a speck half a second old is 2 metres along.
    world.set(air, wind, "turn", Value::F32(90.0)).unwrap();
    world.set(air, wind, "strength", Value::F32(4.0)).unwrap();
    world.set(air, wind, "gusts", Value::F32(0.0)).unwrap();
    let before = world.checksum();
    let blown = drawn(&world);
    assert_eq!(world.checksum(), before);
    assert!(!still.is_empty() && still.len() == blown.len());
    for (still, blown) in still.iter().zip(&blown) {
        assert!((blown[0] - (still[0] - 2.0)).abs() < 1e-3, "{still:?} {blown:?}");
        assert_eq!((blown[1], blown[2]), (still[1], still[2]));
    }
}
