use super::*;
use frost_core::{parent_schema, Schema, Value};
use frost_gfx::Color;

fn models() -> Vec<Model> {
    (0..3)
        .map(|i| Model {
            ranges: if i == 0 { [(0, 2), (2, 2), (4, 2)] } else { [(i * 2, 2); 3] },
            places: if i == 0 { [0, 1, 2] } else { [i as usize; 3] },
            far: None,
            low: [-0.5; 3],
            high: [0.5; 3],
            materials: if i == 1 {
                vec![Some("seal".into()), Some("body".into())]
            } else {
                vec![Some("body".into()), Some("seal".into())]
            },
        })
        .collect()
}
/// The draws the parts say, as the order puts them together.
fn drawn(parts: &[Part], source: &[(u32, u32, MeshDraw)]) -> Vec<(u32, u32, MeshDraw)> {
    let of = |part: &Part| &source[part.at as usize];
    parts.iter().map(|part| (part.key, part.slot, part.draw(of(part)))).collect()
}
fn draw(mesh: u32, x: f32, z: f32) -> MeshDraw {
    MeshDraw {
        mesh,
        rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, z]],
        color: Color::rgb(if mesh == 0 { 0xffaa44 } else { 0x11ffff }),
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
    }
}

#[test]
fn cached_lods_match_cold_projection_through_changes_restores_and_band_edges() {
    let mut world = World::new();
    let mesh = world.declare(Schema::new("Mesh").field("far", Value::F32(0.0))).unwrap();
    let parent = world.declare(parent_schema()).unwrap();
    let mut entities = Vec::new();
    for i in 0..96 {
        let entity = world.spawn();
        world.name(entity, &format!("thing{i}")).unwrap();
        world.insert(entity, mesh).unwrap();
        if i > 0 && i % 3 == 0 {
            world.insert(entity, parent).unwrap();
            world.set(entity, parent, "of", Value::Str(format!("thing{}", i - 1))).unwrap();
        }
        entities.push(entity);
    }
    let mut cache = cache::Cache::default();
    let mut stable = cache::Cache::default();
    let table = models();
    let mut changes = crate::changes::Changes::default();
    let snapshot = world.clone();
    for frame in 0..20 {
        if frame == 6 {
            world.set(entities[2], mesh, "far", Value::F32(3.0)).unwrap();
        }
        if frame == 8 {
            world.name(entities[2], "renamed").unwrap();
        }
        if frame == 10 {
            world = snapshot.clone();
        }
        if frame == 12 {
            world.despawn(entities[4]);
            entities[4] = world.spawn();
            world.insert(entities[4], mesh).unwrap();
        }
        let z = if frame < 5 { 0.0 } else { (frame % 4) as f32 * -4.0 };
        let eye = frost_core::Place { at: [0.0, 0.0, f64::from(z)], ..frost_core::Place::ORIGIN };
        let view = View3 {
            clip: frost_core::Mat4::seen(&eye, frost_core::Mat4::lens(50.0, 1.0, 0.1, 0.0)).0,
            eye: [0.0, 0.0, z],
            ..View3::default()
        };
        let input: Vec<_> = world
            .entities(mesh)
            .flat_map(|entity| {
                let z = -0.5 - entity.index() as f32 * 0.3;
                (0..2).map(move |part| (part, entity.index(), draw(part, 0.0, z)))
            })
            .collect();
        let fars = world.column_f32(mesh, "far");
        let rule = ([0.25, 0.08], 25.0, BAND);
        let mut expected = input.clone();
        let mut levels = Vec::new();
        reference::reference(&world, (mesh, fars), (&table, rule, &mut levels), &view, &mut expected);
        // The cache lists things by slot; what order they are drawn in is `meshes/order.rs`'s.
        expected.sort_by_key(|(_, slot, _)| *slot);
        frost_profile::end_frame();
        changes.read(&world, &["Mesh"]);
        let got = apply(
            &world,
            (mesh, fars, (![0, 6, 8, 10, 12].contains(&frame), false), [&changes; 2]),
            (&table, rule, &mut cache),
            (&view, &|_| false),
            (&input, input.len()),
        );
        let got = drawn(got.1, &input);
        frost_profile::end_frame();
        if frame == 1 {
            let profile = frost_profile::last_frame();
            for name in ["lod_projected", "lod_rebuilt"] {
                assert_eq!(
                    profile.counters.iter().find(|c| c.name == name).map_or(0, |c| c.value),
                    0,
                    "static things do no LOD projection or expansion"
                );
            }
        }
        assert_eq!(format!("{got:?}"), format!("{expected:?}"), "frame {frame}");
        let (_, patched) = apply(
            &world,
            (mesh, fars, (false, ![0, 10, 12].contains(&frame)), [&changes; 2]),
            (&table, rule, &mut stable),
            (&view, &|_| false),
            (&input, input.len()),
        );
        let patched = drawn(patched, &input);
        assert_eq!(format!("{patched:?}"), format!("{expected:?}"), "patched frame {frame}");
        for (slot, level) in levels {
            assert_eq!(cache.drawn(world.entity_at(slot).unwrap()), Some(level));
        }
    }
}

/// A model with far pictures is one level more, under their own size whatever the project's
/// sizes: one mesh of one place, through the door's other part within the band; a thing that
/// has a colour of its own on a part, an outline or bones is never drawn from them.
#[test]
fn a_thing_small_enough_is_its_model_s_far_pictures_and_only_one_they_look_like() {
    let mut table = models();
    table[0].far = Some((6, 3, 0.05));
    table.push(Model::of([(6, 1); 3], [-0.5; 3], [0.5; 3]));
    let place = frost_core::Place::ORIGIN;
    let clip = frost_core::Mat4::seen(&place, frost_core::Mat4::lens(90.0, 1.0, 0.1, 0.0)).0;
    let view = View3 { clip, ..View3::default() };
    let mut world = World::new();
    let mesh = world.declare(Schema::new("Mesh").field("far", Value::F32(0.0))).unwrap();
    world.spawn();
    let mut changes = crate::changes::Changes::default();
    changes.read(&world, &["Mesh"]);
    // A metre across, through 90 degrees: 1 / (2 z) of the picture's height.
    let at = |z: f32, change: &dyn Fn(&mut MeshDraw)| {
        let mut source = vec![(0, 0, draw(0, 0.0, 0.0)), (1, 0, draw(1, 0.0, 0.0))];
        for (_, _, draw) in &mut source {
            draw.rows = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -z]];
            draw.color = Color::rgb(0xffffff);
        }
        change(&mut source[1].2);
        let mut cache = cache::Cache::default();
        let things = (mesh, None, (false, false), [&changes; 2]);
        let levels = (&table[..], ([0.2, 0.04], 0.0, 0.1), &mut cache);
        let (_, parts) = apply(&world, things, levels, (&view, &|_| false), (&source, 2));
        parts.iter().map(|part| (part.mesh, part.far, (part.dither * 100.0).round())).collect::<Vec<_>>()
    };
    let whole = |_: &mut MeshDraw| {};
    assert_eq!(at(5.0, &whole), [(2, false, 0.0), (3, false, 0.0)], "level 1");
    assert_eq!(at(10.0, &whole), [(2, false, 250.0), (3, false, 250.0), (6, true, -250.0)], "strewn");
    assert_eq!(at(11.5, &whole), [(6, true, 0.0)], "larger than the project's second size, and far");
    assert_eq!(at(50.0, &whole), [(6, true, 0.0)]);
    assert_eq!(at(50.0, &|draw| draw.color = Color::rgb(0xff0000)).len(), 2, "a part tinted");
    assert_eq!(at(50.0, &|draw| draw.outline[0] = 1.0).len(), 2);
    assert_eq!(at(50.0, &|draw| draw.skin = 1).len(), 2);
}
