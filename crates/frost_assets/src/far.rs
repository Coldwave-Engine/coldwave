//! A model's far pictures: the model as an impostor, which one of it that is small in the
//! picture is drawn from as one square, whatever number of triangles it has. A cooked file of
//! its own, `NAME.vfar` beside `NAME.vmsh`, made of the same source for the models that need
//! it (`frost_render`'s `far.rs` says which) and shared by all that draws the model: things
//! and the kinds of every scatter.
//!
//! The cook draws the model from [`FRAMES`] by [`FRAMES`] ways over the half of the sky above
//! it, from the ground's level up (an octahedron's upper half unfolded into a square, its rim
//! the horizon: [`towards`]), each into a square of [`FRAME`] pixels of two pictures: its
//! colour before it is lit (its base colour picture times its factor and its corners'
//! colours, cut out by its alpha), and what it is lit by: its normal in the model's own frame,
//! as long as the part of the sun it takes, and as alpha its second uvs' v, which a game's
//! material may read. A normal is shorter as those under its pixel face apart, as leaves
//! among them are seen from their backs ([`Impostor::away`]), and where the rest of the model
//! keeps the sun from it, wherever the sun is: the gaps between boughs. Colour and normal are
//! those of one leaf and not of all under a pixel, so a crown has the grain its leaves give
//! it. The square is then drawn with the three frames round the way it is seen, one a pixel
//! and the nearest at most pixels, so nothing jumps as the eye goes round it, and is lit as
//! the model is (`frost_gfx`'s `shaders/impostor.wgsl`).
//!
//! Where the sun casts shadows a model stands in its own; a far one stands in its own shade by
//! how far the sun comes through the model to its surface, the model as dense as the cook
//! measured it ([`Impostor::dense`]).
//!
//! The cook draws on the processor, by + - * / and square roots alone, so every machine
//! makes the same bytes: `FINER` samples a side a pixel, the nearest surface at each,
//! then halved as a picture's levels are (in linear light, weighted by alpha), keeping
//! the share of each frame its cutoff lets through (`Texture::keep_coverage`: a crown does
//! not thin out), and the colour spread into what is cut out so no dark rim shows.
//!
//! A shadow map draws no picture (a masked part casts whole), so a far one casts from a
//! card instead: the model's outline seen from the side as five half widths from its foot
//! to its top ([`Impostor::card`]), each the mean of what its frames seen from the side
//! hold there, so the card covers what the model does: a thin crown casts a thin shadow.
//! The card is turned to the sun, bent from it as far as it is wide (the far side of the
//! model, so the square is lit before it), and under a high sun spread along its length,
//! as a crown seen from above is as long as it is wide (`impostor.wgsl`).
//!
//! `VFAR`, little-endian: `VFAR`, version u32 (1), the model's box (its least corner f32 x 3,
//! its most f32 x 3), its reach f32 (from the box's middle to the edge of a frame), its card
//! f32 x 5, how dense it is to the sun f32, how much of it faces away f32, its metal and its roughness f32 x 2, frames a side
//! u32, then the colour picture and the normal picture, each its length u32 and a cooked
//! texture (VTEX, level 0 a PNG file).

const MAGIC: &[u8; 4] = b"VFAR";
const VERSION: u32 = 1;

/// How many frames a side: 64 ways of seeing a model.
pub const FRAMES: u32 = 8;
/// Pixels a side a frame.
pub const FRAME: u32 = 64;
/// Samples a side a pixel while the cook draws.
#[cfg(feature = "cook")]
const FINER: u32 = 4;
/// The alpha at which a frame is cut out, as a byte.
pub const CUTOFF: u8 = 128;

/// What the pictures are made by, in their key: raised by hand whenever the cooked bytes of
/// any model's would change.
#[cfg(feature = "cook")]
pub(crate) const MADE: &str = "1";

/// A model's far pictures, as cooked.
#[derive(Clone, Debug, PartialEq)]
pub struct Impostor {
    /// The model's box: its least corner and its most.
    pub low: [f32; 3],
    /// See `low`.
    pub high: [f32; 3],
    /// From the middle of that box to the edge of a frame: the half side of the square one is
    /// drawn as, at size 1.
    pub reach: f32,
    /// What its shadow is cast from: its half width at its foot, a quarter, a half and three
    /// quarters of the way up, and its top, as much as the model casts seen from the side.
    pub card: [f32; 5],
    /// How dense it is to the sun: a far one stands in its own shade by it, as its model
    /// stands in its own shadow where the sun casts shadows (`bake.rs`'s `dense`).
    pub dense: f32,
    /// How much of what is seen of it faces away from the eye, as leaves seen from their back
    /// do: so much of the sky's light reaches it from behind.
    pub away: f32,
    /// How much of a metal and how rough it is lit as: the mean of what its frames see, its
    /// materials' pictures of both times their factors.
    pub surface: [f32; 2],
    /// Frames a side.
    pub frames: u32,
    /// The colour picture, a cooked texture whose levels keep its coverage.
    pub colour: Vec<u8>,
    /// The normal picture (its normal in the model's frame; its second uvs' v), cooked.
    pub normal: Vec<u8>,
}

/// The way the model is seen in frame (`i`, `j`) of `frames` a side, pointing from it to
/// the eye, one long: the grid's points on the unfolded upper half of an octahedron, the
/// outer ones on its rim, along the ground. None looks straight down for an even `frames`.
pub fn towards(i: u32, j: u32, frames: u32) -> [f32; 3] {
    let e = [i, j].map(|at| at as f32 / (frames - 1) as f32 * 2.0 - 1.0);
    let (x, z) = ((e[0] + e[1]) * 0.5, (e[0] - e[1]) * 0.5);
    let y = (1.0 - x.abs() - z.abs()).max(0.0);
    let long = (x * x + y * y + z * z).sqrt();
    [x / long, y / long, z / long]
}

/// A frame's right and up in the model's frame, seen along `-towards`: up is the model's
/// up as far as it is square to the way seen.
pub fn axes(towards: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let [x, y, z] = towards;
    let up = [-x * y, 1.0 - y * y, -z * y];
    let long = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
    let up = up.map(|n| n / long);
    let right = [up[1] * z - up[2] * y, up[2] * x - up[0] * z, up[0] * y - up[1] * x];
    (right, up)
}

impl Impostor {
    /// The `VFAR` bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&VERSION.to_le_bytes());
        let numbers = self.low.iter().chain(&self.high).chain([&self.reach]).chain(&self.card);
        for number in numbers.chain([&self.dense, &self.away]).chain(&self.surface) {
            out.extend_from_slice(&number.to_le_bytes());
        }
        out.extend_from_slice(&self.frames.to_le_bytes());
        for picture in [&self.colour, &self.normal] {
            out.extend_from_slice(&(picture.len() as u32).to_le_bytes());
            out.extend_from_slice(picture);
        }
        out
    }

    /// A model's far pictures from their `VFAR` bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "it is not a model's cooked far pictures (VFAR 1)".to_owned();
        let mut rest = bytes.strip_prefix(MAGIC).ok_or_else(bad)?;
        let mut take = |count: usize| {
            let (taken, after) = rest.split_at_checked(count).ok_or_else(bad)?;
            rest = after;
            Ok::<&[u8], String>(taken)
        };
        let mut words = [0u32; 18];
        for word in &mut words {
            *word = u32::from_le_bytes(take(4)?.try_into().map_err(|_| bad())?);
        }
        let numbers = words.map(f32::from_bits);
        let mut picture = || {
            let length = u32::from_le_bytes(take(4)?.try_into().map_err(|_| bad())?);
            take(length as usize).map(<[u8]>::to_vec)
        };
        let (colour, normal) = (picture()?, picture()?);
        let [version, .., frames] = words;
        if version != VERSION || !(2..=16).contains(&frames) || !rest.is_empty() {
            return Err(bad());
        }
        let [_, lx, ly, lz, hx, hy, hz, reach, a, b, c, d, e, dense, away, metal, rough, _] = numbers;
        Ok(Self {
            low: [lx, ly, lz],
            high: [hx, hy, hz],
            reach,
            card: [a, b, c, d, e],
            dense,
            away,
            surface: [metal, rough],
            frames,
            colour,
            normal,
        })
    }
}

#[cfg(feature = "cook")]
mod bake;
#[cfg(feature = "cook")]
pub(crate) use bake::{bake, files};

#[cfg(all(test, feature = "cook"))]
mod tests;
