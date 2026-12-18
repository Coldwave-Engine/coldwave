//! How long a 3D step takes on 0, 1, 2, 4 and 8 worker threads, for 250 boxes falling into
//! a pit and 100 to 2,000 thrown into a bowl, over their fall: the table that says from how
//! much work workers pay (`PER_3D` in `src/pooled.rs`, below which a step keeps to
//! its own thread, so the smaller rows show that and not the workers). Build it for
//! release; the machine's load is printed, as a busy machine's numbers lie.
//!
//! ```text
//! $ cargo run -q --release -p frost_physics --features 3d --example workers
//! ```

#[path = "../tests/lab3d/mod.rs"]
mod lab3d;

use std::time::Instant;

use frost_core::Value;
use frost_physics::Settings3d;
use lab3d::Lab;

/// `count` boxes thrown into a bowl 40 metres across, ten to a row, in layers, each with a
/// speed of its own, so that every one is awake and touching others while it is timed.
fn pile(threads: u32, count: usize) -> Lab {
    let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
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
    lab
}

/// How many steps are timed: the fall, while the bodies are awake.
const STEPS: u32 = 150;

/// A scene by its name, made for a count of worker threads.
type Scene = (&'static str, fn(u32) -> Lab);

fn main() {
    let load = std::process::Command::new("uptime").output();
    println!(
        "load: {}",
        load.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned()).unwrap_or_default()
    );
    println!("ms a step over the first {STEPS} steps, median / worst; awake at the end, on 8");
    println!("{:<12} {:>13} {:>13} {:>13} {:>13} {:>13} {:>6}", "scene", 0, 1, 2, 4, 8, "awake");
    let scenes: [Scene; 6] = [
        ("pit 250", |threads| {
            let mut lab = Lab::with(Settings3d { threads, ..Settings3d::default() });
            lab3d::pit(&mut lab, 250);
            lab
        }),
        ("bowl 100", |threads| pile(threads, 100)),
        ("bowl 200", |threads| pile(threads, 200)),
        ("bowl 400", |threads| pile(threads, 400)),
        ("bowl 800", |threads| pile(threads, 800)),
        ("bowl 2000", |threads| pile(threads, 2000)),
    ];
    for (name, make) in scenes {
        let mut row = format!("{name:<12}");
        let mut awake = 0;
        for threads in [0, 1, 2, 4, 8] {
            let mut lab = make(threads);
            let mut times: Vec<f64> = (0..STEPS)
                .map(|_| {
                    let began = Instant::now();
                    lab.step(1);
                    began.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            row += &format!(" {:>6.3} /{:>6.2}", times[times.len() / 2], times[times.len() - 1]);
            awake = lab.physics.awake();
        }
        println!("{row} {awake:>6}");
    }
}
