//! Boxes dropped into a pit in 3D, as a program: for the build that tests cannot run in.
//!
//! ```text
//! $ cargo run -q -p frost_physics --features 3d --example fall
//! fall: 640 boxes, 600 steps come to 0123456789abcdef, 640 awake
//! ```
//!
//! It drops 640 boxes of three sizes, each turned at random, into a walled pit, steps the
//! 3D simulation 600 times, and prints every step's world checksum folded into one
//! number. The web tests build it for the browser's target, run it there, and require
//! the line a native build prints: Jolt, built with its cross-platform determinism on,
//! gives the same bits in both.

#[path = "../tests/lab3d/mod.rs"]
mod lab3d;

use lab3d::{fold, pit, Lab};

fn main() {
    let mut lab = Lab::new();
    let boxes = pit(&mut lab, 640);
    let sums: Vec<u64> = (0..600)
        .map(|_| {
            lab.step(1);
            lab.world.checksum()
        })
        .collect();
    println!(
        "fall: {} boxes, {} steps come to {:016x}, {} awake",
        boxes.len(),
        sums.len(),
        fold(&sums),
        lab.physics.awake()
    );
}
