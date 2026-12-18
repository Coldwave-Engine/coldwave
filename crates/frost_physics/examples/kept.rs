//! The simulation kept and put back, as a program: for the build that tests cannot run in.
//!
//! ```text
//! $ cargo run -q -p frost_physics --example kept
//! awake: kept at step 120, 240 steps on come to d93f273d6f5e8b25
//! asleep: kept at step 360 with 0 bodies awake, 150 steps on come to 623c50bc809b7389
//! ```
//!
//! A snapshot holds Box2D's own image of itself, which is the bytes of its structures
//! as the compiler laid them out: 4-byte pointers and other paddings in a browser. An
//! image never leaves the program that made it, so the layout only has to agree with
//! itself; this program checks that it does, where it is built. It drops 200 crates in
//! a bin, keeps the simulation while they fall and again when they sleep, plays on,
//! puts it back and plays again, and stops with status 1 if a step's world differs.
//! The lines it prints are the steps' checksums folded into one number: the web tests
//! build it for the browser's target, run it there, and require the lines a native
//! build prints, so the two builds agree on every step, before and after a restore.

#[path = "../tests/lab/mod.rs"]
mod lab;

use frost_core::{Entity, Value};
use lab::Lab;

/// A bin and 200 crates over it, in ten rows of twenty. The crates, bottom row first.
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

/// Many checksums as one number (FNV-1a over their bytes).
fn fold(sums: &[u64]) -> u64 {
    sums.iter().flat_map(|sum| sum.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Keeps the simulation, plays `steps` on (after `wake`), puts it back and plays them
/// again. The first run's checksums, or which step of the second differed.
fn kept_and_put_back(lab: &mut Lab, steps: u32, wake: impl Fn(&mut Lab)) -> Result<Vec<u64>, usize> {
    let (world, kept) = (lab.world.clone(), lab.physics.snapshot());
    wake(lab);
    let first = run(lab, steps);
    lab.world.clone_from(&world);
    lab.physics.restore(&kept);
    wake(lab);
    let again = run(lab, steps);
    match first.iter().zip(&again).position(|(one, other)| one != other) {
        None => Ok(first),
        Some(parted) => Err(parted + 1),
    }
}

fn main() {
    let mut lab = Lab::new();
    let crates = pile(&mut lab);
    let mut step = 120;
    lab.step(step);
    let fail = |what: &str, at: u32, parted: usize| -> ! {
        eprintln!("{what}: kept at step {at} and put back, the world first differs {parted} steps on");
        std::process::exit(1)
    };
    match kept_and_put_back(&mut lab, 240, |_| ()) {
        Ok(sums) => println!("awake: kept at step {step}, 240 steps on come to {:016x}", fold(&sums)),
        Err(parted) => fail("awake", step, parted),
    }
    step += 240;
    while lab.physics.awake() > 0 && step < 6000 {
        lab.step(1);
        step += 1;
    }
    let awake = lab.physics.awake();
    // Woken by a crate of the bottom row thrown up through the pile.
    let kick = |lab: &mut Lab| {
        lab.set(crates[9], "Body.vy", Value::F32(900.0));
        lab.set(crates[9], "Body.vx", Value::F32(120.0));
    };
    match kept_and_put_back(&mut lab, 150, kick) {
        Ok(sums) => println!(
            "asleep: kept at step {step} with {awake} bodies awake, 150 steps on come to {:016x}",
            fold(&sums)
        ),
        Err(parted) => fail("asleep", step, parted),
    }
}
