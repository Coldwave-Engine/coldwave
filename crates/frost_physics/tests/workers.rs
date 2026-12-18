//! Box2D on more than one thread comes to the same bits as on one, and a simulation
//! kept on one number of threads goes on the same put back on another.
//!
//! One test in a file of its own: the number of threads is the program's, and another
//! test of the same program running beside this one would make its worlds with it.

mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

/// A bin and 1,200 crates dropped into it in twenty rows, with a joint-free mess of
/// contacts: enough bodies awake that a step hands its parts to the pool (from 1,000,
/// `pooled::PER_2D`; a smaller step runs them on its own thread).
fn pile() -> (Lab, Vec<Entity>) {
    let mut lab = Lab::new();
    lab.wall((600.0, 8.0), (1200.0, 16.0));
    lab.wall((40.0, 150.0), (16.0, 300.0));
    lab.wall((1160.0, 150.0), (16.0, 300.0));
    let mut crates = Vec::new();
    for row in 0..20 {
        for column in 0..60 {
            let at = (60.0 + column as f32 * 18.0 + (row % 2) as f32 * 5.0, 30.0 + row as f32 * 12.0);
            let fields = [("Collider.w", Value::F32(8.0)), ("Collider.h", Value::F32(8.0))];
            crates.push(lab.spawn(at, &["Rotation", "Collider", "Body"], &fields));
        }
    }
    (lab, crates)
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

#[test]
fn any_number_of_workers_steps_to_the_same_bits_and_a_snapshot_goes_on_under_another() {
    frost_physics::set_workers(1);
    let (mut serial, crates) = pile();
    let alone = run(&mut serial, 240);
    assert_eq!(frost_physics::parts_handed(), 0, "one thread hands nothing over");
    let moved = alone.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(moved > 100, "the pile falls and settles: it moves in {moved} of 239 steps");

    for workers in [2, 4, 8] {
        frost_physics::set_workers(workers);
        assert_eq!(frost_physics::workers(), workers);
        let (mut lab, _) = pile();
        let before = frost_physics::parts_handed();
        let shared = run(&mut lab, 240);
        let handed = frost_physics::parts_handed() - before;
        assert!(handed > 240, "{workers} workers: Box2D handed {handed} parts of 240 steps to the threads");
        let parted = alone.iter().zip(&shared).position(|(one, other)| one != other);
        assert_eq!(parted, None, "{workers} workers part from one at step {parted:?}");
    }

    // Kept at step 120 on four threads, put back on one and on eight: the same after.
    frost_physics::set_workers(4);
    let (mut four, _) = pile();
    run(&mut four, 120);
    let (world, kept) = (four.world.clone(), four.physics.snapshot());
    let after = run(&mut four, 120);
    assert_eq!(after, alone[120..], "four workers, kept and stepped on");
    for workers in [1, 8] {
        frost_physics::set_workers(workers);
        let (mut other, _) = pile();
        other.world.clone_from(&world);
        other.physics.restore(&kept);
        // A kick, so the part after the snapshot is not only what was already falling.
        other.set(crates[5], "Body.vy", Value::F32(600.0));
        four.world.clone_from(&world);
        four.physics.restore(&kept);
        four.set(crates[5], "Body.vy", Value::F32(600.0));
        assert_eq!(run(&mut other, 120), run(&mut four, 120), "put back on {workers} workers");
    }
    frost_physics::set_workers(1);
    assert_eq!(frost_physics::workers(), 1);
    frost_physics::set_workers(0);
    assert_eq!(frost_physics::workers(), 1, "no fewer than one");
}
