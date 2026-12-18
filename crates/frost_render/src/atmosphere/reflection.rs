//! The GGX quadrature never changes. Retain its exact sample coordinates and weights;
//! only the environment texels are read again. Each output keeps its original sum order.
use super::{
    lighting::direction,
    tables::{dot, unit},
};
use frost_core::math::{cos, sin, sqrt};
use frost_gfx::{SkyData, SKY_RECTS};
use std::sync::{Arc, OnceLock};

#[derive(Debug)]
struct Sample {
    indices: [u16; 4],
    fraction: [f32; 2],
    weight: f64,
}

fn plan(row: u32) -> &'static [[Sample; 32]; 32] {
    // Boxed: an empty row's bytes are not all zero, so 192 rows of 24 KB in place would be
    // 4.7 MB of every game's file.
    static ROWS: [OnceLock<Box<[[Sample; 32]; 32]>>; 192] = [const { OnceLock::new() }; 192];
    ROWS[row as usize].get_or_init(|| {
        let rough = (row / 32) as f64 / 5.0;
        let a = rough * rough;
        let samples: [[f64; 3]; 32] = std::array::from_fn(|i| {
            let u = (i as f64 + 0.5) / 32.0;
            let v = f64::from((i as u32).reverse_bits()) / 4294967296.0;
            let ct = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
            let st = sqrt((1.0 - ct * ct).max(0.0));
            [st * cos(2.0 * std::f64::consts::PI * v), st * sin(2.0 * std::f64::consts::PI * v), ct]
        });
        Box::new(std::array::from_fn(|x| {
            let n = direction([x as f64 / 31.0, f64::from(row % 32) / 31.0]);
            let t = unit(if n[1].abs() < 0.99 { [-n[2], 0.0, n[0]] } else { [0.0, n[2], -n[1]] });
            let b = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]];
            std::array::from_fn(|i| {
                let sample = samples[i];
                let h = [0, 1, 2].map(|c| t[c] * sample[0] + b[c] * sample[1] + n[c] * sample[2]);
                let d = [0, 1, 2].map(|c| 2.0 * dot(n, h) * h[c] - n[c]);
                let uv = frost_gfx::sky_uv(d.map(|v| v as f32));
                let p = uv.map(|v| v.clamp(0.0, 1.0) * 63.0);
                let a = p.map(|v| v.floor() as usize);
                let fraction = [0, 1].map(|k| ((p[k] - a[k] as f32) * 256.0 + 0.5).floor() / 256.0);
                let at = |dx: usize, dy: usize| (a[1] + dy).min(63) * 64 + (a[0] + dx).min(63);
                Sample {
                    indices: [at(0, 0), at(1, 0), at(0, 1), at(1, 1)].map(|i| i as u16),
                    fraction,
                    weight: dot(n, d).max(0.0),
                }
            })
        }))
    })
}

#[derive(Debug, Default)]
struct Work {
    texels: Option<Arc<Vec<[f32; 4]>>>,
    wide: usize,
    range: std::ops::Range<u32>,
    out: Vec<[f32; 4]>,
}

impl Work {
    fn run(&mut self) {
        self.out.clear();
        let texels = self.texels.take().expect("reflection input");
        for row in self.range.clone() {
            for samples in plan(row) {
                let mut rgb = [0.0; 3];
                let mut weight = 0.0;
                for sample in samples {
                    let [a, b, c, d] = sample
                        .indices
                        .map(|i| texels[(64 + usize::from(i) / 64) * self.wide + usize::from(i) % 64]);
                    let f = sample.fraction;
                    for k in 0..3 {
                        let value = (a[k] * (1.0 - f[0]) + b[k] * f[0]) * (1.0 - f[1])
                            + (c[k] * (1.0 - f[0]) + d[k] * f[0]) * f[1];
                        rgb[k] += f64::from(value) * sample.weight;
                    }
                    weight += sample.weight;
                }
                let rgb = rgb.map(|v| (v / weight.max(1e-9)) as f32);
                self.out.push([rgb[0], rgb[1], rgb[2], 1.0]);
            }
        }
    }
}

/// A persistent, bounded pool owns its scratch blocks across calls. No borrowed world
/// or renderer crosses a thread, and the web never creates a worker. Small live slices
/// run on the caller; an exact capture can split its independent rows.
pub(super) fn rows(data: &mut SkyData, range: std::ops::Range<u32>) {
    static POOL: OnceLock<std::sync::Mutex<Pool>> = OnceLock::new();
    let mut pool = POOL.get_or_init(|| std::sync::Mutex::new(Pool::new(workers()))).lock().unwrap();
    pool.run(data, range);
}

#[cfg(target_arch = "wasm32")]
fn workers() -> usize {
    1
}
#[cfg(not(target_arch = "wasm32"))]
fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

#[derive(Debug)]
struct Pool {
    blocks: Vec<Work>,
    #[cfg(not(target_arch = "wasm32"))]
    threads: Vec<(std::sync::mpsc::SyncSender<Work>, std::sync::mpsc::Receiver<Work>)>,
}

impl Pool {
    #[cfg(target_arch = "wasm32")]
    fn new(_: usize) -> Self {
        Self { blocks: vec![Work::default()] }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new(count: usize) -> Self {
        let mut pool = Self { blocks: (0..count).map(|_| Work::default()).collect(), threads: Vec::new() };
        for i in 1..count {
            let (send, input) = std::sync::mpsc::sync_channel::<Work>(1);
            let (output, receive) = std::sync::mpsc::sync_channel(1);
            if std::thread::Builder::new()
                .name(format!("sky-{i}"))
                .spawn(move || {
                    while let Ok(mut work) = input.recv() {
                        work.run();
                        if output.send(work).is_err() {
                            break;
                        }
                    }
                })
                .is_err()
            {
                break;
            }
            pool.threads.push((send, receive));
        }
        pool.blocks.truncate(pool.threads.len() + 1);
        pool
    }

    fn run(&mut self, data: &mut SkyData, range: std::ops::Range<u32>) {
        let count = if range.len() < 16 { 1 } else { self.blocks.len() };
        let rows = range.len().div_ceil(count) as u32;
        let wide = data.size()[0] as usize;
        for (i, work) in self.blocks[..count].iter_mut().enumerate() {
            work.range = (range.start + i as u32 * rows).min(range.end)
                ..(range.start + (i + 1) as u32 * rows).min(range.end);
            work.wide = wide;
            work.texels = Some(data.texels.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        for i in 1..count {
            self.threads[i - 1].0.send(std::mem::take(&mut self.blocks[i])).unwrap();
        }
        self.blocks[0].run();
        #[cfg(not(target_arch = "wasm32"))]
        for i in 1..count {
            self.blocks[i] = self.threads[i - 1].1.recv().unwrap();
        }
        // All readers released the shared atlas. Write once without copy-on-write.
        let texels = data.texels_mut();
        for work in &self.blocks[..count] {
            for (row, values) in work.range.clone().zip(work.out.as_chunks::<32>().0) {
                let rect = SKY_RECTS[(row / 32 + 1) as usize];
                let first = (rect[1] as usize + row as usize % 32) * wide + rect[0] as usize;
                texels[first..first + 32].copy_from_slice(values);
            }
        }
    }
}

#[cfg(test)]
#[path = "reflection_tests.rs"]
mod tests;
