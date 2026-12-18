//! Rocks dropped into a bowl in 3D, and questions asked of them, as a program: for the
//! builds that tests cannot run in.
//!
//! ```text
//! $ cargo run -q -p frost_physics --features 3d --example quarry
//! quarry: 108 rocks, 480 steps come to 0123456789abcdef, questions to 0123456789abcdef, 0 awake
//! ```
//!
//! The bowl is a mesh collider and each rock the convex hull of fourteen corners, turned,
//! scaled and some mirrored at random. Every step's world checksum is folded into one
//! number, and so is every answer of the questions asked every fifth step: a box, a ball
//! and a capsule moved through the pile and placed in it, and a line down through it.
//! The web tests build it for the browser's target and for x86-64, and require the line a
//! native build prints: Jolt makes a hull and a mesh, and answers each question, with the
//! same bits in all three.

#[path = "../tests/lab3d/mod.rs"]
mod lab3d;

use frost_core::Probe3d;
use lab3d::{fold, quarry, Dice, Lab};

/// FNV-1a over numbers.
fn add(sum: &mut u64, number: u32) {
    for byte in number.to_le_bytes() {
        *sum = (*sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn main() {
    let mut lab = Lab::new();
    let (_, rocks) = quarry(&mut lab, 108);
    let mut dice = Dice(7);
    let mut asked = 0xcbf2_9ce4_8422_2325u64;
    let mut sums = Vec::new();
    for step in 0..480 {
        lab.step(1);
        sums.push(lab.world.checksum());
        if step % 5 != 0 {
            continue;
        }
        let queries = lab.physics.queries();
        for (shape, size) in [
            (Probe3d::Box, [1.0, 0.5, 0.8]),
            (Probe3d::Sphere, [0.9, 0.0, 0.0]),
            (Probe3d::Capsule, [0.6, 1.8, 0.0]),
        ] {
            let at = [12.0 * dice.roll() - 6.0, 6.0 + 2.0 * dice.roll(), 12.0 * dice.roll() - 6.0];
            let along = [4.0 * dice.roll() - 2.0, -12.0, 4.0 * dice.roll() - 2.0];
            match queries.cast3d(shape, at, size, along, 0xffff, None) {
                Some(hit) => {
                    add(&mut asked, hit.entity.index());
                    for n in hit.at.iter().chain(&hit.normal).chain([&hit.fraction]) {
                        add(&mut asked, n.to_bits());
                    }
                }
                None => add(&mut asked, u32::MAX),
            }
            let middle = [8.0 * dice.roll() - 4.0, 2.0 * dice.roll(), 8.0 * dice.roll() - 4.0];
            let found = queries.overlap3d(shape, middle, size.map(|n| n * 2.0), 0xffff, None);
            add(&mut asked, found.len() as u32);
            for entity in found {
                add(&mut asked, entity.index());
            }
        }
        let (x, z) = (12.0 * dice.roll() - 6.0, 12.0 * dice.roll() - 6.0);
        if let Some(hit) = queries.ray3d([x, 10.0, z], [x, -1.0, z], 0xffff, None) {
            add(&mut asked, hit.entity.index());
            add(&mut asked, hit.fraction.to_bits());
        }
    }
    println!(
        "quarry: {} rocks, {} steps come to {:016x}, questions to {:016x}, {} awake",
        rocks.len(),
        sums.len(),
        fold(&sums),
        asked,
        lab.physics.awake()
    );
}
