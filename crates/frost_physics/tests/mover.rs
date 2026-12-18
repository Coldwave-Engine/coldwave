//! The character mover: walking, slopes, one-way platforms, boxes in the way.

mod lab;

use frost_core::Value;
use lab::Lab;

/// A static triangle: a ramp from `(x, 16)` up to the right, `run` long and `rise` high.
fn ramp(lab: &mut Lab, x: f32, run: f32, rise: f32) {
    let points = format!("0,0 {run},0 {run},{rise}");
    let fields = [("Collider.shape", Value::Str("polygon".into())), ("Collider.points", Value::Str(points))];
    lab.spawn((x, 16.0), &["Collider"], &fields);
}

#[test]
fn it_falls_to_the_floor_stands_and_walks_at_the_speed_it_asks_for() {
    let mut lab = Lab::new();
    lab.tiles(
        (0.0, 0.0),
        "#........................#\n#........................#\n##########################",
    );
    let hero = lab.mover((40.0, 80.0));
    lab.walk(hero, 0.0, 60, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!(lab.flag(hero, "Mover.grounded"));
    assert!((x, (y - 32.0).abs() < 0.3) == (40.0, true), "standing on the floor's top at 16: {x} {y}");
    lab.walk(hero, 120.0, 60, &[], 0.0);
    let (after, height) = lab.place(hero);
    assert!((after - x - 120.0).abs() < 0.5, "a second at 120 over thirteen tile seams: {}", after - x);
    assert!((height - y).abs() < 0.05, "and level: {y} to {height}");
    assert_eq!(lab.get(hero, "Mover.vx"), 120.0, "nothing took its speed");

    // The wall stops it and takes the speed.
    lab.walk(hero, 120.0, 180, &[], 0.0);
    let (x, _) = lab.place(hero);
    assert!((x - (400.0 - 8.0)).abs() < 0.3, "against the wall at 400, half a capsule away: {x}");
    lab.step(1);
    assert_eq!(lab.get(hero, "Mover.vx"), 0.0);
    assert!(lab.flag(hero, "Mover.grounded"));
}

#[test]
fn it_jumps_and_comes_down_and_a_ceiling_stops_the_rise() {
    let mut lab = Lab::new();
    lab.tiles((0.0, 0.0), "....####\n........\n........\n........\n........\n########");
    let hero = lab.mover((24.0, 32.0));
    lab.walk(hero, 0.0, 10, &[], 0.0);
    let (mut highest, mut in_the_air) = (0.0_f32, 0);
    for step in 0..80 {
        lab.walk(hero, 0.0, 1, &[0], 420.0 * f32::from(u8::from(step == 0)));
        highest = highest.max(lab.place(hero).1);
        in_the_air += u32::from(!lab.flag(hero, "Mover.grounded"));
    }
    // Up and down again takes 0.7 seconds: 42 steps.
    assert!((40..=44).contains(&in_the_air), "{in_the_air}");
    // 420 a second against 1200 a second squared rises 73.5; no ceiling is over x = 24.
    assert!((highest - 32.0 - 73.5).abs() < 6.0, "{highest}");
    assert!((lab.place(hero).1 - 32.0).abs() < 0.3);

    // Under the ceiling, whose underside is at 80, the head stops at it.
    lab.set(hero, "Transform.x", Value::F32(96.0));
    lab.walk(hero, 0.0, 5, &[], 0.0);
    let mut highest: f32 = 0.0;
    for step in 0..60 {
        lab.walk(hero, 0.0, 1, &[0], 420.0 * f32::from(u8::from(step == 0)));
        highest = highest.max(lab.place(hero).1);
    }
    assert!((highest - 64.0).abs() < 0.5, "the capsule is 32 tall: {highest}");
    assert!(lab.flag(hero, "Mover.grounded"));
}

#[test]
fn it_walks_up_and_down_a_slope_at_full_speed_and_stands_still_on_it() {
    let mut lab = Lab::new();
    lab.wall((300.0, 8.0), (600.0, 16.0));
    // 30 degrees: 173.2 along for 100 up, then a flat top.
    ramp(&mut lab, 200.0, 173.2, 100.0);
    lab.wall((473.2, 66.0), (200.0, 100.0));
    let hero = lab.mover((100.0, 33.0));
    lab.walk(hero, 120.0, 120, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!((x - 340.0).abs() < 2.0, "two seconds at 120 from 100, slope or not: {x}");
    assert!(y > 80.0 && lab.flag(hero, "Mover.grounded"), "on the slope: {y}");

    // Standing: not one unit of creep in two seconds.
    lab.walk(hero, 0.0, 120, &[], 0.0);
    let stood = lab.place(hero);
    assert!((stood.0 - x).abs() < 0.05 && (stood.1 - y).abs() < 0.3, "{x} {y} to {stood:?}");

    // Down again, without leaving the ground on the way.
    for _ in 0..100 {
        lab.walk(hero, -120.0, 1, &[], 0.0);
        assert!(lab.flag(hero, "Mover.grounded"), "at {:?}", lab.place(hero));
    }
    let (x, y) = lab.place(hero);
    assert!((x - 140.0).abs() < 2.0 && (y - 32.0).abs() < 0.5, "back on the floor: {x} {y}");
}

#[test]
fn a_slope_steeper_than_its_limit_is_a_wall() {
    let mut lab = Lab::new();
    lab.wall((300.0, 8.0), (600.0, 16.0));
    // 60 degrees, against the default limit of 50.
    ramp(&mut lab, 200.0, 100.0, 173.2);
    let hero = lab.mover((100.0, 33.0));
    lab.walk(hero, 120.0, 180, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!(x < 215.0 && y < 40.0, "it did not climb: {x} {y}");
    assert!(lab.flag(hero, "Mover.grounded"));

    // With a limit of 70 the same slope is ground.
    lab.set(hero, "Mover.slope", Value::F32(70.0));
    lab.walk(hero, 120.0, 30, &[], 0.0);
    assert!(lab.place(hero).1 > 60.0, "{:?}", lab.place(hero));
}

#[test]
fn a_one_way_platform_lets_it_up_holds_it_and_lets_it_drop() {
    let mut lab = Lab::new();
    lab.tiles((0.0, 0.0), "........\n..----..\n........\n........\n........\n########");
    let hero = lab.mover((64.0, 32.0));
    lab.walk(hero, 0.0, 10, &[], 0.0);
    // The platform's top is at 80. Walking under it is not stopped by it.
    lab.walk(hero, -60.0, 30, &[], 0.0);
    lab.walk(hero, 60.0, 30, &[], 0.0);
    assert!((lab.place(hero).0 - 64.0).abs() < 0.5);
    // A jump of 520 rises 112: through the platform and onto it.
    lab.walk(hero, 0.0, 90, &[0], 520.0);
    let (_, y) = lab.place(hero);
    assert!((y - 96.0).abs() < 0.5 && lab.flag(hero, "Mover.grounded"), "standing on it: {y}");
    lab.walk(hero, 30.0, 30, &[], 0.0);
    assert!((lab.place(hero).1 - 96.0).abs() < 0.5, "and walking along it");

    // Asking to drop falls through it, to the floor.
    lab.set(hero, "Mover.drop", Value::Bool(true));
    lab.walk(hero, 0.0, 20, &[], 0.0);
    lab.set(hero, "Mover.drop", Value::Bool(false));
    lab.walk(hero, 0.0, 60, &[], 0.0);
    assert!((lab.place(hero).1 - 32.0).abs() < 0.5, "{:?}", lab.place(hero));

    // A fast fall from high above is still caught.
    lab.set(hero, "Transform.y", Value::F32(900.0));
    lab.set(hero, "Mover.vy", Value::F32(-900.0));
    lab.walk(hero, 0.0, 120, &[], 0.0);
    assert!((lab.place(hero).1 - 96.0).abs() < 0.5, "{:?}", lab.place(hero));

    // A dynamic box rests on a one-way platform like on any floor.
    let dropped = lab.crate_at((44.0, 200.0));
    lab.step(120);
    assert!((lab.get(dropped, "Transform.y") - 88.0).abs() < 0.5, "{}", lab.get(dropped, "Transform.y"));
}

#[test]
fn it_pushes_a_box_stands_on_one_and_a_sensor_sees_it() {
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    let zone = lab.spawn(
        (300.0, 40.0),
        &["Collider"],
        &[("Collider.sensor", Value::Bool(true)), ("Collider.h", Value::F32(48.0))],
    );
    let hero = lab.mover((100.0, 33.0));
    let boxed = lab.crate_at((160.0, 24.5));
    let mut seen = Vec::new();
    for _ in 0..240 {
        lab.walk(hero, 90.0, 1, &[], 0.0);
        seen.extend(
            lab.events()
                .into_iter()
                .filter(|event| event.1 == zone)
                .map(|(name, _, who)| (name.to_owned(), who)),
        );
    }
    assert!(lab.get(boxed, "Transform.x") > 300.0, "pushed along: {}", lab.get(boxed, "Transform.x"));
    assert!(lab.place(hero).0 > 280.0, "and the mover kept going: {:?}", lab.place(hero));
    assert!(
        seen.contains(&("sensor_enter".to_owned(), hero)) && seen.contains(&("sensor_exit".to_owned(), hero)),
        "{seen:?}"
    );

    // With no push it is stopped by the box as by a wall.
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    let hero = lab.mover((100.0, 33.0));
    lab.set(hero, "Mover.push", Value::F32(0.0));
    let boxed = lab.spawn(
        (160.0, 32.5),
        &["Collider", "Body"],
        &[("Collider.w", Value::F32(32.0)), ("Collider.h", Value::F32(32.0))],
    );
    lab.walk(hero, 90.0, 120, &[], 0.0);
    assert!((lab.get(boxed, "Transform.x") - 160.0).abs() < 1.0);
    assert!(lab.place(hero).0 < 137.0);
    // And it can jump onto it and stand there.
    lab.walk(hero, 90.0, 22, &[0], 420.0);
    lab.walk(hero, 0.0, 60, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!(x > 140.0 && (y - 64.0).abs() < 1.0 && lab.flag(hero, "Mover.grounded"), "{x} {y}");
}

#[test]
fn held_between_two_boxes_it_still_counts_as_standing_and_jumps_out() {
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    // Two boulders with a gap of 10 between them, narrower than the mover's 16.
    let boulder = |lab: &mut Lab, x: f32| {
        let fields = [("Collider.shape", Value::Str("circle".into())), ("Collider.w", Value::F32(60.0))];
        lab.spawn((x, 46.0), &["Collider"], &fields);
    };
    boulder(&mut lab, 165.0);
    boulder(&mut lab, 235.0);
    let hero = lab.mover((200.0, 120.0));
    lab.walk(hero, 0.0, 90, &[], 0.0);
    let (x, y) = lab.place(hero);
    assert!((x - 200.0).abs() < 1.0 && y > 40.0, "wedged in the gap, off the floor: {x} {y}");
    assert!(lab.flag(hero, "Mover.grounded"), "held from both sides is standing");
    lab.walk(hero, 120.0, 50, &[0], 420.0);
    assert!(lab.place(hero).0 > 240.0, "and so it can jump out: {:?}", lab.place(hero));
}

#[test]
fn walking_over_loose_crates_it_leaves_the_ground_only_to_fall_off_one() {
    for push in [1.0, 0.0] {
        let mut lab = Lab::new();
        lab.wall((400.0, 8.0), (800.0, 16.0));
        // Four rows of thirty crates of 8 with gaps between them, left to settle as they will.
        for row in 0..4 {
            for column in 0..30 {
                let at = (150.0 + column as f32 * 10.0 + (row % 2) as f32 * 3.0, 30.0 + row as f32 * 11.0);
                let size = [("Collider.w", Value::F32(8.0)), ("Collider.h", Value::F32(8.0))];
                lab.spawn(at, &["Collider", "Body"], &size);
            }
        }
        let hero = lab.mover((200.0, 140.0));
        lab.set(hero, "Mover.push", Value::F32(push));
        // Without weight: this is about seams and corners. A mover as heavy as seven of
        // these crates tips them as it goes, and one tipped past its `slope` under its
        // feet is, rightly, not ground.
        lab.set(hero, "Mover.mass", Value::F32(0.0));
        lab.walk(hero, 0.0, 90, &[], 0.0);
        assert!(
            lab.flag(hero, "Mover.grounded") && lab.place(hero).1 > 60.0,
            "on the pile: {:?}",
            lab.place(hero)
        );
        // Ten seconds across the pile and off its far end. Every time it is in the air
        // it is falling off a crate, which takes several steps: never one step of
        // "not standing" from a seam or a corner under its feet.
        let (mut runs, mut run) = (Vec::new(), 0);
        for _ in 0..600 {
            lab.walk(hero, 60.0, 1, &[], 0.0);
            match lab.flag(hero, "Mover.grounded") {
                false => run += 1,
                true if run > 0 => runs.push(std::mem::take(&mut run)),
                true => {}
            }
        }
        assert!(lab.place(hero).0 > 450.0, "it crossed the pile: {:?}", lab.place(hero));
        assert!(!runs.is_empty() && runs.iter().all(|steps| *steps >= 4), "push {push}: {runs:?}");
    }
}

/// A kinematic bar 64 wide and 8 high.
fn platform(lab: &mut Lab, at: (f32, f32), speed: (f32, f32)) -> frost_core::Entity {
    let fields = [
        ("Collider.w", Value::F32(64.0)),
        ("Collider.h", Value::F32(8.0)),
        ("Body.kind", Value::Str("kinematic".into())),
        ("Body.vx", Value::F32(speed.0)),
        ("Body.vy", Value::F32(speed.1)),
    ];
    lab.spawn(at, &["Collider", "Body"], &fields)
}

#[test]
fn a_platform_that_moves_carries_the_mover_that_stands_on_it() {
    // Sideways, up, down, and down faster than anything falls in its first steps.
    for speed in [(60.0, 0.0), (-45.0, 0.0), (0.0, 50.0), (0.0, -50.0), (30.0, -120.0), (40.0, 40.0)] {
        let mut lab = Lab::new();
        let bar = platform(&mut lab, (200.0, 100.0), (0.0, 0.0));
        let hero = lab.mover((200.0, 121.0));
        lab.walk(hero, 0.0, 30, &[], 0.0);
        assert!(lab.flag(hero, "Mover.grounded"));
        lab.set(bar, "Body.vx", Value::F32(speed.0));
        lab.set(bar, "Body.vy", Value::F32(speed.1));
        for step in 0..120 {
            lab.walk(hero, 0.0, 1, &[], 0.0);
            let (bar_at, at) = (lab.place(bar), lab.place(hero));
            assert!(lab.flag(hero, "Mover.grounded"), "{speed:?} step {step}: {at:?} over {bar_at:?}");
            // Standing on it means 4 for half the bar and 16 for half the capsule above it.
            let off = (at.0 - bar_at.0, at.1 - bar_at.1 - 20.0);
            assert!(off.0.abs() < 0.5 && off.1.abs() < 0.5, "{speed:?} step {step}: off by {off:?}");
        }
        assert_eq!(lab.get(hero, "Mover.vx"), 0.0, "its own speed is still its own");

        // It walks on the moving bar at its own speed over the bar's, and jumps off it.
        lab.walk(hero, 30.0, 30, &[], 0.0);
        let (bar_at, at) = (lab.place(bar), lab.place(hero));
        assert!(
            (at.0 - bar_at.0 - 15.0).abs() < 1.0,
            "{speed:?}: half a second at 30 along it: {}",
            at.0 - bar_at.0
        );
        lab.walk(hero, 0.0, 10, &[0], 420.0);
        assert!(!lab.flag(hero, "Mover.grounded") && lab.place(hero).1 > lab.place(bar).1 + 40.0);
    }
}

#[test]
fn a_platform_carries_the_mover_into_a_wall_and_no_further() {
    let mut lab = Lab::new();
    lab.wall((400.0, 8.0), (800.0, 16.0));
    lab.wall((300.0, 100.0), (16.0, 200.0));
    platform(&mut lab, (200.0, 40.0), (60.0, 0.0));
    let hero = lab.mover((220.0, 61.0));
    lab.walk(hero, 0.0, 240, &[], 0.0);
    // The wall's face is at 292; the bar goes on through under it (nothing stops a
    // kinematic body) and the mover is left against the wall, then on the floor.
    let (x, y) = lab.place(hero);
    assert!((x - 284.0).abs() < 0.5, "against the wall: {x}");
    assert!((y - 32.0).abs() < 0.5 && lab.flag(hero, "Mover.grounded"), "on the floor: {y}");
}

#[test]
fn a_lift_that_presses_the_mover_into_a_ceiling_crushes_it_and_nothing_flies_off() {
    for speed in [20.0, 50.0, 200.0] {
        let mut lab = Lab::new();
        // A ceiling whose underside is at 200, a floor, and a lift that comes up under the mover.
        lab.wall((200.0, 208.0), (200.0, 16.0));
        lab.wall((200.0, 8.0), (200.0, 16.0));
        let lift = platform(&mut lab, (200.0, 100.0), (0.0, speed));
        let hero = lab.mover((200.0, 121.0));
        let mut first = None;
        let (mut last, mut count) = (0, 0);
        for step in 0..400 {
            lab.walk(hero, 0.0, 1, &[], 0.0);
            let (x, y) = lab.place(hero);
            // Never through the ceiling or the floor, never thrown anywhere.
            assert!(x == 200.0 && y < 184.5 && y > 31.5, "{speed} step {step}: {x}, {y}");
            let top = lab.place(lift).1 + 4.0;
            if lab.flag(hero, "Mover.crushed") {
                first.get_or_insert((step, top));
                // Squeezed, it is held under the ceiling; then the lift is in it, and it
                // is crushed in every step until it has fallen out of the lift.
                assert!(count > 0 || (y - 184.0).abs() < 0.5, "{speed} step {step}: {y}");
                last = step;
                count += 1;
            } else if top < 167.0 && step >= 3 {
                assert!((y - top - 16.0).abs() < 0.6, "{speed} step {step}: riding at {y} on {top}");
            }
        }
        // The gap closes to the mover's 32 when the lift's top is at 168: crushed is
        // said within a step or two of that, and no longer once the lift has gone by.
        let (began, top) = first.unwrap_or_else(|| panic!("{speed}: never crushed"));
        assert_eq!(count, last - began + 1, "{speed}: crushed without a break, {began} to {last}");
        assert!(count >= 3, "{speed}: long enough for a script that looks every step to see: {count}");
        assert!(top > 167.0 && top < 168.5 + speed / 20.0, "{speed}: first crushed with the lift at {top}");
        // The lift goes on up through it, and it drops to the floor.
        assert!(!lab.flag(hero, "Mover.crushed") && lab.flag(hero, "Mover.grounded"), "{speed}");
        assert!((lab.place(hero).1 - 32.0).abs() < 0.5, "{speed}: {:?}", lab.place(hero));
    }

    // A corridor exactly as high as the mover, and a wall it leans on, crush nothing.
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    lab.wall((200.0, 56.0), (400.0, 16.0));
    lab.wall((300.0, 32.0), (16.0, 32.0));
    let hero = lab.mover((200.0, 32.0));
    for _ in 0..200 {
        lab.walk(hero, 60.0, 1, &[], 0.0);
        assert!(!lab.flag(hero, "Mover.crushed"), "{:?}", lab.place(hero));
    }
    assert!((lab.place(hero).0 - 284.0).abs() < 0.5);
}

#[test]
fn it_stands_exactly_on_what_it_stands_on_however_it_got_there() {
    // A floor of tiles whose top is at 16, a grating whose top is at 64, and a lift.
    let mut lab = Lab::new();
    lab.tiles((0.0, 0.0), "......---.................\n..........................\n..........................\n##########################");
    let exact = |lab: &Lab, hero, y: f32, how: &str| {
        let at = lab.place(hero).1;
        assert!(lab.flag(hero, "Mover.grounded") && (at - y).abs() < 0.01, "{how}: at {at}, not {y}");
    };
    // Dropped from a height that is no whole number of steps above the floor; and from
    // a hair above it, where it counts as standing before it has come down.
    for from in [80.3, 32.2, 32.01] {
        let hero = lab.mover((40.0, from));
        lab.walk(hero, 0.0, 40, &[], 0.0);
        exact(&lab, hero, 32.0, "dropped");
        // A script that goes on pulling it down while it stands changes nothing.
        for _ in 0..30 {
            lab.set(hero, "Mover.vy", Value::F32(-300.0));
            lab.step(1);
        }
        exact(&lab, hero, 32.0, "pulled down");
        // Walked over tile seams, then a jump and a landing.
        lab.walk(hero, 90.0, 45, &[], 0.0);
        exact(&lab, hero, 32.0, "walked");
        lab.walk(hero, 0.0, 60, &[0], 300.0);
        exact(&lab, hero, 32.0, "landed");
        lab.world.despawn(hero);
    }
    // Up through the grating and down onto it.
    let hero = lab.mover((112.0, 32.0));
    lab.walk(hero, 0.0, 70, &[5], 480.0);
    exact(&lab, hero, 80.0, "on the grating");

    // On a lift going up, down, and sideways: its top is 4 above its middle.
    for speed in [(0.0, 40.0), (0.0, -40.0), (35.0, 0.0), (20.0, 25.0)] {
        let mut lab = Lab::new();
        lab.wall((400.0, 8.0), (800.0, 16.0));
        let lift = platform(&mut lab, (200.0, 150.0), speed);
        let hero = lab.mover((200.0, 171.7));
        for step in 0..90 {
            lab.walk(hero, 0.0, 1, &[], 0.0);
            if step >= 10 {
                let top = lab.place(lift).1 + 4.0;
                exact(&lab, hero, top + 16.0, &format!("{speed:?} step {step} on the lift"));
            }
        }
    }

    // On a slope it stands where it is put: exactly on the surface, and not creeping.
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    ramp(&mut lab, 100.0, 200.0, 80.0);
    let hero = lab.mover((200.0, 90.0));
    lab.walk(hero, 0.0, 60, &[], 0.0);
    let rest = lab.place(hero);
    lab.walk(hero, 0.0, 120, &[], 0.0);
    assert_eq!(lab.place(hero), rest, "it does not creep");
    // The capsule's lower circle (radius 8, centre 8 above its feet) touches the ramp,
    // which rises 2 in 5: the centre is the radius away from the line along its normal.
    let (x, y) = rest;
    let line = 16.0 + (x - 100.0) * 0.4;
    let away = (y - 8.0 - line) / (1.0f32 + 0.16).sqrt();
    assert!((away - 8.0).abs() < 0.01, "{away} from the ramp");
}

#[test]
fn a_platform_that_turns_takes_the_mover_round_with_it() {
    // A wheel 200 across turning about (200, 100), a quarter turn a second, and a mover
    // standing on its top. It is taken along with the rim under its feet (at 100 from
    // the centre a quarter turn a second is 157 a second), and walks against it to stay.
    for spin in [90.0, -90.0] {
        let mut lab = Lab::new();
        lab.wall((200.0, -8.0), (800.0, 16.0));
        let fields = [
            ("Collider.shape", Value::Str("circle".into())),
            ("Collider.w", Value::F32(200.0)),
            ("Body.kind", Value::Str("kinematic".into())),
            ("Body.spin", Value::F32(spin)),
        ];
        lab.spawn((200.0, 100.0), &["Collider", "Body"], &fields);
        let hero = lab.mover((200.0, 217.0));
        lab.walk(hero, 0.0, 12, &[], 0.0);
        let (x, y) = lab.place(hero);
        // Anticlockwise takes the top of the wheel to the left. Eleven of the twelve steps
        // were ridden, 2.6 along the rim in each: 29, a little less across.
        let gone = (200.0 - x) * spin.signum();
        assert!(gone > 26.0 && gone < 29.5, "{spin}: taken {gone} round");
        // Still on the wheel: its feet (the capsule's lower centre is 8 above them) are
        // on the rim, 100 from the middle.
        let from_centre = ((x - 200.0).powi(2) + (y - 8.0 - 100.0).powi(2)).sqrt();
        assert!(
            (from_centre - 108.0).abs() < 0.05 && lab.flag(hero, "Mover.grounded"),
            "{spin}: {from_centre}"
        );

        // Walking against the turn at the rim's speed keeps it at the top.
        let mut lab = Lab::new();
        lab.spawn((200.0, 100.0), &["Collider", "Body"], &fields);
        let hero = lab.mover((200.0, 216.0));
        lab.walk(hero, spin.signum() * 157.08, 120, &[], 0.0);
        let (x, y) = lab.place(hero);
        assert!(
            (x - 200.0).abs() < 3.0 && (y - 216.0).abs() < 0.2,
            "{spin}: walking on the spot at {x}, {y}"
        );
    }

    // A bar turning slowly about its middle lifts the mover that stands out on its arm,
    // and the mover stays on the bar's top as it rises.
    let mut lab = Lab::new();
    let fields = [
        ("Collider.w", Value::F32(200.0)),
        ("Collider.h", Value::F32(8.0)),
        ("Body.kind", Value::Str("kinematic".into())),
        ("Body.spin", Value::F32(10.0)),
    ];
    let bar = lab.spawn((200.0, 100.0), &["Collider", "Body"], &fields);
    let hero = lab.mover((260.0, 120.5));
    for step in 0..60 {
        lab.walk(hero, 0.0, 1, &[], 0.0);
        if step >= 5 {
            // How far the capsule's lower centre is above the bar's top face, along the
            // bar's own up: its radius, 8.
            let angle = (lab.get(bar, "Rotation.angle")).to_radians();
            let (x, y) = lab.place(hero);
            let (dx, dy) = (x - 200.0, y - 8.0 - 100.0);
            let above = -angle.sin() * dx + angle.cos() * dy - 4.0;
            assert!((above - 8.0).abs() < 0.05, "step {step}: {above} above the bar at {angle}");
            assert!(lab.flag(hero, "Mover.grounded"), "step {step}");
        }
    }
    assert!(lab.place(hero).1 > 125.0, "it was lifted: {:?}", lab.place(hero));
}
