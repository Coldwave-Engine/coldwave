//! A mover and what presses on it: nothing takes it through what does not move, and a
//! dynamic body that cannot push it aside is held off it.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

/// A floor with its top at 16, as a box or as a row of tiles.
fn floor(lab: &mut Lab, tiles: bool) {
    if tiles {
        lab.tiles((0.0, 0.0), "##############################");
    } else {
        lab.wall((240.0, 8.0), (480.0, 16.0));
    }
}

fn heavy(lab: &mut Lab, at: (f32, f32), density: f32) -> Entity {
    lab.spawn(at, &["Collider", "Body"], &[("Collider.density", Value::F32(density))])
}

#[test]
fn a_crate_that_falls_on_a_standing_mover_stays_on_its_head_and_the_mover_on_the_floor() {
    // The outside report's scene: a crate let go over a mover drove it through the
    // floor and out of the world.
    for tiles in [false, true] {
        for from in [70.0, 230.0, 300.0, 900.0] {
            let mut lab = Lab::new();
            floor(&mut lab, tiles);
            let hero = lab.mover((100.0, 32.0));
            let above = lab.crate_at((100.0, from));
            for step in 0..400 {
                lab.step(1);
                let at = lab.place(hero);
                assert!((at.1 - 32.0).abs() < 0.01 && at.0 == 100.0, "{tiles} {from} {step}: {at:?}");
                assert!(!lab.flag(hero, "Mover.crushed"), "{tiles} {from} {step}: a crate does not crush");
                assert!(lab.flag(hero, "Mover.grounded") || step == 0, "{tiles} {from} {step}");
            }
            // On its head, which is at 48, to a tenth of a unit, and going nowhere.
            let (x, y) = lab.place(above);
            assert!((x - 100.0).abs() < 0.5 && (y - 56.0).abs() < 0.15, "{tiles} {from}: crate at {x} {y}");
            lab.step(60);
            assert_eq!(lab.place(above), (x, y), "{tiles} {from}: it lies still");
        }
    }
}

#[test]
fn no_weight_on_its_head_takes_a_mover_into_the_floor() {
    let mut lab = Lab::new();
    floor(&mut lab, false);
    let hero = lab.mover((100.0, 32.0));
    let mut pile = Vec::new();
    for row in 0..6 {
        pile.push(heavy(&mut lab, (100.0, 80.0 + 30.0 * row as f32), 50.0));
    }
    for step in 0..600 {
        lab.step(1);
        let at = lab.place(hero);
        // It may be pushed along the floor by what slides off it; never into it.
        assert!((at.1 - 32.0).abs() < 0.2, "step {step}: mover at {at:?}");
    }
    // And the pile came down round it: no crate has its middle in the mover.
    let hero = lab.place(hero);
    for body in pile {
        let (x, y) = lab.place(body);
        assert!(y > 48.0 || (x - hero.0).abs() > 8.0, "a crate at {x} {y}, the mover at {hero:?}");
    }
}

#[test]
fn a_crate_that_lands_on_the_edge_of_its_head_tips_off_and_one_it_walks_from_under_falls() {
    let mut lab = Lab::new();
    floor(&mut lab, false);
    let hero = lab.mover((100.0, 32.0));
    let edge = lab.crate_at((110.0, 80.0));
    lab.step(240);
    let (x, y) = lab.place(edge);
    assert!(x > 115.0 && (23.5..24.5).contains(&y), "the crate went off its head to the floor: {x} {y}");
    // It pushed the mover aside on its way, along the floor.
    let at = lab.place(hero);
    assert!(at.0 < 100.0 && (at.1 - 32.0).abs() < 0.01, "mover at {at:?}");

    // One that lies still on its head, long enough to sleep, falls when the mover goes.
    let mut lab = Lab::new();
    floor(&mut lab, false);
    let hero = lab.mover((100.0, 32.0));
    let above = lab.crate_at((100.0, 60.0));
    lab.step(300);
    assert!((lab.place(above).1 - 56.0).abs() < 0.15);
    lab.walk(hero, 120.0, 90, &[], 0.0);
    let (x, y) = lab.place(above);
    assert!(lab.place(hero).0 > 250.0 && (23.5..24.5).contains(&y), "the crate fell to the floor: {x} {y}");
}

#[test]
fn a_body_thrown_at_a_mover_pushes_it_along_but_not_into_a_wall() {
    let mut lab = Lab::new();
    floor(&mut lab, false);
    lab.wall((200.0, 60.0), (16.0, 120.0));
    let hero = lab.mover((120.0, 32.0));
    let thrown = heavy(&mut lab, (40.0, 30.0), 20.0);
    lab.set(thrown, "Body.vx", Value::F32(600.0));
    let mut furthest = 120.0_f32;
    for step in 0..240 {
        lab.step(1);
        let at = lab.place(hero);
        furthest = furthest.max(at.0);
        // The wall's face is at 192 and the mover is 8 from its middle to its side.
        assert!(at.0 <= 184.01 && (at.1 - 32.0).abs() < 0.01, "step {step}: mover at {at:?}");
    }
    assert!(furthest > 150.0, "the crate pushed it along the floor, as far as {furthest}");
    assert!(lab.place(thrown).0 < lab.place(hero).0 - 15.5, "and the crate is not in it");
}

#[test]
fn a_mover_on_a_dynamic_body_is_not_pushed_through_it_by_what_lands_on_its_head() {
    let mut lab = Lab::new();
    floor(&mut lab, false);
    let slab = lab.spawn(
        (100.0, 24.0),
        &["Collider", "Body"],
        &[("Collider.w", Value::F32(64.0)), ("Collider.h", Value::F32(16.0))],
    );
    lab.step(30);
    let top = lab.place(slab).1 + 8.0;
    let hero = lab.mover((100.0, top + 16.0));
    heavy(&mut lab, (100.0, 200.0), 20.0);
    for step in 0..300 {
        lab.walk(hero, 0.0, 1, &[], 0.0);
        let feet = lab.place(hero).1 - 16.0;
        let top = lab.place(slab).1 + 8.0;
        assert!((feet - top).abs() < 0.2, "step {step}: feet {feet}, the slab's top {top}");
    }
}

/// The steps on which `crushed` was read true, from the first to the last, and how many.
fn crushed_span(
    lab: &mut Lab,
    hero: Entity,
    steps: u32,
    mut every: impl FnMut(&Lab, u32),
) -> (u32, u32, u32) {
    let (mut first, mut last, mut count) = (u32::MAX, 0, 0);
    for step in 0..steps {
        lab.step(1);
        every(lab, step);
        if lab.flag(hero, "Mover.crushed") {
            (first, last, count) = (first.min(step), step, count + 1);
        }
    }
    (first, last, count)
}

#[test]
fn crushed_is_true_in_every_step_of_a_crush_with_no_script_and_false_after() {
    // The outside report's two scenes, in which no script runs: a ram that pushes a
    // standing mover against a wall and goes on through it, and a lift that comes down
    // on one that stands on the floor. `crushed` was true for two steps of the first.
    let capsule = [
        ("Collider.shape", Value::Str("capsule".into())),
        ("Collider.w", Value::F32(10.0)),
        ("Collider.h", Value::F32(20.0)),
    ];
    let kinematic = |lab: &mut Lab, at, size: (f32, f32), speed: (f32, f32)| {
        let fields = [
            ("Collider.w", Value::F32(size.0)),
            ("Collider.h", Value::F32(size.1)),
            ("Body.kind", Value::Str("kinematic".into())),
            ("Body.vx", Value::F32(speed.0)),
            ("Body.vy", Value::F32(speed.1)),
        ];
        lab.spawn(at, &["Collider", "Body"], &fields)
    };

    let mut lab = Lab::new();
    floor(&mut lab, false);
    lab.wall((200.0, 60.0), (16.0, 100.0));
    let hero = lab.spawn((100.0, 26.0), &["Collider", "Mover"], &capsule);
    let ram = kinematic(&mut lab, (40.0, 30.0), (16.0, 28.0), (120.0, 0.0));
    let (first, last, count) = crushed_span(&mut lab, hero, 150, |lab, step| {
        let (x, y) = lab.place(hero);
        // The wall's face is at 192 and the mover is 5 from its middle to its side.
        assert!(x < 187.2 && (y - 26.0).abs() < 0.01, "step {step}: {x}, {y}");
    });
    // It is caught when the ram's face, 8 ahead of its middle, is 10 from the wall: the
    // ram at 174. The ram goes 2 a step, and it is said within two steps of that.
    let caught = lab.place(ram).0 - 2.0 * (149 - first) as f32;
    assert!((174.0..=178.5).contains(&caught), "first crushed with the ram at {caught}");
    assert_eq!(count, last - first + 1, "without a break from {first} to {last}");
    // The ram is 16 thick and goes 2 a step: some eight steps to go over its middle.
    assert!((8..=14).contains(&count), "{count} steps");
    assert!(!lab.flag(hero, "Mover.crushed"), "and it is free once the ram has gone through the wall");

    let mut lab = Lab::new();
    floor(&mut lab, false);
    let hero = lab.spawn((100.0, 26.0), &["Collider", "Mover"], &capsule);
    kinematic(&mut lab, (100.0, 80.0), (40.0, 8.0), (0.0, -40.0));
    let (first, last, count) = crushed_span(&mut lab, hero, 150, |lab, step| {
        // It stays on the floor while the lift goes through it. Once the lift's top is
        // under its middle it is no longer in the lift but on it: 4 up, and down with it.
        let y = lab.place(hero).1;
        assert!(y > 25.8 && y < 30.1 && (step > 90 || (y - 26.0).abs() < 0.01), "step {step}: {y}");
    });
    // The lift's underside meets its head, at 36, after 60 steps; it is 8 thick and the
    // mover 20 tall, and it goes two thirds of a unit a step: it is crushed until the
    // lift's top is under its middle, some 34 steps.
    assert!((58..=63).contains(&first), "first crushed at step {first}");
    assert_eq!(count, last - first + 1, "without a break from {first} to {last}");
    assert!((30..=44).contains(&count), "{count} steps");
    assert!(!lab.flag(hero, "Mover.crushed") && lab.flag(hero, "Mover.grounded"));
    assert!((lab.place(hero).1 - 26.0).abs() < 0.001, "back on the floor: {:?}", lab.place(hero));
}
