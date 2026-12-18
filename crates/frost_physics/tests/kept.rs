//! The simulation kept and put back while its bodies sleep.
//!
//! A pile that has come to rest sleeps: Box2D takes its bodies out of the step. Which
//! bodies sleep, and in which islands, is in no component, so it is what a snapshot is
//! most likely to get wrong, and a pile woken after a restore is where it would show.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

/// A bin and 200 crates over it, in ten rows of twenty as the physics fixture drops
/// them. The crates, bottom row first.
fn pile(lab: &mut Lab) -> Vec<Entity> {
    lab.wall((240.0, 8.0), (480.0, 16.0));
    lab.wall((130.0, 100.0), (16.0, 200.0));
    lab.wall((350.0, 100.0), (16.0, 200.0));
    let mut crates = Vec::new();
    for row in 0..10 {
        for column in 0..20 {
            let at = (145.0 + column as f32 * 10.0 + (row % 2) as f32 * 3.0, 30.0 + row as f32 * 11.0);
            let fields = [("Collider.w", Value::F32(8.0)), ("Collider.h", Value::F32(8.0))];
            crates.push(lab.spawn(at, &["Rotation", "Collider", "Body"], &fields));
        }
    }
    crates
}

/// The world's checksum after each of `steps` steps.
fn run(lab: &mut Lab, steps: u32) -> Vec<u64> {
    (0..steps)
        .map(|_| {
            lab.step(1);
            lab.world.checksum()
        })
        .collect()
}

/// Steps until every body sleeps, and says how many steps that took.
fn settle(lab: &mut Lab) -> u32 {
    let steps = (1..=6000).find(|_| {
        lab.step(1);
        lab.physics.awake() == 0
    });
    steps.expect("the pile sleeps within 100 seconds")
}

/// Throws a crate of the bottom row up through the pile.
fn kick(lab: &mut Lab, crates: &[Entity]) {
    lab.set(crates[9], "Body.vy", Value::F32(900.0));
    lab.set(crates[9], "Body.vx", Value::F32(120.0));
}

#[test]
fn a_sleeping_pile_put_back_and_woken_goes_on_bit_for_bit() {
    let mut lab = Lab::new();
    let crates = pile(&mut lab);
    let took = settle(&mut lab);
    let (world, kept, asleep) = (lab.world.clone(), lab.physics.snapshot(), lab.world.checksum());

    // Asleep, nothing moves; kicked, the pile wakes and goes its way.
    let still = run(&mut lab, 30);
    assert!(still.iter().all(|sum| *sum == asleep) && lab.physics.awake() == 0, "a sleeping pile is still");
    kick(&mut lab, &crates);
    let mut first = run(&mut lab, 10);
    let woken = lab.physics.awake();
    assert!(woken > 50, "the kick woke the pile: {woken} bodies awake");
    first.extend(run(&mut lab, 290));
    let moved = first.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(moved > 40, "and it moved in {moved} of 299 steps before it slept again");

    // Put back from the middle of that, twice: asleep again, and woken, the same.
    for round in 0..2 {
        lab.world.clone_from(&world);
        lab.physics.restore(&kept);
        assert_eq!((lab.world.checksum(), lab.physics.awake()), (asleep, 0), "round {round}: asleep as kept");
        assert_eq!(run(&mut lab, 30), still, "round {round}");
        kick(&mut lab, &crates);
        let again = run(&mut lab, 300);
        let parted = first.iter().zip(&again).position(|(one, other)| one != other);
        assert_eq!(parted, None, "round {round}: first differs this many steps after the kick");
    }

    // And a pile that was never kept or put back goes the same way.
    let mut whole = Lab::new();
    let crates = pile(&mut whole);
    assert_eq!(settle(&mut whole), took);
    assert_eq!(run(&mut whole, 30), still);
    kick(&mut whole, &crates);
    assert_eq!(run(&mut whole, 300), first, "keeping a pile changes nothing");
}

#[test]
fn a_pile_kept_while_half_asleep_goes_on_bit_for_bit() {
    // Some islands asleep and some not: a crate alone outside the bin is at rest and
    // asleep long before the pile is.
    let mut lab = Lab::new();
    pile(&mut lab);
    lab.spawn(
        (60.0, 22.0),
        &["Rotation", "Collider", "Body"],
        &[("Collider.w", Value::F32(8.0)), ("Collider.h", Value::F32(8.0))],
    );
    lab.step(1);
    assert_eq!(lab.physics.awake(), 201);
    let mut steps = 1;
    while lab.physics.awake() == 201 {
        lab.step(1);
        steps += 1;
        assert!(steps < 6000, "nothing ever sleeps");
    }
    assert!(lab.physics.awake() >= 150, "the pile is still awake: {}", lab.physics.awake());
    let (world, kept, awake) = (lab.world.clone(), lab.physics.snapshot(), lab.physics.awake());
    let first = run(&mut lab, 400);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    assert_eq!(lab.physics.awake(), awake);
    assert_eq!(run(&mut lab, 400), first, "kept with {awake} bodies awake after {steps} steps");
}

/// A pile made as in `pile` and stepped a while: what one game of a pile has at a moment.
fn tumbling(lab: &mut Lab) -> Vec<Entity> {
    let crates = pile(lab);
    run(lab, 120);
    crates
}

#[test]
fn a_pile_kept_in_one_simulation_goes_on_in_another_bit_for_bit_and_leaves_the_first_alone() {
    let mut first = Lab::new();
    let crates = tumbling(&mut first);
    let (world, kept) = (first.world.clone(), first.physics.snapshot());
    let mut twin = Lab::new();
    tumbling(&mut twin);
    let then = run(&mut twin, 200);

    // The first moves on, and lets go of half its crates and their bodies.
    let moved_on = |lab: &mut Lab| {
        for gone in &crates[..100] {
            assert!(lab.world.despawn(*gone));
        }
        run(lab, 30)
    };
    moved_on(&mut first);

    // Another simulation of the same pile, put back to the moment kept in the first: it
    // goes on as the first did from there. Before, the handles kept beside Box2D's image
    // named the first's world: this one moved the first's crates, and read those the
    // first had let go of past Box2D's arrays.
    let mut other = Lab::new();
    pile(&mut other);
    other.world.clone_from(&world);
    other.physics.restore(&kept);
    assert_eq!(run(&mut other, 200), then, "the other goes on as the first did");

    // And the first goes on as a pile that was never kept.
    let mut alone = Lab::new();
    tumbling(&mut alone);
    moved_on(&mut alone);
    assert_eq!(run(&mut first, 100), run(&mut alone, 100), "the first is not touched by it");
}
