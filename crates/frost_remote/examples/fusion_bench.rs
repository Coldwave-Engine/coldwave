//! Reproduce simulation-only Fusion measurements without linking a window or CLI.
//! cargo run --release -p frost_remote --example fusion_bench --features dotnet -- GAME [MODULE_DIR]
#[cfg(feature = "dotnet")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs, path::Path, time::Instant};
    let args: Vec<_> = std::env::args().collect();
    let game = args.get(1).ok_or("give a game.toml, optionally a folder for its Fusion module")?;
    let mut session = frost_remote::Session::load(Path::new(game))?;
    if let Some(out) = args.get(2) {
        let fusion = session.fusion()?;
        fs::create_dir_all(out)?;
        fs::write(Path::new(out).join("compiled.wasm"), &fusion.bytes)?;
        for (name, description) in
            session.scripts().iter().filter(|n| n.ends_with(".cs")).zip(fusion.descriptions)
        {
            let path = Path::new(out).join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, description)?;
        }
        println!("module_bytes={} widened={}", fusion.bytes.len(), fusion.widened);
    }
    let mut times = Vec::new();
    for step in 0..360 {
        let start = Instant::now();
        session.step_recorded()?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        if step >= 30 {
            times.push(elapsed);
        }
        frost_profile::end_frame();
    }
    times.sort_by(f64::total_cmp);
    println!(
        "median_ms={:.6} p99_ms={:.6} checksum={:016x} steps=360 warm=30",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        session.checksum()
    );
    Ok(())
}

#[cfg(not(feature = "dotnet"))]
fn main() {
    eprintln!("fusion_bench needs --features dotnet");
}
