//! 3D physics on worker threads: the same bits on any number of them.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::Value;
use frost_physics::Settings3d;
use lab3d::{fold, Lab};

/// `count` boxes thrown into a bowl 40 metres across, in layers of a hundred, each with a
/// speed of its own: past the 1,000 bodies awake from which a step's jobs go to the
/// program's pool (`PER_3D` in `src/pooled.rs`), until they settle.
fn bowl(lab: &mut Lab, count: usize) {
    lab.wall([0.0, -0.5, 0.0], [40.0, 1.0, 40.0]);
    for (at, size) in [
        ([20.0, 10.0, 0.0], [1.0, 20.0, 40.0]),
        ([-20.0, 10.0, 0.0], [1.0, 20.0, 40.0]),
        ([0.0, 10.0, 20.0], [40.0, 20.0, 1.0]),
        ([0.0, 10.0, -20.0], [40.0, 20.0, 1.0]),
    ] {
        lab.wall(at, size);
    }
    for i in 0..count {
        let (layer, cell) = ((i / 100) as f32, i % 100);
        let at = [-9.0 + 2.0 * (cell % 10) as f32, 1.0 + 1.1 * layer, -9.0 + 2.0 * (cell / 10) as f32];
        let fields = [
            ("Collider.w", Value::F32(0.8)),
            ("Collider.d", Value::F32(0.8)),
            ("Body.vx", Value::F32(((i * 7) % 11) as f32 - 5.0)),
            ("Body.vz", Value::F32(((i * 5) % 9) as f32 - 4.0)),
        ];
        lab.spawn(at, &["Collider", "Body"], &fields);
    }
}

/// A pile of 1,200 boxes thrown into a bowl, a mover walking into it and a ball thrown at
/// it, for 240 steps on `threads` worker threads: every step's world checksum, folded.
fn run(threads: u32) -> u64 {
    let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
    bowl(&mut lab, 1200);
    let text = |value: &str| Value::Str(value.to_owned());
    let capsule = [
        ("Collider.shape", text("capsule")),
        ("Collider.w", Value::F32(0.6)),
        ("Collider.h", Value::F32(1.8)),
    ];
    let walker = lab.spawn([10.0, 1.0, 0.0], &["Collider", "Mover"], &capsule);
    let ball =
        [("Collider.shape", text("sphere")), ("Collider.w", Value::F32(0.5)), ("Body.vx", Value::F32(-9.0))];
    lab.spawn([14.0, 3.0, 0.5], &["Collider", "Body"], &ball);
    let mut sums = Vec::new();
    for _ in 0..240 {
        lab.set(walker, "Mover.vx", Value::F32(-1.0));
        lab.set(walker, "Mover.vy", Value::F32(-1.0));
        lab.step(1);
        sums.push(lab.world.checksum());
    }
    fold(&sums)
}

#[test]
fn every_number_of_worker_threads_gives_the_same_bits() {
    let alone = run(0);
    for threads in [1, 2, 4, 8] {
        let before = frost_physics::parts_handed();
        assert_eq!(run(threads), alone, "on {threads} worker threads");
        let handed = frost_physics::parts_handed() - before;
        assert!(handed > 240, "{threads} worker threads: Jolt handed {handed} jobs of 240 steps to the pool");
    }
}

/// A snapshot taken at one count of worker threads, put back into a simulation of the same
/// start at another (0 into 4, 4 into 0, 4 into 8) and stepped 120 times, comes to the
/// checksums of the run that was never interrupted.
#[test]
fn a_snapshot_taken_on_some_workers_goes_on_the_same_on_others() {
    let start = |threads: u32| {
        let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
        bowl(&mut lab, 1200);
        lab
    };
    for (from, to) in [(0, 4), (4, 0), (4, 8)] {
        let mut first = start(from);
        first.step(60);
        let (world, kept) = (first.world.clone(), first.physics.snapshot());
        let uninterrupted = first.sums(120);
        let mut other = start(to);
        other.step(13);
        other.world.clone_from(&world);
        other.physics.restore(&kept);
        assert_eq!(other.sums(120), uninterrupted, "kept on {from} workers, put back on {to}");
    }
}
