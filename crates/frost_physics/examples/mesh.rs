//! A navigation mesh baked in 3D and paths found on it, as a program: for the builds that
//! tests cannot run in.
//!
//! ```text
//! $ cargo run -q -p frost_physics --features nav3d --example mesh
//! mesh: 246 solids, 60 tiles, 738 polygons, 137348 bytes come to 0123456789abcdef (stages ...); 320 paths, ...
//! ```
//!
//! It builds a level of a few hundred colliders that stand still, about eleven thousand
//! triangles: a slab, two storeys over it, ramps at 30, 39 and 41 degrees where 40 is the
//! steepest walked, stairs whose steps are just under, at and just over the highest
//! climbed, ledges from thinner than an agent to wider, pillars, balls and capsules, turned
//! boxes scattered about and a ground of hills. It asks for 320 paths between places on
//! and off it, eight a step, and prints one line: a sum of every byte of every tile and of
//! the mesh that joins them, the sums of each stage of the bake, and a sum of every path
//! (the step it came at, whether it stops short, and every corner's bits).
//!
//! It does all of it twice, the second time with every block of memory Recast and Detour
//! ask for filled with another byte first, and stops with status 1 unless both come to
//! the same line: no result reads memory it did not write. A native build, one for
//! x86-64 and the web build run by Node must print the same line
//! (`cargo test -p frost_cli --test web_node`).

#[path = "../tests/lab3d/mod.rs"]
mod lab3d;

use frost_core::{math, NavTaken, Schema, Value};
use frost_physics::NavSettings3d;
use lab3d::{Dice, Lab};

/// A quaternion that turns by `degrees` about z, with the engine's own sine and cosine.
fn about_z(degrees: f64) -> [f32; 4] {
    let half = degrees.to_radians() / 2.0;
    [0.0, 0.0, math::sin(half) as f32, math::cos(half) as f32]
}

fn turned(lab: &mut Lab, at: [f32; 3], size: [f32; 3], turn: [f32; 4], shape: &str) {
    let fields = [
        ("Collider.shape", Value::Str(shape.to_owned())),
        ("Collider.w", Value::F32(size[0])),
        ("Collider.h", Value::F32(size[1])),
        ("Collider.d", Value::F32(size[2])),
        ("Transform.qx", Value::F32(turn[0])),
        ("Transform.qy", Value::F32(turn[1])),
        ("Transform.qz", Value::F32(turn[2])),
        ("Transform.qw", Value::F32(turn[3])),
    ];
    lab.spawn(at, &["Collider"], &fields);
}

/// The level: how many solids it has.
fn level(lab: &mut Lab) -> usize {
    let mut dice = Dice(2026);
    let wall = |lab: &mut Lab, at: [f32; 3], size: [f32; 3]| {
        lab.wall(at, size);
    };
    // The slab everything stands on, and two storeys over its west side.
    wall(lab, [0.0, -0.5, 0.0], [40.0, 1.0, 40.0]);
    for storey in 1..=2 {
        let top = 3.2 * storey as f32;
        wall(lab, [-6.0, top - 0.2, 0.0], [20.0, 0.4, 30.0]);
        // Ramps up to it from the storey below, at three slopes, each 2 wide.
        for (at, degrees) in [30.0f64, 39.0, 41.0].into_iter().enumerate() {
            let long = 3.2 / math::sin(degrees.to_radians());
            let reach = (long * math::cos(degrees.to_radians())) as f32;
            let z = -10.0 + 5.0 * at as f32 + 0.37 * storey as f32;
            let place = [4.0 + reach / 2.0, top - 1.6 - 0.1, z];
            turned(lab, place, [long as f32, 0.2, 2.0], about_z(-degrees), "box");
            // A landing at each ramp's foot on the upper storey's level below.
            if storey == 2 {
                wall(lab, [4.0 + reach + 1.5, 3.0, z], [3.0, 0.4, 2.0]);
            }
        }
    }
    // A bridge from the first storey to the landings of the second storey's ramps.
    wall(lab, [9.0, 3.0, 9.0], [10.0, 0.4, 2.0]);
    wall(lab, [13.0, 3.0, 0.0], [2.0, 0.4, 20.0]);
    // Stairs up to the first storey from the south: steps under the climb (0.45), at
    // the four cells of height it comes to, at it, and just over it.
    for (flight, rise) in [0.3f32, 0.4, 0.45, 0.5].into_iter().enumerate() {
        let x = -14.0 + 4.0 * flight as f32;
        let steps = (3.2 / rise).ceil() as usize;
        for step in 0..steps {
            let high = (rise * (step + 1) as f32).min(3.2);
            wall(lab, [x, high / 2.0, 15.0 + 0.4 * (steps - step) as f32], [2.0, high, 0.4]);
        }
    }
    // Ledges along a wall, from thinner than an agent stands on to wide, joined end to end.
    wall(lab, [-19.5, 3.0, 0.0], [1.0, 6.0, 40.0]);
    for (at, wide) in [0.3f32, 0.5, 0.75, 1.0, 1.5, 0.4, 0.6].into_iter().enumerate() {
        let z = -17.0 + 5.0 * at as f32;
        wall(lab, [-19.0 + wide / 2.0, 0.9, z], [wide, 0.2, 5.0]);
    }
    wall(lab, [-17.5, 0.5, -18.75], [3.0, 1.0, 1.5]);
    // Low beams: one an agent walks under, one it does not.
    wall(lab, [10.0, 2.2, -16.0], [8.0, 0.4, 1.0]);
    wall(lab, [10.0, 1.7, -12.0], [8.0, 0.4, 1.0]);
    // Pillars, balls and capsules on the slab.
    for at in 0..36 {
        let place = [-2.0 + 20.0 * dice.roll(), 0.0, -18.0 + 36.0 * dice.roll()];
        let (shape, size, lift) = match at % 3 {
            0 => ("cylinder", [0.6 + dice.roll(), 0.4 + 3.0 * dice.roll(), 0.0], 0.5),
            1 => ("sphere", [1.0 + 2.0 * dice.roll(), 0.0, 0.0], 0.2),
            _ => ("capsule", [0.5 + dice.roll(), 2.0 + dice.roll(), 0.0], 0.5),
        };
        let size = [size[0], size[1].max(0.01), 1.0];
        turned(lab, [place[0], size[1] * lift, place[2]], size, [0.0, 0.0, 0.0, 1.0], shape);
    }
    // Boxes turned every way, on the slab and on the storeys.
    for at in 0..150 {
        let storey = (at % 3) as f32;
        let spread = if at % 3 == 0 { [38.0, 38.0] } else { [18.0, 28.0] };
        let middle = if at % 3 == 0 { 0.0 } else { -6.0 };
        let place = [
            middle + spread[0] * (dice.roll() - 0.5),
            3.2 * storey + 0.3 * dice.roll(),
            spread[1] * (dice.roll() - 0.5),
        ];
        let turn = [dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5, dice.roll() - 0.5];
        let long = turn.iter().map(|n| n * n).sum::<f32>().sqrt();
        let size = [0.3 + 1.5 * dice.roll(), 0.2 + dice.roll(), 0.3 + 1.5 * dice.roll()];
        turned(lab, place, size, turn.map(|n| n / long), "box");
    }
    // A ground of hills east of the slab: 33 by 33 heights over 16 by 16, from a coarse
    // grid of 9 by 9 drawn at random and spread between, level along its west edge.
    let coarse: Vec<f32> = (0..81).map(|at| if at % 9 == 0 { 0.0 } else { 2.5 * dice.roll() }).collect();
    let heights: Vec<f32> = (0..33 * 33)
        .map(|at| {
            let (i, j) = (at % 33, at / 33);
            let (ci, cj) = ((i / 4).min(7), (j / 4).min(7));
            let (fi, fj) = ((i - ci * 4) as f32 / 4.0, (j - cj * 4) as f32 / 4.0);
            let corner = |di: usize, dj: usize| coarse[(cj + dj) * 9 + ci + di];
            let low = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * fi;
            let high = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * fi;
            low + (high - low) * fj
        })
        .collect();
    lab.physics.set_ground("hills", 33, [16.0, 16.0], &heights);
    let fields = [
        ("Collider.shape", Value::Str("ground".to_owned())),
        ("Ground.file", Value::Str("hills".to_owned())),
    ];
    lab.spawn([28.0, 0.0, 0.0], &["Ground", "Collider"], &fields);
    lab.world.len(lab.world.component("Collider").unwrap())
}

/// FNV-1a over numbers.
fn fold(sum: &mut u64, number: u32) {
    for byte in number.to_le_bytes() {
        *sum = (*sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// Bakes the level and asks for the paths, with memory filled with `fill`: the line.
fn run(fill: u8) -> String {
    let mut lab = Lab::new();
    lab.world.declare(Schema::new("Ground").field("file", Value::Str(String::new()))).unwrap();
    lab.physics.set_navigation(NavSettings3d { budget: 600, ..NavSettings3d::default() });
    lab.physics.nav_prove(fill);
    let solids = level(&mut lab);
    let mut dice = Dice(405);
    let (mut waiting, mut sum) = (Vec::new(), 0xcbf2_9ce4_8422_2325u64);
    let (mut asked, mut partial, mut corners, mut none) = (0, 0, 0, 0);
    for step in 1..=400u32 {
        if asked < 320 {
            for _ in 0..8 {
                let mut place = || {
                    let (x, z) = (-21.0 + 58.0 * dice.roll(), -21.0 + 42.0 * dice.roll());
                    // On one of the storeys where they are, on the slab or the hills elsewhere.
                    let storeys =
                        if (-16.0..4.0).contains(&x) && (-15.0..15.0).contains(&z) { 3.0 } else { 1.0 };
                    let storey = (dice.roll() * storeys) as u32;
                    // One place in ten is in the air or under the ground: off the mesh.
                    let off = if dice.roll() < 0.1 { 40.0 * dice.roll() - 20.0 } else { 0.0 };
                    [x, 3.2 * storey as f32 + 0.9 + off, z]
                };
                waiting.push(frost_core::nav_ask(&mut lab.world, place(), place()));
                asked += 1;
            }
        }
        lab.step(1);
        waiting.retain(|id| match frost_core::nav_take(&mut lab.world, *id) {
            NavTaken::Found(path) => {
                fold(&mut sum, *id);
                fold(&mut sum, step);
                fold(&mut sum, u32::from(path.partial));
                for side in path.points.iter().flatten() {
                    fold(&mut sum, side.to_bits());
                }
                partial += usize::from(path.partial);
                none += usize::from(path.points.is_empty());
                corners += path.points.len();
                false
            }
            _ => true,
        });
        if asked == 320 && waiting.is_empty() {
            break;
        }
    }
    assert!(waiting.is_empty(), "{} paths were never answered", waiting.len());
    let baked = lab.physics.nav_baked();
    let stages: Vec<String> = baked.stages.iter().map(|stage| format!("{stage:016x}")).collect();
    format!(
        "mesh: {solids} solids, {} tiles, {} polygons, {} bytes come to {:016x} (stages {}); {asked} paths, {partial} short, {none} with no way, {corners} corners come to {sum:016x}",
        baked.tiles,
        baked.polygons,
        baked.bytes,
        baked.sum,
        stages.join(" "),
    )
}

fn main() {
    let (plain, filled) = (run(0), run(0xa5));
    println!("{plain}");
    if plain != filled {
        println!("with memory filled with a5 first:\n{filled}");
        std::process::exit(1);
    }
}
