//! The five joints against a world, with no game around it.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

/// A dynamic box with a joint of a kind to the world, and the joint's other fields.
fn joined(lab: &mut Lab, at: (f32, f32), size: (f32, f32), kind: &str, fields: &[(&str, Value)]) -> Entity {
    let own =
        [("Collider.w", Value::F32(size.0)), ("Collider.h", Value::F32(size.1)), ("Joint.kind", text(kind))];
    let entity = lab.spawn(at, &["Rotation", "Collider", "Body", "Joint"], &own);
    for (field, value) in fields {
        lab.set(entity, field, value.clone());
    }
    entity
}

#[test]
fn a_distance_joint_is_a_rod_and_what_hangs_from_it_swings() {
    let mut lab = Lab::new();
    // Held 50 to the right of a point of the world, level with it.
    let rod = [("Joint.to_x", Value::F32(100.0)), ("Joint.to_y", Value::F32(100.0))];
    let bob = joined(&mut lab, (150.0, 100.0), (16.0, 16.0), "distance", &rod);
    let (mut left, mut low) = (f32::MAX, f32::MAX);
    for step in 0..240 {
        lab.step(1);
        let (x, y) = lab.place(bob);
        let far = ((x - 100.0).powi(2) + (y - 100.0).powi(2)).sqrt();
        assert!((far - 50.0).abs() < 0.5, "step {step}: {far} from the pin");
        (left, low) = (left.min(x), low.min(y));
    }
    assert!(left < 60.0 && (low - 50.0).abs() < 0.5, "it swung through the bottom and up: {left}, {low}");
    assert_eq!(
        lab.physics.joints().iter().map(|joint| (joint.entity, joint.kind, joint.a)).collect::<Vec<_>>(),
        [(bob, "distance", (100.0, 100.0))],
        "an editor draws it from its pin"
    );

    // As a spring it stretches under the weight and comes to rest lower than the rod.
    let mut lab = Lab::new();
    let spring = [
        ("Joint.to_x", Value::F32(100.0)),
        ("Joint.to_y", Value::F32(150.0)),
        ("Joint.spring", Value::F32(2.0)),
        ("Joint.damping", Value::F32(0.7)),
    ];
    let bob = joined(&mut lab, (100.0, 100.0), (16.0, 16.0), "distance", &spring);
    lab.step(600);
    let (x, y) = lab.place(bob);
    assert!(x == 100.0 && y < 95.0 && y > 85.0, "at rest below 100: {y}");
    assert!(lab.get(bob, "Body.vy").abs() < 0.5);
}

#[test]
fn a_revolute_joint_is_a_hinge_with_a_motor_and_limits() {
    let mut lab = Lab::new();
    let motor = [("Joint.speed", Value::F32(90.0)), ("Joint.power", Value::F32(2.0e4))];
    let plank = joined(&mut lab, (200.0, 100.0), (64.0, 8.0), "revolute", &motor);
    lab.step(60);
    let angle = lab.get(plank, "Rotation.angle");
    assert!((angle - 90.0).abs() < 2.0, "a quarter turn in a second: {angle}");
    assert!(
        lab.place(plank).0 == 200.0 && (lab.place(plank).1 - 100.0).abs() < 0.1,
        "{:?}",
        lab.place(plank)
    );

    // Limits count from how it was when the joint was made, and the motor is changed
    // without making it again: 45 either side of level, not of where it has got to.
    let mut lab = Lab::new();
    let plank = joined(&mut lab, (200.0, 100.0), (64.0, 8.0), "revolute", &motor);
    lab.set(plank, "Joint.limit", Value::Bool(true));
    lab.set(plank, "Joint.min", Value::F32(-45.0));
    lab.set(plank, "Joint.max", Value::F32(45.0));
    lab.step(120);
    let angle = lab.get(plank, "Rotation.angle");
    assert!((angle - 45.0).abs() < 1.0, "stopped at its limit: {angle}");
    lab.set(plank, "Joint.speed", Value::F32(-90.0));
    lab.step(120);
    let angle = lab.get(plank, "Rotation.angle");
    assert!((angle + 45.0).abs() < 1.0, "and at the other: {angle}");

    // Off its centre, with no motor, it swings from the pin: always 28 from it.
    let mut lab = Lab::new();
    let door = joined(&mut lab, (200.0, 100.0), (64.0, 8.0), "revolute", &[("Joint.x", Value::F32(-28.0))]);
    let mut low = f32::MAX;
    for step in 0..240 {
        lab.step(1);
        let (x, y) = lab.place(door);
        let far = ((x - 172.0).powi(2) + (y - 100.0).powi(2)).sqrt();
        assert!((far - 28.0).abs() < 0.3, "step {step}: {far} from the pin at 172, 100");
        low = low.min(y);
    }
    assert!((low - 72.0).abs() < 0.5, "through straight down: {low}");
}

/// The reference says it: a motor of 500 N·m on a door of 0.2 kg (a metre by a fifth, no
/// gravity) driven each way for two seconds goes 11.6 past its limits of 0 and 45, as
/// Box2D settles the two by turns; 5 N·m goes 0.12 past.
#[test]
fn a_motor_far_stronger_than_its_door_pushes_a_little_past_its_limit() {
    let past = |power: f32| {
        let settings = frost_physics::Settings { gravity: (0.0, 0.0), ..frost_physics::Settings::default() };
        let unit = settings.unit;
        let mut lab = Lab::with(settings);
        let fields = [
            ("Joint.x", Value::F32(-0.5 * unit)),
            ("Joint.speed", Value::F32(90.0)),
            ("Joint.power", Value::F32(power * unit * unit)),
            ("Joint.limit", Value::Bool(true)),
            ("Joint.max", Value::F32(45.0)),
        ];
        let door = joined(&mut lab, (100.0, 100.0), (unit, 0.2 * unit), "revolute", &fields);
        let mut most = 0.0_f32;
        for step in 0..240 {
            if step == 120 {
                lab.set(door, "Joint.speed", Value::F32(-90.0));
            }
            lab.step(1);
            let angle = lab.get(door, "Rotation.angle");
            most = most.max(angle - 45.0).max(-angle);
        }
        most
    };
    let (gentle, brutal) = (past(5.0), past(500.0));
    assert!(gentle < 0.25 && (brutal - 11.6).abs() < 0.25, "{gentle} {brutal}");
}

#[test]
fn a_prismatic_joint_is_a_slider() {
    let mut lab = Lab::new();
    let motor = [
        ("Joint.speed", Value::F32(32.0)),
        ("Joint.power", Value::F32(2000.0)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.max", Value::F32(48.0)),
    ];
    let block = joined(&mut lab, (100.0, 100.0), (16.0, 16.0), "prismatic", &motor);
    lab.step(60);
    let (x, y) = lab.place(block);
    assert!(
        (x - 132.0).abs() < 1.0 && (y - 100.0).abs() < 0.1,
        "32 along in a second, and not down: {x}, {y}"
    );
    assert_eq!(lab.get(block, "Rotation.angle"), 0.0, "it does not turn");
    lab.step(120);
    assert!((lab.place(block).0 - 148.0).abs() < 0.5, "stopped at 48: {}", lab.place(block).0);

    // Straight up, with no motor and a floor at its lower limit: a lift that drops.
    let mut lab = Lab::new();
    let rail = [
        ("Joint.angle", Value::F32(90.0)),
        ("Joint.limit", Value::Bool(true)),
        ("Joint.min", Value::F32(-30.0)),
    ];
    let lift = joined(&mut lab, (100.0, 100.0), (32.0, 8.0), "prismatic", &rail);
    lab.step(120);
    let (x, y) = lab.place(lift);
    assert!(x == 100.0 && (y - 70.0).abs() < 0.5, "down its rail to the stop: {x}, {y}");
}

#[test]
fn a_weld_makes_two_bodies_one_and_removing_it_parts_them() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let table = lab.wall((100.0, 60.0), (32.0, 8.0));
    lab.world.name(table, "table").unwrap();
    // A plank that would tip off the table's edge, were it not stuck to it.
    let stuck = [("Joint.to", text("table"))];
    let plank = joined(&mut lab, (140.0, 68.0), (64.0, 8.0), "weld", &stuck);
    lab.step(120);
    let (x, y) = lab.place(plank);
    assert!((x - 140.0).abs() < 0.2 && (y - 68.0).abs() < 0.2, "held: {x}, {y}");
    assert!(lab.get(plank, "Rotation.angle").abs() < 0.5);

    let joint = lab.world.component("Joint").unwrap();
    assert!(lab.world.remove(plank, joint));
    lab.step(120);
    assert!(lab.place(plank).1 < 50.0, "it tipped off and fell: {:?}", lab.place(plank));
    assert!(lab.physics.joints().is_empty());
}

/// A cart on two wheels set down on a floor. How far the chassis has sunk towards its
/// wheels after three seconds, from the 10 it was made above them.
fn sag(spring: f32, limit: Option<(f32, f32)>) -> f32 {
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    let chassis = lab.spawn((100.0, 32.0), &["Collider", "Body"], &[("Collider.w", Value::F32(48.0))]);
    lab.world.name(chassis, "chassis").unwrap();
    let mut wheels = Vec::new();
    for x in [84.0, 116.0] {
        let mut wheel = vec![
            ("Collider.shape", text("circle")),
            ("Collider.w", Value::F32(12.0)),
            ("Joint.kind", text("wheel")),
            ("Joint.to", text("chassis")),
            ("Joint.angle", Value::F32(90.0)),
            ("Joint.spring", Value::F32(spring)),
            ("Joint.damping", Value::F32(0.7)),
        ];
        if let Some((least, most)) = limit {
            wheel.push(("Joint.limit", Value::Bool(true)));
            wheel.push(("Joint.min", Value::F32(least)));
            wheel.push(("Joint.max", Value::F32(most)));
        }
        wheels.push(lab.spawn((x, 22.0), &["Rotation", "Collider", "Body", "Joint"], &wheel));
    }
    lab.step(180);
    10.0 - (lab.place(chassis).1 - lab.place(wheels[0]).1)
}

#[test]
fn a_wheel_with_no_spring_is_on_a_rigid_axle() {
    // The outside report: with `spring = 0` the chassis sank onto its wheels, and the
    // reference said "0: rigid".
    let rigid = sag(0.0, None);
    assert!(rigid.abs() < 0.1, "held where it was made: it sank {rigid}");
    let soft = sag(3.0, None);
    assert!(soft > 0.5, "a soft spring gives under the chassis: {soft}");
    // No spring and a range to slide in: free between the two ends, and it comes down
    // to the lower one.
    let loose = sag(0.0, Some((-3.0, 3.0)));
    assert!((loose.abs() - 3.0).abs() < 0.2, "down to the end of its range: {loose}");
}

#[test]
fn wheels_on_sprung_axles_drive_a_cart_along_the_floor() {
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    let chassis = lab.spawn((100.0, 40.0), &["Collider", "Body"], &[("Collider.w", Value::F32(48.0))]);
    lab.world.name(chassis, "chassis").unwrap();
    let mut wheels = Vec::new();
    for x in [84.0, 116.0] {
        let wheel = [
            ("Collider.shape", text("circle")),
            ("Collider.w", Value::F32(12.0)),
            ("Joint.kind", text("wheel")),
            ("Joint.to", text("chassis")),
            ("Joint.angle", Value::F32(90.0)),
            ("Joint.spring", Value::F32(5.0)),
            ("Joint.damping", Value::F32(0.7)),
            ("Joint.speed", Value::F32(-360.0)),
            ("Joint.power", Value::F32(1.0e5)),
        ];
        wheels.push(lab.spawn((x, 30.0), &["Rotation", "Collider", "Body", "Joint"], &wheel));
    }
    lab.step(180);
    // A wheel of radius 6 at a turn a second rolls 37.7 a second: 113 in three, less
    // what it took to settle on its springs and get going.
    let (x, y) = lab.place(chassis);
    assert!(x > 180.0 && x < 215.0, "driven to the right: {x}");
    assert!(y > 24.0 && y < 40.0, "carried above its wheels: {y}");
    for (wheel, off) in wheels.iter().zip([-16.0, 16.0]) {
        let (wx, wy) = lab.place(*wheel);
        assert!(
            (wx - x - off).abs() < 1.0 && (wy - 22.0).abs() < 0.5,
            "under the chassis, on the floor: {wx}, {wy}"
        );
    }
}

#[test]
fn a_joint_that_cannot_be_made_says_why() {
    let problem = |fields: &[(&str, Value)], components: &[&str]| {
        let mut lab = Lab::new();
        let mover = lab.mover((300.0, 100.0));
        lab.world.name(mover, "hero").unwrap();
        let marker = lab.spawn((0.0, 0.0), &[], &[]);
        lab.world.name(marker, "marker").unwrap();
        lab.spawn((100.0, 100.0), components, fields);
        let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
        (error.code(), error.to_string())
    };
    let whole = ["Collider", "Body", "Joint"];
    let (code, said) = problem(&[("Joint.kind", text("ball"))], &whole);
    assert!(code == "E1111" && said.contains("a 3D game's") && said.contains("\"revolute\""), "{said}");
    let (code, said) = problem(&[("Joint.kind", text("hinge"))], &whole);
    assert!(
        code == "E1110" && said.contains("kind \"hinge\"") && said.contains("\"revolute\" (a hinge)"),
        "{said}"
    );
    for (fields, components, why) in [
        (vec![("Joint.to", text("nobody"))], &whole[..], "names \"nobody\", and no entity has that name"),
        (vec![("Joint.to", text("marker"))], &whole[..], "names \"marker\", which has no `Collider`"),
        (vec![("Joint.to", text("hero"))], &whole[..], "names \"hero\", which is a `Mover`"),
        (vec![], &["Joint"][..], "is on an entity with no `Collider`, and has no `from`"),
        (
            vec![("Joint.from", text("nobody"))],
            &["Joint"][..],
            "names \"nobody\", and no entity has that name",
        ),
        (vec![("Joint.from", text("hero"))], &["Joint"][..], "names \"hero\", which is a `Mover`"),
    ] {
        let (code, said) = problem(&fields, components);
        assert!(code == "E1111" && said.contains(why) && said.contains("(left empty: the world)"), "{said}");
    }
}

#[test]
fn a_joint_outlives_its_body_being_made_again_and_goes_with_what_it_held() {
    let mut lab = Lab::new();
    let post = lab.wall((100.0, 100.0), (8.0, 8.0));
    lab.world.name(post, "post").unwrap();
    let rod = [("Joint.to", text("post")), ("Joint.collide", Value::Bool(false))];
    let bob = joined(&mut lab, (150.0, 100.0), (16.0, 16.0), "distance", &rod);
    lab.step(30);
    // A different collider is a different body: the joint is made again on it, from
    // where the two are then.
    lab.set(bob, "Collider.w", Value::F32(12.0));
    let before = lab.place(bob);
    let length = ((before.0 - 100.0).powi(2) + (before.1 - 100.0).powi(2)).sqrt();
    for step in 0..120 {
        lab.step(1);
        let (x, y) = lab.place(bob);
        let far = ((x - 100.0).powi(2) + (y - 100.0).powi(2)).sqrt();
        assert!((far - length).abs() < 0.5, "step {step}: {far}, was {length}");
    }
    // The post goes, as when a rope is cut: the joint goes with it, the game is told
    // once and is not stopped, and the bob falls.
    assert!(lab.physics.warnings().is_empty());
    lab.world.name(bob, "bob").unwrap();
    assert!(lab.world.despawn(post));
    lab.step(120);
    assert!(lab.place(bob).1 < -100.0, "{:?}", lab.place(bob));
    let joint = lab.world.component("Joint").unwrap();
    assert!(!lab.world.has(bob, joint) && lab.physics.joints().is_empty());
    let warnings = lab.physics.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("W1112 bob: what its `Joint` joined was despawned"), "{warnings:?}");
}

#[test]
fn entities_that_are_only_joints_make_a_chain_fixed_at_both_ends() {
    let mut lab = Lab::new();
    // Two posts 100 apart and four links of 25 between them, end to end. No link has a
    // joint of its own: five entities that are nothing but a hinge name what they join.
    for (name, x) in [("left", 100.0), ("right", 200.0)] {
        let post = lab.wall((x, 100.0), (4.0, 4.0));
        lab.world.name(post, name).unwrap();
    }
    let mut links = Vec::new();
    for k in 0..4 {
        let size = [("Collider.w", Value::F32(25.0)), ("Collider.h", Value::F32(4.0))];
        let link = lab.spawn((112.5 + 25.0 * k as f32, 100.0), &["Collider", "Body"], &size);
        lab.world.name(link, &format!("link{k}")).unwrap();
        links.push(link);
    }
    let mut hinges = Vec::new();
    for (from, to, x) in [
        ("link0", "left", -12.5),
        ("link1", "link0", -12.5),
        ("link2", "link1", -12.5),
        ("link3", "link2", -12.5),
        ("link3", "right", 12.5),
    ] {
        let fields = [("Joint.from", text(from)), ("Joint.to", text(to)), ("Joint.x", Value::F32(x))];
        let joint = lab.world.spawn();
        lab.world.insert(joint, lab.world.component("Joint").unwrap()).unwrap();
        for (field, value) in fields {
            lab.set(joint, field, value);
        }
        hinges.push(joint);
    }
    lab.step(300);
    assert_eq!(lab.physics.joints().len(), 5);
    // It hangs between the posts: the ends stay on them, and nothing has fallen.
    let (first, last) = (lab.place(links[0]), lab.place(links[3]));
    assert!((first.0 - 112.5).abs() < 2.0 && (last.0 - 187.5).abs() < 2.0, "{first:?} {last:?}");
    for link in &links {
        let (x, y) = lab.place(*link);
        assert!(x > 100.0 && x < 200.0 && y > 85.0 && y < 101.0, "{x}, {y}");
    }
    let held = lab.physics.joints();
    let end = held.iter().find(|joint| joint.entity == hinges[4]).unwrap();
    assert!((end.a.0 - 200.0).abs() < 0.01 && (end.b.0 - 200.0).abs() < 0.5, "{end:?}");

    // Cut in the middle by despawning one hinge: no warning, and the halves swing apart.
    assert!(lab.world.despawn(hinges[2]));
    lab.step(200);
    assert_eq!(lab.physics.joints().len(), 4);
    assert!(lab.physics.warnings().is_empty());
    let (a, b) = (lab.place(links[1]), lab.place(links[2]));
    let apart = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    assert!(apart > 30.0, "links that were held 25 apart are {apart} apart");
    // A link is despawned: the two hinges that named it are removed, and that is said.
    assert!(lab.world.despawn(links[0]));
    lab.step(2);
    assert_eq!(lab.physics.joints().len(), 2);
    assert_eq!(lab.physics.warnings().len(), 2, "{:?}", lab.physics.warnings());
}

/// A pendulum 100 long made of `links` equal links on hinges, with no damping, let go
/// straight at `degrees` from hanging. The share of its energy it still has after a
/// minute: what it has above hanging at rest, in height and in motion.
fn kept(links: u32, degrees: f32, substeps: u32) -> f32 {
    let mut lab = Lab::with(frost_physics::Settings { substeps, ..Default::default() });
    let (across, down) = degrees.to_radians().sin_cos();
    let length = 100.0 / links as f32;
    let mut chain: Vec<frost_core::Entity> = Vec::new();
    for link in 0..links {
        let far = length * (link + 1) as f32;
        let fields = [
            ("Collider.shape", text("circle")),
            ("Collider.w", Value::F32(12.0)),
            ("Joint.kind", text("revolute")),
            ("Joint.to", text(&if link == 0 { String::new() } else { format!("link{}", link - 1) })),
            ("Joint.x", Value::F32(-length * across)),
            ("Joint.y", Value::F32(length * down)),
        ];
        let made =
            lab.spawn((240.0 + far * across, 250.0 - far * down), &["Collider", "Body", "Joint"], &fields);
        lab.world.name(made, &format!("link{link}")).unwrap();
        chain.push(made);
    }
    let rest: f32 = (1..=links).map(|link| -980.0 * length * link as f32).sum();
    // For each link, of mass 1: its height, its speed, and its turning (a disc of radius 6).
    let energy = |lab: &Lab| -> f32 {
        let each = |&link: &frost_core::Entity| {
            let (vx, vy) = (lab.get(link, "Body.vx"), lab.get(link, "Body.vy"));
            let spin = lab.get(link, "Body.spin").to_radians();
            980.0 * (lab.place(link).1 - 250.0) + 0.5 * (vx * vx + vy * vy) + 9.0 * spin * spin
        };
        chain.iter().map(each).sum::<f32>() - rest
    };
    let start = energy(&lab);
    lab.step(3600);
    energy(&lab) / start
}

#[test]
fn a_chain_keeps_its_swing_unless_it_is_let_go_so_hard_that_it_whips() {
    // The outside report: a chain of 4 let go level lost a quarter of its reach in a
    // minute and a single link none. What the reference says of it, in numbers.
    let single = kept(1, 90.0, 4);
    assert!((single - 1.0).abs() < 0.03, "one link let go level keeps all of it: {single}");
    let gentle = kept(4, 30.0, 4);
    assert!(gentle > 0.95 && gentle < 1.01, "a chain of 4 from 30 degrees keeps nearly all: {gentle}");
    // Let go level the chain folds and whips, and the solver takes what moves that fast.
    for substeps in [4, 8, 16] {
        let whipped = kept(4, 90.0, substeps);
        assert!(
            whipped > 0.05 && whipped < 0.4,
            "a chain of 4 let go level, {substeps} sub-steps: {whipped}"
        );
    }
}

#[test]
fn a_joint_between_two_things_that_never_move_is_made_with_a_warning() {
    // The outside report: taken silently. It holds nothing, which is said once.
    let mut lab = Lab::new();
    let post = lab.spawn((30.0, 10.0), &["Collider"], &[]);
    lab.world.name(post, "post").unwrap();
    let sign = lab.spawn((10.0, 10.0), &["Collider", "Joint"], &[("Joint.to", text("post"))]);
    lab.world.name(sign, "sign").unwrap();
    // And one to the world from a collider with no body.
    lab.spawn((60.0, 10.0), &["Collider", "Joint"], &[]);
    // A joint with one end that moves is no mistake, whatever the other is.
    lab.spawn((90.0, 10.0), &["Collider", "Body", "Joint"], &[("Joint.to", text("post"))]);
    lab.step(30);
    let warnings = lab.physics.warnings();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[0].starts_with("W1114 sign: its `Joint` joins two things that never move"),
        "{warnings:?}"
    );
    assert!(
        warnings[1].starts_with("W1114 e2.0: ") && warnings[1].ends_with("Give one of them a `Body`."),
        "{warnings:?}"
    );
    assert_eq!(lab.physics.joints().len(), 3, "they are made all the same");
}
