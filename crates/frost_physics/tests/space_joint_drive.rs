//! 3D joints a controller drives and reads: a hinge's or a slider's spring
//! pulled to `target`, and `physics.joint`'s answer, read from Jolt's own state.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Entity, JointState3d, Value};
use lab3d::Lab;

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

fn n(value: f32) -> Value {
    Value::F32(value)
}

fn read(lab: &Lab, entity: Entity) -> JointState3d {
    lab.physics.queries().joint3d(entity).expect("a joint made")
}

/// A rod of 1 kg, 1 m long along x, on a hinge about z at its left end, at the world's
/// origin: an arm held out level by its hinge's spring, and the rest of `fields`.
fn arm(lab: &mut Lab, fields: &[(&str, Value)]) -> Entity {
    let own = [
        ("Collider.w", n(1.0)),
        ("Collider.h", n(0.1)),
        ("Collider.d", n(0.1)),
        ("Collider.density", n(100.0)),
        ("Joint.kind", text("revolute")),
        ("Joint.x", n(-0.5)),
        ("Joint.axis_z", n(1.0)),
    ];
    let rod = lab.spawn([0.5, 0.0, 0.0], &["Collider", "Body", "Joint"], &own);
    for (field, value) in fields {
        lab.set(rod, field, value.clone());
    }
    rod
}

#[test]
fn a_hinge_s_spring_pulls_it_to_its_target_and_its_motor_holds_the_arm_s_weight() {
    let mut lab = Lab::new();
    let drive = [("Joint.spring", n(6.0)), ("Joint.damping", n(1.0)), ("Joint.target", n(30.0))];
    let rod = arm(&mut lab, &drive);
    lab.step(180);
    let held = read(&lab, rod);
    assert_eq!(held.kind, "revolute");
    // Jolt makes a spring of a frequency stiff by the inertia at the joint: the rod's own
    // about its middle, (1 + 0.01) / 12, so (2 pi 6)^2 times that, 119.6 N m a radian. Its
    // weight turns it by 9.81 x 0.5 x cos(angle): it settles where the two are equal,
    // short of its target by about 2 degrees.
    let stiff = (1.0 + 0.01) / 12.0 * (2.0 * std::f64::consts::PI * 6.0).powi(2);
    let mut settled = 30.0_f64;
    for _ in 0..20 {
        settled = 30.0 - (9.81 * 0.5 * settled.to_radians().cos() / stiff).to_degrees();
    }
    assert!((held.at - settled).abs() < 0.01, "settled at {} for {settled}", held.at);
    assert!(held.rate.abs() < 0.01, "at rest: {}", held.rate);
    // What holds it is the motor: the weight's turning force about the hinge.
    let weight = 9.81 * 0.5 * settled.to_radians().cos();
    assert!((f64::from(held.effort) - weight).abs() < 0.01, "the motor holds {weight}: {}", held.effort);
    // The hinge holds it up: 9.81 N upwards on the rod, to 0.2% (the last substep's
    // impulse, which the motor's and the pin's share).
    assert!(held.force[0].abs() < 0.01 && (held.force[1] - 9.81).abs() < 0.02, "{:?}", held.force);
    assert_eq!(held.limit, 0);
    // The angle is the turn of the rod itself, as its own quaternion says.
    let (qz, qw) = (lab.get(rod, "Transform.qz"), lab.get(rod, "Transform.qw"));
    assert!((held.at - 2.0 * f64::from(qz.atan2(qw).to_degrees())).abs() < 1e-3, "{}", held.at);

    // A new target in place: the same joint, counted from where it was made.
    lab.set(rod, "Joint.target", n(-45.0));
    lab.step(180);
    let held = read(&lab, rod);
    assert!((held.at + 45.0).abs() < 2.5 && held.at < -45.0, "then just under -45: {}", held.at);
}

#[test]
fn a_motor_weaker_than_its_load_gives_all_it_has_and_no_more() {
    let mut lab = Lab::new();
    let drive = [
        ("Joint.spring", n(6.0)),
        ("Joint.damping", n(1.0)),
        ("Joint.target", n(0.0)),
        ("Joint.power", n(2.0)),
    ];
    let rod = arm(&mut lab, &drive);
    lab.step(30);
    let held = read(&lab, rod);
    // The weight's 4.9 N m is more than 2: it falls, its motor pushing back with all of 2.
    assert!(held.at < -5.0 && held.rate < 0.0, "it falls: {} at {}", held.at, held.rate);
    assert!((held.effort - 2.0).abs() < 1e-4, "the motor at its limit: {}", held.effort);
}

#[test]
fn a_hinge_pulled_past_its_limit_stops_there_and_says_which() {
    let mut lab = Lab::with(frost_physics::Settings3d { gravity: [0.0; 3], ..Default::default() });
    let drive = [
        ("Joint.spring", n(6.0)),
        ("Joint.damping", n(1.0)),
        ("Joint.target", n(80.0)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.min", n(-10.0)),
        ("Joint.max", n(20.0)),
    ];
    let rod = arm(&mut lab, &drive);
    lab.step(120);
    // Jolt holds a target inside the limits: the spring pulls to 20.
    let held = read(&lab, rod);
    assert!((held.at - 20.0).abs() < 0.01, "{}", held.at);
    // Then driven past it by speed, the limit holds it: at `max`.
    lab.set(rod, "Joint.spring", n(0.0));
    lab.set(rod, "Joint.speed", n(90.0));
    lab.set(rod, "Joint.power", n(50.0));
    lab.step(60);
    let held = read(&lab, rod);
    assert_eq!(held.limit, 1, "at max: {held:?}");
    assert!((held.at - 20.0).abs() < 1.0, "{}", held.at);
    lab.set(rod, "Joint.speed", n(-90.0));
    lab.step(60);
    assert_eq!(read(&lab, rod).limit, -1, "at min: {:?}", read(&lab, rod));
}

#[test]
fn a_hinge_with_no_limits_counts_its_whole_turns() {
    let mut lab = Lab::with(frost_physics::Settings3d { gravity: [0.0; 3], ..Default::default() });
    let drive = [("Joint.speed", n(400.0)), ("Joint.power", n(100.0))];
    let rod = arm(&mut lab, &drive);
    lab.step(180);
    let held = read(&lab, rod);
    // Three seconds at 400 a second, less what it took to get up to speed.
    assert!(held.at > 1170.0 && held.at < 1200.0 && (held.rate - 400.0).abs() < 0.5, "{held:?}");
    // The pin holds the rod's middle on its circle: m w^2 r, 1 x 6.98^2 x 0.5.
    let pull = f64::from(held.force[0].hypot(held.force[1]));
    let spin = f64::from(held.rate).to_radians();
    assert!((pull - spin * spin * 0.5).abs() < 0.3, "{pull} {held:?}");
    lab.set(rod, "Joint.speed", n(-400.0));
    lab.step(180);
    assert!(read(&lab, rod).at.abs() < 20.0, "and back: {:?}", read(&lab, rod));
}

#[test]
fn a_slider_s_spring_pulls_it_to_its_target_and_reads_its_travel() {
    let mut lab = Lab::with(frost_physics::Settings3d { gravity: [0.0; 3], ..Default::default() });
    let own = [
        ("Collider.w", n(0.2)),
        ("Collider.h", n(0.2)),
        ("Collider.d", n(0.2)),
        ("Joint.kind", text("prismatic")),
        ("Joint.axis_x", n(1.0)),
        ("Joint.spring", n(2.0)),
        ("Joint.damping", n(1.0)),
        ("Joint.target", n(0.5)),
    ];
    let block = lab.spawn([0.0, 1.0, 0.0], &["Collider", "Body", "Joint"], &own);
    lab.step(15);
    let moving = read(&lab, block);
    let x = lab.get(block, "Transform.x");
    assert!((moving.at - f64::from(x)).abs() < 1e-5, "its travel is how far it went: {} {x}", moving.at);
    assert!((moving.rate - lab.get(block, "Body.vx")).abs() < 1e-4, "{moving:?}");
    lab.step(180);
    let held = read(&lab, block);
    assert!((held.at - 0.5).abs() < 1e-3 && held.rate.abs() < 1e-3, "{held:?}");
    // With a speed too it pulls while it drives: Jolt's position-and-velocity motor, whose
    // damping wants that speed. Held still with a speed, it rests where the two balance:
    // past its target, the way it drives, by the speed times 2 damping over 2 pi spring
    // and a step.
    lab.set(block, "Joint.target", n(-0.5));
    lab.set(block, "Joint.speed", n(-0.2));
    lab.step(240);
    let short = 0.2 * (2.0 / (2.0 * std::f64::consts::PI * 2.0) + 1.0 / 60.0);
    assert!((read(&lab, block).at - (-0.5 - short)).abs() < 1e-3, "{:?}", read(&lab, block));
}

#[test]
fn reading_a_joint_changes_nothing() {
    let run = |reads: bool| {
        let mut lab = Lab::new();
        let drive = [("Joint.spring", n(3.0)), ("Joint.damping", n(0.3)), ("Joint.target", n(60.0))];
        let rod = arm(&mut lab, &drive);
        let mut sums = Vec::new();
        for _ in 0..90 {
            lab.step(1);
            if reads {
                read(&lab, rod);
            }
            sums.push(lab.world.checksum());
        }
        (sums, lab.physics.snapshot().bytes())
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn what_a_joint_may_go_wrong_with_is_warned_of_once_made() {
    let mut lab = Lab::new();
    let limits = [("Joint.limit", Value::Bool(true)), ("Joint.min", n(10.0)), ("Joint.max", n(50.0))];
    let rod = arm(&mut lab, &limits);
    lab.world.name(rod, "elbow").unwrap();
    lab.step(1);
    let warnings = lab.physics.warnings();
    assert!(
        warnings.len() == 1
            && warnings[0]
                .starts_with("W1119 elbow: its `Joint` is a hinge whose limits, 10.0 to 50.0 degrees")
            && warnings[0].contains("held between 0.0 and 50.0 instead"),
        "{warnings:?}"
    );
    // A knuckle of 0.03 between a forearm of 0.5 and a hand of 0.25 may shake: said with
    // the three masses. A light part on a heavy base alone is not.
    let mut lab = Lab::new();
    let part = |lab: &mut Lab, name: &str, at: f32, side: f32, density: f32| {
        let fields = [
            ("Collider.w", n(side)),
            ("Collider.h", n(side)),
            ("Collider.d", n(side)),
            ("Collider.density", n(density)),
        ];
        let part = lab.spawn([at, 1.0, 0.0], &["Collider", "Body"], &fields);
        lab.world.name(part, name).unwrap();
        part
    };
    let joint = lab.world.component("Joint").unwrap();
    let join = |lab: &mut Lab, part: Entity, to: &str| {
        lab.world.insert(part, joint).unwrap();
        lab.set(part, "Joint.to", text(to));
    };
    part(&mut lab, "fore", 0.0, 0.5, 4.0);
    let knuckle = part(&mut lab, "knuckle", 0.4, 0.1, 30.0);
    join(&mut lab, knuckle, "fore");
    lab.step(1);
    assert_eq!(lab.physics.warnings(), Vec::<String>::new(), "on its base alone");
    let hand = part(&mut lab, "hand", 0.7, 0.5, 2.0);
    join(&mut lab, hand, "knuckle");
    lab.step(1);
    let warnings = lab.physics.warnings();
    assert!(
        warnings.len() == 1
            && warnings[0].starts_with("W1118 knuckle: weighs 0.030 and is held between \"fore\" (mass 0.500, 16.7 times as heavy) and \"hand\" (mass 0.250, 8.3 times as heavy)")
            && warnings[0].contains("may shake"),
        "{warnings:?}"
    );
}
