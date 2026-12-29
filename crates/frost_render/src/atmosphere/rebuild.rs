//! Fixed-work rebuild slices. Budgets are calibrated work counts, never elapsed time.
//! A displayed environment is immutable until its replacement is complete.
use super::{
    clouds, deck, land, lighting, night,
    params::Params,
    tables::{self, Tables, R},
};
use frost_core::math::{acos, atan2, pow, sqrt};
use frost_gfx::{SkyData, SKY_RECTS};
use std::sync::Arc;

pub(super) struct Build {
    pub p: Params,
    pub tables: Arc<Tables>,
    pub data: SkyData,
    stage: u32,
    cursor: usize,
    pub eye: [f32; 3],
    pub step: u32,
    /// The side wanted for a pictured sky's own square (0: the default), and whether the
    /// atlas being built already holds it.
    pub fine: u32,
    filled: bool,
    /// The sky's picture made [`SMALL`] ([`shrink`]), which its light is read from; without a picture empty.
    small: Vec<[f64; 3]>,
    pub whole: bool,
}
impl std::fmt::Debug for Build {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Build").field("stage", &self.stage).field("cursor", &self.cursor).finish()
    }
}
impl Build {
    pub fn new(p: Params, eye: [f32; 3], step: u32, tables: Option<Arc<Tables>>, mut data: SkyData) -> Self {
        let same = tables.as_ref().is_some_and(|t| t.turbidity == p.turbidity && t.albedo == p.albedo);
        let tables = if same { tables.unwrap() } else { Arc::new(Tables::empty(&p)) };
        data.blend = 1.0;
        Self {
            p,
            tables,
            data,
            stage: if same { 2 } else { 0 },
            cursor: 0,
            eye,
            step,
            fine: 0,
            filled: false,
            small: Vec::new(),
            whole: false,
        }
    }
    /// The sky `shown` again, with the land's shade alone worked out anew.
    pub fn shaded(p: Params, eye: [f32; 3], step: u32, tables: Arc<Tables>, shown: SkyData) -> Self {
        let mut build = Self::new(p, eye, step, Some(tables), shown);
        build.stage = 9;
        build
    }
    // About 0.5 ms of work on the measured native host per slice. Work ceilings stay
    // the same on every backend; clock speed changes duration, never the result.
    pub fn slice(&mut self, picture: Option<&crate::pictures::Picture>) -> bool {
        if self.stage == 3 {
            self.fine(picture);
        }
        let p = &self.p;
        let sun = crate::sky::day(p.time, p.turn).towards;
        let at = [0.0, R + p.altitude / 1000.0, 0.0];
        match self.stage {
            0 | 1 => {
                let end = if self.stage == 0 { 2048 } else { 2304 };
                let count = if self.stage == 0 { 128 } else { 2 };
                let t = Arc::get_mut(&mut self.tables).expect("unpublished tables");
                for i in self.cursor..(self.cursor + count).min(end) {
                    t.texel(i);
                }
                self.cursor = (self.cursor + count).min(end);
                if self.cursor == end {
                    self.stage += 1;
                    if end == 2304 {
                        self.cursor = 0;
                    }
                }
            }
            2 => {
                // Noise is immutable over the day. Build four rows at a time.
                for row in self.cursor..(self.cursor + 4).min(128) {
                    clouds::row(&mut self.data, p, row);
                }
                if let Some(pic) = picture {
                    shrink(pic, self.cursor as u32 / 4, &mut self.small);
                }
                self.cursor += 4;
                if self.cursor >= 128 {
                    self.next();
                }
            }
            3 => {
                let closed = p.deck();
                let under = if closed > 0.0 { deck::light(p, &self.tables) } else { [0.0; 3] };
                let side = SKY_RECTS[0][2];
                let (across, texels) = (f64::from(side - 1), (side * side) as usize);
                let pictured = self.small.len() == (SMALL[0] * SMALL[1]) as usize;
                for i in self.cursor..(self.cursor + 128).min(texels) {
                    let (x, y) = (i as u32 % side, i as u32 / side);
                    let d = lighting::view_direction([f64::from(x) / across, f64::from(y) / across]);
                    // A ground-bound ray's background must meet the horizon haze;
                    // sampling the solid Earth here made distant ground fade to black.
                    let sky_dir = if d[1] < 0.0 { tables::unit([d[0], 0.001, d[2]]) } else { d };
                    let rgb = if pictured {
                        towards(SMALL, d, p.turn, |x, y| self.small[(y * SMALL[0] + x) as usize])
                    } else {
                        self.tables.radiance(at, sky_dir, sun)
                    };
                    let shut = closed * deck::shade(d[1]);
                    let rgb = [0, 1, 2].map(|c| rgb[c] * p.tint[c] * (1.0 - closed) + under[c] * shut);
                    lighting::write(&mut self.data, SKY_RECTS[0], x, y, rgb);
                }
                self.cursor += 128;
                if self.cursor >= texels {
                    self.next();
                }
            }
            4 => {
                for i in self.cursor..(self.cursor + 128).min(2048) {
                    let x = (i % 64) as u32;
                    let y = (i / 64) as u32;
                    let mu = f64::from(y) / 31.0 * 2.0 - 1.0;
                    let d = [sqrt((1.0 - mu * mu).max(0.0)), mu, 0.0];
                    let length =
                        f64::from((p.distance - p.haze_start).max(1.0)) * f64::from(x) / 63.0 / 1000.0;
                    let (limit, ground) = tables::path(at, d);
                    let end = tables::point(at, d, length.min(limit * 0.999999));
                    let (first, last) = if ground {
                        let back = d.map(|v| -v);
                        (self.tables.sun(end, back), self.tables.sun(at, back))
                    } else {
                        (self.tables.sun(at, d), self.tables.sun(end, d))
                    };
                    let mut tr = [0, 1, 2].map(|c| (first[c] / last[c].max(1e-12)).clamp(0.0, 1.0));
                    // `Sky.air` times the air on the same path: its optical depth times as
                    // much. At 1 the table is what it was, bit for bit.
                    if p.air != 1.0 {
                        tr = tr.map(|through| pow(through, p.air));
                    }
                    let tail = ((f64::from(x) / 63.0 - 0.75) / 0.25).clamp(0.0, 1.0);
                    lighting::write(
                        &mut self.data,
                        SKY_RECTS[7],
                        x,
                        y,
                        tr.map(|v| v * (1.0 - tail * tail * (3.0 - 2.0 * tail))),
                    );
                }
                self.cursor += 128;
                if self.cursor >= 2048 {
                    self.next();
                }
            }
            5 => {
                super::uniforms::update(&mut self.data, p, &self.tables, self.eye, self.step);
                let wide = self.data.size()[0] as usize;
                for y in 0..64 {
                    for x in 416..480 {
                        self.data.texels_mut()[y * wide + x] = [0.0; 4];
                    }
                }
                night::stars(&mut self.data, p, sun, 0);
                self.next();
            }
            6 => {
                // An open sky lights things from below as its horizon is bright. Under a
                // closed one the ground gives back what it does of the light that falls on it.
                let below = 1.0 - p.deck() * (1.0 - p.albedo / deck::EDGE);
                for i in self.cursor..(self.cursor + 64).min(4096) {
                    let x = (i % 64) as u32;
                    let y = (i / 64) as u32;
                    let d = lighting::direction([f64::from(x) / 63.0, f64::from(y) / 63.0]).map(|v| v as f32);
                    let part = if d[1] < 0.0 { below } else { 1.0 };
                    let rgb = self.data.radiance_low(d).map(|v| f64::from(v) * part);
                    lighting::write(&mut self.data, [0, 64, 64, 64], x, y, rgb);
                }
                self.cursor += 64;
                if self.cursor >= 4096 {
                    self.next();
                }
            }
            7 => {
                lighting::diffuse(&mut self.data);
                self.next();
            }
            8 => {
                let end = if self.whole { 192 } else { (self.cursor + 4).min(192) };
                super::reflection::rows(&mut self.data, self.cursor as u32..end as u32);
                self.cursor = end;
                if self.cursor >= 192 {
                    self.next();
                }
            }
            9 => {
                land::write(&mut self.data, p);
                self.next();
            }
            _ => return true,
        }
        false
    }
    fn next(&mut self) {
        self.stage += 1;
        self.cursor = 0;
    }
    pub fn finish(&mut self, previous: Option<&SkyData>) {
        self.data.previous_sh = previous.map_or(self.data.sh, |d| d.sh);
        // Each atlas is as wide as its own pictured sky needs.
        let wide = self.data.size()[0];
        let was = previous.map_or(wide, |d| d.size()[0]);
        for y in 0..64 {
            for x in 0..64 {
                let (i, old) = ((y * wide + x) as usize, (y * was + x) as usize);
                let value = previous.map_or(self.data.texels[i], |d| d.texels[old]);
                self.data.texels_mut()[i + 64] = value;
            }
        }
        for y in 0..192 {
            for x in 0..32 {
                let (i, old) = ((y * wide + 256 + x) as usize, (y * was + 256 + x) as usize);
                let value = previous.map_or(self.data.texels[i], |d| d.texels[old]);
                self.data.texels_mut()[i - 128] = value;
            }
        }
        // The land's shade that was, for the new one to come in softly.
        let ([x0, y0, across, down], [x1, y1, ..]) = (SkyData::LANDS[0], SkyData::LANDS[1]);
        for y in 0..down {
            for x in 0..across {
                let (i, old) = ((y0 + y) * wide + x0 + x, (y0 + y) * was + x0 + x);
                let value = previous.map_or(self.data.texels[i as usize], |d| d.texels[old as usize]);
                self.data.texels_mut()[((y1 + y) * wide + x1 + x) as usize] = value;
            }
        }
        self.data.prepare_upload();
    }
}
/// How wide and tall a sky's picture is made small: each pixel is about as wide as the rays its light is
/// summed over are apart.
const SMALL: [u32; 2] = [64, 32];
/// Adds a `row` of `picture` made small to `out`: each pixel is the mean of those it stands for. So all
/// of a picture gives light, and what is small and bright in it as much whichever way the sky
/// is turned: read off single pixels, a dark sky with a moon gave 0.9 to 1.2 of its light.
fn shrink(picture: &crate::pictures::Picture, row: u32, out: &mut Vec<[f64; 3]>) {
    // One at least, where the picture is no larger.
    let part = |n: u32, of: u32, long: u32| n * long / of..((n + 1) * long / of).max(n * long / of + 1);
    for x in 0..SMALL[0] {
        let (down, along) = (part(row, SMALL[1], picture.height), part(x, SMALL[0], picture.width));
        let count = down.len() * along.len();
        let mut sum = [0.0; 3];
        for y in down {
            let [first, end] = [along.start, along.end].map(|x| ((y * picture.width + x) * 4) as usize);
            for pixel in picture.pixels[first..end].as_chunks::<4>().0 {
                (0..3).for_each(|c| sum[c] += f64::from(frost_core::linear_of(pixel[c])));
            }
        }
        out.push(sum.map(|c| c / count as f64));
    }
}
/// A pixel's linear colour.
fn linear(picture: &crate::pictures::Picture, x: u32, y: u32) -> [f64; 3] {
    let i = ((y * picture.width + x) * 4) as usize;
    [0, 1, 2].map(|c| f64::from(frost_core::linear_of(picture.pixels[i + c])))
}
/// How many texels a side a pictured sky's own square is by default: what is seen of it.
/// Its light is worked out from the 63 every sky has, whatever this is.
pub(crate) const SKY_PICTURE: u32 = 512;
/// The side of the square a picture is given: `wanted` (0: the default) held between 64
/// and 1024 ([`frost_gfx::SKY_PICTURE_MOST`]) in whole 32s (a slice fills a thirty-second
/// of it), and no finer than the picture itself (half its width is what its horizon holds).
pub(crate) fn picture_side(wanted: u32, picture: &crate::pictures::Picture) -> u32 {
    let wanted = if wanted == 0 { SKY_PICTURE } else { wanted };
    let holds = (picture.width / 2).max(picture.height / 2);
    (wanted.min(holds).clamp(64, frost_gfx::SKY_PICTURE_MOST) / 32) * 32
}
/// What a square was filled from: the picture (its size and a sparse sum of its bytes),
/// its turn and tint, and the side. Never 0.
fn picture_key(picture: &crate::pictures::Picture, p: &Params, side: u32) -> u64 {
    let mut key = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |n: u64| key = (key ^ n).wrapping_mul(0x0000_0100_0000_01b3);
    for n in [picture.width, picture.height, side, p.turn.to_bits()] {
        mix(u64::from(n));
    }
    for c in p.tint {
        mix(c.to_bits());
    }
    for byte in picture.pixels.iter().step_by(4099) {
        mix(u64::from(*byte));
    }
    key | 1
}
/// The linear colour towards `d` of a picture `wide` by `tall` whose pixels are `read`, mixed from the
/// four about it (round the seam across, held at the poles).
fn towards([wide, tall]: [u32; 2], d: [f64; 3], turn: f32, read: impl Fn(u32, u32) -> [f64; 3]) -> [f64; 3] {
    let pi = std::f64::consts::PI;
    let u = (atan2(d[2], d[0]) / (2.0 * pi) + 0.5 + f64::from(turn) / 360.0).rem_euclid(1.0);
    let v = acos(d[1].clamp(-1.0, 1.0)) / pi;
    let (x, y) = (u * f64::from(wide) - 0.5, v * f64::from(tall) - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let (fx, fy) = (x - left, y - top);
    let read = |dx: i64, dy: i64| {
        let x = (left as i64 + dx).rem_euclid(i64::from(wide)) as u32;
        read(x, (top as i64 + dy).clamp(0, i64::from(tall) - 1) as u32)
    };
    let (a, b, c, e) = (read(0, 0), read(1, 0), read(0, 1), read(1, 1));
    [0, 1, 2].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + e[k] * fx) * fy)
}
impl Build {
    /// Stage 3's share of the pictured sky's own square: a thirty-second of its rows each
    /// slice, so a sky with a picture is ready in as many slices as one without. A square
    /// already filled from the same picture (an atlas used again) is left as it is.
    fn fine(&mut self, picture: Option<&crate::pictures::Picture>) {
        let side = picture.map_or(0, |pic| picture_side(self.fine, pic));
        if self.cursor == 0 {
            self.data.set_picture(side);
            self.filled = picture.is_some_and(|pic| self.data.picture_key == picture_key(pic, &self.p, side));
        }
        let Some(pic) = picture.filter(|_| !self.filled) else { return };
        let (rows, wide) = (side as usize / 32, self.data.size()[0] as usize);
        let (p, first) = (&self.p, self.cursor / 128 * rows);
        let top = frost_gfx::SKY_SIZE[1] as usize;
        let texels = self.data.texels_mut();
        for y in first..first + rows {
            for x in 0..side as usize {
                let uv = [x as f64 / f64::from(side - 1), y as f64 / f64::from(side - 1)];
                let size = [pic.width, pic.height];
                let rgb = towards(size, lighting::view_direction(uv), p.turn, |x, y| linear(pic, x, y));
                let rgb = [0, 1, 2].map(|c| (rgb[c] * p.tint[c]) as f32);
                texels[(top + y) * wide + x] = [rgb[0], rgb[1], rgb[2], 1.0];
            }
        }
        if self.cursor + 128 >= 4096 {
            self.data.picture_key = picture_key(pic, p, side);
        }
    }
}
