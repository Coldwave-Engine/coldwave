//! Scene loading benchmark, independent of graphics and scripting.
//! Run with `cargo run --release -p frost_scene --example load -- 100000 [parser]`.

use std::fmt::Write;
use std::time::Instant;

use frost_core::{Schema, Value, World};

fn main() {
    let count: usize = std::env::args().nth(1).map(|n| n.parse().expect("entity count")).unwrap_or(100_000);
    // `parser` as the second argument: the general parser alone, as before the reader.
    frost_scene::parser_only(std::env::args().nth(2).as_deref() == Some("parser"));
    let mut text = String::new();
    for i in 0..count {
        writeln!(text, "[r{i}]\nTransform = {{ x = {}, y = {} }}", i % 1900, i % 1000).unwrap();
    }
    for _ in 0..3 {
        let mut world = World::new();
        world
            .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
            .unwrap();
        let start = Instant::now();
        let loaded = frost_scene::load(&mut world, &text).unwrap();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{count} entities, {} bytes, {ms:.3} ms, checksum {:016x}, {:?}",
            text.len(),
            world.checksum(),
            loaded.read
        );
    }
}
