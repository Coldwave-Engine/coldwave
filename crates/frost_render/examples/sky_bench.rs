//! Reproducible native/wasm CPU cost; no graphics adapter or assets are needed.
use frost_core::{Space, Value, World};
use frost_gfx::Camera;
use std::{hint::black_box, time::Instant};
fn main() {
    let mut world = World::new();
    let mut renderer = frost_render::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("desert".into())).unwrap();
    let camera = Camera::pixels(1920.0, 1080.0);
    let start = Instant::now();
    let mut held = renderer.frame_lighting(&world, camera);
    black_box(&held);
    println!("cold_ms {:.4}", start.elapsed().as_secs_f64() * 1000.0);
    for mode in ["still", "weather", "day", "haze", "midnight"] {
        if mode == "midnight" {
            world.set(e, id, "time", Value::F32(23.52)).unwrap();
            black_box(renderer.frame_lighting(&world, camera));
        }
        let mut timings = Vec::new();
        let mut slices = Vec::new();
        frost_profile::end_frame();
        for step in 0..960 {
            world.advance_change_tick();
            if mode == "weather" {
                world.set(e, id, "cloud_coverage", Value::F32(0.08 + step as f32 * 0.0001)).unwrap();
            }
            if mode == "midnight" {
                world.set(e, id, "time", Value::F32((23.52 + step as f32 * 0.001) % 24.0)).unwrap();
            }
            if mode == "day" {
                world.set(e, id, "time", Value::F32(12.0 + step as f32 * 0.001)).unwrap();
            }
            if mode == "haze" {
                world.set(e, id, "turbidity", Value::F32(2.0 + step as f32 * 0.0001)).unwrap();
            }
            let start = Instant::now();
            let next = renderer.frame_lighting(&world, camera);
            black_box(&held);
            held = next;
            timings.push(start.elapsed().as_secs_f64() * 1000.0);
            frost_profile::end_frame();
            slices.push(
                frost_profile::last_frame()
                    .spans
                    .iter()
                    .find(|s| s.name == "sky.slice")
                    .map_or(0.0, |s| s.total_ns as f64 / 1e6),
            );
        }
        timings.sort_by(f64::total_cmp);
        let rebuilt = slices.iter().filter(|ms| **ms > 0.0).count();
        slices.sort_by(f64::total_cmp);
        println!("sky.slice: frames {rebuilt}/960 median_ms {:.4} max_ms {:.4}", slices[480], slices[959]);
        println!(
            "{mode}: n=960 median_ms {:.4} p95_ms {:.4} max_ms {:.4}",
            timings[480], timings[912], timings[959]
        );
    }
    captured_still();
}

// Off-screen draws settle first. Time that path too, with no animated lighting.
fn captured_still() {
    let mut world = World::new();
    let mut renderer = frost_render::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    for field in ["cloud_coverage", "cirrus_coverage", "wind_x", "wind_z"] {
        world.set(e, id, field, Value::F32(0.0)).unwrap();
    }
    let camera = Camera::pixels(1920.0, 1080.0);
    renderer.settle_sky(&world, camera);
    frost_profile::end_frame();
    let mut timings = Vec::new();
    let mut slices = 0;
    for _ in 0..200 {
        world.advance_change_tick();
        let start = Instant::now();
        renderer.settle_sky(&world, camera);
        black_box(renderer.frame_lighting(&world, camera));
        timings.push(start.elapsed().as_secs_f64() * 1000.0);
        frost_profile::end_frame();
        slices += frost_profile::last_frame()
            .spans
            .iter()
            .filter(|s| s.name == "sky.slice")
            .map(|s| s.count)
            .sum::<u32>();
    }
    timings.sort_by(f64::total_cmp);
    println!(
        "captured still: n=200 median_ms {:.4} p95_ms {:.4} max_ms {:.4}; sky.slice count {slices}",
        timings[100], timings[190], timings[199]
    );
}
