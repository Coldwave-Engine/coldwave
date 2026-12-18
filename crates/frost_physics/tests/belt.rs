//! `Collider.surface`: a belt. What lies on it is taken along at the speed it runs,
//! a body by its friction and a mover as by anything that carries it.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

fn number(value: f32) -> Value {
    Value::F32(value)
}

/// A floor from 0 to 480 with its top at 16, and on it a belt from 100 to 300 whose top
/// is at 24 and runs at `speed`.
fn belt(lab: &mut Lab, speed: f32) -> Entity {
    lab.wall((240.0, 8.0), (480.0, 16.0));
    let fields =
        [("Collider.w", number(200.0)), ("Collider.h", number(8.0)), ("Collider.surface", number(speed))];
    lab.spawn((200.0, 20.0), &["Collider"], &fields)
}

#[test]
fn a_belt_takes_a_crate_along_at_its_speed_and_leaves_it_at_its_end() {
    for speed in [60.0f32, -60.0] {
        let mut lab = Lab::new();
        belt(&mut lab, speed);
        let on = lab.crate_at((200.0, 32.0));
        lab.step(45);
        // Up to speed, and it has not turned over.
        assert!((lab.get(on, "Body.vx") - speed).abs() < 2.0, "{speed}: {}", lab.get(on, "Body.vx"));
        assert!((lab.place(on).1 - 32.0).abs() < 0.5, "{speed}: {:?}", lab.place(on));
        // Off the end it is on the floor, which runs nowhere, and stops there.
        lab.step(240);
        let (x, y) = lab.place(on);
        assert!(if speed > 0.0 { x > 300.0 } else { x < 100.0 }, "{speed}: {x}");
        assert!((y - 24.0).abs() < 0.5 && lab.get(on, "Body.vx").abs() < 1.0, "{speed}: {y}");
    }
    // A belt that stands still is a floor.
    let mut lab = Lab::new();
    belt(&mut lab, 0.0);
    let on = lab.crate_at((200.0, 32.0));
    lab.step(120);
    assert!((lab.place(on).0 - 200.0).abs() < 0.01, "{:?}", lab.place(on));
}

#[test]
fn a_mover_on_a_belt_is_taken_along_and_can_walk_against_it() {
    let mut lab = Lab::new();
    belt(&mut lab, 60.0);
    let hero = lab.mover((150.0, 40.0));
    // Standing: a unit a step, the belt's 60 a second, from the step it lands in.
    lab.walk(hero, 0.0, 30, &[], 0.0);
    assert!(lab.flag(hero, "Mover.grounded"));
    let from = lab.place(hero);
    lab.walk(hero, 0.0, 60, &[], 0.0);
    let to = lab.place(hero);
    assert!((to.0 - from.0 - 60.0).abs() < 0.01 && to.1 == from.1, "{from:?} to {to:?}");
    // Walking against it at its speed it stays where it is; faster, it gains ground.
    lab.walk(hero, -60.0, 60, &[], 0.0);
    assert!((lab.place(hero).0 - to.0).abs() < 0.01, "{:?}", lab.place(hero));
    lab.walk(hero, -90.0, 60, &[], 0.0);
    assert!((lab.place(hero).0 - (to.0 - 30.0)).abs() < 0.01, "{:?}", lab.place(hero));
    // Carried off the end, it steps down to the floor and stands still there.
    lab.walk(hero, 0.0, 300, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!(x > 300.0 && lab.flag(hero, "Mover.grounded"), "{x}, {y}");
    let rest = lab.place(hero);
    lab.walk(hero, 0.0, 30, &[], 0.0);
    assert_eq!(lab.place(hero), rest);
}

#[test]
fn a_belt_on_a_lift_carries_both_ways_at_once_and_a_wall_stops_what_it_carries() {
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    lab.wall((300.0, 100.0), (16.0, 200.0));
    let fields = [
        ("Collider.w", number(120.0)),
        ("Collider.h", number(8.0)),
        ("Collider.surface", number(30.0)),
        ("Body.kind", Value::Str("kinematic".into())),
        ("Body.vy", number(20.0)),
    ];
    let lift = lab.spawn((200.0, 40.0), &["Collider", "Body"], &fields);
    let hero = lab.mover((180.0, 60.0));
    lab.walk(hero, 0.0, 20, &[], 0.0);
    let from = (lab.place(hero), lab.place(lift));
    lab.walk(hero, 0.0, 60, &[], 0.0);
    let to = (lab.place(hero), lab.place(lift));
    assert!((to.0 .0 - from.0 .0 - 30.0).abs() < 0.05, "across with the belt: {from:?} to {to:?}");
    assert!(
        ((to.0 .1 - from.0 .1) - (to.1 .1 - from.1 .1)).abs() < 0.05,
        "up with the lift: {from:?} to {to:?}"
    );
    // The wall's face is at 292: the belt runs on under it and it goes no further.
    lab.walk(hero, 0.0, 240, &[], 0.0);
    assert!(lab.place(hero).0 < 292.0 - 5.9, "{:?}", lab.place(hero));
}

#[test]
fn a_one_way_belt_carries_what_stands_on_it_and_not_what_passes_up_through_it() {
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    let fields = [
        ("Collider.w", number(200.0)),
        ("Collider.h", number(4.0)),
        ("Collider.surface", number(60.0)),
        ("Collider.one_way", Value::Bool(true)),
    ];
    lab.spawn((200.0, 70.0), &["Collider"], &fields);
    // From the floor under it, a jump goes up through it: it is not taken along on
    // the way, and it is from the step it lands on it.
    let hero = lab.mover((150.0, 32.5));
    lab.walk(hero, 0.0, 10, &[], 0.0);
    let mut carried_from = None;
    for step in 0..90 {
        let before = lab.place(hero);
        lab.walk(hero, 0.0, 1, if step == 0 { &[0] } else { &[] }, 520.0);
        let now = lab.place(hero);
        let on_it = lab.flag(hero, "Mover.grounded") && now.1 > 80.0;
        match carried_from {
            None if on_it => carried_from = Some(step),
            None => assert_eq!(now.0, before.0, "step {step}: {before:?} to {now:?}"),
            Some(_) => assert!((now.0 - before.0 - 1.0).abs() < 0.01, "step {step}: {before:?} to {now:?}"),
        }
    }
    assert!(carried_from.is_some_and(|step| step > 10 && step < 80), "{carried_from:?}");
    assert!((lab.place(hero).1 - 88.0).abs() < 0.01, "{:?}", lab.place(hero));
}
