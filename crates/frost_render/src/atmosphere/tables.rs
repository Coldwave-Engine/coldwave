//! Spherical Earth atmosphere: Beer-Lambert transmission, Rayleigh/Mie single scattering
//! and Hillaire's isotropic multiple-scattering closure L2/(1-f). All lengths in km,
//! radiance linear. Midpoint quadrature and portable f64 maths; no GPU integration.
use super::params::Params;
use frost_core::math::{exp, sqrt};
pub(super) const R: f64 = 6360.0;
const TOP: f64 = 6460.0;
const PI: f64 = std::f64::consts::PI;
const RAY: [f64; 3] = [0.005802, 0.013558, 0.033100];
const OZONE: [f64; 3] = [0.000650, 0.001881, 0.000085];

pub(super) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = sqrt(dot(v, v)).max(1e-12);
    v.map(|n| n / l)
}
pub(super) fn point(p: [f64; 3], d: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|c| p[c] + d[c] * t)
}
fn sphere(p: [f64; 3], d: [f64; 3], r: f64) -> Option<[f64; 2]> {
    let b = dot(p, d);
    let q = b * b - dot(p, p) + r * r;
    (q >= 0.0).then(|| [-b - sqrt(q), -b + sqrt(q)])
}
pub(super) fn path(p: [f64; 3], d: [f64; 3]) -> (f64, bool) {
    if let Some(t) = sphere(p, d, R).filter(|t| t[0] > 0.000001) {
        return (t[0], true);
    }
    (sphere(p, d, TOP).map_or(0.0, |t| t[1].max(0.0)), false)
}
fn medium(h: f64, turbidity: f64) -> ([f64; 3], [f64; 3], f64) {
    let ray = RAY.map(|b| b * exp(-h.max(0.0) / 8.0));
    let mie = 0.003996 * turbidity * exp(-h.max(0.0) / 1.2);
    let ozone = (1.0 - (h - 25.0).abs() / 15.0).max(0.0);
    let extinction = [0, 1, 2].map(|c| ray[c] + mie / 0.9 + OZONE[c] * ozone);
    (extinction, ray, mie)
}
pub(super) fn transmission(p: [f64; 3], d: [f64; 3], distance: f64, turbidity: f64) -> [f64; 3] {
    let dt = distance / 32.0;
    let mut tau = [0.0; 3];
    for i in 0..32 {
        let at = point(p, d, (f64::from(i) + 0.5) * dt);
        let (ext, _, _) = medium(sqrt(dot(at, at)) - R, turbidity);
        for c in 0..3 {
            tau[c] += ext[c] * dt;
        }
    }
    tau.map(|t| exp(-t))
}

#[derive(Debug)]
pub(super) struct Tables {
    pub trans: Vec<[f64; 3]>,
    pub multi: Vec<[f64; 3]>,
    pub turbidity: f64,
    pub albedo: f64,
}
fn sample(data: &[[f64; 3]], w: usize, h: usize, uv: [f64; 2]) -> [f64; 3] {
    let p = [uv[0].clamp(0.0, 1.0) * (w - 1) as f64, uv[1].clamp(0.0, 1.0) * (h - 1) as f64];
    let [x, y] = p.map(|n| n as usize);
    let [fx, fy] = [p[0] - x as f64, p[1] - y as f64];
    let (x1, y1) = ((x + 1).min(w - 1), (y + 1).min(h - 1));
    [0, 1, 2].map(|c| {
        (data[y * w + x][c] * (1.0 - fx) + data[y * w + x1][c] * fx) * (1.0 - fy)
            + (data[y1 * w + x][c] * (1.0 - fx) + data[y1 * w + x1][c] * fx) * fy
    })
}
impl Tables {
    pub fn empty(p: &Params) -> Self {
        Self {
            trans: vec![[0.0; 3]; 2048],
            multi: vec![[0.0; 3]; 256],
            turbidity: p.turbidity,
            albedo: p.albedo,
        }
    }
    #[cfg(test)]
    pub fn new(p: &Params) -> Self {
        let mut t = Self::empty(p);
        for index in 0..2304 {
            t.texel(index);
        }
        t
    }
    // One independent quadrature cell. A rebuild budgets transmittance and the more
    // expensive multiple-scattering cells separately, never against a wall clock.
    pub fn texel(&mut self, index: usize) {
        if index < 2048 {
            let x = (index % 64) as u32;
            let y = (index / 64) as u32;
            let at = [0.0, R + 0.001 + f64::from(y) / 31.0 * 99.999, 0.0];
            let mu = f64::from(x) / 63.0 * 2.0 - 1.0;
            let d = [sqrt((1.0 - mu * mu).max(0.0)), mu, 0.0];
            let (length, ground) = path(at, d);
            self.trans[index] = if ground { [0.0; 3] } else { transmission(at, d, length, self.turbidity) };
        } else {
            let x = ((index - 2048) % 16) as u32;
            let y = ((index - 2048) / 16) as u32;
            let at = [0.0, R + 0.001 + f64::from(y) / 15.0 * 99.999, 0.0];
            let mu = f64::from(x) / 15.0 * 2.0 - 1.0;
            let sun = [sqrt((1.0 - mu * mu).max(0.0)), mu, 0.0];
            let mut source = [0.0; 3];
            let mut fraction = [0.0; 3];
            for i in 0..32 {
                let d = super::lighting::sphere_direction(i, 32);
                let (length, ground) = path(at, d);
                let dt = length / 16.0;
                let mut tr = [1.0; 3];
                for j in 0..16 {
                    let pos = point(at, d, (f64::from(j) + 0.5) * dt);
                    let h = sqrt(dot(pos, pos)) - R;
                    let (ext, ray, mie) = medium(h, self.turbidity);
                    let sun_tr = self.sun(pos, sun);
                    for c in 0..3 {
                        let pass = exp(-ext[c] * dt);
                        let weight = tr[c] * (1.0 - pass) / ext[c].max(1e-9);
                        source[c] += weight * (ray[c] + mie) * sun_tr[c] / (4.0 * PI) / 32.0;
                        fraction[c] += weight * (ray[c] + mie) / 32.0;
                        tr[c] *= pass;
                    }
                }
                if ground {
                    let pos = point(at, d, length - 0.00001);
                    let n = unit(pos);
                    let sun_tr = self.sun(pos, sun);
                    for c in 0..3 {
                        source[c] += tr[c] * self.albedo * dot(n, sun).max(0.0) * sun_tr[c] / PI / 32.0;
                    }
                }
            }
            self.multi[index - 2048] = [0, 1, 2].map(|c| source[c] / (1.0 - fraction[c].min(0.98)));
        }
    }
    pub fn sun(&self, p: [f64; 3], sun: [f64; 3]) -> [f64; 3] {
        let r = sqrt(dot(p, p));
        let mu = dot(p, sun) / r;
        if path(p, sun).1 {
            return [0.0; 3];
        }
        sample(&self.trans, 64, 32, [mu * 0.5 + 0.5, (r - R - 0.001) / 99.999])
    }
    pub fn radiance(&self, at: [f64; 3], d: [f64; 3], sun: [f64; 3]) -> [f64; 3] {
        let (length, ground) = path(at, d);

        let mu = dot(d, sun).clamp(-1.0, 1.0);
        let ray_phase = 3.0 * (1.0 + mu * mu) / (16.0 * PI);
        let g = 0.8;
        let den = 1.0 + g * g - 2.0 * g * mu;
        let mie_phase = (1.0 - g * g) / (4.0 * PI * den * sqrt(den));
        let mut tr = [1.0; 3];
        let mut light = [0.0; 3];
        for i in 0..24 {
            let a = f64::from(i) / 24.0;
            let b = f64::from(i + 1) / 24.0;
            let dt = length * (b * b - a * a);
            let pos = point(at, d, length * (a * a + b * b) * 0.5);
            let r = sqrt(dot(pos, pos));
            let h = r - R;
            let (ext, ray, mie) = medium(h, self.turbidity);
            let sun_tr = self.sun(pos, sun);
            let multi = sample(&self.multi, 16, 16, [dot(pos, sun) / r * 0.5 + 0.5, (h - 0.001) / 99.999]);
            for c in 0..3 {
                let pass = exp(-ext[c] * dt);
                let source = (ray[c] * ray_phase + mie * mie_phase) * sun_tr[c] + (ray[c] + mie) * multi[c];
                light[c] += tr[c] * source * (1.0 - pass) / ext[c].max(1e-9);
                tr[c] *= pass;
            }
        }
        if ground {
            let pos = point(at, d, length - 0.00001);
            let sun_tr = self.sun(pos, sun);
            let multi = sample(&self.multi, 16, 16, [dot(unit(pos), sun) * 0.5 + 0.5, 0.0]);
            for c in 0..3 {
                light[c] += tr[c] * self.albedo * (dot(unit(pos), sun).max(0.0) * sun_tr[c] / PI + multi[c]);
            }
        }
        light.map(|v| v * 4.0)
    }
}
