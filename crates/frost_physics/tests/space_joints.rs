//! 3D joints: 2D's `Joint` on Jolt's constraints, with a third side and a ball.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Entity, Value};
use frost_physics::Settings3d;
use lab3d::{fold, Lab};

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

fn n(value: f32) -> Value {
    Value::F32(value)
}

/// A dynamic box of a size with a `Joint` of a kind, and the joint's other fields.
fn joined(lab: &mut Lab, at: [f32; 3], size: [f32; 3], kind: &str, fields: &[(&str, Value)]) -> Entity {
    let own = [
        ("Collider.w", n(size[0])),
        ("Collider.h", n(size[1])),
        ("Collider.d", n(size[2])),
        ("Joint.kind", text(kind)),
    ];
    let entity = lab.spawn(at, &["Collider", "Body", "Joint"], &own);
    for (field, value) in fields {
        lab.set(entity, field, value.clone());
    }
    entity
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

/// How far a body has turned about y, in degrees, from its turn.
fn yaw(lab: &Lab, entity: Entity) -> f32 {
    let (qy, qw) = (lab.get(entity, "Transform.qy"), lab.get(entity, "Transform.qw"));
    2.0 * qy.atan2(qw).to_degrees()
}

#[test]
fn a_distance_joint_is_a_rod_and_what_hangs_from_it_swings_and_a_spring_stretches() {
    let mut lab = Lab::new();
    // Held a metre along x from a point of the world, level with it.
    let rod = [("Joint.to_x", n(0.0)), ("Joint.to_y", n(2.0))];
    let bob = joined(&mut lab, [1.0, 2.0, 0.0], [0.2, 0.2, 0.2], "distance", &rod);
    let (mut left, mut low) = (f32::MAX, f32::MAX);
    for step in 0..240 {
        lab.step(1);
        let at = lab.place(bob);
        assert!((far(at, [0.0, 2.0, 0.0]) - 1.0).abs() < 0.01, "step {step}: {at:?}");
        (left, low) = (left.min(at[0]), low.min(at[1]));
    }
    assert!(left < -0.8 && (low - 1.0).abs() < 0.01, "it swung through the bottom and up: {left}, {low}");
    let drawn = lab.physics.joints();
    assert_eq!(drawn.len(), 1);
    assert_eq!((drawn[0].entity, drawn[0].kind, drawn[0].a), (bob, "distance", [0.0, 2.0, 0.0]));
    let at = lab.place(bob);
    assert!(far(drawn[0].b, at) < 1e-4 && drawn[0].axis == [0.0; 3], "{drawn:?} {at:?}");

    // As a spring it stretches under the weight and comes to rest lower than the rod.
    let mut lab = Lab::new();
    let spring = [("Joint.to_y", n(2.0)), ("Joint.spring", n(2.0)), ("Joint.damping", n(0.7))];
    let bob = joined(&mut lab, [0.0, 1.0, 0.0], [0.2, 0.2, 0.2], "distance", &spring);
    lab.step(600);
    let [x, y, z] = lab.place(bob);
    assert!(x.abs() < 1e-3 && z.abs() < 1e-3 && y < 0.95 && y > 0.8, "at rest below 1: {y}");
}

#[test]
fn a_door_on_a_hinge_about_y_turns_with_its_motor_and_stops_at_its_limit() {
    let door = |lab: &mut Lab, limit: bool| {
        let frame = lab.wall([0.0, 1.0, 0.0], [0.1, 2.0, 0.1]);
        lab.world.name(frame, "frame").unwrap();
        let hinge = [
            ("Joint.to", text("frame")),
            ("Joint.x", n(-0.5)),
            ("Joint.axis_y", n(1.0)),
            ("Joint.speed", n(90.0)),
            // A door of 0.2 kg: a motor thousands of times stronger than it needs pushes
            // past a limit, as a solver that settles each step by turns allows.
            ("Joint.power", n(5.0)),
            ("Joint.limit", Value::Bool(limit)),
            ("Joint.max", n(45.0)),
        ];
        joined(lab, [0.6, 1.0, 0.0], [1.0, 2.0, 0.1], "revolute", &hinge)
    };
    let mut lab = Lab::new();
    let free = door(&mut lab, false);
    lab.step(60);
    let (turned, [_, y, _]) = (yaw(&lab, free), lab.place(free));
    assert!((turned - 90.0).abs() < 3.0, "a quarter turn in a second at 90 a second: {turned}");
    assert!((y - 1.0).abs() < 0.01, "the hinge holds it up: {y}");
    let drawn = lab.physics.joints()[0];
    assert!(far(drawn.axis, [0.0, 1.0, 0.0]) < 1e-4 && far(drawn.a, [0.1, 1.0, 0.0]) < 0.01, "{drawn:?}");

    let mut lab = Lab::new();
    let stopped = door(&mut lab, true);
    lab.step(120);
    let turned = yaw(&lab, stopped);
    assert!((turned - 45.0).abs() < 2.0, "its limit stops it at 45: {turned}");
    // Driven the other way, it goes back to where it started, the limit's least (0).
    lab.set(stopped, "Joint.speed", n(-90.0));
    lab.step(60);
    assert!(yaw(&lab, stopped).abs() < 2.0, "{}", yaw(&lab, stopped));
}

/// How far past its limits of 0 and 45 a door of 0.2 kg goes, driven each way for two
/// seconds at 90 a second by a motor of `power`: the most past either.
fn past(power: f32) -> f32 {
    let mut lab = Lab::new();
    let frame = lab.wall([0.0, 1.0, 0.0], [0.1, 2.0, 0.1]);
    lab.world.name(frame, "frame").unwrap();
    let hinge = [
        ("Joint.to", text("frame")),
        ("Joint.x", n(-0.5)),
        ("Joint.axis_y", n(1.0)),
        ("Joint.speed", n(90.0)),
        ("Joint.power", n(power)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.max", n(45.0)),
    ];
    let door = joined(&mut lab, [0.6, 1.0, 0.0], [1.0, 2.0, 0.1], "revolute", &hinge);
    let mut most = 0.0_f32;
    for step in 0..240 {
        if step == 120 {
            lab.set(door, "Joint.speed", n(-90.0));
        }
        lab.step(1);
        let turned = yaw(&lab, door);
        most = most.max(turned - 45.0).max(-turned);
    }
    most
}

/// The reference says it: a motor far stronger than its load pushes a little past its
/// limit, as Jolt's solver (and Box2D's in 2D, further) settles the two by turns.
#[test]
fn a_motor_far_stronger_than_its_door_pushes_a_little_past_its_limit() {
    let [gentle, strong, brutal] = [5.0, 50.0, 500.0].map(past);
    assert!(gentle < 1.0 && strong < 2.0, "{gentle} {strong}");
    assert!((brutal - 7.5).abs() < 0.25, "as the reference says: {brutal}");
}

#[test]
fn a_slider_slides_along_its_axis_made_one_long_and_an_axis_wins_over_angle() {
    // Along z, given as two long, with an `angle` the axis overrides.
    let slide = |lab: &mut Lab, axis: [f32; 3]| {
        let fields = [
            ("Joint.axis_x", n(axis[0])),
            ("Joint.axis_y", n(axis[1])),
            ("Joint.axis_z", n(axis[2])),
            ("Joint.angle", n(90.0)),
            ("Joint.speed", n(1.0)),
            ("Joint.power", n(100.0)),
        ];
        joined(lab, [0.0, 3.0, 0.0], [0.4, 0.4, 0.4], "prismatic", &fields)
    };
    let mut lab = Lab::new();
    let block = slide(&mut lab, [0.0, 0.0, 2.0]);
    lab.step(60);
    let [x, y, z] = lab.place(block);
    assert!(
        x.abs() < 1e-3 && (y - 3.0).abs() < 1e-3 && (z - 1.0).abs() < 0.05,
        "a metre along z: {x} {y} {z}"
    );
    let mut one_long = Lab::new();
    let other = slide(&mut one_long, [0.0, 0.0, 1.0]);
    one_long.step(60);
    assert_eq!(one_long.place(other), lab.place(block), "the same bits as the axis one long");

    // With no axis, `angle` is 2D's: 90 slides up, against the weight.
    let mut lab = Lab::new();
    let block = slide(&mut lab, [0.0; 3]);
    lab.step(60);
    let [x, y, z] = lab.place(block);
    assert!(x.abs() < 1e-3 && z.abs() < 1e-3 && (y - 4.0).abs() < 0.05, "a metre up: {x} {y} {z}");
}

#[test]
fn a_weld_makes_two_bodies_one_and_removing_it_parts_them() {
    let mut lab = Lab::new();
    let held = joined(&mut lab, [0.0, 3.0, 0.0], [0.4, 0.4, 0.4], "weld", &[]);
    lab.step(60);
    assert!(far(lab.place(held), [0.0, 3.0, 0.0]) < 1e-3, "welded to the world: {:?}", lab.place(held));
    let joint = lab.world.component("Joint").unwrap();
    assert!(lab.world.remove(held, joint));
    lab.step(30);
    assert!(lab.place(held)[1] < 2.5, "let go, it falls: {:?}", lab.place(held));
    assert!(lab.physics.joints().is_empty());
}

/// A chain of `links` balls a metre apart along x from a point of the world, each on a
/// ball joint to the one before: the links, the first held by the world.
fn chain(lab: &mut Lab, links: usize) -> Vec<Entity> {
    let mut made: Vec<Entity> = Vec::new();
    for link in 0..links {
        let fields = [
            ("Collider.shape", text("sphere")),
            ("Collider.w", n(0.3)),
            ("Joint.kind", text("ball")),
            ("Joint.x", n(-1.0)),
        ];
        let entity = lab.spawn([1.0 + link as f32, 5.0, 0.0], &["Collider", "Body", "Joint"], &fields);
        if let Some(&before) = made.last() {
            let name = format!("link{}", link - 1);
            lab.world.name(before, &name).unwrap();
            lab.set(entity, "Joint.to", text(&name));
        }
        made.push(entity);
    }
    made
}

#[test]
fn a_chain_of_balls_swings_every_way_and_keeps_its_links() {
    let mut lab = Lab::new();
    let links = chain(&mut lab, 5);
    // Pushed sideways, it swings out of the x-y plane: a ball turns every way.
    lab.set(links[4], "Body.vz", n(3.0));
    let mut most_z = 0.0_f32;
    for step in 0..180 {
        lab.step(1);
        let mut before = [0.0, 5.0, 0.0];
        for &link in &links {
            let at = lab.place(link);
            assert!((far(at, before) - 1.0).abs() < 0.05, "step {step}: a link is {} long", far(at, before));
            before = at;
        }
        most_z = most_z.max(lab.place(links[4])[2].abs());
    }
    assert!(most_z > 0.5, "it swung out of its plane: {most_z}");
    let drawn = lab.physics.joints();
    assert_eq!(
        drawn.iter().map(|joint| (joint.entity, joint.kind)).collect::<Vec<_>>(),
        links.iter().map(|&link| (link, "ball")).collect::<Vec<_>>()
    );
}

#[test]
fn a_joint_goes_with_what_it_held_and_outlives_its_body_being_made_again() {
    let mut lab = Lab::new();
    let links = chain(&mut lab, 3);
    lab.step(10);
    // The middle link made bigger: its body is made again, and both its joints with it.
    lab.set(links[1], "Collider.w", n(0.5));
    lab.step(60);
    assert_eq!(lab.physics.joints().len(), 3);
    assert!((far(lab.place(links[2]), lab.place(links[1])) - 1.0).abs() < 0.05);
    // The middle link despawned: the last one's joint goes, the `Joint` comes off and
    // that is said; the first one stays.
    lab.world.despawn(links[1]);
    lab.step(1);
    let joint = lab.world.component("Joint").unwrap();
    assert!(!lab.world.has(links[2], joint));
    assert_eq!(lab.physics.joints().iter().map(|joint| joint.entity).collect::<Vec<_>>(), [links[0]]);
    // The first link, light between the world and the made-bigger middle one, was warned
    // of when the middle link's joint was made again (`W1118`, 4.6 times).
    let warnings = lab.physics.warnings();
    assert!(
        warnings.len() == 2
            && warnings[0].starts_with("W1118 link0: weighs 0.014 and is held between \"the world\"")
            && warnings[1].starts_with("W1112 ")
            && warnings[1].contains("was despawned"),
        "{warnings:?}"
    );
}

#[test]
fn a_joint_between_two_things_that_never_move_is_made_with_a_warning() {
    let mut lab = Lab::new();
    let post = lab.wall([3.0, 1.0, 0.0], [0.2, 2.0, 0.2]);
    lab.world.name(post, "post").unwrap();
    let sign = lab.spawn([1.0, 1.0, 0.0], &["Collider", "Joint"], &[("Joint.to", text("post"))]);
    lab.world.name(sign, "sign").unwrap();
    lab.spawn([5.0, 1.0, 0.0], &["Collider", "Body", "Joint"], &[("Joint.to", text("post"))]);
    lab.step(30);
    let warnings = lab.physics.warnings();
    assert!(
        warnings.len() == 1
            && warnings[0].starts_with("W1114 sign: its `Joint` joins two things that never move"),
        "{warnings:?}"
    );
    assert_eq!(lab.physics.joints().len(), 2, "both are made all the same");
}

#[test]
fn what_a_3d_joint_cannot_be_is_said_in_words() {
    let problem = |kind: &str, fields: &[(&str, Value)]| {
        let mut lab = Lab::new();
        joined(&mut lab, [0.0, 2.0, 0.0], [0.4, 0.4, 0.4], kind, fields);
        let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
        (error.code(), error.to_string())
    };
    let (code, said) = problem("hinge", &[]);
    assert!(code == "E1110" && said.contains("\"ball\" (turning every way"), "{said}");
    for (kind, fields, why) in [
        ("weld", vec![("Joint.spring", n(2.0))], "a 3D weld does not give"),
        ("distance", vec![("Joint.power", n(10.0))], "a 3D distance joint has no motor"),
        ("wheel", vec![], "a car's wheels come with a `Vehicle` on its body"),
        ("ball", vec![("Joint.limit", Value::Bool(true))], "how far it swings and twists"),
    ] {
        let (code, said) = problem(kind, &fields);
        assert!(code == "E1111" && said.contains(why), "{kind}: {said}");
    }
    // A mover cannot be held.
    let mut lab = Lab::new();
    let capsule = [("Collider.shape", text("capsule")), ("Collider.w", n(0.5)), ("Collider.h", n(1.8))];
    let hero = lab.spawn([3.0, 1.0, 0.0], &["Collider", "Mover"], &capsule);
    lab.world.name(hero, "hero").unwrap();
    joined(&mut lab, [0.0, 2.0, 0.0], [0.4, 0.4, 0.4], "ball", &[("Joint.to", text("hero"))]);
    let said = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err().to_string();
    assert!(said.contains("names \"hero\", which is a `Mover`"), "{said}");
}

/// A swinging chain, a door driven on its hinge and a slider, on `threads` workers.
fn yard(threads: u32) -> Lab {
    let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
    let links = chain(&mut lab, 6);
    lab.set(links[5], "Body.vz", n(2.0));
    let frame = lab.wall([-3.0, 1.0, 0.0], [0.1, 2.0, 0.1]);
    lab.world.name(frame, "frame").unwrap();
    let hinge = [
        ("Joint.to", text("frame")),
        ("Joint.x", n(-0.5)),
        ("Joint.axis_y", n(1.0)),
        ("Joint.speed", n(60.0)),
        ("Joint.power", n(5.0)),
    ];
    joined(&mut lab, [-2.4, 1.0, 0.0], [1.0, 2.0, 0.1], "revolute", &hinge);
    let slide = [
        ("Joint.axis_z", n(1.0)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.min", n(-1.0)),
        ("Joint.max", n(1.0)),
    ];
    let block = joined(&mut lab, [3.0, 2.0, 0.0], [0.4, 0.4, 0.4], "prismatic", &slide);
    lab.set(block, "Body.vz", n(4.0));
    // An arm its spring pulls to a target while it drives at a speed.
    let servo = [
        ("Joint.axis_z", n(1.0)),
        ("Joint.x", n(-0.4)),
        ("Joint.spring", n(3.0)),
        ("Joint.damping", n(0.5)),
        ("Joint.target", n(70.0)),
        ("Joint.speed", n(30.0)),
        ("Joint.power", n(20.0)),
    ];
    joined(&mut lab, [6.0, 3.0, 0.0], [0.8, 0.1, 0.1], "revolute", &servo);
    lab.wall([0.0, -0.5, 0.0], [20.0, 1.0, 20.0]);
    lab
}

#[test]
fn joints_mid_swing_put_back_go_on_bit_for_bit_on_any_workers() {
    let mut lab = yard(0);
    lab.step(40);
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    let first = lab.sums(120);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.sums(120), first, "put back mid-swing");
    // The same yard on four workers, and a snapshot of it put back into one on none.
    let mut four = yard(4);
    four.step(40);
    let kept = four.physics.snapshot();
    let mut none = yard(0);
    none.world.clone_from(&four.world);
    none.physics.restore(&kept);
    assert_eq!(fold(&four.sums(120)), fold(&first), "four workers, the same bits");
    assert_eq!(fold(&none.sums(120)), fold(&first), "taken on four, put back on none");
}

#[test]
fn a_motor_put_back_keeps_the_strength_a_script_gave_it_after_it_was_made() {
    // A door made with a strong motor, then given a weak one, as a script writes `power`
    // to grip or to let go. Jolt's state holds the motor's speed but not its strength,
    // which a snapshot must put back from the joint's fields, not from how it was made.
    let mut lab = Lab::new();
    let frame = lab.wall([0.0, 1.0, 0.0], [0.1, 2.0, 0.1]);
    lab.world.name(frame, "frame").unwrap();
    let hinge = [
        ("Joint.to", text("frame")),
        ("Joint.x", n(-0.5)),
        ("Joint.axis_y", n(1.0)),
        ("Joint.speed", n(90.0)),
        ("Joint.power", n(5.0)),
    ];
    let door = joined(&mut lab, [0.6, 1.0, 0.0], [1.0, 2.0, 0.1], "revolute", &hinge);
    lab.step(10);
    lab.set(door, "Joint.power", n(0.002));
    lab.set(door, "Joint.speed", n(-90.0));
    lab.step(10);
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    let first = lab.sums(90);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.sums(90), first, "put back with the motor's strength as it was set");
}

/// Joints made on bodies that are turned, and kept moving: a door its motor pushes
/// against a stop, a beam welded to it at an angle, and a block a motor drives along a
/// tilted slider; and a ball and a rod, which hold no turn.
fn turned() -> Lab {
    let mut lab = Lab::new();
    let turn = |lab: &mut Lab, entity: Entity, q: [f32; 4]| {
        let long = q.iter().map(|n| n * n).sum::<f32>().sqrt();
        for (field, value) in
            ["Transform.qx", "Transform.qy", "Transform.qz", "Transform.qw"].into_iter().zip(q)
        {
            lab.set(entity, field, n(value / long));
        }
    };
    let frame = lab.wall([-3.0, 1.0, 0.0], [0.1, 2.0, 0.1]);
    lab.world.name(frame, "frame").unwrap();
    let hinge = [
        ("Joint.to", text("frame")),
        ("Joint.x", n(-0.5)),
        ("Joint.axis_y", n(1.0)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.min", n(-20.0)),
        ("Joint.max", n(20.0)),
        ("Joint.speed", n(90.0)),
        ("Joint.power", n(40.0)),
    ];
    let door = joined(&mut lab, [-2.4, 1.0, 0.0], [1.0, 2.0, 0.1], "revolute", &hinge);
    lab.world.name(door, "door").unwrap();
    turn(&mut lab, door, [0.08, 0.3, 0.0, 0.95]);
    let beam = joined(&mut lab, [-2.0, 1.8, 0.4], [1.2, 0.2, 0.2], "weld", &[("Joint.to", text("door"))]);
    turn(&mut lab, beam, [0.0, 0.1, 0.4, 0.9]);
    let slide = [
        ("Joint.axis_x", n(1.0)),
        ("Joint.axis_y", n(0.5)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.min", n(-2.0)),
        ("Joint.max", n(2.0)),
        ("Joint.speed", n(0.2)),
        ("Joint.power", n(30.0)),
    ];
    let block = joined(&mut lab, [3.0, 3.0, 0.0], [0.4, 0.4, 0.4], "prismatic", &slide);
    turn(&mut lab, block, [0.08, 0.3, 0.0, 0.95]);
    // A ball and a rod, which hold no turn, on turned bodies swinging.
    let ball = joined(&mut lab, [1.0, 3.0, 2.0], [0.3, 0.3, 0.3], "ball", &[("Joint.x", n(-0.8))]);
    turn(&mut lab, ball, [0.2, 0.1, 0.3, 0.9]);
    lab.set(ball, "Body.vz", n(2.0));
    let rod = [("Joint.to_x", n(-1.0)), ("Joint.to_y", n(4.0)), ("Joint.to_z", n(-2.0))];
    let bob = joined(&mut lab, [0.0, 3.5, -2.0], [0.2, 0.4, 0.2], "distance", &rod);
    turn(&mut lab, bob, [0.3, 0.0, 0.2, 0.9]);
    lab.set(bob, "Body.vz", n(1.5));
    // A turned arm its spring pulls to a target, and a wheel that turns all the way round
    // and round, its whole turns counted.
    let servo = [
        ("Joint.axis_z", n(1.0)),
        ("Joint.x", n(-0.4)),
        ("Joint.spring", n(3.0)),
        ("Joint.damping", n(0.4)),
        ("Joint.target", n(40.0)),
        ("Joint.power", n(30.0)),
    ];
    let arm = joined(&mut lab, [-6.0, 4.0, 1.0], [0.8, 0.1, 0.1], "revolute", &servo);
    turn(&mut lab, arm, [0.1, 0.2, 0.3, 0.9]);
    lab.world.name(arm, "servo").unwrap();
    let spin = [("Joint.axis_x", n(1.0)), ("Joint.speed", n(720.0)), ("Joint.power", n(50.0))];
    let wheel = joined(&mut lab, [6.0, 4.0, 2.0], [0.2, 0.6, 0.6], "revolute", &spin);
    lab.world.name(wheel, "wheel").unwrap();
    lab.wall([0.0, -0.5, 0.0], [20.0, 1.0, 20.0]);
    lab
}

/// The world's checksum and what `physics.joint` reads of the servo and the wheel after
/// each of `steps` steps, the read's numbers by their bits.
fn sums_and_reads(lab: &mut Lab, steps: u32) -> Vec<(u64, Vec<u64>)> {
    let ends = ["servo", "wheel"].map(|name| lab.world.named(name).unwrap());
    (0..steps)
        .map(|_| {
            lab.step(1);
            let reads = ends.iter().flat_map(|&end| {
                let read = lab.physics.queries().joint3d(end).unwrap();
                let small = [read.rate, read.effort, read.force[0], read.force[1], read.force[2]];
                [read.at.to_bits(), u64::from(read.limit as u8)]
                    .into_iter()
                    .chain(small.map(|n| u64::from(n.to_bits())))
            });
            (lab.world.checksum(), reads.collect())
        })
        .collect()
}

#[test]
fn joints_made_on_turned_bodies_put_back_into_a_fresh_space_go_on_bit_for_bit() {
    // A joint holds its bodies to the turn between them when it was made, which Jolt works
    // out in other bits from the frames a snapshot keeps than from those it was first made
    // with: a fresh space, which holds none of the joints, makes each again from those.
    // The servo's target, spring and strength are changed mid-run, as a controller
    // writes them, and the wheel has turned more than once: a snapshot keeps the motor
    // as it was set and the turns counted, and what `physics.joint` reads goes on the
    // same, bit for bit.
    let mut lab = turned();
    lab.step(20);
    let servo = lab.world.named("servo").unwrap();
    lab.set(servo, "Joint.target", n(-25.0));
    lab.set(servo, "Joint.spring", n(5.0));
    lab.set(servo, "Joint.damping", n(1.0));
    lab.set(servo, "Joint.power", n(2.0));
    lab.step(20);
    let wheel = lab.world.named("wheel").unwrap();
    assert!(lab.physics.queries().joint3d(wheel).unwrap().at > 360.0, "the wheel has turned round");
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    let first = sums_and_reads(&mut lab, 120);
    let mut fresh = turned();
    fresh.world.clone_from(&world);
    fresh.physics.restore(&kept);
    let again = sums_and_reads(&mut fresh, 120);
    let differs = first.iter().zip(&again).position(|(a, b)| a != b);
    assert_eq!(differs, None, "put back into a fresh space: the first step after it that differs");
}
