//! 3D physics on Jolt: bodies made from components, stepped, and written back.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::Value;
use frost_physics::Settings3d;
use lab3d::{fold, pit, Lab};

/// A box of 1 metre dropped from 3 metres onto a floor whose top is at 0.
#[test]
fn a_box_falls_onto_the_floor_and_rests_on_it() {
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let crate_ = lab.spawn([0.0, 3.0, 0.0], &["Collider", "Body"], &[]);
    lab.step(30);
    let falling = lab.place(crate_)[1];
    assert!(falling < 3.0 && falling > 0.5, "half a second in it is on its way down: {falling}");
    assert!(lab.get(crate_, "Body.vy") < -1.0, "and falling");
    lab.step(270);
    let [x, y, z] = lab.place(crate_);
    // Jolt lets what rests sink in by up to 2 cm (its penetration slop) rather than jitter.
    assert!((0.475..=0.5).contains(&y), "it rests with its middle half a metre up: {y}");
    assert!(x.abs() < 1e-3 && z.abs() < 1e-3, "straight down: {x}, {z}");
    assert_eq!(lab.physics.awake(), 0, "and goes to sleep");
}

#[test]
fn gravity_and_the_unit_are_the_project_s() {
    // A game measured in centimetres, where things fall along z.
    let settings = Settings3d { gravity: [0.0, 0.0, -981.0], unit: 100.0, substeps: 1, threads: 0 };
    let mut lab = Lab::with(settings);
    let ball = lab.spawn(
        [0.0, 0.0, 500.0],
        &["Collider", "Body"],
        &[("Collider.shape", Value::Str("sphere".into())), ("Collider.w", Value::F32(20.0))],
    );
    lab.step(60);
    // After a second of falling, about 981 units a second (less the first step's).
    let speed = lab.get(ball, "Body.vz");
    assert!((speed + 981.0).abs() < 20.0, "{speed}");
    assert_eq!(lab.get(ball, "Transform.y"), 0.0, "and nothing else moved");
}

#[test]
fn a_body_that_tumbles_turns_and_one_that_is_fixed_does_not() {
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    // Two long boxes dropped on an edge, each spun about z: one tips over, the other may not.
    let spin =
        [("Collider.w", Value::F32(0.2)), ("Collider.h", Value::F32(2.0)), ("Body.spin_z", Value::F32(90.0))];
    let tips = lab.spawn([-2.0, 1.5, 0.0], &["Collider", "Body"], &spin);
    let mut fixed = spin.to_vec();
    fixed.push(("Body.fixed", Value::Bool(true)));
    let stays = lab.spawn([2.0, 1.5, 0.0], &["Collider", "Body"], &fixed);
    lab.step(120);
    assert!(lab.get(tips, "Transform.qw") < 0.95, "it turned: {}", lab.get(tips, "Transform.qw"));
    assert_eq!(lab.get(stays, "Transform.qw"), 1.0, "a fixed body never turns");
    assert!((lab.place(stays)[1] - 1.0).abs() < 0.02, "and stands on its end: {:?}", lab.place(stays));
}

#[test]
fn a_body_moved_or_thrown_by_a_script_goes_from_there() {
    let mut lab = Lab::new();
    let ball = lab.spawn(
        [0.0, 0.0, 0.0],
        &["Collider", "Body"],
        &[("Collider.shape", Value::Str("sphere".into())), ("Body.gravity", Value::F32(0.0))],
    );
    lab.step(1);
    lab.set(ball, "Transform.x", Value::F32(5.0));
    lab.set(ball, "Body.vz", Value::F32(-2.0));
    lab.step(30);
    let [x, y, z] = lab.place(ball);
    assert_eq!((x, y), (5.0, 0.0), "moved, then left alone by gravity");
    assert!((z + 1.0).abs() < 0.01, "and half a second at 2 a second along -z: {z}");
}

#[test]
fn a_static_or_kinematic_body_is_not_pushed() {
    let mut lab = Lab::new();
    let lift = lab.spawn(
        [0.0, 0.0, 0.0],
        &["Collider", "Body"],
        &[
            ("Body.kind", Value::Str("kinematic".into())),
            ("Body.vy", Value::F32(1.0)),
            ("Collider.w", Value::F32(4.0)),
            ("Collider.h", Value::F32(0.2)),
            ("Collider.d", Value::F32(4.0)),
        ],
    );
    let rider = lab.spawn([0.0, 0.6, 0.0], &["Collider", "Body"], &[]);
    lab.step(60);
    assert!(
        (lab.place(lift)[1] - 1.0).abs() < 1e-3,
        "the lift goes up at its own speed: {:?}",
        lab.place(lift)
    );
    assert!(lab.place(rider)[1] > 1.4, "and carries what is on it: {:?}", lab.place(rider));
}

#[test]
fn a_collider_that_is_wrong_says_what_and_where() {
    let mut lab = Lab::new();
    let cone = lab.spawn([0.0, 0.0, 0.0], &["Collider"], &[("Collider.shape", Value::Str("cone".into()))]);
    lab.world.name(cone, "cone").unwrap();
    let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
    assert_eq!(error.code(), "E1102");
    let said = error.to_string();
    assert!(said.contains("entity cone") && said.contains("\"cone\"") && said.contains("cylinder"), "{said}");
    lab.set(cone, "Collider.shape", Value::Str("box".into()));
    lab.set(cone, "Collider.d", Value::F32(0.0));
    let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
    assert_eq!((error.code(), error.to_string().contains("`Collider.d` = 0")), ("E1104", true), "{error}");
    lab.set(cone, "Collider.d", Value::F32(1.0));
    lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap();
    assert_eq!(lab.physics.bodies(), 1, "mended, it has its body");
}

#[test]
fn a_body_whose_collider_or_entity_goes_is_removed() {
    let mut lab = Lab::new();
    let one = lab.spawn([0.0, 0.0, 0.0], &["Collider", "Body"], &[]);
    let two = lab.spawn([3.0, 0.0, 0.0], &["Collider", "Body"], &[]);
    lab.step(1);
    assert_eq!(lab.physics.bodies(), 2);
    let collider = lab.world.component("Collider").unwrap();
    lab.world.remove(one, collider);
    lab.world.despawn(two);
    lab.step(1);
    assert_eq!(lab.physics.bodies(), 0);
}

/// The same pile twice, in two worlds: the same bits at every step. What the web tests
/// hold across machines (`fall`), held here within one.
#[test]
fn the_same_pile_comes_to_the_same_checksums_twice() {
    let run = || {
        let mut lab = Lab::new();
        pit(&mut lab, 200);
        let sums: Vec<u64> = (0..200)
            .map(|_| {
                lab.step(1);
                lab.world.checksum()
            })
            .collect();
        fold(&sums)
    };
    assert_eq!(run(), run());
}
