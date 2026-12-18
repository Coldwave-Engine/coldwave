//! Per-fragment weather twin of shaders/clouds.wgsl. Only explicit tile loads,
//! sums, products and square roots: no hardware filtering or platform noise.
use crate::SkyData;
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
impl SkyData {
    fn noise(&self, p: [f32; 2], layer: u32) -> f32 {
        self.sample([352, 64 + layer * 64, 64, 64], p.map(|x| x - x.floor()))[0]
    }
    /// Density at a place on a cloud sheet; also used for light taps and ground shadows.
    pub fn cloud_amount(&self, at: [f32; 2], layer: u32) -> f32 {
        let w = self.weather[1 + layer as usize];
        if w[0] <= 0.0 {
            return 0.0;
        }
        let mut p = [(at[0] - self.weather[3][0]) / 4800.0, (at[1] - self.weather[3][1]) / 4800.0];
        if layer == 1 {
            p = [p[0] * 0.3 + p[1] * 0.08, p[1] * 1.2];
        }
        let warp = [
            self.noise([p[0] * 0.7 + 0.13, p[1] * 0.7 + 0.61], layer),
            self.noise([p[0] * 0.7 + 0.73, p[1] * 0.7 + 0.29], layer),
        ];
        p = [p[0] + (warp[0] - 0.5) * 0.08, p[1] + (warp[1] - 0.5) * 0.08];
        let mut n = 0.0;
        let mut weight = 0.57;
        for _ in 0..6 {
            n += self.noise(p, layer) * weight;
            p = [p[0] * 1.6 + p[1] * 1.2 + 0.17, -p[0] * 1.2 + p[1] * 1.6 + 0.31];
            weight *= 0.5;
        }
        let threshold = 0.76 - w[0] * 0.50;
        let body = smooth(threshold, threshold + 0.17, n);
        body * w[1]
    }
    // Density in a 600 m slab. A column's coverage sets its billowing top; height
    // shears the noise and erosion removes material, including at the silhouette.
    fn volume_density(&self, p: [f32; 2], height: f32) -> f32 {
        if !(0.0..1.0).contains(&height) {
            return 0.0;
        }
        let column = self.cloud_amount([p[0] + height * 40.0, p[1] - height * 30.0], 0);
        let body = column / self.weather[1][1].max(0.0001);
        let top = 0.25 + body * 0.75;
        let shape = smooth(0.0, 0.12, height) * (1.0 - smooth(top * 0.55, top, height));
        let erosion = self.noise(
            [
                (p[0] - self.weather[3][0]) / 600.0 + height * 0.7,
                (p[1] - self.weather[3][1]) / 600.0 - height * 0.9,
            ],
            0,
        );
        (body * shape - erosion * 0.22 * (1.0 - body * 0.5)).max(0.0) * self.weather[1][1]
    }
    // Positive, monotone approximation to exp(-tau), shared verbatim with WGSL.
    fn cloud_pass(tau: f32) -> f32 {
        1.0 / (1.0 + tau + tau * tau * (0.5 + tau * (0.16666667 + 0.041666667 * tau)))
    }
    fn volume_light(&self, p: [f32; 2], height: f32, light: [f32; 3]) -> f32 {
        let edge = if light[1] >= 0.0 { 1.0 - height } else { height };
        let length = (edge / light[1].abs().max(0.08)).min(3.0);
        let mut depth = 0.0;
        for j in 0..2 {
            let t = (j as f32 + 0.5) * length * 0.5;
            depth += self.volume_density(
                [p[0] + light[0] * t * 600.0, p[1] + light[2] * t * 600.0],
                height + light[1] * t,
            );
        }
        Self::cloud_pass(depth * length * 2.0)
    }
    fn cumulus(&self, dir: [f32; 3], distance: f32, rgb: [f32; 3]) -> [f32; 3] {
        let light = if self.sun[1] > -0.06 { self.sun } else { self.moon };
        let mu = (dir[0] * light[0] + dir[1] * light[1] + dir[2] * light[2]).clamp(-1.0, 1.0);
        let den = 1.0 + 0.76 * 0.76 - 2.0 * 0.76 * mu;
        let phase = (1.0 - 0.76 * 0.76) / (den * den.sqrt());
        let path = 1.0 / dir[1].max(0.15);
        let mut transmitted = 1.0;
        let mut scatter = [0.0; 3];
        // Analytic slab: integrate one column with four height midpoints and the
        // slant path length. Two light midpoints each: at most 12 densities. Keeping
        // the footprint fixed avoids four separated copies of small distant clouds.
        let p = [self.weather[4][0] + dir[0] * distance, self.weather[4][2] + dir[2] * distance];
        for i in 0..4 {
            let height = (i as f32 + 0.5) * 0.25;
            let density = self.volume_density(p, height);
            if density <= 0.0 {
                continue;
            }
            let alpha = 1.0 - Self::cloud_pass(density * path);
            let lit = self.volume_light(p, height, light);
            let powder = 1.0 - Self::cloud_pass(density * 2.0);
            let direct = lit * (0.85 + powder * 0.35 + phase * 0.12);
            for (c, sum) in scatter.iter_mut().enumerate() {
                let source = (self.weather[5][c] + self.moon_color[c] * 1.6) * direct
                    + self.weather[6][c] * (0.45 + height * 0.55);
                *sum += transmitted * alpha * source;
            }
            transmitted *= 1.0 - alpha;
        }
        let fade = smooth(0.04, 0.22, dir[1]);
        [0, 1, 2].map(|c| rgb[c] * (1.0 - fade + transmitted * fade) + scatter[c] * fade)
    }
    /// Finite cumulus volume below a thin cirrus shell, both lit in linear HDR.
    pub fn clouds(&self, dir: [f32; 3], mut rgb: [f32; 3]) -> [f32; 3] {
        if self.weather[0][3] < 0.5 || dir[1] <= 0.0 {
            return rgb;
        }
        for layer in [1, 0] {
            let w = self.weather[1 + layer as usize];
            if w[0] <= 0.0 {
                continue;
            }
            let h = (w[2] - self.weather[4][1]).max(1.0);
            let b = 6360000.0 * dir[1];
            let distance = 12720000.0 * h / ((b * b + 12720000.0 * h).sqrt() + b);
            if layer == 0 {
                rgb = self.cumulus(dir, distance, rgb);
                continue;
            }
            let p = [self.weather[4][0] + dir[0] * distance, self.weather[4][2] + dir[2] * distance];
            let amount = self.cloud_amount(p, layer);
            let fade = smooth(0.08, 0.45, dir[1]);
            let alpha = (1.0 - 1.0 / (1.0 + amount * 5.0)) * fade * 0.25;
            if alpha <= 0.0 {
                continue;
            }
            let light_dir = if self.sun[1] > -0.06 { self.sun } else { self.moon };
            let tap1 = self.cloud_amount([p[0] + light_dir[0] * 420.0, p[1] + light_dir[2] * 420.0], layer);
            let tap2 = self.cloud_amount([p[0] + light_dir[0] * 1100.0, p[1] + light_dir[2] * 1100.0], layer);
            let transmission = 1.0 / (1.0 + (tap1 + tap2) * 2.4 + amount * 0.7);
            let mu = (dir[0] * light_dir[0] + dir[1] * light_dir[1] + dir[2] * light_dir[2]).clamp(-1.0, 1.0);
            let den = 1.0 + 0.76 * 0.76 - 2.0 * 0.76 * mu;
            let phase = (1.0 - 0.76 * 0.76) / (den * den.sqrt());
            let powder = 1.0 - 1.0 / (1.0 + amount * 3.0);
            let silver = phase * 0.10 / (1.0 + amount * amount * 8.0);
            let direct = transmission * (0.6 + 0.4 * powder) + silver;
            let ambient = self.weather[6];
            for c in 0..3 {
                let light = self.weather[5][c] + self.moon_color[c] * 1.6;
                let cloud = light * direct + ambient[c] * (0.36 + 0.24 / (1.0 + amount * 2.0));
                rgb[c] = rgb[c] * (1.0 - alpha) + cloud * alpha;
            }
        }
        rgb
    }
    /// Adapted night airglow, galactic dust lanes, twilight and ground bounce; the first
    /// two times how bright the night is (`weather[5][3]`, 1 as drawn).
    pub fn night_sky(&self, d: [f32; 3]) -> [f32; 3] {
        let dark = self.weather[0][0];
        let band = (1.0 - (d[0] * 0.421 + d[1] * 0.316 + d[2] * 0.843).abs() / 0.24).max(0.0);
        let dust = self.noise([d[0] * 0.9 + 0.4, d[2] * 0.9 + 0.5], 1);
        let milky = band * band * (0.3 + dust * 0.7);
        let horizon = (1.0 - d[1].abs()).max(0.0);
        let anti = (1.0 - (d[0] * self.sun[0] + d[2] * self.sun[2])).clamp(0.0, 2.0) * 0.5;
        let twilight = (1.0 - (self.sun[1] + 0.055).abs() / 0.12).max(0.0);
        let belt = smooth(0.0, 0.10, d[1]) * (1.0 - smooth(0.12, 0.32, d[1])) * anti * twilight;
        let lingering = smooth(-0.30, -0.04, self.sun[1]) * (1.0 - smooth(0.0, 0.25, self.sun[1]));
        let warm = lingering * (0.45 + 0.55 * horizon) * (1.0 - 0.45 * anti);
        let bounce = (1.0 - smooth(0.0, 0.09, d[1].abs())) * self.weather[0][2];
        [0, 1, 2].map(|c| {
            (dark
                * self.weather[5][3]
                * ([0.024, 0.042, 0.078][c] * (0.55 + 0.45 * horizon) + [0.012, 0.015, 0.025][c] * milky)
                + [0.16, 0.075, 0.03][c] * warm
                + [0.13, 0.043, 0.070][c] * belt
                + [0.09, 0.065, 0.035][c] * bounce * (1.0 - dark))
                * self.weather[1 + c][3]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab() -> SkyData {
        let mut data = SkyData::default();
        data.weather[0][3] = 1.0;
        data.weather[1] = [1.0, 1.0, 1800.0, 1.0];
        data.texels_mut().fill([0.8; 4]);
        data
    }

    #[test]
    fn finite_density_and_light_depth_distinguish_the_top_from_the_base() {
        let data = slab();
        let p = [0.0; 2];
        assert_eq!(data.volume_density(p, -0.1), 0.0);
        assert_eq!(data.volume_density(p, 1.0), 0.0);
        assert!(data.volume_density(p, 0.3) > data.volume_density(p, 0.9));
        let base = data.volume_light(p, 0.15, [0.0, 1.0, 0.0]);
        let top = data.volume_light(p, 0.85, [0.0, 1.0, 0.0]);
        assert!(top > base * 2.0, "lit top {top}, shaded base {base}");
        let below = data.volume_light(p, 0.15, [0.0, -1.0, 0.0]);
        assert!(below > base * 2.0, "sun below the slab lights its underside: {below}, {base}");
        let mut dense = data.clone();
        dense.weather[1][1] = 4.0;
        assert!(dense.volume_light(p, 0.15, [0.0, 1.0, 0.0]) < base);
    }

    #[test]
    fn sun_facing_thin_clouds_have_a_silver_lining() {
        let mut data = slab();
        data.sun = [0.8, 0.6, 0.0];
        data.weather[5] = [1.0, 0.9, 0.8, 0.0];
        data.weather[1][1] = 0.25;
        let facing = data.clouds([0.8, 0.6, 0.0], [0.0; 3]);
        let away = data.clouds([-0.8, 0.6, 0.0], [0.0; 3]);
        assert!(facing[0] > away[0] * 2.0, "forward scattering rim: {facing:?}, {away:?}");
    }

    #[test]
    fn erosion_softens_edges_and_zero_density_preserves_hdr_behind() {
        let mut data = slab();
        let mut previous = 0.0;
        for i in 0..101 {
            let value = i as f32 / 100.0;
            data.texels_mut().fill([value; 4]);
            let density = data.volume_density([0.0; 2], 0.3);
            assert!((density - previous).abs() < 0.15, "no hard density cutoff");
            previous = density;
        }
        data.weather[1][1] = 0.0;
        let hdr = [24.0, 12.0, 6.0];
        assert_eq!(data.clouds([0.0, 1.0, 0.0], hdr), hdr);
        for tau in [0.0, 0.1, 0.5, 1.0, 2.0, 8.0, 100.0] {
            let transmitted = SkyData::cloud_pass(tau);
            assert!((0.0..=1.0).contains(&transmitted));
            if tau <= 2.0 {
                assert!((transmitted - (-tau).exp()).abs() < 0.01);
            }
        }
    }
}
