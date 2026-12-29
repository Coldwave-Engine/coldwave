//! A painted ground: more than four layers, each with a colour, a normal and a surface
//! picture, weighed by painted masks as well as by slope and height, blended by the
//! pictures' heights and varied over the whole ground against tiling.
//!
//! ```toml
//! heights = "valley.png"
//! size = [1023, 1023]
//! high = 180
//! blend = 0.15        # how deep the height blend reaches (0: weights alone)
//! variation = 0.3     # how much the colour varies over tens of metres (0: none)
//! wide = 8            # from afar its pictures are read 8 times as wide (none: never)
//! tints = [[0.7, 0.9, 0.6], [1.3, 1.2, 0.8]]  # its colour times one to the other, in patches
//! layers = [
//!     { image = "meadow.png", normal = "meadow_n.png", surface = "meadow_s.png", tile = 6 },
//!     { image = "dirt.png", mask = "paths.png", tile = 4 },
//!     { image = "rock.png", normal = "rock_n.png", slope = [28, 40], tile = 8, triplanar = true },
//! ]
//! ```
//!
//! A layer's `mask` is a grey picture of the heights' size: how much it covers there. A
//! ground is painted when it has any of `blend`, `variation`, `wide`, a layer's `normal`,
//! `surface`, `mask` or `triplanar`, or more than four layers (at most [`MOST`]); else it
//! is cooked and drawn as it always was.
//!
//! The cook works out every layer's weight at every sample by the rule a ground always had
//! (from the last layer down, each covers what is left by its mask, its slope or its
//! height), so the runtime reads one kind of weight: a byte a layer a sample. A layer's
//! pictures are packed as the device reads them: its colour with the surface's height in
//! alpha, and its normal's x and y with the surface's roughness and occlusion. A surface
//! picture is occlusion, roughness and height in red, green and blue (glTF's order, with
//! height for metal); a normal picture is tangent space, green up (OpenGL's).
//!
//! `VGRD` 3, after the heights: the layer count u32 (its lowest byte; `wide` is the next and
//! whether it has `tints` the bit after, so a file without them is the bytes it always
//! was), `blend` f32, `variation` f32, its tints' two colours and layers u32 x 3 when it has them, then
//! each layer's tile f32, whether it is triplanar u32, and its two cooked pictures, each
//! with its length u32 first; then the weights, `side * side * layers` bytes, sample by
//! sample from -z, each sample's layers in order.

use crate::Texture;

/// The most layers a painted ground has.
pub const MOST: usize = 16;

/// A ground's [`Painted::tints`] when it has none: by one twice, on no layer.
pub const NO_TINTS: [u32; 3] = [0x64_6464, 0x64_6464, 0];

/// One layer of a painted ground, as the device reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedLayer {
    /// Metres its pictures span before they repeat.
    pub tile: f32,
    /// Read from three sides, for a cliff that a picture from above would stretch over.
    pub triplanar: bool,
    /// Its colour, the surface's height in alpha, with every level.
    pub colour: Texture,
    /// Its normal's x and y, its roughness and its occlusion, with every level.
    pub surface: Texture,
}

/// What a painted ground has beside its heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    /// Its layers, at most [`MOST`], every picture of them one size.
    pub layers: Vec<PaintedLayer>,
    /// How deep the pictures' heights blend the layers, in the height's own 0 to 1.
    pub blend: f32,
    /// How much the colour varies over the ground, 0 to 1.
    pub variation: f32,
    /// How many times as wide its layers' pictures are read from afar, mixed in from where
    /// a pixel holds more than one of a picture's own to where it holds this many (2 to
    /// 64) and from there again, so a hillside a long way off is not one tile over and
    /// over; 0: never.
    pub wide: u32,
    /// What its colour is multiplied by where its broad variation is lowest and where it is
    /// highest (red, green and blue in hundredths, a byte each as 0xRRGGBB, mixed between),
    /// and which layers are so tinted, a bit a layer; [`NO_TINTS`]: none.
    pub tints: [u32; 3],
    /// Each sample's weight of each layer, 0 to 255, sample by sample, layers in order.
    pub weights: Vec<u8>,
}

impl Painted {
    pub(super) fn write(&self, out: &mut Vec<u8>) {
        let tinted = self.tints != NO_TINTS;
        let count = self.layers.len() as u32 | self.wide << 8 | u32::from(tinted) << 16;
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&self.blend.to_le_bytes());
        out.extend_from_slice(&self.variation.to_le_bytes());
        for tint in self.tints.iter().filter(|_| tinted) {
            out.extend_from_slice(&tint.to_le_bytes());
        }
        for layer in &self.layers {
            out.extend_from_slice(&layer.tile.to_le_bytes());
            out.extend_from_slice(&u32::from(layer.triplanar).to_le_bytes());
            for picture in [&layer.colour, &layer.surface] {
                let bytes = picture.to_bytes();
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(&bytes);
            }
        }
        out.extend_from_slice(&self.weights);
    }

    /// Reads what [`Painted::write`] wrote, from `rest` at `at`, for a ground `side` a side:
    /// all of it, or None.
    pub(super) fn read(rest: &[u8], mut at: usize, side: u32) -> Option<Self> {
        let word = |at: usize| rest.get(at..at + 4).map(|b| [b[0], b[1], b[2], b[3]]);
        let many = u32::from_le_bytes(word(at)?);
        let (wide, tinted) = ((many >> 8) & 0xff, many >> 16);
        let many = (many & 0xff) as usize;
        if many == 0 || many > MOST || wide == 1 || wide > 64 || tinted > 1 {
            return None;
        }
        let blend = f32::from_le_bytes(word(at + 4)?);
        let variation = f32::from_le_bytes(word(at + 8)?);
        at += 12;
        let mut tints = NO_TINTS;
        for tint in tints.iter_mut().filter(|_| tinted == 1) {
            *tint = u32::from_le_bytes(word(at)?);
            at += 4;
        }
        let mut layers = Vec::with_capacity(many);
        for _ in 0..many {
            let tile = f32::from_le_bytes(word(at)?);
            let triplanar = u32::from_le_bytes(word(at + 4)?) != 0;
            at += 8;
            let mut pictures = [None, None];
            for picture in &mut pictures {
                let length = u32::from_le_bytes(word(at)?) as usize;
                *picture = Some(Texture::from_bytes(rest.get(at + 4..at + 4 + length)?).ok()?);
                at += 4 + length;
            }
            let [colour, surface] = pictures.map(Option::unwrap);
            layers.push(PaintedLayer { tile, triplanar, colour, surface });
        }
        let count = side as usize * side as usize * many;
        let weights = rest.get(at..at + count)?.to_vec();
        (at + count == rest.len()).then_some(Self { layers, blend, variation, wide, tints, weights })
    }

    /// Each layer's weight at the sample `x`, `z`, from 0 to 1.
    pub fn sample(&self, side: u32, x: u32, z: u32) -> impl Iterator<Item = f32> + '_ {
        let n = self.layers.len();
        let at = (z as usize * side as usize + x as usize) * n;
        self.weights[at..at + n].iter().map(|w| f32::from(*w) / 255.0)
    }

    /// `colour` (sRGB, 0 to 1) varied and tinted as `painted_fragment` draws it where its
    /// layers weigh `weights`, `x` and `z` metres from the ground's corner.
    pub(super) fn varied(&self, colour: [f32; 3], weights: &[f32], (x, z): (f64, f64)) -> [f32; 3] {
        let (broad, fine) = variation(x, z);
        let (broad, fine) = (broad as f32, fine as f32);
        let v = self.variation * ((broad - 0.5) * 0.9 + (fine - 0.5) * 0.35);
        let varied = [1.0, 0.85, 0.6].map(|share| 1.0 + v * share);
        let [first, second, layers] = self.tints;
        let share: f32 =
            weights.iter().enumerate().filter(|(at, _)| layers >> at & 1 == 1).map(|(_, w)| w).sum();
        let t = ((broad + (fine - 0.5) * 0.3 - 0.36) / 0.28).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        std::array::from_fn(|channel| {
            let part = |tint: u32| (tint >> (16 - 8 * channel) & 255) as f32 / 100.0;
            let tint = part(first) + (part(second) - part(first)) * t;
            (colour[channel] * varied[channel] * (1.0 + (tint - 1.0) * share)).clamp(0.0, 1.0)
        })
    }

    /// The weights as the device reads them: four layers a picture, a picture `side` by
    /// `side` with every level, as many as the layers need.
    pub fn pictures(&self, side: u32) -> Vec<Texture> {
        let n = self.layers.len();
        let samples = side as usize * side as usize;
        (0..n.div_ceil(4))
            .map(|slice| {
                let mut rgba = vec![0u8; samples * 4];
                for (sample, out) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    for (channel, weight) in out.iter_mut().enumerate() {
                        let layer = slice * 4 + channel;
                        if layer < n {
                            *weight = self.weights[sample * n + layer];
                        }
                    }
                }
                // As data, each channel halved on its own (no alpha weighs the others).
                Texture::made(side, side, rgba, false, 0).with_levels_by_channel()
            })
            .collect()
    }

    /// How many layers a side its atlases hold: the fewest whole squares for its layers.
    pub fn columns(&self) -> u32 {
        let n = self.layers.len() as u32;
        (1..=4).find(|c| c * c >= n).unwrap_or(4)
    }

    /// Its layers' pictures as the device reads them: two atlases, the colours' and the
    /// surfaces', each [`Painted::columns`] layers a side, layer `k` at column `k % columns`
    /// and row `k / columns`, a corner no layer fills black; each level the layers' own
    /// levels side by side, as many as theirs.
    pub fn atlases(&self) -> [Texture; 2] {
        let columns = self.columns() as usize;
        let pick = |k: usize, colour: bool| {
            let layer = &self.layers[k];
            if colour {
                &layer.colour
            } else {
                &layer.surface
            }
        };
        [true, false].map(|colour| {
            let first = pick(0, colour);
            let levels = 1 + first.mips.len();
            let mut made = Vec::with_capacity(levels);
            let (mut w, mut h) = (first.width as usize, first.height as usize);
            for level in 0..levels {
                // A level is the atlas's own halved, as the device has it: past a layer's
                // odd size the layers' levels side by side are not, and the atlas stops.
                let atlas = |n: usize| ((n * columns) >> level).max(1);
                if (w * columns, h * columns) != (atlas(first.width as usize), atlas(first.height as usize)) {
                    break;
                }
                let mut rgba = vec![0u8; w * h * columns * columns * 4];
                let row_bytes = w * columns * 4;
                for k in 0..self.layers.len() {
                    let picture = pick(k, colour);
                    let source = if level == 0 { &picture.rgba } else { &picture.mips[level - 1] };
                    let (cx, cy) = (k % columns, k / columns);
                    for y in 0..h {
                        let to = (cy * h + y) * row_bytes + cx * w * 4;
                        rgba[to..to + w * 4].copy_from_slice(&source[y * w * 4..(y + 1) * w * 4]);
                    }
                }
                made.push(rgba);
                (w, h) = ((w / 2).max(1), (h / 2).max(1));
            }
            let rgba = made.remove(0);
            let (width, height) = (first.width * columns as u32, first.height * columns as u32);
            Texture { width, height, rgba, colour, mips: made }
        })
    }

    /// Its numbers as the device reads them: each layer's tile and whether it is triplanar
    /// as one whole number, `tenths of a metre * 2 + triplanar` (to 204.7 metres), two
    /// layers a number (`first + second * 4096`), eight numbers for sixteen layers.
    pub fn codes(&self) -> [f32; 8] {
        let code = |layer: &PaintedLayer| {
            let tenths = (layer.tile * 10.0).round().clamp(1.0, 2047.0) as u32;
            tenths * 2 + u32::from(layer.triplanar)
        };
        let mut out = [0.0; 8];
        for (at, pair) in self.layers.chunks(2).enumerate() {
            let second = pair.get(1).map_or(0, code);
            out[at] = (code(&pair[0]) + second * 4096) as f32;
        }
        out
    }
}

impl Texture {
    /// Its levels below level 0 made again with every channel halved on its own: the
    /// halving weighs colour by alpha, which a picture of four numbers must not.
    fn with_levels_by_channel(mut self) -> Self {
        self.mips = by_channel(self.width, self.height, &self.rgba, false);
        self
    }
}

/// Every level below `rgba`'s level 0, each channel halved on its own; `colour`: the first
/// three halved as light (sRGB), the fourth as a number.
fn by_channel(width: u32, height: u32, rgba: &[u8], colour: bool) -> Vec<Vec<u8>> {
    let solid: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let fourth: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[3], p[3], 255]).collect();
    let three = Texture::made(width, height, solid, colour, 0).mips;
    let four = Texture::made(width, height, fourth, false, 0).mips;
    three
        .into_iter()
        .zip(four)
        .map(|(three, four)| {
            three
                .as_chunks::<4>()
                .0
                .iter()
                .zip(four.as_chunks::<4>().0.iter())
                .flat_map(|(a, b)| [a[0], a[1], a[2], b[0]])
                .collect()
        })
        .collect()
}

/// What decides how much of a painted layer covers those before it.
#[cfg(feature = "cook")]
#[derive(Clone, Debug, PartialEq)]
enum Cover {
    /// Everywhere: the first layer.
    All,
    /// By a rule of slope or height, as an unpainted ground's.
    Rule(super::Rule),
    /// By its mask: a sample for each of the heights'.
    Mask(Vec<u16>),
}

/// What a painted layer says, as the `.ground.toml` writes it.
#[cfg(feature = "cook")]
pub(super) struct Said {
    pub(super) image: String,
    pub(super) normal: Option<String>,
    pub(super) surface: Option<String>,
    pub(super) mask: Option<String>,
    pub(super) rule: super::Rule,
    pub(super) tile: f32,
    pub(super) triplanar: bool,
    /// Whether the file's `tints` colour it.
    pub(super) tinted: bool,
}

/// The pictures one size, or why not.
#[cfg(feature = "cook")]
fn same_size(found: &mut Option<(u32, u32)>, (w, h): (u32, u32), file: &str) -> Result<(), String> {
    match *found {
        Some((width, height)) if (width, height) != (w, h) => Err(format!(
            "its layer's picture {file} is {w} by {h}, and every picture of a painted ground's layers is one size ({width} by {height} here)"
        )),
        _ => {
            *found = Some((w, h));
            Ok(())
        }
    }
}

/// A painted ground's layers cooked from what its file says: their pictures read through
/// `beside` and packed, and every sample's weights worked out over `ground`'s heights.
#[cfg(feature = "cook")]
pub(super) fn cook(
    ground: &super::Ground,
    said: Vec<Said>,
    (blend, variation, wide, tints): (f32, f32, u32, [u32; 3]),
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    most: u32,
) -> Result<Painted, String> {
    if said.len() > MOST {
        return Err(format!("it has {} layers, and a painted ground has at most {MOST}", said.len()));
    }
    let mut size = None;
    let mut layers = Vec::with_capacity(said.len());
    let mut covers = Vec::with_capacity(said.len());
    for (at, layer) in said.into_iter().enumerate() {
        let read = |file: &str| {
            crate::picture::decode(&beside(file)?)
                .map_err(|reason| format!("its layer's picture, {file}: {reason}"))
        };
        let (w, h, colour) = read(&layer.image)?;
        same_size(&mut size, (w, h), &layer.image)?;
        let pixels = (w * h) as usize;
        let normal = match &layer.normal {
            Some(file) => {
                let (nw, nh, normal) = read(file)?;
                same_size(&mut size, (nw, nh), file)?;
                normal
            }
            None => [128, 128, 255, 255].repeat(pixels),
        };
        // Occlusion none, rough, half height: a surface no picture says.
        let surface = match &layer.surface {
            Some(file) => {
                let (sw, sh, surface) = read(file)?;
                same_size(&mut size, (sw, sh), file)?;
                surface
            }
            None => [255, 230, 128, 255].repeat(pixels),
        };
        let packed = |rgba: Vec<u8>, colour: bool| {
            let mips = by_channel(w, h, &rgba, colour);
            let mut texture = Texture { width: w, height: h, rgba, colour, mips };
            while most > 0 && texture.width.max(texture.height) > most {
                texture.rgba = texture.mips.remove(0);
                (texture.width, texture.height) = ((texture.width / 2).max(1), (texture.height / 2).max(1));
            }
            texture
        };
        let tinted: Vec<u8> = colour
            .as_chunks::<4>()
            .0
            .iter()
            .zip(surface.as_chunks::<4>().0.iter())
            .flat_map(|(c, s)| [c[0], c[1], c[2], s[2]])
            .collect();
        let bumped: Vec<u8> = normal
            .as_chunks::<4>()
            .0
            .iter()
            .zip(surface.as_chunks::<4>().0.iter())
            .flat_map(|(n, s)| [n[0], n[1], s[1], s[0]])
            .collect();
        layers.push(PaintedLayer {
            tile: layer.tile,
            triplanar: layer.triplanar,
            colour: packed(tinted, true),
            surface: packed(bumped, false),
        });
        covers.push(match (&layer.mask, layer.rule) {
            (Some(file), _) => {
                let (mw, mh, mask) =
                    crate::image::grey(&beside(file)?).map_err(|reason| format!("its layer's mask, {file}: {reason}"))?;
                if (mw, mh) != (ground.side, ground.side) {
                    return Err(format!(
                        "its layer's mask, {file}, is {mw} by {mh} samples, and a mask is the heights' size, {0} by {0}",
                        ground.side
                    ));
                }
                Cover::Mask(mask)
            }
            (None, super::Rule::None) if at == 0 => Cover::All,
            (None, rule) => Cover::Rule(rule),
        });
    }
    let weights = weights(ground, &covers);
    Ok(Painted { layers, blend, variation, wide, tints, weights })
}

/// Every sample's weight of each layer, by `covers`: from the last layer down, each covers
/// what is left, the first all of the rest; worked in `f64`, the same on every machine.
#[cfg(feature = "cook")]
fn weights(ground: &super::Ground, covers: &[Cover]) -> Vec<u8> {
    let side = ground.side;
    let mut out = Vec::with_capacity(side as usize * side as usize * covers.len());
    let mut each = vec![0.0f64; covers.len()];
    for z in 0..side {
        for x in 0..side {
            let at = (z * side + x) as usize;
            let height = f64::from(ground.sample(x, z));
            let steep = 1.0 - f64::from(ground.corner_normal(x, z)[1]);
            let mut left = 1.0f64;
            for (layer, cover) in covers.iter().enumerate().rev() {
                let cover = match cover {
                    Cover::All => 1.0,
                    Cover::Mask(mask) => f64::from(mask[at]) / 65535.0,
                    Cover::Rule(super::Rule::None) => 1.0,
                    Cover::Rule(super::Rule::Height(from, to)) => ramp(height, *from, *to),
                    Cover::Rule(super::Rule::Steep(from, to)) => ramp(steep, *from, *to),
                };
                let cover = if layer == 0 { 1.0 } else { cover };
                each[layer] = left * cover;
                left *= 1.0 - cover;
            }
            out.extend(each.iter().map(|weight| (weight * 255.0).round().clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// 0 to 1 from `from` to `to`, smoothly, in `f64`; a step at `from` when they are equal.
#[cfg(feature = "cook")]
fn ramp(value: f64, from: f32, to: f32) -> f64 {
    let (from, to) = (f64::from(from), f64::from(to));
    let t = if to > from {
        ((value - from) / (to - from)).clamp(0.0, 1.0)
    } else {
        f64::from(u8::from(value >= from))
    };
    t * t * (3.0 - 2.0 * t)
}

/// The ground's field as the device reads it, `side` by `side`: its variation in red and
/// green (two sizes of smooth noise over tens of metres, the same on every machine) and
/// its height in blue and alpha (sixteen bits from its lowest to its highest), for grass to
/// stand on; and that lowest and highest.
pub fn field(ground: &super::Ground) -> (Texture, [f32; 2]) {
    let side = ground.side;
    let low = ground.heights.iter().copied().fold(f32::MAX, f32::min);
    let high = ground.heights.iter().copied().fold(f32::MIN, f32::max).max(low + 1e-3);
    let [dx, dz] = ground.spacing();
    let mut rgba = Vec::with_capacity(side as usize * side as usize * 4);
    for z in 0..side {
        for x in 0..side {
            let (wx, wz) = (f64::from(x as f32 * dx), f64::from(z as f32 * dz));
            let (broad, fine) = variation(wx, wz);
            let h = f64::from((ground.sample(x, z) - low) / (high - low));
            let h = (h * 65535.0).round().clamp(0.0, 65535.0) as u16;
            rgba.extend([
                (broad * 255.0).round() as u8,
                (fine * 255.0).round() as u8,
                (h >> 8) as u8,
                h as u8,
            ]);
        }
    }
    let texture = Texture { width: side, height: side, rgba, colour: false, mips: Vec::new() };
    let mips = by_channel(side, side, &texture.rgba, false);
    (Texture { mips, ..texture }, [low, high])
}

/// A painted ground's two sizes of variation, 0 to 1, `x` and `z` metres from its corner.
fn variation(x: f64, z: f64) -> (f64, f64) {
    let broad = noise(x / 61.0, z / 61.0, 1) * 0.6 + noise(x / 23.0, z / 23.0, 2) * 0.4;
    (broad, noise(x / 9.0, z / 9.0, 3))
}

/// Smooth value noise from 0 to 1 at `x`, `z` (in cells), of the lattice `seed` gives.
pub(crate) fn noise(x: f64, z: f64, seed: u32) -> f64 {
    let (i, j) = (x.floor(), z.floor());
    let (u, v) = (x - i, z - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let at =
        |a: f64, b: f64| f64::from(hash(a as i64 as u32, b as i64 as u32, seed) >> 8) / f64::from(1u32 << 24);
    let (a, b, c, d) = (at(i, j), at(i + 1.0, j), at(i, j + 1.0), at(i + 1.0, j + 1.0));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// A whole number mixed from three: the same on every machine.
pub(crate) fn hash(a: u32, b: u32, seed: u32) -> u32 {
    let mut h = a.wrapping_mul(0x8da6_b343) ^ b.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

#[cfg(all(test, feature = "cook"))]
mod tests {
    use super::super::{cook, Ground};
    use super::{Painted, PaintedLayer, Texture};

    fn png(side: u32, grey: bool, bytes: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut file, side, side);
        encoder.set_color(if grey { ::png::ColorType::Grayscale } else { ::png::ColorType::Rgba });
        encoder.write_header().unwrap().write_image_data(bytes).unwrap();
        file
    }

    /// A flat 4 by 4 ground over 3 metres, its second layer painted on its right half and
    /// its third by height, never reached.
    fn painted() -> Ground {
        let heights = png(4, true, &[0; 16]);
        let mask = png(4, true, &[0, 0, 255, 255].repeat(4));
        let colour = png(2, false, &[200, 100, 50, 255].repeat(4));
        let surface = png(2, false, &[255, 60, 200, 255].repeat(4));
        let text = b"heights = \"h.png\"\nsize = [3, 3]\nblend = 0.2\nlayers = [{ image = \"c.png\", surface = \"s.png\", tile = 2 }, { image = \"c.png\", mask = \"m.png\" }, { image = \"c.png\", height = [5, 6], triplanar = true }]\n";
        let beside = |name: &str| match name {
            "h.png" => Ok(heights.clone()),
            "m.png" => Ok(mask.clone()),
            "c.png" => Ok(colour.clone()),
            "s.png" => Ok(surface.clone()),
            _ => Err(name.to_owned()),
        };
        Ground::from_bytes(&cook(text, &beside, 0).unwrap()).unwrap()
    }

    #[test]
    fn a_painted_ground_weighs_its_mask_and_rules_at_every_sample_and_is_kept_whole() {
        let ground = painted();
        let kept = ground.painted.as_ref().expect("a painted ground");
        assert_eq!((kept.layers.len(), kept.blend), (3, 0.2));
        assert!(kept.layers[2].triplanar && !kept.layers[0].triplanar);
        // The colour with the surface's height in alpha; the flat normal with its roughness
        // and occlusion.
        assert_eq!(&kept.layers[0].colour.rgba[..4], &[200, 100, 50, 200]);
        assert_eq!(&kept.layers[0].surface.rgba[..4], &[128, 128, 60, 255]);
        assert_eq!(&kept.layers[1].surface.rgba[..4], &[128, 128, 230, 255], "no surface: rough");
        // Left: the first layer; right: the painted one; the third nowhere.
        assert_eq!(kept.sample(4, 0, 0).collect::<Vec<_>>(), [1.0, 0.0, 0.0]);
        assert_eq!(kept.sample(4, 3, 2).collect::<Vec<_>>(), [0.0, 1.0, 0.0]);
        // Between samples 1 and 2 (x = 0): half and half, as the device mixes them.
        let half = ground.weights(0.0, 0.0, 0.0);
        assert!((half[0] - 0.5).abs() < 1e-6 && (half[1] - 0.5).abs() < 1e-6, "{half:?}");
        assert_eq!(Ground::from_bytes(&ground.to_bytes()), Ok(ground.clone()));
        // `wide` is kept in the count's word: no byte more, and none other without it.
        let mut wider = ground.clone();
        wider.painted.as_mut().unwrap().wide = 8;
        assert_eq!(Ground::from_bytes(&wider.to_bytes()), Ok(wider.clone()));
        assert_eq!(wider.to_bytes().len(), ground.to_bytes().len());
        let mut cut = ground.to_bytes();
        cut.pop();
        assert!(Ground::from_bytes(&cut).is_err());
        // Four layers a picture, every level.
        let pictures = kept.pictures(4);
        assert_eq!((pictures.len(), pictures[0].mips.len()), (1, 2));
        assert_eq!(&pictures[0].rgba[12..16], &[0, 255, 0, 0]);
        // Three layers two a side, the fourth square black; every level the layers' own.
        let [colours, surfaces] = kept.atlases();
        assert_eq!((kept.columns(), colours.width, colours.mips.len()), (2, 4, 1));
        assert_eq!(&colours.rgba[..4], &[200, 100, 50, 200]);
        assert_eq!(&colours.rgba[colours.rgba.len() - 4..], &[0, 0, 0, 0]);
        assert_eq!(&surfaces.mips[0][..4], &kept.layers[0].surface.mips[0][..4]);
        // Tiles in tenths of a metre, doubled, the third layer triplanar; two a number.
        assert_eq!(kept.codes()[..2], [(40 + 20 * 4096) as f32, 21.0]);
        let (field, [low, high]) = super::field(&ground);
        assert_eq!((field.width, low, high), (4, 0.0, 1e-3));
    }

    /// Two layers 6 by 6: the atlas is 12, 6 and 3 across, and a layer's 1 by 1 level, two
    /// by two of which make no 3, is left out.
    #[test]
    fn an_atlas_of_layers_of_an_odd_size_keeps_the_levels_that_halve_it() {
        let picture = |colour| Texture {
            width: 6,
            height: 6,
            rgba: vec![9; 6 * 6 * 4],
            colour,
            mips: vec![vec![9; 3 * 3 * 4], vec![9; 4]],
        };
        let layer =
            PaintedLayer { tile: 1.0, triplanar: false, colour: picture(true), surface: picture(false) };
        let painted = Painted {
            layers: vec![layer.clone(), layer],
            blend: 0.0,
            variation: 0.0,
            wide: 0,
            tints: super::NO_TINTS,
            weights: Vec::new(),
        };
        let [colours, _] = painted.atlases();
        let sizes: Vec<usize> = colours.mips.iter().map(Vec::len).collect();
        assert_eq!((colours.width, sizes), (12, vec![6 * 6 * 4]));
    }

    #[test]
    fn a_painted_ground_refuses_pictures_of_two_sizes_and_a_mask_of_the_wrong_size() {
        let heights = png(4, true, &[0; 16]);
        let beside = |name: &str| match name {
            "h.png" => Ok(heights.clone()),
            "a.png" => Ok(png(2, false, &[9; 16])),
            "b.png" => Ok(png(4, false, &[9; 64])),
            "m.png" => Ok(png(2, true, &[0; 4])),
            _ => Err(name.to_owned()),
        };
        let sizes =
            b"heights = \"h.png\"\nsize = [3, 3]\nlayers = [{ image = \"a.png\", normal = \"b.png\" }]\n";
        assert!(cook(sizes, &beside, 0).unwrap_err().contains("one size"));
        let mask = b"heights = \"h.png\"\nsize = [3, 3]\nlayers = [{ image = \"a.png\" }, { image = \"a.png\", mask = \"m.png\" }]\n";
        assert!(cook(mask, &beside, 0).unwrap_err().contains("the heights' size"));
        let both = b"heights = \"h.png\"\nsize = [3, 3]\nlayers = [{ image = \"a.png\" }, { image = \"a.png\", mask = \"m.png\", slope = [1, 2] }]\n";
        assert!(cook(both, &beside, 0).unwrap_err().contains("a mask and a rule"));
    }
}
