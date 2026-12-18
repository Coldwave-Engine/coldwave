//! `Mover.step`: a mover on the ground walks up onto a ledge no higher than that,
//! where without it the ledge is a wall.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

/// A floor with its top at 16 and a block on it from 200 to 400 whose top is `high`
/// above the floor; a mover at 150 that steps `step` high, standing.
fn room(high: f32, step: f32) -> (Lab, Entity) {
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    lab.wall((300.0, 16.0 + high / 2.0), (200.0, high));
    let hero = lab.mover((150.0, 32.5));
    lab.set(hero, "Mover.step", Value::F32(step));
    lab.walk(hero, 0.0, 10, &[], 0.0);
    assert_eq!(lab.place(hero), (150.0, 32.0));
    (lab, hero)
}

#[test]
fn a_ledge_no_higher_than_its_step_is_walked_up_and_a_higher_one_is_a_wall() {
    // Up: its feet end on the block, and it never stopped or jumped ahead on the way.
    let (mut lab, hero) = room(6.0, 8.0);
    let mut last = lab.place(hero);
    for _ in 0..60 {
        lab.walk(hero, 90.0, 1, &[], 0.0);
        let now = lab.place(hero);
        assert!(now.0 - last.0 > 1.0 && now.0 - last.0 < 3.6, "{last:?} to {now:?}");
        assert!(now.1 >= last.1 - 0.01 && lab.flag(hero, "Mover.grounded"), "{last:?} to {now:?}");
        assert_eq!(lab.get(hero, "Mover.vx"), 90.0);
        last = now;
    }
    assert!(last.0 > 230.0 && (last.1 - 38.0).abs() < 0.01, "{last:?}");
    // And down again off its far end, as off any ledge.
    lab.walk(hero, -90.0, 80, &[], 0.0);
    assert!((lab.place(hero).1 - 32.0).abs() < 0.01, "{:?}", lab.place(hero));

    // A ledge higher than its foot is round, which it meets with its side.
    let (mut lab, hero) = room(12.0, 14.0);
    lab.walk(hero, 90.0, 60, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!(x > 230.0 && (y - 44.0).abs() < 0.01, "{x}, {y}");

    // Without a step, and with one that is too low, the block stops it.
    for (high, step) in [(6.0, 0.0), (12.0, 8.0)] {
        let (mut lab, hero) = room(high, step);
        lab.walk(hero, 90.0, 60, &[], 0.0);
        let (x, y) = lab.place(hero);
        assert!(x < 192.6 && (y - 32.0).abs() < 0.01, "{high}, {step}: {x}, {y}");
        assert_eq!(lab.get(hero, "Mover.vx"), 0.0, "{high}, {step}");
    }
}

#[test]
fn stairs_are_walked_up_at_a_walk() {
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    // Five stairs, each 6 high and 16 deep, from 200.
    for stair in 0..5 {
        let (left, high) = (200.0 + 16.0 * stair as f32, 6.0 * (stair + 1) as f32);
        lab.wall(((left + 480.0) / 2.0, 16.0 + high / 2.0), (480.0 - left, high));
    }
    let hero = lab.mover((150.0, 32.5));
    lab.set(hero, "Mover.step", Value::F32(8.0));
    lab.walk(hero, 90.0, 100, &[], 0.0);
    let (x, y) = lab.place(hero);
    // 100 steps at 90 is 150 across; the corners cost it a little.
    assert!(x > 290.0 && (y - 62.0).abs() < 0.01, "{x}, {y}");
}

#[test]
fn it_steps_only_where_it_fits_and_only_from_the_ground() {
    // A ceiling over the block that leaves no room for the mover on it.
    let (mut lab, hero) = room(6.0, 8.0);
    lab.wall((300.0, 22.0 + 30.0 + 50.0), (200.0, 100.0));
    lab.walk(hero, 90.0, 60, &[], 0.0);
    assert!(lab.place(hero).0 < 192.6, "{:?}", lab.place(hero));

    // In the air beside it, it is not lifted onto it: it comes down first.
    let (mut lab, hero) = room(6.0, 8.0);
    lab.set(hero, "Transform.x", Value::F32(190.0));
    lab.set(hero, "Transform.y", Value::F32(35.0));
    lab.set(hero, "Mover.vx", Value::F32(90.0));
    lab.set(hero, "Mover.vy", Value::F32(-60.0));
    lab.step(1);
    assert!(lab.place(hero).1 < 35.0, "{:?}", lab.place(hero));

    // A crate that low is pushed, not climbed.
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    let low = [("Collider.w", Value::F32(16.0)), ("Collider.h", Value::F32(6.0))];
    let pushed = lab.spawn((200.0, 19.0), &["Collider", "Body"], &low);
    let hero = lab.mover((150.0, 32.5));
    lab.set(hero, "Mover.step", Value::F32(8.0));
    lab.walk(hero, 90.0, 90, &[], 0.0);
    assert!(lab.place(pushed).0 > 230.0 && (lab.place(hero).1 - 32.0).abs() < 0.01, "{:?}", lab.place(hero));
}

#[test]
fn a_kerb_no_deeper_than_its_step_is_walked_down_and_a_deeper_one_is_a_fall() {
    // Off the block's left end, down to the floor: 6 down with a step of 8 it has the
    // ground under it all the way; with no step, or 12 down, it is in the air a while.
    for (high, step, walked) in [(6.0, 8.0, true), (6.0, 0.0, false), (12.0, 8.0, false)] {
        let (mut lab, hero) = room(high, step);
        lab.set(hero, "Transform.x", Value::F32(230.0));
        lab.set(hero, "Transform.y", Value::F32(32.5 + high));
        lab.walk(hero, 0.0, 10, &[], 0.0);
        let mut most = 0.0f32;
        for _ in 0..40 {
            lab.walk(hero, -90.0, 1, &[], 0.0);
            most = most.max(lab.get(hero, "Mover.air"));
        }
        let (x, y) = lab.place(hero);
        assert!(x < 185.0 && (y - 32.0).abs() < 0.01, "{high}, {step}: {x}, {y}");
        assert_eq!(most == 0.0, walked, "{high}, {step}: in the air for {most}");
    }
}

#[test]
fn air_is_how_long_it_has_been_off_the_ground() {
    let (mut lab, hero) = room(6.0, 0.0);
    assert_eq!(lab.get(hero, "Mover.air"), 0.0);
    lab.walk(hero, 0.0, 1, &[0], 300.0);
    let mut last = 0.0;
    for step in 1..=20 {
        lab.walk(hero, 0.0, 1, &[], 0.0);
        let air = lab.get(hero, "Mover.air");
        assert!((air - (step + 1) as f32 / 60.0).abs() < 1e-4 || air == 0.0, "step {step}: {air}");
        assert!(air > last || air == 0.0, "step {step}: {air} after {last}");
        last = air;
    }
    lab.walk(hero, 0.0, 60, &[], 0.0);
    assert!(lab.flag(hero, "Mover.grounded"));
    assert_eq!(lab.get(hero, "Mover.air"), 0.0);
}
