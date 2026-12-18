//! Twin of shaders/celestial.wgsl: angular discs, phase, aureoles and catalogue.
use crate::{sky_uv, SkyData};
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt().max(0.000001);
    v.map(|x| x / l)
}
impl SkyData {
    fn disc(&self, ray: [f32; 3], centre: [f32; 3], moon: bool) -> [f32; 3] {
        if dot(ray, centre) < 0.99 {
            return [0.0; 3];
        }
        let right =
            if centre[1].abs() < 0.99 { unit(cross(centre, [0.0, 1.0, 0.0])) } else { [1.0, 0.0, 0.0] };
        let up = cross(right, centre);
        let flatten = if moon { 1.0 } else { 0.78 + 0.22 * (centre[1].max(0.0) * 20.0).min(1.0) };
        let u = dot(ray, right) / 0.00465;
        let v = dot(ray, up) / (0.00465 * flatten);
        let r = u * u + v * v;
        if r >= 1.0 {
            return [0.0; 3];
        }
        let z = (1.0 - r).sqrt();
        if !moon {
            return [0, 1, 2].map(|c| self.weather[7][c] * (0.4 + 0.6 * z) * 24.0);
        }
        let normal = [0, 1, 2].map(|c| right[c] * u + up[c] * v - centre[c] * z);
        let lit = dot(normal, self.sun).max(0.0);
        let maria = self.sample([352, 128, 64, 64], [u * 0.28 + 0.5, v * 0.28 + 0.5])[0];
        [0.62, 0.72, 0.95]
            .map(|c| c * (lit * (0.65 + 0.35 * maria) + 0.018) * (0.25 + 0.75 * self.weather[0][0]))
    }
    /// True half-degree sun/moon, atmospheric flattening, limb darkening and stars.
    pub fn celestial(&self, ray: [f32; 3]) -> [f32; 3] {
        if ray[1] <= 0.0 {
            return [0.0; 3];
        }
        let sun = self.disc(ray, self.sun, false);
        let moon = self.disc(ray, self.moon, true);
        let ds = [0, 1, 2].map(|c| ray[c] - self.sun[c]);
        let dm = [0, 1, 2].map(|c| ray[c] - self.moon[c]);
        let width = 0.00018 + self.weather[0][1] * 0.00012;
        let aureole = 0.13 / (1.0 + dot(ds, ds) / width);
        let halo = self.weather[0][0] * 0.05 / (1.0 + dot(dm, dm) / 0.00022);
        let mut rgb = [0, 1, 2].map(|c| {
            sun[c] + moon[c] + self.weather[7][c] * aureole + [0.45, 0.63, 1.0][c] * halo * self.weather[7][3]
        });
        if !self.stars || self.weather[0][0] <= 0.0 {
            return rgb;
        }
        let cell = sky_uv(ray).map(|n| (n * 64.0).floor() as i32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (cell[0] + dx, cell[1] + dy);
                if !(0..64).contains(&x) || !(0..64).contains(&y) {
                    continue;
                }
                let star = self.texels[(y as u32 * self.size()[0] + 416 + x as u32) as usize];
                let delta = [0, 1, 2].map(|c| ray[c] - star[c]);
                let energy = star[3].abs();
                let radius = 0.00065 + 0.0012 * energy.sqrt();
                let shape = (1.0 - dot(delta, delta) / (radius * radius)).clamp(0.0, 1.0);
                let cycle = self.weather[3][2] * 0.013 + energy * 17.0;
                let twinkle = 0.88 + 0.12 * ((cycle - cycle.floor()) * 2.0 - 1.0).abs();
                let color = if star[3] < 0.0 { [1.0, 0.78, 0.58] } else { [0.76, 0.86, 1.0] };
                for c in 0..3 {
                    rgb[c] += color[c] * energy * shape * shape * twinkle * self.weather[0][0];
                }
            }
        }
        rgb
    }
}
