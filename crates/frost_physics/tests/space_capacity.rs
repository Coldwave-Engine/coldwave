//! Large piles exercise both the body table and the contact buffers.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::Value;
use frost_physics::Settings3d;
use lab3d::Lab;

fn pile(count: usize, threads: u32) -> Lab {
    let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
    lab.wall([0.0, -0.5, 0.0], [60.0, 1.0, 60.0]);
    for i in 0..count {
        let (x, z, y) = (i % 50, (i / 50) % 50, i / 2500);
        let at =
            [(x as f32 - 25.0) * 1.1 + (y % 2) as f32 * 0.3, 1.0 + y as f32 * 0.8, (z as f32 - 25.0) * 1.1];
        lab.spawn(
            at,
            &["Body", "Collider"],
            &[
                ("Collider.w", Value::F32(0.5)),
                ("Collider.h", Value::F32(0.5)),
                ("Collider.d", Value::F32(0.5)),
            ],
        );
    }
    lab
}

#[test]
fn thirty_two_thousand_bodies_fit() {
    let mut lab = pile(32_000, 0);
    lab.step(1);
    assert_eq!(lab.physics.bodies(), 32_001);
}

#[test]
#[ignore = "large contacting pile: run in release when changing Jolt or its workers"]
fn a_large_pile_has_no_lost_contacts_and_matches_at_every_step_on_all_workers() {
    let mut expected = Vec::new();
    for threads in [0, 1, 3, 7] {
        let mut lab = pile(32_000, threads);
        let start = std::time::Instant::now();
        for step in 0..120 {
            lab.step(1); // A full contact buffer is an error, never a successful step.
            let checksum = lab.world.checksum();
            if threads == 0 {
                expected.push(checksum);
            } else {
                assert_eq!(checksum, expected[step], "step {step}, {} threads", threads + 1);
            }
        }
        println!(
            "32k boxes, {} threads, 120 steps and checksums: {:.3} s",
            threads + 1,
            start.elapsed().as_secs_f64()
        );
    }
}
