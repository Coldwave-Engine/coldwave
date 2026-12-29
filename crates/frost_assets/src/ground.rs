//! Grounds: a height field a 3D game stands on. A `.ground.toml` file names a grey PNG of
//! heights (16 bits a sample, or 8) and says how big the field is and how high black and
//! white are:
//!
//! ```toml
//! heights = "hill.png"   # beside this file; row 0 at -z, column 0 at -x
//! size = [128, 128]      # metres across x and z, centred on the thing that has it
//! low = 0.0              # the height of black
//! high = 12.0            # the height of white
//! layers = [              # up to 4 pictures, each tiled every `tile` metres; the first
//!     { image = "grass.png", tile = 4 },                    # everywhere,
//!     { image = "rock.png", tile = 3, slope = [30, 45] },   # each later one over those
//!     { image = "snow.png", tile = 6, height = [9, 11] },   # before it, by slope or height
//! ]
//! ```
//!
//! A later layer covers what is under it from none at the first number to all at the
//! second (smoothly: `t * t * (3 - 2 * t)`), by the slope in degrees or the height in the
//! world; [`Ground::weights`] is the rule, which the renderer's ground shader follows.
//!
//! The cook makes it into a [`Ground`] (`VGRD`): the heights as `f32`, worked out in
//! `f64` from whole numbers, so the same on every machine. The picture is square, its side
//! from 4 to 4096 samples: 4 kilometres of land a metre a sample is one ground, which the
//! renderer draws in tiles, the far ones coarser (`frost_render`'s `grounds.rs`).
//!
//! `VGRD` layout, little-endian: "VGRD", version u32 (2), side u32, size f32 x 2, then
//! side * side heights f32, row by row from -z; then the layers, u32, each its tile f32,
//! its rule u32 (0 none, 1 height, 2 slope), from and to f32 (a slope's as 1 - cos of its
//! angle, what the shader compares the normal's y with), and its picture's cooked bytes,
//! their length u32 first.
//!
//! A painted ground (more layers, each with a normal and a surface picture, painted masks,
//! height blending: [`painted`]) is `VGRD` 3, which has its painted layers where version 2
//! has its layers. A file that asks for none of it cooks to the version 2 bytes it always did.

pub mod painted;

pub use painted::{Painted, PaintedLayer};

use crate::Texture;

const MAGIC: &[u8; 4] = b"VGRD";
const VERSION: u32 = 2;
/// The version of a painted ground's bytes.
const PAINTED: u32 = 3;

/// The most layers a ground has.
pub const LAYERS: usize = 4;

/// What decides how much of a layer covers those before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// Everywhere: the first layer.
    None,
    /// The height in the world, from none at `.0` to all at `.1`.
    Height(f32, f32),
    /// The steepness, `1 - normal.y`, from none at `.0` to all at `.1`.
    Steep(f32, f32),
}

/// One picture layer of a ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Metres the picture spans before it repeats.
    pub tile: f32,
    /// Where it covers.
    pub rule: Rule,
    /// The picture, with every level.
    pub picture: Texture,
}

/// The fewest and the most samples a side.
pub const SIDES: (u32, u32) = (4, 4096);

/// A ground's heights, as cooked.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// Samples a side.
    pub side: u32,
    /// Metres across x and z.
    pub size: [f32; 2],
    /// `side * side` heights in metres, row by row from -z, each row from -x.
    pub heights: Vec<f32>,
    /// Its picture layers, at most [`LAYERS`]; none: drawn in its `Ground.color`.
    pub layers: Vec<Layer>,
    /// Its painted layers, in place of `layers`: a painted ground's ([`painted`]).
    pub painted: Option<Painted>,
}

/// 0 to 1 from `from` to `to`, smoothly; a step at `from` when they are equal.
fn ramp(value: f32, from: f32, to: f32) -> f32 {
    let t = if to > from {
        ((value - from) / (to - from)).clamp(0.0, 1.0)
    } else {
        f32::from(u8::from(value >= from))
    };
    t * t * (3.0 - 2.0 * t)
}

impl Ground {
    /// The `VGRD` bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20 + self.heights.len() * 4);
        out.extend_from_slice(MAGIC);
        let version = if self.painted.is_some() { PAINTED } else { VERSION };
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        for value in self.size.iter().chain(&self.heights) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        if let Some(painted) = &self.painted {
            painted.write(&mut out);
            return out;
        }
        out.extend_from_slice(&(self.layers.len() as u32).to_le_bytes());
        for layer in &self.layers {
            let (kind, from, to) = match layer.rule {
                Rule::None => (0u32, 0.0, 0.0),
                Rule::Height(from, to) => (1, from, to),
                Rule::Steep(from, to) => (2, from, to),
            };
            out.extend_from_slice(&layer.tile.to_le_bytes());
            out.extend_from_slice(&kind.to_le_bytes());
            out.extend_from_slice(&from.to_le_bytes());
            out.extend_from_slice(&to.to_le_bytes());
            let picture = layer.picture.to_bytes();
            out.extend_from_slice(&(picture.len() as u32).to_le_bytes());
            out.extend_from_slice(&picture);
        }
        out
    }

    /// A ground from its `VGRD` bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "it is not a cooked ground (VGRD 2 or 3)".to_owned();
        let rest = bytes.strip_prefix(MAGIC).ok_or_else(bad)?;
        let word = |at: usize| rest.get(at..at + 4).map(|b| [b[0], b[1], b[2], b[3]]).ok_or_else(bad);
        let version = u32::from_le_bytes(word(0)?);
        if version != VERSION && version != PAINTED {
            return Err(bad());
        }
        let side = u32::from_le_bytes(word(4)?);
        if !(SIDES.0..=SIDES.1).contains(&side) {
            return Err(bad());
        }
        let count = side as usize * side as usize;
        let float = |at: usize| word(at).map(f32::from_le_bytes);
        let size = [float(8)?, float(12)?];
        let heights = (0..count).map(|at| float(16 + at * 4)).collect::<Result<Vec<f32>, String>>()?;
        let mut at = 16 + count * 4;
        if version == PAINTED {
            let painted = Painted::read(rest, at, side).ok_or_else(bad)?;
            return Ok(Self { side, size, heights, layers: Vec::new(), painted: Some(painted) });
        }
        let many = u32::from_le_bytes(word(at)?) as usize;
        at += 4;
        let mut layers = Vec::new();
        for _ in 0..many.min(LAYERS + 1) {
            let (tile, kind, from, to) =
                (float(at)?, u32::from_le_bytes(word(at + 4)?), float(at + 8)?, float(at + 12)?);
            let length = u32::from_le_bytes(word(at + 16)?) as usize;
            let picture = rest.get(at + 20..at + 20 + length).ok_or_else(bad)?;
            let rule = match kind {
                0 => Rule::None,
                1 => Rule::Height(from, to),
                2 => Rule::Steep(from, to),
                _ => return Err(bad()),
            };
            layers.push(Layer { tile, rule, picture: Texture::from_bytes(picture)? });
            at += 20 + length;
        }
        if many > LAYERS || at != rest.len() {
            return Err(bad());
        }
        Ok(Self { side, size, heights, layers, painted: None })
    }

    /// The metres between two samples along x and along z.
    pub fn spacing(&self) -> [f32; 2] {
        let cells = (self.side - 1) as f32;
        [self.size[0] / cells, self.size[1] / cells]
    }

    /// The height at sample `x`, `z`.
    pub fn sample(&self, x: u32, z: u32) -> f32 {
        self.heights[(z * self.side + x) as usize]
    }

    /// The height and the normal (one long, up) of the surface at `x`, `z` metres from the
    /// ground's middle, or None off its edge. A cell is two triangles split from its
    /// corner nearest -x and -z to the one nearest +x and +z, as the physics splits it.
    pub fn at(&self, x: f32, z: f32) -> Option<(f32, [f32; 3])> {
        let [dx, dz] = self.spacing();
        let (u, v) = ((x + self.size[0] / 2.0) / dx, (z + self.size[1] / 2.0) / dz);
        let last = (self.side - 1) as f32;
        if !(0.0..=last).contains(&u) || !(0.0..=last).contains(&v) {
            return None;
        }
        let (i, j) = ((u.floor() as u32).min(self.side - 2), (v.floor() as u32).min(self.side - 2));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let (h00, h10, h01, h11) =
            (self.sample(i, j), self.sample(i + 1, j), self.sample(i, j + 1), self.sample(i + 1, j + 1));
        // Below the diagonal (more along x than z): the triangle 00, 10, 11; else 00, 11, 01.
        let (height, along_x, along_z) = if fu >= fv {
            (h00 + (h10 - h00) * fu + (h11 - h10) * fv, h10 - h00, h11 - h10)
        } else {
            (h00 + (h11 - h01) * fu + (h01 - h00) * fv, h11 - h01, h01 - h00)
        };
        // The normal of the plane rising along_x a cell along x and along_z a cell along z.
        let n = [-along_x / dx, 1.0, -along_z / dz];
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        Some((height, n.map(|c| c / long)))
    }

    /// The normal at sample `x`, `z` (one long, up), from its neighbours' heights: what
    /// the drawn mesh's corner has there.
    pub fn corner_normal(&self, x: u32, z: u32) -> [f32; 3] {
        let [dx, dz] = self.spacing();
        let last = self.side - 1;
        let across = |a: u32, b: u32, spacing: f32| spacing * (b - a) as f32;
        let (x0, x1, z0, z1) =
            (x.saturating_sub(1), (x + 1).min(last), z.saturating_sub(1), (z + 1).min(last));
        let slope_x = (self.sample(x1, z) - self.sample(x0, z)) / across(x0, x1, dx);
        let slope_z = (self.sample(x, z1) - self.sample(x, z0)) / across(z0, z1, dz);
        let normal = [-slope_x, 1.0, -slope_z];
        let long = (normal.iter().map(|c| c * c).sum::<f32>()).sqrt();
        normal.map(|c| c / long)
    }

    /// Each layer's weight at `x`, `z` metres from the ground's middle, its surface `y` in
    /// the world: from the last layer down, each covers what is left by its rule, the
    /// first all of the rest. The steepness is that of the corners' normals mixed across
    /// the triangle, as the drawn mesh has it. Empty with no layers or off the edge.
    ///
    /// A painted ground's are its cooked weights there, mixed between the four samples
    /// round the point as the device mixes them, before its pictures' heights blend them.
    pub fn weights(&self, x: f32, z: f32, y: f32) -> Vec<f32> {
        let mut weights = Vec::new();
        self.weights_into(x, z, y, &mut weights);
        weights
    }

    /// [`Self::weights`] put in `weights`, in place of what is there.
    pub fn weights_into(&self, x: f32, z: f32, y: f32, weights: &mut Vec<f32>) {
        weights.clear();
        let [dx, dz] = self.spacing();
        let (u, v) = ((x + self.size[0] / 2.0) / dx, (z + self.size[1] / 2.0) / dz);
        let last = (self.side - 1) as f32;
        if let Some(painted) = &self.painted {
            if !(0.0..=last).contains(&u) || !(0.0..=last).contains(&v) {
                return;
            }
            let (i, j) = ((u.floor() as u32).min(self.side - 2), (v.floor() as u32).min(self.side - 2));
            let (fu, fv) = (u - i as f32, v - j as f32);
            weights.resize(painted.layers.len(), 0.0);
            for (di, dj, share) in [
                (0, 0, (1.0 - fu) * (1.0 - fv)),
                (1, 0, fu * (1.0 - fv)),
                (0, 1, (1.0 - fu) * fv),
                (1, 1, fu * fv),
            ] {
                for (out, weight) in weights.iter_mut().zip(painted.sample(self.side, i + di, j + dj)) {
                    *out += weight * share;
                }
            }
            let sum: f32 = weights.iter().sum();
            weights.iter_mut().for_each(|w| *w = if sum > 0.0 { *w / sum } else { 0.0 });
            return;
        }
        if self.layers.is_empty() || !(0.0..=last).contains(&u) || !(0.0..=last).contains(&v) {
            return;
        }
        let (i, j) = ((u.floor() as u32).min(self.side - 2), (v.floor() as u32).min(self.side - 2));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let corner = |a: u32, b: u32| self.corner_normal(a, b);
        let (n00, n10, n01, n11) = (corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1));
        let mixed: [f32; 3] = if fu >= fv {
            [0, 1, 2].map(|c| n00[c] * (1.0 - fu) + n10[c] * (fu - fv) + n11[c] * fv)
        } else {
            [0, 1, 2].map(|c| n00[c] * (1.0 - fv) + n01[c] * (fv - fu) + n11[c] * fu)
        };
        let long = (mixed.iter().map(|c| c * c).sum::<f32>()).sqrt();
        let steep = 1.0 - mixed[1] / long;
        let mut left = 1.0;
        weights.resize(self.layers.len(), 0.0);
        for (at, layer) in self.layers.iter().enumerate().rev() {
            let cover = match layer.rule {
                Rule::None => 1.0,
                Rule::Height(from, to) => ramp(y, from, to),
                Rule::Steep(from, to) => ramp(steep, from, to),
            };
            // In 256ths, as the ground's shader steps it.
            let cover = if at == 0 { 1.0 } else { (cover * 256.0 + 0.5).floor() / 256.0 };
            weights[at] = left * cover;
            left *= 1.0 - cover;
        }
    }

    /// The normal at `x`, `z` metres from its middle (one long, up), its corners' mixed
    /// between the four round it: smooth over the ground, where [`Self::at`]'s is its
    /// triangle's. Off the ground, that of its nearest edge.
    pub fn smooth_normal(&self, x: f32, z: f32) -> [f32; 3] {
        let last = (self.side - 1) as f32;
        let [dx, dz] = self.spacing();
        let place = |at: f32, half: f32, spacing: f32| {
            let at = ((at + half) / spacing).clamp(0.0, last);
            let first = (at as u32).min(self.side - 2);
            (first, at - first as f32)
        };
        let (i, u) = place(x, self.size[0] / 2.0, dx);
        let (j, v) = place(z, self.size[1] / 2.0, dz);
        let mut mixed = [0.0; 3];
        for (a, b, share) in
            [(0, 0, (1.0 - u) * (1.0 - v)), (1, 0, u * (1.0 - v)), (0, 1, (1.0 - u) * v), (1, 1, u * v)]
        {
            if share > 0.0 {
                let corner = self.corner_normal(i + a, j + b);
                mixed.iter_mut().zip(corner).for_each(|(sum, n)| *sum += n * share);
            }
        }
        let long = mixed.iter().map(|c| c * c).sum::<f32>().sqrt();
        mixed.map(|c| c / long)
    }

    /// Its colour from afar at `x`, `z` metres from its middle, sRGB from 0 to 1: its layers'
    /// average colours by their `weights` there ([`Self::weights`]), a painted one's varied
    /// and tinted as it is drawn. None for a ground with no layers.
    pub fn tone(&self, weights: &[f32], x: f32, z: f32) -> Option<[f32; 3]> {
        let average = |at: usize| match &self.painted {
            Some(painted) => painted.layers.get(at).map(|layer| &layer.colour),
            None => self.layers.get(at).map(|layer| &layer.picture),
        };
        let mut tone = [0.0; 3];
        for (at, weight) in weights.iter().enumerate().filter(|(_, weight)| **weight > 0.0) {
            // A picture's last level is one pixel, or a few of one that is not square.
            let picture = average(at)?;
            let least = picture.mips.last().unwrap_or(&picture.rgba);
            for (sum, byte) in tone.iter_mut().zip(least) {
                *sum += f32::from(*byte) / 255.0 * weight;
            }
        }
        if weights.is_empty() {
            return None;
        }
        let from = |at: f32, size: f32| f64::from(at + size / 2.0);
        let corner = (from(x, self.size[0]), from(z, self.size[1]));
        Some(self.painted.as_ref().map_or(tone, |painted| painted.varied(tone, weights, corner)))
    }
}

/// The pictures a `.ground.toml` names, by their paths from the file's folder: its
/// heights, then each layer's.
#[cfg(feature = "cook")]
pub(crate) fn files(source: &[u8]) -> Result<Vec<String>, String> {
    let said = read(source)?;
    let pictures = said.layers.into_iter().flat_map(|layer| {
        std::iter::once(layer.image).chain([layer.normal, layer.surface, layer.mask].into_iter().flatten())
    });
    Ok(std::iter::once(said.heights).chain(pictures).collect())
}

/// The picture of each layer of a `.ground.toml`, in its order: what a scatter names a
/// layer by (`scatter.rs`).
#[cfg(feature = "cook")]
pub(crate) fn layer_images(source: &[u8]) -> Result<Vec<String>, String> {
    Ok(read(source)?.layers.into_iter().map(|layer| layer.image).collect())
}

/// Every picture a `.ground.toml` names (its heights and its layers'), by its path from
/// the file's folder; none for a file that is not one.
#[cfg(feature = "cook")]
pub fn pictures_of(source: &[u8]) -> Vec<String> {
    files(source).unwrap_or_default()
}

/// What a `.ground.toml` says.
#[cfg(feature = "cook")]
struct Said {
    heights: String,
    size: [f32; 2],
    low: f64,
    high: f64,
    layers: Vec<painted::Said>,
    /// Its `blend`, `variation`, `wide` and `tints` ([`painted::Painted::tints`]), when it
    /// is painted ([`painted`]); None: it is not.
    painted: Option<(f32, f32, u32, [u32; 3])>,
}

/// The keys of a `.ground.toml`: what the cook reads, and what a schema of the file says.
pub const KEYS: [&str; 9] =
    ["heights", "size", "low", "high", "layers", "blend", "variation", "wide", "tints"];
/// The keys of one of its `layers`.
pub const LAYER_KEYS: [&str; 9] =
    ["image", "tile", "height", "slope", "normal", "surface", "mask", "triplanar", "tinted"];

/// What a `.ground.toml` says: the picture, the size, the heights of black and white, and
/// the layers.
#[cfg(feature = "cook")]
fn read(source: &[u8]) -> Result<Said, String> {
    use toml::de::{DeTable, DeValue};
    let text = std::str::from_utf8(source).map_err(|_| "it is not UTF-8 text".to_owned())?;
    let table = DeTable::parse(text).map_err(|error| format!("it is not TOML: {}", error.message()))?;
    let table = table.get_ref();
    for key in table.keys() {
        if !KEYS.contains(&key.get_ref().as_ref()) {
            return Err(format!("it has `{}`, which a ground does not: {}", key.get_ref(), KEYS.join(", ")));
        }
    }
    let number = |value: &DeValue| match value {
        DeValue::Integer(x) => x.as_str().parse::<f64>().ok(),
        DeValue::Float(x) => x.as_str().parse::<f64>().ok(),
        _ => None,
    };
    let pair = |value: Option<&DeValue>| match value {
        Some(DeValue::Array(pair)) if pair.len() == 2 => {
            let both: Option<Vec<f64>> = pair.iter().map(|item| number(item.get_ref())).collect();
            both.map(|both| [both[0], both[1]])
        }
        _ => None,
    };
    let get = |key: &str| table.get(key).map(|item| item.get_ref());
    let heights = match get("heights") {
        Some(DeValue::String(name)) => name.to_string(),
        _ => return Err("it has no `heights = \"NAME.png\"`: the grey picture of its heights".to_owned()),
    };
    let size = pair(get("size")).filter(|both| both.iter().all(|n| *n > 0.0));
    let size = size.ok_or("its `size` is not two numbers above 0, the metres across x and z")?;
    let low = get("low").map_or(Some(0.0), number).ok_or("its `low` is not a number")?;
    let high = get("high").map_or(Some(1.0), number).ok_or("its `high` is not a number")?;
    let mut layers = Vec::new();
    if let Some(given) = get("layers") {
        let DeValue::Array(list) = given else {
            return Err("its `layers` is not a list of tables".to_owned());
        };
        if list.len() > painted::MOST {
            return Err(format!("it has {} layers, and a ground has at most {}", list.len(), painted::MOST));
        }
        for (at, item) in list.iter().enumerate() {
            let wrong = |what: &str| format!("its layer {} {what}", at + 1);
            let DeValue::Table(layer) = item.get_ref() else { return Err(wrong("is not a table")) };
            let field = |key: &str| layer.get(key).map(|item| item.get_ref());
            for key in layer.keys() {
                if !LAYER_KEYS.contains(&key.get_ref().as_ref()) {
                    return Err(wrong(&format!(
                        "has `{}`: a layer has image, tile, height or slope or mask, normal, surface, triplanar and tinted",
                        key.get_ref()
                    )));
                }
            }
            let Some(DeValue::String(image)) = field("image") else {
                return Err(wrong("has no `image = \"NAME.png\"`"));
            };
            let tile = field("tile").map_or(Some(1.0), number).filter(|tile| *tile > 0.0);
            let tile = tile.ok_or_else(|| wrong("has a `tile` that is not a number above 0"))? as f32;
            let text = |key: &str| match field(key) {
                None => Ok(None),
                Some(DeValue::String(name)) => Ok(Some(name.to_string())),
                Some(_) => Err(wrong(&format!("has a `{key}` that is not the name of a picture"))),
            };
            let mask = text("mask")?;
            let flag = |key: &str, none: bool| match field(key) {
                None => Ok(none),
                Some(DeValue::Boolean(on)) => Ok(*on),
                Some(_) => Err(wrong(&format!("has a `{key}` that is not true or false"))),
            };
            let (triplanar, tinted) = (flag("triplanar", false)?, flag("tinted", true)?);
            let ruled = field("height").is_some() || field("slope").is_some();
            let rule = match (pair(field("height")), pair(field("slope"))) {
                _ if at == 0 && (ruled || mask.is_some()) => {
                    return Err(wrong("is the first, which is everywhere: it has no height, slope or mask"))
                }
                _ if ruled && mask.is_some() => {
                    return Err(wrong(
                        "has a mask and a rule: it covers by one of `mask`, `height` or `slope`",
                    ))
                }
                (None, None) if at == 0 || mask.is_some() => Rule::None,
                (Some([from, to]), None) => Rule::Height(from as f32, to as f32),
                // Degrees from level, kept as how far the normal's y is from 1.
                (None, Some([from, to])) if (0.0..=90.0).contains(&from) && (0.0..=90.0).contains(&to) => {
                    let steep = |degrees: f64| (1.0 - frost_core::math::cos(degrees.to_radians())) as f32;
                    Rule::Steep(steep(from), steep(to))
                }
                _ => return Err(wrong(
                    "needs one of `height = [from, to]` (metres) or `slope = [from, to]` (degrees, 0 to 90)",
                )),
            };
            let (normal, surface) = (text("normal")?, text("surface")?);
            let image = image.to_string();
            layers.push(painted::Said { image, normal, surface, mask, rule, tile, triplanar, tinted });
        }
    }
    let share = |key: &str| match get(key) {
        None => Ok(None),
        Some(value) => match number(value) {
            Some(n) if (0.0..=1.0).contains(&n) => Ok(Some(n as f32)),
            _ => Err(format!("its `{key}` is not a number from 0 to 1")),
        },
    };
    let (blend, variation) = (share("blend")?, share("variation")?);
    let wide = match get("wide").map(number) {
        None => 0,
        Some(Some(n)) if n.fract() == 0.0 && (2.0..=64.0).contains(&n) => n as u32,
        Some(_) => return Err("its `wide` is not a whole number from 2 to 64".to_owned()),
    };
    // What its tinted layers' colour is multiplied by where its broad variation is lowest
    // and where it is highest: red, green and blue each, from 0 to 2.55, kept as hundredths.
    const TINTS: &str =
        "its `tints` is not two colours' factors, [[r, g, b], [r, g, b]], each from 0 to 2.55";
    let tints = match get("tints") {
        None => None,
        Some(DeValue::Array(pair)) if pair.len() == 2 => {
            let factors = |item: &DeValue| match item {
                DeValue::Array(three) if three.len() == 3 => {
                    let bytes =
                        three.iter().map(|n| number(n.get_ref()).filter(|n| (0.0..=2.55).contains(n)));
                    let bytes: Option<Vec<u32>> =
                        bytes.map(|n| n.map(|n| (n * 100.0).round() as u32)).collect();
                    bytes.map(|bytes| bytes[0] << 16 | bytes[1] << 8 | bytes[2])
                }
                _ => None,
            };
            let both = (factors(pair[0].get_ref()), factors(pair[1].get_ref()));
            let (Some(low), Some(high)) = both else { return Err(TINTS.to_owned()) };
            let which = layers.iter().enumerate().map(|(at, l)| u32::from(l.tinted) << at).sum();
            Some([low, high, which])
        }
        Some(_) => return Err(TINTS.to_owned()),
    };
    if layers.is_empty() && (blend.is_some() || variation.is_some() || wide > 0 || tints.is_some()) {
        return Err("its `blend`, `variation`, `wide` and `tints` are of its layers, and it has no `layers`"
            .to_owned());
    }
    if tints.is_none() && layers.iter().any(|l| !l.tinted) {
        return Err("a layer's `tinted` is of the file's `tints = [[r, g, b], [r, g, b]]`, and it has none"
            .to_owned());
    }
    let painted = blend.is_some()
        || variation.is_some()
        || wide > 0
        || tints.is_some()
        || layers.len() > LAYERS
        || layers
            .iter()
            .any(|l| l.normal.is_some() || l.surface.is_some() || l.mask.is_some() || l.triplanar);
    let painted = painted
        .then(|| (blend.unwrap_or(0.0), variation.unwrap_or(0.0), wide, tints.unwrap_or(painted::NO_TINTS)));
    Ok(Said { heights, size: [size[0] as f32, size[1] as f32], low, high, layers, painted })
}

/// A `.ground.toml` cooked: its pictures read through `beside`, its samples made metres
/// and each layer's picture given every level, halved first to `most` on a side (none with 0).
#[cfg(feature = "cook")]
pub(crate) fn cook(
    source: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    most: u32,
) -> Result<Vec<u8>, String> {
    let said = read(source)?;
    let file = &said.heights;
    let (width, height, samples) =
        crate::image::grey(&beside(file)?).map_err(|reason| format!("its heights, {file}: {reason}"))?;
    if width != height || !(SIDES.0..=SIDES.1).contains(&width) {
        return Err(format!(
            "its heights, {file}, are {width} by {height} samples, and a ground's are square and from {} to {} a side",
            SIDES.0, SIDES.1
        ));
    }
    let (low, high) = (said.low, said.high);
    let heights =
        samples.iter().map(|sample| (low + f64::from(*sample) * (high - low) / 65535.0) as f32).collect();
    let mut ground = Ground { side: width, size: said.size, heights, layers: Vec::new(), painted: None };
    if let Some(shares) = said.painted {
        ground.painted = Some(painted::cook(&ground, said.layers, shares, beside, most)?);
        return Ok(ground.to_bytes());
    }
    for painted::Said { image, tile, rule, .. } in said.layers {
        let (w, h, rgba) = crate::picture::decode(&beside(&image)?)
            .map_err(|reason| format!("its layer's picture, {image}: {reason}"))?;
        ground.layers.push(Layer { tile, rule, picture: Texture::made(w, h, rgba, true, most) });
    }
    Ok(ground.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slope() -> Ground {
        // Four samples a side over 3 metres: one metre apart, rising 1 a metre along x.
        let heights = (0..16).map(|at| (at % 4) as f32).collect();
        Ground { side: 4, size: [3.0, 3.0], heights, layers: Vec::new(), painted: None }
    }

    #[test]
    fn a_ground_is_kept_as_vgrd_and_read_back_whole() {
        let ground = slope();
        assert_eq!(Ground::from_bytes(&ground.to_bytes()), Ok(ground.clone()));
        assert!(Ground::from_bytes(b"VGRD").is_err());
        let mut cut = ground.to_bytes();
        cut.pop();
        assert!(Ground::from_bytes(&cut).is_err());
    }

    #[test]
    fn the_surface_is_two_triangles_a_cell_and_off_the_edge_is_nothing() {
        let ground = slope();
        let (height, normal) = ground.at(0.0, 0.0).unwrap();
        assert!((height - 1.5).abs() < 1e-6, "{height}");
        let s = 0.5f32.sqrt();
        assert!(normal.iter().zip([-s, s, 0.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{normal:?}");
        assert_eq!(ground.at(-1.5, -1.5).map(|(h, _)| h), Some(0.0));
        assert_eq!(ground.at(1.5, 1.5).map(|(h, _)| h), Some(3.0));
        assert_eq!(ground.at(1.6, 0.0), None);
        // A ridge along the diagonal: each triangle has its own slope.
        let mut ridge =
            Ground { side: 4, size: [3.0, 3.0], heights: vec![0.0; 16], layers: Vec::new(), painted: None };
        ridge.heights[4 + 1] = 1.0; // x 1, z 1
        let below = ridge.at(-0.6, -1.4).unwrap().0; // u 0.9, v 0.1 in the first cell
        let above = ridge.at(-1.4, -0.6).unwrap().0; // u 0.1, v 0.9
        assert!((below - 0.1).abs() < 1e-6 && (above - 0.1).abs() < 1e-6, "{below} {above}");
    }

    #[cfg(feature = "cook")]
    #[test]
    fn a_ground_file_and_its_16_bit_picture_cook_to_metres_and_a_wrong_picture_is_refused() {
        let grey = |side: u32, depth: ::png::BitDepth, bytes: &[u8]| {
            let mut file = Vec::new();
            let mut encoder = ::png::Encoder::new(&mut file, side, side);
            encoder.set_color(::png::ColorType::Grayscale);
            encoder.set_depth(depth);
            encoder.write_header().unwrap().write_image_data(bytes).unwrap();
            file
        };
        // 4 by 4, every sample 0 but the last, which is white.
        let mut samples = vec![0u8; 32];
        samples[30..].copy_from_slice(&[0xff, 0xff]);
        let picture = grey(4, ::png::BitDepth::Sixteen, &samples);
        let text = b"heights = \"h.png\"\nsize = [30, 60]\nlow = -2\nhigh = 10.5\n";
        let beside = |name: &str| if name == "h.png" { Ok(picture.clone()) } else { Err(name.to_owned()) };
        assert_eq!(files(text), Ok(vec!["h.png".to_owned()]));
        let ground = Ground::from_bytes(&cook(text, &beside, 0).unwrap()).unwrap();
        assert_eq!((ground.side, ground.size), (4, [30.0, 60.0]));
        assert_eq!((ground.heights[0], ground.heights[15]), (-2.0, 10.5));
        let small = grey(3, ::png::BitDepth::Eight, &[0; 9]);
        let refused = cook(text, &|_: &str| Ok(small.clone()), 0).unwrap_err();
        assert!(refused.contains("square and from 4 to 4096"), "{refused}");
        // An odd side is a whole number of cells too: 5 samples, 4 cells.
        let odd = grey(5, ::png::BitDepth::Eight, &[0; 25]);
        assert_eq!(Ground::from_bytes(&cook(text, &|_: &str| Ok(odd.clone()), 0).unwrap()).unwrap().side, 5);
        assert!(cook(b"size = [1, 1]", &beside, 0).unwrap_err().contains("heights"));
        // A painted ground's shares with no layers to paint: refused, not cooked to a
        // ground no reader takes.
        let bare = b"heights = \"h.png\"\nsize = [30, 60]\nvariation = 0.3\n";
        assert!(cook(bare, &beside, 0).unwrap_err().contains("no `layers`"));
        let bare = b"heights = \"h.png\"\nsize = [30, 60]\nwide = 8\n";
        assert!(cook(bare, &beside, 0).unwrap_err().contains("no `layers`"));
        let one = b"heights = \"h.png\"\nsize = [30, 60]\nwide = 1\nlayers = [{ image = \"c.png\" }]\n";
        assert!(cook(one, &beside, 0).unwrap_err().contains("whole number from 2 to 64"));
    }

    #[cfg(feature = "cook")]
    #[test]
    fn layers_are_cooked_with_their_rules_and_weighed_from_the_last_down() {
        let rgba = |side: u32, byte: u8| {
            let mut file = Vec::new();
            let mut encoder = ::png::Encoder::new(&mut file, side, side);
            encoder.set_color(::png::ColorType::Rgba);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&vec![byte; (side * side * 4) as usize])
                .unwrap();
            file
        };
        let mut heights = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut heights, 4, 4);
        encoder.set_color(::png::ColorType::Grayscale);
        // Rising along x from 0 to white: a slope of 45 degrees over 3 metres when high is 3.
        let row: Vec<u8> = [0u8, 85, 170, 255].repeat(4);
        encoder.write_header().unwrap().write_image_data(&row).unwrap();
        let text = b"heights = \"h.png\"\nsize = [3, 3]\nhigh = 3\nlayers = [{ image = \"a.png\", tile = 2 }, { image = \"b.png\", slope = [30, 40] }, { image = \"c.png\", height = [2, 2.5] }]\n";
        let beside = |name: &str| match name {
            "h.png" => Ok(heights.clone()),
            "a.png" => Ok(rgba(4, 10)),
            "b.png" => Ok(rgba(8, 20)),
            "c.png" => Ok(rgba(2, 30)),
            _ => Err(name.to_owned()),
        };
        assert_eq!(files(text).unwrap(), ["h.png", "a.png", "b.png", "c.png"]);
        let ground = Ground::from_bytes(&cook(text, &beside, 0).unwrap()).unwrap();
        assert_eq!(ground.layers.len(), 3);
        assert_eq!((ground.layers[0].tile, ground.layers[0].rule), (2.0, Rule::None));
        assert_eq!(ground.layers[1].picture.mips.len(), 3, "8 by 8 has three levels below it");
        let Rule::Steep(from, to) = ground.layers[1].rule else { panic!("a slope") };
        assert!((from - 0.1339746).abs() < 1e-6 && (to - 0.2339556).abs() < 1e-6, "{from} {to}");
        // 45 degrees everywhere: all rock below 2 metres, all snow above 2.5, half and half
        // smoothly between, and nothing of the grass.
        let low = ground.weights(0.0, 0.0, 1.0);
        assert_eq!(low, vec![0.0, 1.0, 0.0]);
        assert_eq!(ground.weights(0.0, 0.0, 3.0), vec![0.0, 0.0, 1.0]);
        let between = ground.weights(0.0, 0.0, 2.25);
        assert!((between[1] - 0.5).abs() < 1e-6 && (between[2] - 0.5).abs() < 1e-6, "{between:?}");
        assert!(ground.weights(9.0, 0.0, 1.0).is_empty(), "off its edge");
        let refused = cook(
            b"heights = \"h.png\"\nsize = [3, 3]\nlayers = [{ image = \"a.png\", slope = [1, 2] }]\n",
            &beside,
            0,
        );
        assert!(refused.unwrap_err().contains("is the first, which is everywhere"));
        assert_eq!(
            super::files(text).unwrap().len(),
            4,
            "a ground no key paints names its pictures as before"
        );
    }
}
