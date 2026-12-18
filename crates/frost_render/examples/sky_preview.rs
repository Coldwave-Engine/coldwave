//! CPU diagnostic, using the fragment twin. Not a kept shot or GPU parity evidence.
use frost_core::{Space, Value, World};
use frost_gfx::Camera;
use std::{
    io::{BufWriter, Write},
    time::Instant,
};
fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|n| n / l)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 4 {
        return Err("usage: sky_preview <look> <hour> out.ppm".into());
    }
    let hour: f32 = args[2].parse()?;
    let mut world = World::new();
    let mut renderer = frost_render::Renderer::in_space(&mut world, false, Space::Three)?;
    let sky = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, sky)?;
    world.set(e, sky, "look", Value::Str(args[1].clone()))?;
    world.set(e, sky, "time", Value::F32(hour))?;
    world.set(e, sky, "turn", Value::F32(-70.0))?;
    let begin = Instant::now();
    let view = renderer.frame_lighting(&world, Camera::pixels(1920.0, 1080.0)).unwrap();
    let data = view.atmosphere.unwrap();
    eprintln!("cold sky {:?}", begin.elapsed());
    let mut file = BufWriter::new(std::fs::File::create(&args[3])?);
    file.write_all(b"P6\n1920 1080\n255\n")?;
    // Same broad lens for each look. Face the light's azimuth, with enough elevation
    // to show the real half-degree moon at midnight; no hand-painted preview elements.
    let light = if data.sun[1] < -0.15 { data.moon } else { data.sun };
    let horizontal = unit([light[0], 0.0, light[2]]);
    let forward = [horizontal[0] * 0.9063078, 0.4226183, horizontal[2] * 0.9063078];
    let up = [-horizontal[0] * 0.4226183, 0.9063078, -horizontal[2] * 0.4226183];
    let right = [-horizontal[2], 0.0, horizontal[0]];
    let mut row = Vec::with_capacity(1920 * 3);
    let frame = Instant::now();
    for y in 0..1080 {
        row.clear();
        for x in 0..1920 {
            let dx = (x as f32 + 0.5 - 960.0) / 960.0 * 1.2;
            let dy = (540.0 - y as f32 - 0.5) / 960.0 * 1.2;
            let ray = unit(std::array::from_fn(|c| forward[c] + right[c] * dx + up[c] * dy));
            let rgb = data.radiance(ray);
            // Raw LDR diagnostic; the showcase's ACES presentation is checked separately.
            row.extend(rgb.map(frost_core::srgb_byte));
        }
        file.write_all(&row)?;
    }
    file.flush()?;
    eprintln!("1920x1080 CPU twin (including PPM write) {:?}", frame.elapsed());
    Ok(())
}
