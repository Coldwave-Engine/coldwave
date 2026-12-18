//! 3D physics: what touched as events, and the simulation kept and put back.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::Value;
use lab3d::{pit, Lab};

fn ball(lab: &mut Lab, at: [f32; 3]) -> frost_core::Entity {
    let fields = [("Collider.shape", Value::Str("sphere".into())), ("Collider.w", Value::F32(0.5))];
    lab.spawn(at, &["Collider", "Body"], &fields)
}

#[test]
fn a_landing_is_one_contact_and_sleeping_on_the_floor_ends_nothing() {
    let mut lab = Lab::new();
    let floor = lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let falling = ball(&mut lab, [0.0, 2.0, 0.0]);
    let events = lab.events_over(400);
    let names: Vec<_> = events.iter().map(|(_, name, a, b)| (name.as_str(), *a, *b)).collect();
    assert_eq!(names, [("contact_enter", floor, falling)], "{events:?}");
    assert_eq!(lab.physics.awake(), 0, "it went to sleep, still touching");
    // Thrown up, it leaves the floor: that ends the contact, and landing again begins one.
    lab.set(falling, "Body.vy", Value::F32(5.0));
    let events = lab.events_over(200);
    let names: Vec<_> = events.iter().map(|(_, name, a, b)| (name.as_str(), *a, *b)).collect();
    assert_eq!(names, [("contact_exit", floor, falling), ("contact_enter", floor, falling)], "{events:?}");
}

#[test]
fn a_sensor_tells_what_goes_in_and_comes_out_and_stops_nothing() {
    let mut lab = Lab::new();
    let sensor = lab.wall([0.0, 2.0, 0.0], [2.0, 1.0, 2.0]);
    lab.set(sensor, "Collider.sensor", Value::Bool(true));
    let falling = ball(&mut lab, [0.0, 4.0, 0.0]);
    let events = lab.events_over(90);
    let names: Vec<_> = events.iter().map(|(_, name, a, b)| (name.as_str(), *a, *b)).collect();
    assert_eq!(names, [("sensor_enter", sensor, falling), ("sensor_exit", sensor, falling)], "{events:?}");
    assert!(lab.place(falling)[1] < 0.0, "it fell through");
}

#[test]
fn a_body_despawned_while_touching_ends_its_contact() {
    let mut lab = Lab::new();
    let floor = lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let resting = ball(&mut lab, [0.0, 0.3, 0.0]);
    let events = lab.events_over(10);
    assert_eq!(events.len(), 1, "{events:?}");
    lab.world.despawn(resting);
    lab.step(1);
    assert_eq!(lab.events(), [("contact_exit".to_owned(), floor, resting)]);
}

/// Takes a snapshot of `lab`, plays `after` steps (after `wake`), puts it back and plays
/// them again (after `wake` again): both runs' checksums.
fn kept_and_put_back(lab: &mut Lab, after: u32, wake: impl Fn(&mut Lab)) -> (Vec<u64>, Vec<u64>) {
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    wake(lab);
    let first = lab.sums(after);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    wake(lab);
    (first, lab.sums(after))
}

#[test]
fn a_falling_pile_put_back_goes_on_bit_for_bit() {
    let mut lab = Lab::new();
    pit(&mut lab, 200);
    lab.step(60);
    let (first, again) = kept_and_put_back(&mut lab, 120, |_| ());
    assert_eq!(first, again);
}

#[test]
fn a_sleeping_pile_put_back_and_woken_goes_on_bit_for_bit() {
    let mut lab = Lab::new();
    let boxes = pit(&mut lab, 200);
    let mut steps = 0;
    while lab.physics.awake() > 0 && steps < 3000 {
        lab.step(1);
        steps += 1;
    }
    assert_eq!(lab.physics.awake(), 0, "the pile slept after {steps} steps");
    let kick = |lab: &mut Lab| lab.set(boxes[3], "Body.vy", Value::F32(12.0));
    let (first, again) = kept_and_put_back(&mut lab, 150, kick);
    assert_eq!(first, again);
}

/// A snapshot put back into another game loaded from the same start, which has gone on
/// further, and into a fresh one: both go on as the first did.
#[test]
fn a_snapshot_put_back_into_another_simulation_of_the_game_goes_on_bit_for_bit() {
    let start = || {
        let mut lab = Lab::new();
        pit(&mut lab, 150);
        lab
    };
    let mut first = start();
    first.step(90);
    let (world, kept) = (first.world.clone(), first.physics.snapshot());
    let sums = first.sums(120);
    for ahead in [0, 300] {
        let mut other = start();
        other.step(ahead);
        other.world.clone_from(&world);
        other.physics.restore(&kept);
        assert_eq!(other.sums(120), sums, "into a game {ahead} steps in");
    }
}

#[test]
fn a_snapshot_from_before_a_body_was_made_or_removed_puts_the_bodies_back_too() {
    let mut lab = Lab::new();
    lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let doomed = ball(&mut lab, [0.0, 1.0, 0.0]);
    lab.step(20);
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    // Afterwards one body goes and two come.
    let change = |lab: &mut Lab| {
        lab.world.despawn(doomed);
        ball(lab, [1.0, 2.0, 0.0]);
        ball(lab, [-1.0, 2.0, 0.0]);
    };
    change(&mut lab);
    let first = lab.sums(100);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.physics.bodies(), 2, "the floor and the ball, as when it was kept");
    change(&mut lab);
    assert_eq!(lab.sums(100), first);
}
