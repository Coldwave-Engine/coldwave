//! The optimized quadrature is held to the original arithmetic, including order.
use super::super::lighting::{environment, write};
use super::*;
const PI: f64 = std::f64::consts::PI;

#[test]
fn every_reflection_byte_matches_the_original_at_every_worker_count() {
    for side in [0, 1024] {
        let mut original = SkyData::default();
        original.set_picture(side);
        for (i, pixel) in original.texels_mut().iter_mut().enumerate() {
            *pixel = std::array::from_fn(|c| ((i * 13 + c * 71) % 997) as f32 / 333.0);
        }
        let mut expected = original.clone();
        for row in 0..192 {
            reference(&mut expected, row);
        }
        let bits = |data: &SkyData| data.texels.iter().map(|p| p.map(f32::to_bits)).collect::<Vec<_>>();
        for count in [1, 2, 4, 8] {
            let mut pool = Pool::new(count);
            let mut got = original.clone();
            pool.run(&mut got, 0..192);
            assert_eq!(bits(&got), bits(&expected), "side={side}, workers={count}");
            // Reuse the same workers/scratch and the live-frame four-row slice.
            for first in (0..192).step_by(4) {
                pool.run(&mut got, first..first + 4);
            }
            assert_eq!(bits(&got), bits(&expected));
        }
    }
}

fn reference(data: &mut SkyData, row: u32) {
    let level = (row / 32) as usize;
    let y = row % 32;
    let rect = SKY_RECTS[level + 1];
    let rough = level as f64 / 5.0;
    let a = rough * rough;
    let samples: [[f64; 3]; 32] = std::array::from_fn(|i| {
        let u = (i as f64 + 0.5) / 32.0;
        let v = f64::from((i as u32).reverse_bits()) / 4294967296.0;
        let ct = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
        let st = sqrt((1.0 - ct * ct).max(0.0));
        [st * cos(2.0 * PI * v), st * sin(2.0 * PI * v), ct]
    });
    for x in 0..32 {
        let n = direction([f64::from(x) / 31.0, f64::from(y) / 31.0]);
        let t = unit(if n[1].abs() < 0.99 { [-n[2], 0.0, n[0]] } else { [0.0, n[2], -n[1]] });
        let b = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]];
        let mut rgb = [0.0; 3];
        let mut weight = 0.0;
        for sample in &samples {
            let h = [0, 1, 2].map(|c| t[c] * sample[0] + b[c] * sample[1] + n[c] * sample[2]);
            let d = [0, 1, 2].map(|c| 2.0 * dot(n, h) * h[c] - n[c]);
            let w = dot(n, d).max(0.0);
            let sample = environment(data, d.map(|v| v as f32));
            for c in 0..3 {
                rgb[c] += f64::from(sample[c]) * w;
            }
            weight += w;
        }
        write(data, rect, x, y, rgb.map(|v| v / weight.max(1e-9)));
    }
}

#[test]
#[ignore = "CPU measurement, run alone with --nocapture"]
fn reflection_cpu_measurement() {
    let mut data = SkyData::default();
    for (i, p) in data.texels_mut().iter_mut().enumerate() {
        *p = [(i % 997) as f32 / 333.0; 4];
    }
    let mut measure = |name: &str, run: &mut dyn FnMut(&mut SkyData)| {
        run(&mut data);
        let mut times = Vec::new();
        for _ in 0..31 {
            let start = std::time::Instant::now();
            run(&mut data);
            std::hint::black_box(&data);
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        println!("{name}: median {:.4} ms, p95 {:.4} ms", times[15], times[29]);
    };
    measure("original", &mut |data| {
        for row in 0..192 {
            reference(data, row);
        }
    });
    for count in [1, 2, 4, 8] {
        let mut pool = Pool::new(count);
        measure(&format!("cached, {count} workers"), &mut |data| pool.run(data, 0..192));
    }
}
