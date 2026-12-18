//! 3D vehicles: a `Vehicle` makes a dynamic body a car on four wheels, on Jolt.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Entity, Value};
use frost_physics::{Settings3d, Unfit};
use lab3d::{fold, Lab};

fn n(value: f32) -> Value {
    Value::F32(value)
}

/// The proposal's family car (1.8 by 0.6 by 4 metres, 1,210 kg) with its middle at `at`,
/// facing +z, with every `Vehicle` field left as it is declared.
fn car(lab: &mut Lab, at: [f32; 3]) -> Entity {
    let body = [
        ("Collider.w", n(1.8)),
        ("Collider.h", n(0.6)),
        ("Collider.d", n(4.0)),
        ("Collider.density", n(280.0)),
    ];
    lab.spawn(at, &["Collider", "Body", "Vehicle"], &body)
}

/// A car standing on a floor 400 metres across whose top is y 0, come to rest on its springs.
fn parked() -> (Lab, Entity) {
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [400.0, 1.0, 400.0]);
    let car = car(&mut lab, [0.0, 1.0, 0.0]);
    lab.step(120);
    (lab, car)
}

fn whole(lab: &Lab, entity: Entity, field: &str) -> i32 {
    let (component, field) = field.split_once('.').unwrap();
    match lab.world.get(entity, lab.world.component(component).unwrap(), field) {
        Ok(Value::I32(value)) => value,
        other => panic!("{component}.{field}: {other:?}"),
    }
}

/// How far a wheel turned between two moments, as the angle between its two turns (radians).
fn turned(a: [f32; 4], b: [f32; 4]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    2.0 * dot.abs().min(1.0).acos()
}

/// Full throttle for five seconds from rest: 15.4 metres a second.
fn at_speed() -> (Lab, Entity) {
    let (mut lab, car) = parked();
    lab.set(car, "Vehicle.forward", n(1.0));
    lab.step(300);
    lab.set(car, "Vehicle.forward", n(0.0));
    (lab, car)
}

/// Steps until the car stands: how many steps, how far it went along z, and how far each
/// wheel rolled on the way.
fn stopping(lab: &mut Lab, car: Entity) -> (u32, f32, [f32; 4]) {
    let (from, mut steps, mut rolled) = (lab.place(car)[2], 0, [0.0; 4]);
    while lab.get(car, "Vehicle.speed").abs() > 0.05 && steps < 1200 {
        let before = lab.physics.vehicles()[0].wheels;
        lab.step(1);
        steps += 1;
        let after = lab.physics.vehicles()[0].wheels;
        for wheel in 0..4 {
            rolled[wheel] += turned(before[wheel].turn, after[wheel].turn);
        }
    }
    (steps, lab.place(car)[2] - from, rolled)
}

#[test]
fn a_car_settles_on_its_springs() {
    let (mut lab, car) = parked();
    // Its wheels hang 0.2 below `hang` (0.2 under its middle) and the springs give 0.11
    // under its weight at 1.5 swings a second: g over (2 pi 1.5) squared.
    let [x, y, z] = lab.place(car);
    assert!(x.abs() < 1e-3 && z.abs() < 1e-3 && (y - 0.59).abs() < 0.015, "at rest: {x} {y} {z}");
    assert_eq!(whole(&lab, car, "Vehicle.touching"), 4);
    let drawn = lab.physics.vehicles();
    assert_eq!((drawn.len(), drawn[0].entity), (1, car));
    // Front left first: its left is +x and its front +z. Each stands on the floor.
    let places = [[0.8, 1.25], [-0.8, 1.25], [0.8, -1.25], [-0.8, -1.25]];
    for (wheel, [x, z]) in drawn[0].wheels.iter().zip(places) {
        let at = wheel.at;
        assert!((at[0] - x).abs() < 1e-3 && (at[1] - 0.3).abs() < 2e-3 && (at[2] - z).abs() < 1e-3, "{at:?}");
        assert!(wheel.touching && (wheel.turn[3] - 1.0).abs() < 1e-6, "unturned: {wheel:?}");
    }
    assert_eq!(
        lab.get(car, "Vehicle.speed").abs() < 1e-3,
        lab.physics.awake() == 0,
        "it sleeps where it stands"
    );
    // Stiffer springs give less: g over (2 pi 3) squared is 0.03.
    lab.set(car, "Vehicle.spring", n(3.0));
    lab.step(120);
    assert!((lab.place(car)[1] - 0.67).abs() < 0.015, "on stiffer springs: {}", lab.place(car)[1]);
}

#[test]
fn a_car_drives_straight_comes_to_a_speed_and_reverses_once_it_has_stopped() {
    let (mut lab, car) = at_speed();
    let ([x, _, z], speed) = (lab.place(car), lab.get(car, "Vehicle.speed"));
    assert!((speed - 15.4).abs() < 0.5 && z > 35.0 && x.abs() < 0.05, "five seconds: {speed} at {x}, {z}");
    // Along its own forward, which is the world's z but for how far its nose has lifted.
    assert!((speed - lab.get(car, "Body.vz")).abs() < 0.02, "{speed} and {}", lab.get(car, "Body.vz"));
    assert!(whole(&lab, car, "Vehicle.gear") >= 1 && lab.get(car, "Vehicle.revs") >= 1000.0);
    // Asked to go back while it rolls on, it brakes; stopped, it takes reverse.
    lab.set(car, "Vehicle.forward", n(-1.0));
    lab.step(30);
    let slowed = lab.get(car, "Vehicle.speed");
    assert!(slowed > 5.0 && slowed < speed - 2.0, "braking first: {slowed}");
    assert!(whole(&lab, car, "Vehicle.gear") >= 0, "not in reverse while it rolls forward");
    lab.step(270);
    assert!(lab.get(car, "Vehicle.speed") < -5.0 && whole(&lab, car, "Vehicle.gear") == -1);
    // What a driver does is held to its range: forward 9 is forward 1.
    let (mut lab, car) = parked();
    lab.set(car, "Vehicle.forward", n(9.0));
    lab.step(300);
    assert_eq!(lab.get(car, "Vehicle.speed").to_bits(), speed.to_bits());
}

#[test]
fn a_car_steers_a_circle_of_the_radius_its_steer_and_wheelbase_give() {
    // The middle of the back axle goes round wheelbase / tan(steer): 2.5 / tan(35 degrees)
    // is 3.570, and the car's own middle, 1.25 ahead of it, round 3.783.
    for (right, steer, radius) in
        [(1.0, 35.0, 3.783), (-1.0, 35.0, 3.783), (1.0, 20.0, 6.981), (0.5, 35.0, 8.03)]
    {
        let (mut lab, car) = parked();
        lab.set(car, "Vehicle.steer", n(steer));
        lab.set(car, "Vehicle.right", n(right));
        let (mut least, mut most) = ([f32::MAX; 3], [f32::MIN; 3]);
        for step in 0..2400 {
            // A walking pace, so that the tyres roll where they point.
            let slow = lab.get(car, "Vehicle.speed") < 2.0;
            lab.set(car, "Vehicle.forward", n(if slow { 0.1 } else { 0.0 }));
            lab.step(1);
            let at = lab.place(car);
            for side in 0..3 {
                (least[side], most[side]) = (least[side].min(at[side]), most[side].max(at[side]));
            }
            assert!(step < 300 || whole(&lab, car, "Vehicle.touching") == 4);
        }
        let (across, along) = ((most[0] - least[0]) / 2.0, (most[2] - least[2]) / 2.0);
        assert!(
            (across - radius).abs() < 0.03 * radius,
            "right {right} steer {steer}: {across} for {radius}"
        );
        assert!((along - radius).abs() < 0.03 * radius, "right {right} steer {steer}: {along} for {radius}");
        // Its right is -x: steering right it goes round a middle on that side.
        let middle = (most[0] + least[0]) / 2.0;
        assert!(middle * right.signum() < -0.9 * radius, "right {right}: round {middle}");
    }
}

#[test]
fn a_car_brakes_to_a_stop_within_a_measured_distance() {
    let (mut lab, car) = at_speed();
    lab.set(car, "Vehicle.brake", n(1.0));
    let (steps, far, _) = stopping(&mut lab, car);
    // From 15.4 metres a second: 19.1 metres in 136 steps, 0.63 of gravity.
    assert!((130..=142).contains(&steps) && (far - 19.1).abs() < 1.0, "{steps} steps over {far}");
    lab.step(120);
    assert!(
        lab.get(car, "Vehicle.speed").abs() < 0.01 && lab.place(car)[0].abs() < 0.05,
        "it stands, straight"
    );
    // Half the pedal is a longer way, and weaker brakes a longer one still.
    let (mut lab, car) = at_speed();
    lab.set(car, "Vehicle.brake", n(0.5));
    let (_, half, _) = stopping(&mut lab, car);
    let (mut lab, car) = at_speed();
    lab.set(car, "Vehicle.brakes", n(300.0));
    lab.set(car, "Vehicle.brake", n(1.0));
    let (_, weak, _) = stopping(&mut lab, car);
    assert!(half > far + 2.0 && weak > half + 2.0, "{far} {half} {weak}");
}

#[test]
fn the_handbrake_locks_the_back_wheels_and_leaves_the_front_rolling() {
    let (mut lab, car) = at_speed();
    lab.set(car, "Vehicle.handbrake", n(1.0));
    lab.step(30);
    let (steps, far, rolled) = stopping(&mut lab, car);
    let [front_left, front_right, back_left, back_right] = rolled;
    assert!(front_left > 30.0 && front_right > 30.0, "the front rolls on: {rolled:?}");
    assert!(back_left < 0.05 && back_right < 0.05, "the back is locked: {rolled:?}");
    // Two locked wheels stop it in over twice the brakes' 19 metres.
    assert!(far > 30.0 && far < 50.0 && steps > 200, "{steps} steps over {far}");
}

#[test]
fn touching_counts_the_wheels_on_something_as_a_car_goes_off_a_ledge() {
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [20.0, 1.0, 20.0]);
    // A sensor across its way is not ground.
    lab.spawn(
        [0.0, 0.1, 5.0],
        &["Collider"],
        &[("Collider.w", n(20.0)), ("Collider.sensor", Value::Bool(true))],
    );
    let car = car(&mut lab, [0.0, 1.0, 0.0]);
    lab.step(120);
    lab.set(car, "Vehicle.forward", n(0.5));
    let mut seen = vec![whole(&lab, car, "Vehicle.touching")];
    for _ in 0..360 {
        lab.step(1);
        let touching = whole(&lab, car, "Vehicle.touching");
        let wheels = lab.physics.vehicles()[0].wheels;
        assert_eq!(wheels.iter().filter(|wheel| wheel.touching).count() as i32, touching);
        if touching == 2 {
            assert!(!wheels[0].touching && !wheels[1].touching, "the front goes over first: {wheels:?}");
        }
        if seen.last() != Some(&touching) {
            seen.push(touching);
        }
    }
    assert_eq!(seen, [4, 2, 0], "all four, the back two, none");
    assert!(lab.place(car)[1] < -10.0, "and it falls");
}

/// What `physics.unfit` says of an entity made of `components` with `fields`.
fn unfit(components: &[&str], fields: &[(&str, Value)]) -> (Unfit, String) {
    let mut lab = Lab::new();
    let entity = lab.spawn([0.0, 1.0, 0.0], components, fields);
    lab.physics.settle(&lab.world).unwrap();
    let (whose, why) = lab.physics.unfit().expect("refused");
    assert_eq!(whose, entity);
    assert!(lab.physics.vehicles().is_empty(), "and no car is made");
    let said = why.to_string();
    (why, said)
}

#[test]
fn what_a_vehicle_cannot_be_is_said_in_words() {
    let capsule = [("Collider.shape", Value::Str("capsule".to_owned())), ("Collider.h", n(2.0))];
    let kind = |kind: &str| [("Body.kind", Value::Str(kind.to_owned()))];
    let (why, said) = unfit(&["Vehicle"], &[]);
    assert!(why == Unfit::NoCollider && said.contains("Give it a `Collider`"), "{said}");
    let (why, said) = unfit(&["Collider", "Vehicle"], &[]);
    assert!(why == Unfit::Body("none") && said.contains("Give it a `Body`"), "{said}");
    let (why, said) = unfit(&["Collider", "Mover", "Vehicle"], &capsule);
    assert!(why == Unfit::Body("mover") && said.contains("Take the `Mover` away"), "{said}");
    for body in ["kinematic", "static"] {
        let (why, said) = unfit(&["Collider", "Body", "Vehicle"], &kind(body));
        assert!(why == Unfit::Body(body), "{said}");
        assert!(
            said.contains(&format!("on a {body} body")) && said.contains("Leave `Body.kind` at \"dynamic\"")
        );
    }
    for (field, value, wants) in [
        ("wheel", n(0.0), "a wheel's radius is above 0"),
        ("width", n(-1.0), "a wheel's width is above 0"),
        ("track", n(0.0), "from the left wheels to the right"),
        ("front", n(-2.0), "the front axle's z is above `back`"),
        ("hang", n(f32::INFINITY), "a place in the car's own frame"),
        ("travel", n(0.0), "how far a wheel hangs below `hang` is above 0"),
        ("spring", n(0.0), "swings a second are above 0"),
        ("damping", n(-0.1), "damping is 0"),
        ("steer", n(90.0), "from 0 to under 90 degrees"),
        ("drive", Value::Str("rear".to_owned()), "\"front\", \"back\" or \"all\""),
        ("torque", n(-1.0), "the engine's most torque is 0"),
        ("rpm", n(0.0), "revolutions a minute are above 0"),
        ("brakes", n(-1.0), "the most a brake does is 0"),
        ("handbrakes", n(f32::NAN), "the most the handbrake does is 0"),
        ("forward", n(f32::NAN), "what a driver does is a number"),
    ] {
        let name = format!("Vehicle.{field}");
        let (why, said) = unfit(&["Collider", "Body", "Vehicle"], &[(&name, value)]);
        assert!(matches!(&why, Unfit::Field { field: found, .. } if *found == field), "{field}: {why:?}");
        assert!(
            said.starts_with(&format!("has `Vehicle.{field}` ")) && said.contains(wants),
            "{field}: {said}"
        );
    }
    // Put right, it is a car from the next step on, and the refusal is gone.
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [40.0, 1.0, 40.0]);
    let car = car(&mut lab, [0.0, 1.0, 0.0]);
    lab.set(car, "Vehicle.wheel", n(-0.3));
    lab.step(1);
    assert!(lab.physics.unfit().is_some() && lab.physics.vehicles().is_empty());
    lab.set(car, "Vehicle.wheel", n(0.3));
    lab.step(1);
    assert!(lab.physics.unfit().is_none() && lab.physics.vehicles().len() == 1);
}

#[test]
fn a_car_is_made_again_when_what_it_is_made_of_changes_and_goes_with_its_part() {
    let (mut lab, car) = parked();
    assert_eq!(lab.physics.awake(), 0, "asleep where it stands");
    // What a driver does wakes it, and changes nothing of what it is made of.
    lab.set(car, "Vehicle.forward", n(1.0));
    lab.step(120);
    let revs = lab.get(car, "Vehicle.revs");
    assert!(lab.get(car, "Vehicle.speed") > 5.0 && revs > 5000.0, "driven: {revs}");
    // A new wheel makes the car again: its engine starts from idle, and it rides higher.
    lab.set(car, "Vehicle.wheel", n(0.4));
    lab.step(1);
    assert!(lab.get(car, "Vehicle.revs") < revs - 1000.0, "a new engine: {}", lab.get(car, "Vehicle.revs"));
    lab.set(car, "Vehicle.forward", n(0.0));
    lab.set(car, "Vehicle.brake", n(1.0));
    lab.step(300);
    assert!((lab.place(car)[1] - 0.69).abs() < 0.02, "on bigger wheels: {}", lab.place(car)[1]);
    // Its body made again (a new `Collider`) keeps it a car.
    lab.set(car, "Collider.h", n(0.8));
    lab.step(120);
    assert_eq!((lab.physics.vehicles().len(), whole(&lab, car, "Vehicle.touching")), (1, 4));
    // Without its `Vehicle` it is a box, which falls onto the floor.
    let vehicle = lab.world.component("Vehicle").unwrap();
    assert!(lab.world.remove(car, vehicle));
    lab.step(120);
    assert!(
        lab.physics.vehicles().is_empty() && (lab.place(car)[1] - 0.4).abs() < 0.01,
        "{:?}",
        lab.place(car)
    );
    lab.world.insert(car, vehicle).unwrap();
    lab.step(120);
    assert!(
        lab.physics.vehicles().len() == 1 && lab.place(car)[1] > 0.55,
        "a car again: {:?}",
        lab.place(car)
    );
    lab.world.despawn(car);
    lab.step(1);
    assert!(lab.physics.vehicles().is_empty() && lab.physics.bodies() == 1);
}

#[test]
fn a_car_in_another_unit_drives_the_same() {
    // The same car in centimetres: lengths times 100, torques times 100 squared, and a
    // density a millionth (a cubic metre is a million cubic units).
    let mut lab = Lab::with(Settings3d { unit: 100.0, gravity: [0.0, -981.0, 0.0], ..Settings3d::default() });
    lab.wall([0.0, -50.0, 0.0], [40000.0, 100.0, 40000.0]);
    let body = [
        ("Collider.w", n(180.0)),
        ("Collider.h", n(60.0)),
        ("Collider.d", n(400.0)),
        ("Collider.density", n(280.0)),
    ];
    let car = lab.spawn([0.0, 100.0, 0.0], &["Collider", "Body", "Vehicle"], &body);
    for (field, metres) in [
        ("wheel", 0.3),
        ("width", 0.2),
        ("track", 1.6),
        ("front", 1.25),
        ("back", -1.25),
        ("hang", -0.2),
        ("travel", 0.2),
    ] {
        lab.set(car, &format!("Vehicle.{field}"), n(metres * 100.0));
    }
    for (field, metres) in [("torque", 500.0), ("brakes", 1500.0), ("handbrakes", 4000.0)] {
        lab.set(car, &format!("Vehicle.{field}"), n(metres * 10000.0));
    }
    lab.step(120);
    lab.set(car, "Vehicle.forward", n(1.0));
    lab.step(300);
    let (speed, [_, y, z]) = (lab.get(car, "Vehicle.speed"), lab.place(car));
    assert!((speed - 1540.0).abs() < 50.0 && (y - 58.0).abs() < 1.5 && z > 3500.0, "{speed} at {y}, {z}");
    let wheel = lab.physics.vehicles()[0].wheels[0];
    assert!((wheel.at[0] - 80.0).abs() < 0.5 && (wheel.at[1] - 30.0).abs() < 0.5, "{wheel:?}");
}

/// Two cars, one turning hard and one braking into a skid, among joints, on `threads`
/// workers: a joint is removed on the way, so Jolt's order of them all is not the order
/// they were made in.
fn yard(threads: u32) -> Lab {
    let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
    lab.wall([0.0, -0.5, 0.0], [400.0, 1.0, 400.0]);
    let bob = |lab: &mut Lab, x: f32| {
        let rod =
            [("Joint.kind", Value::Str("distance".to_owned())), ("Joint.to_x", n(x)), ("Joint.to_y", n(6.0))];
        lab.spawn([x + 1.0, 6.0, -8.0], &["Collider", "Body", "Joint"], &rod)
    };
    let first = bob(&mut lab, -3.0);
    bob(&mut lab, 3.0);
    let turning = car(&mut lab, [0.0, 1.0, 0.0]);
    let skidding = car(&mut lab, [8.0, 1.0, 0.0]);
    lab.set(skidding, "Vehicle.drive", Value::Str("all".to_owned()));
    for car in [turning, skidding] {
        lab.set(car, "Vehicle.forward", n(1.0));
    }
    lab.step(100);
    let joint = lab.world.component("Joint").unwrap();
    assert!(lab.world.remove(first, joint));
    lab.set(turning, "Vehicle.right", n(0.7));
    lab.set(skidding, "Vehicle.right", n(-1.0));
    lab.set(skidding, "Vehicle.handbrake", n(1.0));
    lab.step(40);
    lab
}

#[test]
fn cars_mid_turn_put_back_go_on_bit_for_bit_on_any_workers() {
    let mut lab = yard(0);
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    let drawn = lab.physics.vehicles();
    let first = lab.sums(180);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.physics.vehicles(), drawn, "the wheels where they were, turned as they were");
    assert_eq!(lab.sums(180), first, "put back mid-turn");
    // The same yard on four workers, and a snapshot of it put back into one that never
    // ran: its joints and cars are made again in the order Jolt had them.
    let mut four = yard(4);
    let kept = four.physics.snapshot();
    let mut none = Lab::new();
    none.world.clone_from(&four.world);
    none.physics.restore(&kept);
    assert_eq!(none.physics.vehicles(), drawn);
    assert_eq!(fold(&four.sums(180)), fold(&first), "four workers, the same bits");
    assert_eq!(fold(&none.sums(180)), fold(&first), "taken on four, put back on none");
}

#[test]
fn the_reference_s_rows_are_the_fields_a_vehicle_declares() {
    let world = Lab::new().world;
    let schema = world.schema(world.component("Vehicle").unwrap());
    let declared: Vec<(String, &str, String)> = schema
        .fields()
        .iter()
        .map(|field| match &field.default {
            Value::F32(number) => (field.name.to_string(), "number", number.to_string()),
            Value::F64(number) => (field.name.to_string(), "number", number.to_string()),
            Value::I32(number) => (field.name.to_string(), "whole number", number.to_string()),
            Value::U32(number) => (field.name.to_string(), "whole number", number.to_string()),
            Value::Str(text) => (field.name.to_string(), "text", format!("`\"{text}\"`")),
            Value::Bool(flag) => (field.name.to_string(), "true or false", flag.to_string()),
        })
        .collect();
    // A row a field, but for what a car is made of: one row, its fields and their
    // defaults in the order declared.
    let mut table = Vec::new();
    for row in frost_physics::REFERENCE.lines().filter(|line| line.starts_with("| `Vehicle` | `")) {
        let cells: Vec<&str> = row.split(" | ").collect();
        let (names, defaults): (Vec<&str>, Vec<&str>) =
            (cells[1].split(", ").collect(), cells[3].split(", ").collect());
        assert_eq!(names.len(), defaults.len(), "{row}");
        for (name, default) in names.iter().zip(defaults) {
            let name = name.trim_matches('`');
            let kind = match cells[2] {
                "number, `drive` text" if name == "drive" => "text",
                "number, `drive` text" => "number",
                kind => kind,
            };
            table.push((name.to_owned(), kind, default.to_owned()));
        }
    }
    assert_eq!(table, declared, "every field, with its type and default, in the order declared");
}
