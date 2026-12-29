//! CPU-made sky data. Owns the atlas layout and the sampling twin of shaders/sky_data.wgsl.
//! No device, clock or atmosphere integration lives here.

/// Width and height of the float atlas. Unused texels are zero.
pub const SKY_SIZE: [u32; 2] = [480, 192];
/// The most texels a side of a pictured sky's square ([`SkyData::set_picture`]): the atlas
/// is the first rows of the frame's floats on the device, whose rows are this wide.
pub const SKY_PICTURE_MOST: u32 = 1024;
/// The radiance a sky's light is worked out from, and what is seen of one with no picture (63 texels a
/// side: an octahedral square has a crease along each of its middle lines, and with a texel on them
/// no read mixes the two sides of one), six reflection roughness levels and aerial transmission.
/// Previous sky: (64,0); previous reflections: (128,0); lit environment: (0,64);
/// noise: (352,64) and (352,128); stars: (416,0).
pub const SKY_RECTS: [[u32; 4]; 8] = [
    [0, 0, 63, 63],
    [256, 0, 32, 32],
    [256, 32, 32, 32],
    [256, 64, 32, 32],
    [256, 96, 32, 32],
    [256, 128, 32, 32],
    [256, 160, 32, 32],
    [288, 32, 64, 32],
];

/// One immutable, deterministic sky at a simulation step. Shared by the CPU witness
/// and the GPU upload. Texels and lighting are linear radiance, never sRGB.
#[derive(Clone, Debug, PartialEq)]
pub struct SkyData {
    /// RGBA32F texels in row order; alpha is reserved.
    pub texels: std::sync::Arc<Vec<[f32; 4]>>,
    packed: std::sync::Arc<Vec<u8>>,
    /// Nine real spherical harmonics, cosine-convolved / pi and adapted for twilight visibility.
    pub sh: [[f32; 3]; 9],
    /// Towards the moon, one unit long.
    pub moon: [f32; 3],
    /// Towards the sun, one unit long.
    pub sun: [f32; 3],
    /// Whether the current catalogue has visible stars.
    pub stars: bool,
    /// Moon radiance, including phase and atmospheric transmission.
    pub moon_color: [f32; 3],
    /// Metres spanned by the aerial perspective table.
    pub distance: f32,
    /// Unfogged distance before the aerial table starts, in metres.
    pub haze_start: f32,
    /// Live weather and celestial parameters, shared verbatim with the shader.
    pub weather: [[f32; 4]; 8],
    /// How far the low clouds have closed over the whole sky (`Sky.cloud_coverage` from 1
    /// to 2), 0 to 1: this much of the sun's, the moon's and the stars' own light is gone.
    pub closed: f32,
    /// Previous environment SH, blended during a deterministic transition.
    pub previous_sh: [[f32; 3]; 9],
    /// Blend from the previous environment, indexed by simulation step.
    pub blend: f32,
    /// Side of the pictured sky's own square of texels, under the atlas from row 192: what
    /// is seen of a `Sky.picture`, finer than the 63 texels its light is worked out from.
    /// 0: there is none. Set by [`SkyData::set_picture`].
    pub picture: u32,
    /// What that square was filled from, for its maker to know it need not fill it again.
    pub picture_key: u64,
}

impl Default for SkyData {
    fn default() -> Self {
        Self {
            texels: std::sync::Arc::new(vec![[0.0; 4]; (SKY_SIZE[0] * SKY_SIZE[1]) as usize]),
            packed: std::sync::Arc::new(Vec::new()),
            sh: [[0.0; 3]; 9],
            moon: [0.0, 1.0, 0.0],
            sun: [0.0, 1.0, 0.0],
            stars: false,
            moon_color: [0.0; 3],
            distance: 100_000.0,
            haze_start: 0.0,
            weather: [[0.0; 4]; 8],
            closed: 0.0,
            previous_sh: [[0.0; 3]; 9],
            blend: 1.0,
            picture: 0,
            picture_key: 0,
        }
    }
}

/// A unit direction's octahedral coordinates (y up); includes a nonzero sign at folds.
pub fn sky_uv(d: [f32; 3]) -> [f32; 2] {
    let sum = (d[0].abs() + d[1].abs() + d[2].abs()).max(0.000001);
    let (mut x, mut y) = (d[0] / sum, d[2] / sum);
    if d[1] < 0.0 {
        let old = x;
        x = (1.0 - y.abs()) * if x < 0.0 { -1.0 } else { 1.0 };
        y = (1.0 - old.abs()) * if y < 0.0 { -1.0 } else { 1.0 };
    }
    [x * 0.5 + 0.5, y * 0.5 + 0.5]
}

// Concentrate the sky-view texels at the horizon, where spherical transmission changes
// fastest. Reflection levels and the stellar catalogue keep ordinary octahedral UVs.
fn sky_view_uv(d: [f32; 3]) -> [f32; 2] {
    let flat = (d[0] * d[0] + d[2] * d[2]).sqrt();
    if flat < 0.000001 {
        return sky_uv(d);
    }
    let y = (d[1].abs() * flat).sqrt() * if d[1] < 0.0 { -1.0 } else { 1.0 };
    sky_uv([d[0], y, d[2]])
}

/// The nine basis functions, in the same order as shaders/ambient.wgsl.
pub fn sky_basis([x, y, z]: [f32; 3]) -> [f32; 9] {
    [
        0.282095,
        0.488603 * y,
        0.488603 * z,
        0.488603 * x,
        1.092548 * x * y,
        1.092548 * y * z,
        0.315392 * (3.0 * z * z - 1.0),
        1.092548 * x * z,
        0.546274 * (x * x - y * y),
    ]
}

impl SkyData {
    /// Width and height of the atlas: [`SKY_SIZE`], and under it the pictured sky's square
    /// where there is one (the atlas is as wide as the wider of the two).
    pub fn size(&self) -> [u32; 2] {
        [SKY_SIZE[0].max(self.picture), SKY_SIZE[1] + self.picture]
    }
    /// Where the pictured sky's square is, if there is one.
    pub fn picture_rect(&self) -> Option<[u32; 4]> {
        (self.picture > 0).then_some([0, SKY_SIZE[1], self.picture, self.picture])
    }
    /// Where a wide land's far shade is (`frost_render`'s `atmosphere/land.rs`), as it is and as
    /// it was before the last change, which [`Self::blend`] goes over from: a first texel with
    /// the land's corner (x, z) and its places a metre along x and z (0: no land), then how high
    /// the shade stands at [`Self::LAND_SIDE`] places a side, row by row, four to a texel. Read
    /// while `weather[6][3]` is 1.
    pub const LANDS: [[u32; 4]; 2] = [[64, 64, 64, 128], [416, 64, 64, 128]];
    /// Places a side of the land its far shade is worked out at.
    pub const LAND_SIDE: u32 = 180;
    /// Makes room for a pictured sky's square `side` texels a side (0: none), keeping the
    /// rest of the atlas. A square of another size is emptied. One wider than
    /// [`SKY_PICTURE_MOST`] is refused (a panic): the device could not hold it.
    pub fn set_picture(&mut self, side: u32) {
        assert!(
            side <= SKY_PICTURE_MOST,
            "a pictured sky's square is {SKY_PICTURE_MOST} texels a side at most, not {side}"
        );
        if side == self.picture {
            return;
        }
        let was = self.size()[0] as usize;
        (self.picture, self.picture_key) = (side, 0);
        let [wide, tall] = self.size().map(|n| n as usize);
        let mut texels = vec![[0.0; 4]; wide * tall];
        for row in 0..SKY_SIZE[1] as usize {
            let from = &self.texels[row * was..row * was + SKY_SIZE[0] as usize];
            texels[row * wide..row * wide + SKY_SIZE[0] as usize].copy_from_slice(from);
        }
        self.texels = std::sync::Arc::new(texels);
    }
    /// Explicit four-texel interpolation, weights quantised to 1/256 on every backend.
    pub fn sample(&self, rect: [u32; 4], uv: [f32; 2]) -> [f32; 3] {
        let rgba = self.sample4(rect, uv);
        [rgba[0], rgba[1], rgba[2]]
    }
    /// Four-channel version of the explicit atlas sample; stellar entries use alpha.
    pub fn sample4(&self, rect: [u32; 4], uv: [f32; 2]) -> [f32; 4] {
        let [x, y, w, h] = rect;
        let p = [uv[0].clamp(0.0, 1.0) * (w - 1) as f32, uv[1].clamp(0.0, 1.0) * (h - 1) as f32];
        let a = p.map(|v| v.floor() as u32);
        let f = [0, 1].map(|k| ((p[k] - a[k] as f32) * 256.0 + 0.5).floor() / 256.0);
        let read = |dx: u32, dy: u32| {
            self.texels[((y + (a[1] + dy).min(h - 1)) * self.size()[0] + x + (a[0] + dx).min(w - 1)) as usize]
        };
        let (a, b, c, d) = (read(0, 0), read(1, 0), read(0, 1), read(1, 1));
        [0, 1, 2, 3].map(|k| {
            (a[k] * (1.0 - f[0]) + b[k] * f[0]) * (1.0 - f[1]) + (c[k] * (1.0 - f[0]) + d[k] * f[0]) * f[1]
        })
    }
    /// Sky radiance with sharp stars and discs attenuated by cumulus volume and thin cirrus:
    /// what is seen, a pictured sky from its own finer square.
    pub fn radiance(&self, dir: [f32; 3]) -> [f32; 3] {
        self.seen(dir, Self::SPREAD)
    }
    /// The same as a fragment `spread` radians across sees it (`sky_fragment`): the soft
    /// form of the low clouds draws nothing finer than the fragment.
    pub fn seen(&self, dir: [f32; 3], spread: f32) -> [f32; 3] {
        self.radiance_from(self.picture_rect().unwrap_or(SKY_RECTS[0]), dir, spread)
    }
    /// The same from the texels its light is worked out from, one across.
    pub fn radiance_low(&self, dir: [f32; 3]) -> [f32; 3] {
        self.radiance_from(SKY_RECTS[0], dir, std::f32::consts::PI / 64.0)
    }
    /// The air's own light along `dir`: the tables and, with weather, the twilight's and the
    /// night's glow, with no cloud, star or disc: what the air between the eye and a surface
    /// scatters towards it (`sky_air`).
    pub fn air(&self, dir: [f32; 3]) -> [f32; 3] {
        self.air_from(self.picture_rect().unwrap_or(SKY_RECTS[0]), dir)
    }
    fn air_from(&self, rect: [u32; 4], dir: [f32; 3]) -> [f32; 3] {
        let sky = self.sample4(rect, sky_view_uv(dir));
        let old = self.sample([64, 0, 63, 63], sky_view_uv(dir));
        let base = [0, 1, 2].map(|c| old[c] * (1.0 - self.blend) + sky[c] * self.blend);
        if self.weather[0][3] < 0.5 {
            return base;
        }
        let night = self.night_sky(dir);
        [0, 1, 2].map(|c| base[c] + night[c])
    }
    fn radiance_from(&self, rect: [u32; 4], dir: [f32; 3], spread: f32) -> [f32; 3] {
        let air = self.air_from(rect, dir);
        if self.weather[0][3] < 0.5 {
            return air;
        }
        let celestial = self.celestial(dir);
        self.clouds_seen(dir, [0, 1, 2].map(|c| air[c] + celestial[c]), spread)
    }
    /// Diffuse sky light at a surface normal. Truncated SH ringing is clamped to zero.
    pub fn ambient(&self, n: [f32; 3]) -> [f32; 3] {
        let basis = sky_basis(n);
        [0, 1, 2].map(|c| {
            (0..9)
                .map(|i| {
                    (self.previous_sh[i][c] * (1.0 - self.blend) + self.sh[i][c] * self.blend) * basis[i]
                })
                .sum::<f32>()
                .max(0.0)
        })
    }
    /// Prefiltered sky reflection; roughness blends two of six stored levels.
    pub fn reflection(&self, dir: [f32; 3], rough: f32) -> [f32; 3] {
        let level = rough.clamp(0.0, 1.0) * 5.0;
        let low = level.floor() as usize;
        let f = level - low as f32;
        let a = self.sample(SKY_RECTS[1 + low], sky_uv(dir));
        let b = self.sample(SKY_RECTS[1 + (low + 1).min(5)], sky_uv(dir));
        let old_a = self.sample([128, low as u32 * 32, 32, 32], sky_uv(dir));
        let old_b = self.sample([128, (low + 1).min(5) as u32 * 32, 32, 32], sky_uv(dir));
        [0, 1, 2].map(|c| {
            (old_a[c] * (1.0 - f) + old_b[c] * f) * (1.0 - self.blend)
                + (a[c] * (1.0 - f) + b[c] * f) * self.blend
        })
    }
    /// Soft projected cloud visibility, periodic across the authored weather tile.
    pub fn cloud_shadow(&self, at: [f32; 3]) -> f32 {
        if self.weather[0][3] < 0.5 {
            return 1.0;
        }
        let distance = self.weather[1][2] / self.sun[1].max(0.08);
        let past = |c: usize, wind: f32| at[c] + (self.sun[c] * distance - wind);
        let p = [past(0, self.weather[3][0]), past(2, self.weather[3][1])];
        1.0 / (1.0 + self.cloud_amount(p, 0) * 1.6)
    }
    /// How much of the sun the land between lets through to a place: its far shade, soft over
    /// half the way between two places of it.
    pub fn land_shadow(&self, at: [f32; 3]) -> f32 {
        if self.weather[6][3] < 0.5 {
            return 1.0;
        }
        let now = self.land_lit(Self::LANDS[0], at);
        if self.blend >= 1.0 {
            return now;
        }
        self.land_lit(Self::LANDS[1], at) * (1.0 - self.blend) + now * self.blend
    }
    fn land_lit(&self, [x0, y0, across, _]: [u32; 4], at: [f32; 3]) -> f32 {
        let wide = self.size()[0];
        let load = |n: u32| self.texels[((y0 + n / across) * wide + x0 + n % across) as usize];
        let head = load(0);
        let p = [(at[0] - head[0]) * head[2], (at[2] - head[1]) * head[3]];
        let last = (Self::LAND_SIDE - 1) as f32;
        if head[2] <= 0.0 || p.iter().any(|v| !(0.0..=last).contains(v)) {
            return 1.0;
        }
        let a = p.map(|v| v.floor().min(last - 1.0));
        let f = [0, 1].map(|c| ((p[c] - a[c]) * 256.0 + 0.5).floor() / 256.0);
        let first = 4 + a[1] as u32 * Self::LAND_SIDE + a[0] as u32;
        let place = |n: u32| load((first + n) / 4)[((first + n) % 4) as usize];
        let row = |n: u32| place(n) * (1.0 - f[0]) + place(n + 1) * f[0];
        let over = row(0) * (1.0 - f[1]) + row(Self::LAND_SIDE) * f[1];
        let t = ((over - at[1]) * 2.0 * head[2].max(head[3]) - 0.2).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }
    /// How much of the sun reaches a place past the clouds and the land, both far off.
    pub fn sunlit(&self, at: [f32; 3]) -> f32 {
        self.cloud_shadow(at) * self.land_shadow(at)
    }
    /// RGB aerial transmission along the eye-to-surface segment.
    pub fn transmission(&self, off: [f32; 3]) -> [f32; 3] {
        let length = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt().max(0.000001);
        self.sample(
            SKY_RECTS[7],
            [(length - self.haze_start).max(0.0) / self.distance, off[1] / length * 0.5 + 0.5],
        )
    }
    /// Finalises an edited atlas for upload, retaining the byte arena between builds.
    /// Call after changing texels and before handing this sky to a View3.
    pub fn prepare_upload(&mut self) {
        let [wide, tall] = self.size();
        assert_eq!(self.texels.len(), (wide * tall) as usize);
        // What a view or the device still holds is never written, nor copied to be written.
        if std::sync::Arc::get_mut(&mut self.packed).is_none() {
            self.packed = std::sync::Arc::default();
        }
        let packed = std::sync::Arc::make_mut(&mut self.packed);
        packed.resize(self.texels.len() * 16, 0);
        for (bytes, texel) in packed.as_chunks_mut::<16>().0.iter_mut().zip(self.texels.iter()) {
            for (bytes, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(texel) {
                *bytes = value.to_le_bytes();
            }
        }
    }
    /// Whether two views share the same immutable GPU payload (uniforms may differ).
    pub fn same_texture(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.packed, &other.packed)
    }
    /// Mutable build arena; published views always retain their own immutable payload.
    pub fn texels_mut(&mut self) -> &mut Vec<[f32; 4]> {
        std::sync::Arc::make_mut(&mut self.texels)
    }
    /// Packed upload, made once per rebuilt atlas, shared by both shadow bind groups.
    pub(crate) fn bytes(&self) -> &[u8] {
        let [wide, tall] = self.size();
        assert_eq!(self.packed.len(), (wide * tall * 16) as usize, "prepare the sky before upload");
        &self.packed
    }
}
