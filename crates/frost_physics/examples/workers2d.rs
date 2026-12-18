//! How long a 2D step takes on 1, 2, 4 and 8 threads (`set_workers`), for piles of 100, 400,
//! 1,600 and 6,400 crates dropped into a bin: the table that says from how many awake bodies
//! Box2D's parts pay to go to the pool (`PER_2D` in `src/pooled.rs`, below which a
//! step runs them on its own thread, so the smaller rows show that). Each figure is the
//! whole run's median of five, in ms. Build it for release; the machine's load is printed.
//!
//! ```text
//! $ cargo run -q --release -p frost_physics --features workers --example workers2d
//! ```

#[path = "../tests/lab/mod.rs"]
mod lab;

use std::time::Instant;

use frost_core::Value;
use lab::Lab;

/// A bin as wide as `count` crates need, and `count` crates over it in rows of up to 80.
fn pile(count: usize) -> Lab {
    let mut lab = Lab::new();
    let across = count.min(80);
    let width = 40.0 + across as f32 * 18.0;
    lab.wall((width / 2.0, 8.0), (width, 16.0));
    lab.wall((8.0, 400.0), (16.0, 800.0));
    lab.wall((width - 8.0, 400.0), (16.0, 800.0));
    for at in 0..count {
        let (row, column) = (at / across, at % across);
        let place = (28.0 + column as f32 * 18.0 + (row % 2) as f32 * 5.0, 30.0 + row as f32 * 12.0);
        let fields = [("Collider.w", Value::F32(8.0)), ("Collider.h", Value::F32(8.0))];
        lab.spawn(place, &["Rotation", "Collider", "Body"], &fields);
    }
    lab
}

fn main() {
    let load = std::process::Command::new("uptime").output();
    println!(
        "load: {}",
        load.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned()).unwrap_or_default()
    );
    println!("ms for the whole run, median of 5, and its checksum on 1 thread");
    println!("{:<8} {:>6} {:>9} {:>9} {:>9} {:>9}", "bodies", "steps", 1, 2, 4, 8);
    for (count, steps) in [(100, 600), (400, 600), (1600, 300), (6400, 300)] {
        let mut row = format!("{count:<8} {steps:>6}");
        let mut sums = Vec::new();
        for workers in [1, 2, 4, 8] {
            frost_physics::set_workers(workers);
            let mut times = Vec::new();
            for _ in 0..5 {
                let mut lab = pile(count);
                let began = Instant::now();
                lab.step(steps);
                times.push(began.elapsed().as_secs_f64() * 1000.0);
                sums.push(lab.world.checksum());
            }
            times.sort_by(f64::total_cmp);
            row += &format!(" {:>9.1}", times[2]);
        }
        let same = sums.windows(2).all(|pair| pair[0] == pair[1]);
        println!("{row}   {}", if same { "same checksum on every count" } else { "CHECKSUMS DIFFER" });
    }
}
