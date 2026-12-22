//! A 2D skin's triangles: where its bones put its points, and what the load says of one
//! it cannot draw.

use frost_core::{Value, World};
use frost_gfx::{Camera, ShapeKind};

use super::{Skin, SkinPoint};
use crate::Renderer;

const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

/// A strip 20 long on two bones, `root/upper` at (100, 50) and `root/lower` 10 along it:
/// three points on the upper bone's end move with it alone, the one at the elbow half
/// with each, the last with the lower bone alone.
fn strip(world: &mut World, r: &mut Renderer) -> (frost_core::Entity, frost_core::Entity) {
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let rotation = r.rotation.unwrap();
    let skin = world.component("Skin").unwrap();
    let thing = |world: &mut World, name: &str, under: Option<&str>, x: f32, y: f32| {
        let e = world.spawn();
        world.name(e, name).unwrap();
        world.insert(e, r.transform).unwrap();
        world.set(e, r.transform, "x", Value::F32(x)).unwrap();
        world.set(e, r.transform, "y", Value::F32(y)).unwrap();
        if let Some(of) = under {
            world.insert(e, parent).unwrap();
            world.set(e, parent, "of", Value::Str(of.into())).unwrap();
            world.insert(e, rotation).unwrap();
        }
        e
    };
    let root = thing(world, "root", None, 100.0, 50.0);
    world.insert(root, skin).unwrap();
    world.set(root, skin, "of", Value::Str("strip".into())).unwrap();
    thing(world, "root/upper", Some("root"), 0.0, 0.0);
    let lower = thing(world, "root/lower", Some("root/upper"), 10.0, 0.0);
    let one = |bone: &str, x: f32, y: f32| vec![(bone.to_owned(), [x, y], 1.0)];
    let points = vec![
        SkinPoint { at: [0.0, 0.0], bones: one("upper", 0.0, 2.0) },
        SkinPoint { at: [0.0, 4.0], bones: one("upper", 0.0, -2.0) },
        SkinPoint {
            at: [4.0, 0.0],
            bones: vec![("upper".into(), [10.0, 2.0], 0.5), ("lower".into(), [0.0, 2.0], 0.5)],
        },
        SkinPoint { at: [8.0, 0.0], bones: one("lower", 10.0, 2.0) },
    ];
    let made = Skin { image: "strip.png".into(), points, triangles: vec![[0, 1, 2], [2, 1, 3]] };
    r.set_image("strip.png", 8, 4, vec![255; 8 * 4 * 4]).unwrap();
    r.set_skin("strip", made);
    (root, lower)
}

/// The corners of each triangle drawn, in the batch's units, from its quad and its rows.
fn corners(r: &Renderer) -> Vec<[[f32; 2]; 3]> {
    let triangles =
        r.quads.iter().filter(|quad| quad.shape.is_some_and(|shape| shape.kind == ShapeKind::Triangle));
    let at = |quad: &frost_gfx::Quad, x: f32, y: f32| [quad.x + x * quad.w, quad.y + y * quad.h];
    triangles
        .map(|quad| {
            let [x0, y0, x1, y1, x2, y2, ..] = r.sprites.numbers[quad.numbers as usize];
            [at(quad, x0, y0), at(quad, x1, y1), at(quad, x2, y2)]
        })
        .collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn a_skin_s_points_are_where_their_bones_put_them_weighted() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let (_, lower) = strip(&mut world, &mut r);
    r.batch(&world, VIEW);
    let straight = corners(&r);
    assert_eq!(straight.len(), 2);
    assert!(near(straight[0][0], [100.0, 52.0]) && near(straight[0][2], [110.0, 52.0]), "{straight:?}");
    assert!(near(straight[1][2], [120.0, 52.0]), "{straight:?}");
    // The lower bone turned a quarter: the point it alone moves swings round the elbow, the
    // one it shares goes half way.
    world.set(lower, r.rotation.unwrap(), "angle", Value::F32(90.0)).unwrap();
    r.batch(&world, VIEW);
    let bent = corners(&r);
    assert!(near(bent[1][2], [108.0, 60.0]), "{bent:?}");
    assert!(near(bent[0][2], [109.0, 51.0]), "{bent:?}");
    // Its places on the picture are the points' pixels over the picture's size.
    let quad = r.quads.iter().find(|quad| quad.shape.is_some()).unwrap();
    assert_eq!(r.sprites.numbers[quad.numbers as usize + 1][..6], [0.0, 0.0, 0.0, 1.0, 0.5, 0.0]);
}

#[test]
fn a_skin_no_project_has_or_a_bone_no_thing_is_stops_the_load() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let (root, lower) = strip(&mut world, &mut r);
    assert_eq!(r.check_skins(&world), Ok(()));
    assert!(world.despawn(lower));
    let missing = r.check_skins(&world).unwrap_err();
    assert!(missing.contains("\"lower\"") && missing.contains("root/lower"), "{missing}");
    let skin = world.component("Skin").unwrap();
    world.set(root, skin, "of", Value::Str("cape".into())).unwrap();
    let unknown = r.check_skins(&world).unwrap_err();
    assert!(unknown.contains("\"cape\"") && unknown.contains("declares strip"), "{unknown}");
}

/// A skin under one skeleton moved under another with the same bones' names: it is bent by
/// the bones of the one it is under now.
#[test]
fn a_skin_moved_under_another_skeleton_is_bent_by_its_bones() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    let (root, _) = strip(&mut world, &mut r);
    let (parent, skin) = (world.component("Parent").unwrap(), world.component("Skin").unwrap());
    let rotation = r.rotation.unwrap();
    let thing = |world: &mut World, name: &str, under: &str, x: f32| {
        let e = world.spawn();
        world.name(e, name).unwrap();
        for part in [r.transform, parent, rotation] {
            world.insert(e, part).unwrap();
        }
        world.set(e, r.transform, "x", Value::F32(x)).unwrap();
        world.set(e, parent, "of", Value::Str(under.into())).unwrap();
        e
    };
    // A second skeleton 100 to the right, and a cape under the first that draws the skin.
    let other = world.spawn();
    world.name(other, "other").unwrap();
    world.insert(other, r.transform).unwrap();
    world.set(other, r.transform, "x", Value::F32(200.0)).unwrap();
    world.set(other, r.transform, "y", Value::F32(50.0)).unwrap();
    thing(&mut world, "other/upper", "other", 0.0);
    thing(&mut world, "other/lower", "other/upper", 10.0);
    world.set(root, skin, "of", Value::Str(String::new())).unwrap();
    let cape = thing(&mut world, "cape", "root", 0.0);
    world.insert(cape, skin).unwrap();
    world.set(cape, skin, "of", Value::Str("strip".into())).unwrap();
    r.batch(&world, VIEW);
    assert!(near(corners(&r)[1][2], [120.0, 52.0]), "{:?}", corners(&r));
    world.set(cape, parent, "of", Value::Str("other".into())).unwrap();
    r.batch(&world, VIEW);
    assert!(near(corners(&r)[1][2], [220.0, 52.0]), "under the other skeleton now: {:?}", corners(&r));
}
