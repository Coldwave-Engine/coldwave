//! The clock stays outside gameplay. Run through `scripts/csharp-interop`.
use std::{path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let game = args.get(1).ok_or("give a project file and a target label")?;
    let label = args.get(2).ok_or("give a target label")?;
    let mut session = frost_remote::Session::load(Path::new(game))?;
    frost_profile::end_frame();
    let frame = frost_profile::last_frame();
    if label == "NativeAOT" && !frame.spans.iter().any(|span| span.name == "csharp.runtime.native") {
        return Err("the benchmark did not load the exported NativeAOT library".into());
    }
    for span in frame.spans {
        if span.name.starts_with("csharp.runtime.") {
            println!("csharp-interop: {} {:.3} ms ({label})", span.name, span.total_ns as f64 / 1e6);
        }
    }
    let names = ["World.Get", "World.Set", "World.Find", "World.Has", "Maths.Sin", "column walk"];
    for name in names {
        let mut times = Vec::new();
        for step in 0..120 {
            let start = Instant::now();
            session.step_recorded()?;
            let ns = start.elapsed().as_nanos();
            if session.steps() == 1 {
                println!("csharp-interop: first step {:.3} ms ({label})", ns as f64 / 1e6);
            }
            // Warm every loop, not just the first kind. No clock enters the script.
            if step >= 20 {
                times.push(ns);
            }
        }
        times.sort_unstable();
        let name = if name == "column walk" && label == "Luau" { "get/set walk" } else { name };
        println!("csharp-interop: {name} {:.2} ns/call ({label})", times[times.len() / 2] as f64 / 8192.0);
    }
    println!("csharp-interop: world checksum {:016x} ({label})", session.checksum());
    Ok(())
}
