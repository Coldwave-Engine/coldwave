//! Colliders made from a model in 3D (a "mesh" of its triangles, a "hull" round its
//! corners) and questions asked with a ball or a capsule as well as a box.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Probe3d, Value};
use lab3d::{models, quarry, Lab};

fn named(shape: &str, file: &str) -> [(&'static str, Value); 2] {
    [("Collider.shape", Value::Str(shape.to_owned())), ("Mesh.file", Value::Str(file.to_owned()))]
}

#[test]
fn rocks_dropped_into_a_bowl_come_to_rest_in_it_and_the_mesh_never_moves() {
    let mut lab = Lab::new();
    let (bowl, rocks) = quarry(&mut lab, 72);
    lab.step(480);
    assert_eq!(lab.place(bowl), [0.0; 3], "a mesh stands where it is put");
    for rock in rocks {
        let [x, y, z] = lab.place(rock);
        // On the bowl, whose surface is (x² + z²) / 32 high, and inside its rim.
        assert!(x.abs() < 8.0 && z.abs() < 8.0, "{rock:?} left the bowl: {x}, {y}, {z}");
        assert!(y > (x * x + z * z) / 32.0 - 0.1, "{rock:?} went through the bowl: {x}, {y}, {z}");
    }
    assert_eq!(lab.physics.awake(), 0, "and they sleep");
}

#[test]
fn a_ray_a_moved_ball_and_a_capsule_meet_the_inside_of_a_mesh() {
    let mut lab = Lab::new();
    models(&mut lab);
    let bowl = lab.spawn([0.0; 3], &["Collider", "Mesh"], &named("mesh", "bowl"));
    lab.physics.settle(&lab.world).unwrap();
    let asked = lab.physics.queries();
    let hit = asked.ray3d([0.0, 5.0, 0.0], [0.0, -5.0, 0.0], 0xffff, None).unwrap();
    assert_eq!(hit.entity, bowl);
    assert!(hit.at[1].abs() < 1e-3 && (hit.normal[1] - 1.0).abs() < 1e-3, "{hit:?}");
    // A ball 2 across dropped from 5 rests on the bottom at 1: four tenths of a move of 10.
    let hit =
        asked.cast3d(Probe3d::Sphere, [0.0, 5.0, 0.0], [2.0, 0.0, 0.0], [0.0, -10.0, 0.0], 0xffff, None);
    let hit = hit.unwrap();
    assert!((hit.fraction - 0.4).abs() < 2e-3 && hit.at[1].abs() < 1e-2, "{hit:?}");
    // A capsule 1 across and 3 tall from 5 stands on it with its middle at 1.5.
    let hit =
        asked.cast3d(Probe3d::Capsule, [0.0, 5.0, 0.0], [1.0, 3.0, 0.0], [0.0, -10.0, 0.0], 0xffff, None);
    let hit = hit.unwrap();
    assert!((hit.fraction - 0.35).abs() < 2e-3, "{hit:?}");
    // As tall as wide, a capsule is a ball.
    let ball =
        asked.cast3d(Probe3d::Capsule, [0.0, 5.0, 0.0], [2.0, 1.0, 0.0], [0.0, -10.0, 0.0], 0xffff, None);
    assert_eq!(ball.map(|hit| hit.fraction), Some(hit_fraction_of_a_ball(&lab)));
    // Placed: a ball touching the bottom finds the bowl; one in the air, nothing; a capsule
    // through the bottom, the bowl.
    assert_eq!(asked.overlap3d(Probe3d::Sphere, [0.0, 0.9, 0.0], [2.0, 0.0, 0.0], 0xffff, None), [bowl]);
    assert!(asked.overlap3d(Probe3d::Sphere, [0.0, 1.1, 0.0], [2.0, 0.0, 0.0], 0xffff, None).is_empty());
    assert_eq!(asked.overlap3d(Probe3d::Capsule, [0.0, 1.0, 0.0], [0.5, 3.0, 0.0], 0xffff, None), [bowl]);
    assert_eq!(asked.overlap3d(Probe3d::Capsule, [0.0, 1.0, 0.0], [0.5, 3.0, 0.0], 0xffff, Some(bowl)), []);
    // A size that is not above 0 asks nothing.
    assert_eq!(
        asked.cast3d(Probe3d::Sphere, [0.0, 5.0, 0.0], [0.0; 3], [0.0, -10.0, 0.0], 0xffff, None),
        None
    );
    assert!(asked.overlap3d(Probe3d::Capsule, [0.0, 1.0, 0.0], [0.5, -3.0, 0.0], 0xffff, None).is_empty());
}

fn hit_fraction_of_a_ball(lab: &Lab) -> f32 {
    let asked = lab.physics.queries();
    asked
        .cast3d(Probe3d::Sphere, [0.0, 5.0, 0.0], [2.0, 0.0, 0.0], [0.0, -10.0, 0.0], 0xffff, None)
        .unwrap()
        .fraction
}

#[test]
fn a_hull_weighs_what_its_corners_hold_and_is_scaled_with_its_thing() {
    let mut lab = Lab::new();
    models(&mut lab);
    let cube: Vec<[f32; 3]> =
        (0..8).map(|at| [0, 1, 2].map(|side| if at >> side & 1 == 0 { -0.5 } else { 0.5 })).collect();
    lab.physics.set_model("cube", &cube, &[]);
    let mut fields = named("hull", "cube").to_vec();
    let one = lab.spawn([0.0, 5.0, 0.0], &["Collider", "Mesh", "Body"], &fields);
    fields.extend([("Transform.sx", Value::F32(-2.0)), ("Transform.sy", Value::F32(3.0))]);
    let six = lab.spawn([5.0, 5.0, 0.0], &["Collider", "Mesh", "Body"], &fields);
    lab.physics.settle(&lab.world).unwrap();
    let asked = lab.physics.queries();
    let mass = |entity| asked.mass3d(entity).unwrap().mass;
    assert!((mass(one) - 1.0).abs() < 0.02, "a cube of a metre at density 1: {}", mass(one));
    assert!((mass(six) - 6.0).abs() < 0.1, "scaled 2 by 3 by 1, mirrored: {}", mass(six));
    let shapes = lab.physics.shapes();
    let six_shape = shapes.iter().find(|shape| shape.entity == six).unwrap();
    assert_eq!((six_shape.shape, six_shape.size), ("hull", [2.0, 3.0, 1.0]));
}

#[test]
fn a_mesh_or_hull_that_cannot_be_says_what_and_where() {
    let mut lab = Lab::new();
    models(&mut lab);
    let thing = lab.spawn([0.0; 3], &["Collider", "Mesh", "Body"], &named("mesh", "bowl"));
    lab.world.name(thing, "level").unwrap();
    let said = |lab: &mut Lab| {
        let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
        (error.code(), error.to_string())
    };
    let (code, text) = said(&mut lab);
    assert!(code == "E1102" && text.contains("entity level") && text.contains("on a dynamic body"), "{text}");
    lab.set(thing, "Body.kind", Value::Str("kinematic".into()));
    lab.set(thing, "Mesh.file", Value::Str("cliff".into()));
    let (code, text) = said(&mut lab);
    assert!(code == "E1102" && text.contains("names no model the game loaded"), "{text}");
    // Flat corners hold no hull.
    lab.physics.set_model(
        "sheet",
        &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0]],
        &[],
    );
    lab.set(thing, "Collider.shape", Value::Str("hull".into()));
    lab.set(thing, "Mesh.file", Value::Str("sheet".into()));
    let (code, text) = said(&mut lab);
    assert!(code == "E1102" && text.contains("cannot make a hull of"), "{text}");
    // A kinematic mesh is made, and moves.
    lab.set(thing, "Collider.shape", Value::Str("mesh".into()));
    lab.set(thing, "Mesh.file", Value::Str("bowl".into()));
    lab.set(thing, "Body.vy", Value::F32(1.0));
    lab.step(60);
    assert!((lab.place(thing)[1] - 1.0).abs() < 1e-3, "{:?}", lab.place(thing));
}

#[test]
fn a_quarry_put_back_goes_on_bit_for_bit() {
    let mut lab = Lab::new();
    quarry(&mut lab, 72);
    lab.step(90);
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    let first = lab.sums(120);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.sums(120), first);
}
