//! Movers in 3D: a character a script walks, as 2D's `Mover` with a third side.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Entity, Value};
use lab3d::Lab;

/// A capsule of 0.6 by 1.8 metres, standing with its feet at `at`.
fn hero(lab: &mut Lab, at: [f32; 3]) -> Entity {
    let capsule = [
        ("Collider.shape", Value::Str("capsule".into())),
        ("Collider.w", Value::F32(0.6)),
        ("Collider.h", Value::F32(1.8)),
    ];
    lab.spawn([at[0], at[1] + 0.9, at[2]], &["Collider", "Mover"], &capsule)
}

/// A floor 40 metres square whose top is at 0.
fn floor(lab: &mut Lab) -> Entity {
    lab.wall([0.0, -0.5, 0.0], [40.0, 1.0, 40.0])
}

/// Walks `who` at `run` (x, z) for `steps`, with the script's own gravity, as 2D's lab does.
fn walk(lab: &mut Lab, who: &[Entity], run: [f32; 2], steps: u32) {
    for _ in 0..steps {
        for &mover in who {
            let vy = match lab.flag(mover, "Mover.grounded") {
                true => 0.0,
                false => (lab.get(mover, "Mover.vy") - 9.81 / 60.0).max(-30.0),
            };
            lab.set(mover, "Mover.vx", Value::F32(run[0]));
            lab.set(mover, "Mover.vy", Value::F32(vy));
            lab.set(mover, "Mover.vz", Value::F32(run[1]));
        }
        lab.step(1);
    }
}

#[test]
fn it_falls_stands_walks_and_a_wall_stops_it() {
    let mut lab = Lab::new();
    floor(&mut lab);
    lab.wall([5.0, 1.0, 0.0], [1.0, 2.0, 10.0]);
    let hero = hero(&mut lab, [0.0, 2.0, 0.0]);
    walk(&mut lab, &[hero], [0.0, 0.0], 90);
    assert!(lab.flag(hero, "Mover.grounded"));
    let [x, y, z] = lab.place(hero);
    assert!(x.abs() < 1e-3 && (y - 0.9).abs() < 0.05 && z.abs() < 1e-3, "on the floor: {x} {y} {z}");
    walk(&mut lab, &[hero], [0.0, 2.0], 60);
    assert!((lab.place(hero)[2] - 2.0).abs() < 0.05, "a second at 2 a second towards the viewer");
    assert!((lab.get(hero, "Mover.vz") - 2.0).abs() < 1e-3, "nothing took its speed");
    walk(&mut lab, &[hero], [3.0, 0.0], 120);
    assert!((lab.place(hero)[0] - (4.5 - 0.3)).abs() < 0.05, "against the wall, half a capsule off");
    assert!(lab.get(hero, "Mover.vx").abs() < 0.05, "the wall took its speed");
}

/// (1) The lift: standing on a kinematic body, a mover is carried by it, up, down and
/// across, keeps its footing when it stops, and is carried round a turning one without
/// being turned itself.
#[test]
fn a_lift_carries_it_up_down_and_across_and_a_turning_one_carries_it_round() {
    let mut lab = Lab::new();
    floor(&mut lab);
    let lift = lab.spawn(
        [0.0, 0.25, 0.0],
        &["Collider", "Body"],
        &[
            ("Collider.w", Value::F32(4.0)),
            ("Collider.h", Value::F32(0.5)),
            ("Collider.d", Value::F32(4.0)),
            ("Body.kind", Value::Str("kinematic".into())),
        ],
    );
    let hero = hero(&mut lab, [0.0, 0.6, 0.0]);
    walk(&mut lab, &[hero], [0.0, 0.0], 30);
    let stood = lab.place(hero)[1];
    for (vx, vy) in [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (0.0, 0.0)] {
        lab.set(lift, "Body.vx", Value::F32(vx));
        lab.set(lift, "Body.vy", Value::F32(vy));
        walk(&mut lab, &[hero], [0.0, 0.0], 30);
        let feet = lab.place(hero)[1] - 0.9;
        let top = lab.place(lift)[1] + 0.25;
        assert!(lab.flag(hero, "Mover.grounded"), "it keeps its footing at {vx} {vy}");
        assert!((feet - top).abs() < 0.06, "its feet on the lift's top: {feet} {top}");
    }
    assert!((lab.place(hero)[0] - lab.place(lift)[0]).abs() < 0.05, "carried across with it");
    assert!((lab.place(hero)[1] - stood).abs() < 0.06, "back where it stood after up and down");
    // A turntable a quarter turn a second, the mover a metre from its middle: carried
    // round with it, and its own turn left as it was.
    lab.set(lift, "Body.vx", Value::F32(0.0));
    lab.set(lift, "Body.spin_y", Value::F32(90.0));
    lab.set(hero, "Transform.x", Value::F32(lab.place(lift)[0] + 1.0));
    walk(&mut lab, &[hero], [0.0, 0.0], 60);
    let [x, _, z] = lab.place(hero);
    let middle = lab.place(lift);
    let reach = ((x - middle[0]).powi(2) + (z - middle[2]).powi(2)).sqrt();
    assert!((reach - 1.0).abs() < 0.1 && z - middle[2] < -0.8, "a quarter round, still a metre out: {x} {z}");
    assert_eq!(lab.get(hero, "Transform.qw"), 1.0, "a platform never turns a mover");
}

/// (2) Two movers meeting pass through each other, as in 2D.
#[test]
fn two_movers_pass_through_each_other() {
    let mut lab = Lab::new();
    floor(&mut lab);
    let (one, two) = (hero(&mut lab, [0.0, 0.0, 0.0]), hero(&mut lab, [2.0, 0.0, 0.0]));
    walk(&mut lab, &[one, two], [0.0, 0.0], 20);
    for _ in 0..90 {
        lab.set(two, "Mover.vx", Value::F32(0.0));
        walk(&mut lab, &[one], [2.0, 0.0], 1);
    }
    assert!(lab.place(one)[0] > 2.5 && (lab.place(two)[0] - 2.0).abs() < 1e-3, "{:?}", lab.place(one));
}

/// (3) A crouch and a teleport: the capsule a script gives a mover is its shape from that
/// step, or the step says there is no room; a place a script writes is where it is.
#[test]
fn a_new_capsule_fits_or_is_refused_and_a_place_written_is_where_it_is() {
    let mut lab = Lab::new();
    floor(&mut lab);
    // A low roof from x = 3 on, its underside 1.2 metres up.
    lab.wall([6.0, 1.7, 0.0], [6.0, 1.0, 6.0]);
    let hero = hero(&mut lab, [0.0, 0.0, 0.0]);
    walk(&mut lab, &[hero], [0.0, 0.0], 20);
    walk(&mut lab, &[hero], [2.0, 0.0], 90);
    assert!(lab.place(hero)[0] < 2.8, "standing, it cannot go under: {:?}", lab.place(hero));
    // Crouched to 1 metre, it walks under.
    lab.set(hero, "Collider.h", Value::F32(1.0));
    walk(&mut lab, &[hero], [2.0, 0.0], 60);
    assert!(lab.place(hero)[0] > 4.0, "crouched, it goes under: {:?}", lab.place(hero));
    // Standing up under the roof does not fit: the step says so, and it stays crouched.
    lab.set(hero, "Collider.h", Value::F32(1.8));
    let said = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err().to_string();
    assert!(said.contains("does not fit"), "{said}");
    lab.set(hero, "Collider.h", Value::F32(1.0));
    lab.step(1);
    // A place written is where it is, that step.
    lab.set(hero, "Transform.x", Value::F32(-8.0));
    lab.set(hero, "Transform.z", Value::F32(3.0));
    walk(&mut lab, &[hero], [0.0, 0.0], 1);
    let [x, _, z] = lab.place(hero);
    assert!((x + 8.0).abs() < 1e-3 && (z - 3.0).abs() < 1e-3, "{x} {z}");
}

#[test]
fn it_says_what_it_stands_on_is_seen_by_a_sensor_and_sends_no_contact() {
    let mut lab = Lab::new();
    let ground = floor(&mut lab);
    let sensor = lab.spawn([3.0, 1.0, 0.0], &["Collider"], &[("Collider.sensor", Value::Bool(true))]);
    let hero = hero(&mut lab, [0.0, 0.0, 0.0]);
    walk(&mut lab, &[hero], [0.0, 0.0], 20);
    assert_eq!(lab.physics.queries().ground(hero), Some(ground));
    let (mut contacts, mut entered) = (0, Vec::new());
    for _ in 0..120 {
        walk(&mut lab, &[hero], [2.0, 0.0], 1);
        let events = lab.events();
        contacts += events.iter().filter(|(name, ..)| name == "contact_enter").count();
        entered.extend(events.iter().filter(|(name, ..)| name == "sensor_enter").map(|&(_, a, b)| (a, b)));
    }
    assert_eq!(contacts, 0, "a mover sends no contact, as in 2D");
    assert_eq!(entered, [(sensor, hero)], "the sensor sees it come");
}

/// A mover walking off a lift that goes up and across, pushing a crate: kept and put back,
/// into the same simulation and into a fresh one of the same start, it goes on bit for bit.
#[test]
fn a_mover_kept_and_put_back_goes_on_bit_for_bit() {
    let start = || {
        let mut lab = Lab::new();
        floor(&mut lab);
        let lift = lab.spawn(
            [0.0, 0.25, 0.0],
            &["Collider", "Body"],
            &[
                ("Collider.w", Value::F32(4.0)),
                ("Collider.h", Value::F32(0.5)),
                ("Collider.d", Value::F32(4.0)),
                ("Body.kind", Value::Str("kinematic".into())),
                ("Body.vx", Value::F32(0.5)),
                ("Body.vy", Value::F32(0.3)),
            ],
        );
        lab.spawn([3.0, 2.0, 0.0], &["Collider", "Body"], &[]);
        let hero = hero(&mut lab, [0.0, 0.6, 0.0]);
        lab.set(hero, "Mover.vx", Value::F32(1.5));
        lab.set(hero, "Mover.vz", Value::F32(0.2));
        (lab, lift)
    };
    let (mut first, _) = start();
    first.step(40);
    let (world, kept) = (first.world.clone(), first.physics.snapshot());
    let sums = first.sums(120);
    first.world.clone_from(&world);
    first.physics.restore(&kept);
    assert_eq!(first.sums(120), sums, "into the same simulation");
    let (mut other, _) = start();
    other.step(7);
    other.world.clone_from(&world);
    other.physics.restore(&kept);
    assert_eq!(other.sums(120), sums, "into another of the same start");
}

/// A dense box of 0.8 metres, as 2D's `heavy`.
fn heavy(lab: &mut Lab, at: [f32; 3], density: f32) -> Entity {
    lab.spawn(
        at,
        &["Collider", "Body"],
        &[
            ("Collider.w", Value::F32(0.8)),
            ("Collider.h", Value::F32(0.8)),
            ("Collider.d", Value::F32(0.8)),
            ("Collider.density", Value::F32(density)),
        ],
    )
}

/// 2D's `a_body_thrown_at_a_mover_pushes_it_along_but_not_into_a_wall`, in 3D.
#[test]
fn a_body_thrown_at_a_mover_pushes_it_along_but_not_into_a_wall() {
    let mut lab = Lab::new();
    floor(&mut lab);
    lab.wall([5.0, 2.0, 0.0], [0.5, 4.0, 6.0]);
    let hero = hero(&mut lab, [2.0, 0.0, 0.0]);
    let thrown = heavy(&mut lab, [-1.0, 0.4, 0.0], 20.0);
    lab.set(thrown, "Body.vx", Value::F32(8.0));
    let mut furthest = 2.0_f32;
    for step in 0..240 {
        walk(&mut lab, &[hero], [0.0, 0.0], 1);
        let at = lab.place(hero);
        furthest = furthest.max(at[0]);
        // The wall's face is at 4.75 and the mover is 0.3 from its middle to its side.
        assert!(at[0] <= 4.451 && (at[1] - 0.9).abs() < 0.02, "step {step}: mover at {at:?}");
    }
    assert!(furthest > 2.6, "the crate pushed it along the floor, as far as {furthest}");
    assert!(lab.place(thrown)[0] < lab.place(hero)[0] - 0.69, "and the crate is not in it");
}

/// 2D's `a_crate_that_falls_on_a_standing_mover_stays_on_its_head_...`, in 3D.
#[test]
fn a_crate_that_falls_on_a_standing_mover_stays_on_its_head_and_the_mover_on_the_floor() {
    for from in [3.0, 6.0, 12.0] {
        let mut lab = Lab::new();
        floor(&mut lab);
        let hero = hero(&mut lab, [0.0, 0.0, 0.0]);
        walk(&mut lab, &[hero], [0.0, 0.0], 10);
        let above = heavy(&mut lab, [0.0, from, 0.0], 1.0);
        for step in 0..300 {
            walk(&mut lab, &[hero], [0.0, 0.0], 1);
            let at = lab.place(hero);
            assert!((at[1] - 0.9).abs() < 0.02 && at[0].abs() < 0.01, "{from} {step}: {at:?}");
            assert!(!lab.flag(hero, "Mover.crushed"), "{from} {step}: a crate does not crush");
        }
        // On its head, which is at 1.8, with the crate's middle 0.4 above it.
        let [x, y, _] = lab.place(above);
        assert!(x.abs() < 0.3 && (y - 2.2).abs() < 0.05, "{from}: crate at {x} {y}");
    }
}

/// 2D's `it_pushes_a_box_...`: walking into a crate pushes it, by `push` as a density.
#[test]
fn walking_into_a_crate_pushes_it_and_push_0_does_not() {
    for (push, moves) in [(1.0, true), (0.0, false)] {
        let mut lab = Lab::new();
        floor(&mut lab);
        let hero = hero(&mut lab, [0.0, 0.0, 0.0]);
        lab.set(hero, "Mover.push", Value::F32(push));
        let boxed = heavy(&mut lab, [1.5, 0.4, 0.0], 1.0);
        walk(&mut lab, &[hero], [2.0, 0.0], 180);
        let x = lab.place(boxed)[0];
        assert_eq!(x > 2.5, moves, "push {push}: crate at {x}");
    }
}
