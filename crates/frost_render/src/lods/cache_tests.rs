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

/// A row of 96 things away from the eye, every third under the one before it, its `Mesh` and them.
fn row() -> (World, frost_core::ComponentId, Vec<Entity>) {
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
    (world, mesh, entities)
}

/// Its draws, each thing's two parts, a third of a metre farther than the one before it.
fn drawing(world: &World, mesh: frost_core::ComponentId) -> Vec<(u32, u32, MeshDraw)> {
    let two = |entity: Entity| {
        let z = -0.5 - entity.index() as f32 * 0.3;
        (0..2).map(move |part| (part, entity.index(), draw(part, 0.0, z)))
    };
    world.entities(mesh).flat_map(two).collect()
}

/// What the eye at `z` sees, looking along -z.
fn seen(z: f32) -> View3 {
    let eye = frost_core::Place { at: [0.0, 0.0, f64::from(z)], ..frost_core::Place::ORIGIN };
    let clip = frost_core::Mat4::seen(&eye, frost_core::Mat4::lens(50.0, 1.0, 0.1, 0.0)).0;
    View3 { clip, eye: [0.0, 0.0, z], ..View3::default() }
}

/// A still seen through `view`.
fn still(view: &View3) -> pace::Turn {
    pace::Pace::default().turn(view.clip, 0.0)
}

#[test]
fn cached_lods_match_cold_projection_through_changes_and_restores() {
    let (mut world, mesh, mut entities) = row();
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
        let (view, input) = (seen(z), drawing(&world, mesh));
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
            (&view, &still(&view), &|_| false),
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
            (&view, &still(&view), &|_| false),
            (&input, input.len()),
        );
        let patched = drawn(patched, &input);
        assert_eq!(format!("{patched:?}"), format!("{expected:?}"), "patched frame {frame}");
        for (slot, level) in levels {
            assert_eq!(cache.drawn(world.entity_at(slot).unwrap()), Some(level));
        }
    }
}

/// An eye walks up a row of things and stands. The parts kept from picture to picture are those a
/// cache that keeps none works out; on the way things go from level to level, and out at their cut
/// with what is under them, through the door; and once the eye has stood for two changes nothing
/// is half way, everything whole at a level its size lets it stay at.
#[test]
fn a_still_eye_s_picture_has_nothing_half_faded() {
    let (world, mesh, entities) = row();
    let (table, rule) = (models(), ([0.25, 0.08], 25.0, BAND));
    let (mut kept, mut cold) = (cache::Cache::default(), cache::Cache::default());
    let mut changes = crate::changes::Changes::default();
    let (mut pace, input) = (pace::Pace::default(), drawing(&world, mesh));
    let (mut most, mut gone) = (0, 0);
    let (walked, stood) = (120, 2 * pace::STEPS as usize);
    for at in 0..walked + stood {
        // A tenth of a metre a step, a little back now and then.
        let walk = at.min(walked) as f32;
        let view = seen(-0.1 * walk + 0.3 * (walk * 0.7).sin());
        changes.read(&world, &["Mesh"]);
        pace.draws();
        let turn = pace.turn(view.clip, at as f32 / 60.0);
        let picture = |cache: &mut cache::Cache, keeps: bool| {
            let things = (mesh, None, (keeps, false), [&changes; 2]);
            let (frame, draws) = ((&view, &turn, &|_: u32| false), (&input[..], input.len()));
            apply(&world, things, (&table, rule, cache), (frame.0, frame.1, frame.2), draws).1.to_vec()
        };
        let parts = picture(&mut kept, at > 0);
        assert_eq!(parts, picture(&mut cold, false), "picture {at}");
        let half = parts.iter().filter(|part| part.dither != 0.0).count();
        (most, gone) = (most.max(half), gone + usize::from(kept.drawn(entities[90]).is_none()));
        if at + 1 < walked + stood {
            continue;
        }
        assert_eq!(half, 0, "nothing is half way");
        for (nth, entity) in entities.iter().enumerate() {
            let away = view.eye[2] + 0.5 + nth as f32 * 0.3;
            let Some([(place, _), _]) = kept.drawn(*entity) else {
                assert!(away > 24.0, "{away}");
                continue;
            };
            assert!(away < 25.1, "{away}");
            let rows = input[2 * nth].2.rows;
            let size = table[0].share(&rows, rows.map(|row| row[3]), &view.clip);
            let [finest, _, coarsest] = asked(&table[0], size, ((rule.0, rule.2), 0.0));
            assert!((finest..=coarsest).contains(&place), "{nth}: {place} at {size}");
        }
    }
    assert!(most > 4 && gone > 0 && gone < walked, "things changed on the way: {most}, {gone}");
}

/// A model with far pictures is one level more, under their own size whatever the project's
/// sizes: one mesh of one place, the change to it through a strewn door; a thing that has a
/// colour of its own on a part, an outline or bones is never drawn from them.
#[test]
fn a_thing_small_enough_is_its_model_s_far_pictures_and_only_one_they_look_like() {
    let mut table = models();
    table[0].far = Some((6, 3, 0.05));
    table.push(Model::of([(6, 1); 3], [-0.5; 3], [0.5; 3]));
    let place = frost_core::Place::ORIGIN;
    let clip = frost_core::Mat4::seen(&place, frost_core::Mat4::lens(90.0, 1.0, 0.1, 0.0)).0;
    let view = View3 { clip, ..View3::default() };
    let mut pace = pace::Pace::default();
    let mut cache = cache::Cache::default();
    let mut world = World::new();
    let mesh = world.declare(Schema::new("Mesh").field("far", Value::F32(0.0))).unwrap();
    world.spawn();
    let mut changes = crate::changes::Changes::default();
    changes.read(&world, &["Mesh"]);
    // A metre across, through 90 degrees: 1 / (2 z) of the picture's height. In a still, or in a
    // picture that `follows` the one before.
    let mut at = |z: f32, change: &dyn Fn(&mut MeshDraw), follows: bool| {
        let mut source = vec![(0, 0, draw(0, 0.0, 0.0)), (1, 0, draw(1, 0.0, 0.0))];
        for (_, _, draw) in &mut source {
            draw.rows = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -z]];
            draw.color = Color::rgb(0xffffff);
        }
        change(&mut source[1].2);
        if follows {
            pace.draws();
        }
        let things = (mesh, None, (false, false), [&changes; 2]);
        let levels = (&table[..], ([0.2, 0.04], 0.0, 0.1), &mut cache);
        let turn = pace.turn(view.clip, 0.0);
        let (_, parts) = apply(&world, things, levels, (&view, &turn, &|_| false), (&source, 2));
        parts.iter().map(|part| (part.mesh, part.far, part.dither)).collect::<Vec<_>>()
    };
    let whole = |_: &mut MeshDraw| {};
    assert_eq!(at(5.0, &whole, false), [(2, false, 0.0), (3, false, 0.0)], "level 1");
    assert_eq!(at(10.5, &whole, false), [(6, true, 0.0)], "larger than the project's second size, and far");
    assert_eq!(at(50.0, &whole, false), [(6, true, 0.0)]);
    assert_eq!(at(50.0, &|draw| draw.color = Color::rgb(0xff0000), false).len(), 2, "a part tinted");
    assert_eq!(at(50.0, &|draw| draw.outline[0] = 1.0, false).len(), 2);
    assert_eq!(at(50.0, &|draw| draw.skin = 1, false).len(), 2);
    // Followed: itself past the size by less than the band, then through the door, then its picture.
    assert_eq!(at(9.5, &whole, true).len(), 2);
    assert_eq!(at(10.5, &whole, true), [(2, false, 0.0), (3, false, 0.0)]);
    let door = frost_gfx::impostor::GRAIN + 15.0 / 16.0;
    assert_eq!(at(11.2, &whole, true), [(2, false, door), (3, false, door), (6, true, -door)], "strewn");
    let last = (0..15).map(|_| at(11.2, &whole, true)).last();
    assert_eq!(last.unwrap(), [(6, true, 0.0)]);
}
