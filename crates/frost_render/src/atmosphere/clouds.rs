//! Two periodic weather tiles, shared by the cumulus volume, cirrus sheet and ground
//! shadows. Optical integration lives in frost_gfx alongside its fragment twin.
use super::{lighting::write, params::Params};
use frost_gfx::SkyData;
fn hash(x: i32, y: i32, seed: u64) -> f64 {
    let mut rng = frost_core::Rng::new(
        seed ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (y as u64).wrapping_mul(0xbf58476d1ce4e5b9),
    );
    f64::from(rng.next_f32())
}
fn noise(x: f64, y: f64, size: i32, seed: u64) -> f64 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let f = [x - x.floor(), y - y.floor()].map(|n| n * n * (3.0 - 2.0 * n));
    let read = |dx: i32, dy: i32| hash((ix + dx).rem_euclid(size), (iy + dy).rem_euclid(size), seed);
    (read(0, 0) * (1.0 - f[0]) + read(1, 0) * f[0]) * (1.0 - f[1])
        + (read(0, 1) * (1.0 - f[0]) + read(1, 1) * f[0]) * f[1]
}
#[cfg(test)]
pub(super) fn make(data: &mut SkyData, p: &Params) {
    for r in 0..128 {
        row(data, p, r);
    }
}
pub(super) fn row(data: &mut SkyData, p: &Params, row: usize) {
    let layer = (row / 64) as u64;
    let y = (row % 64) as u32;
    for x in 0..64 {
        let u = f64::from(x) / 63.0;
        let v = f64::from(y) / 63.0;
        let value = noise(u * 8.0, v * 8.0, 8, p.seed.wrapping_add(layer));
        write(data, [352, 64 + layer as u32 * 64, 64, 64], x, y, [value; 3]);
    }
}
