//! What grows round the eye (`frost_render`'s `scatter/grown.rs`; `grown.wgsl`): the
//! copies of a model that lie in one mesh are placed by the vertex stage on pages of the
//! ground, so the processor walks no copy and writes a page only when it is new. The pages
//! are the last rows of the frame's floats (`skin.rs`), counted up from the lowest, under
//! the sky's and the joints': no slot, no binding and no uniform is added for them.
//!
//! A grown draw is a [`crate::MeshDraw`] whose `skin` is [`GROWN`] and the place of its
//! [`Growth`], whose `rows` are its ground's and whose `uv` is its page's first texel and
//! its patch. It is drawn by the skinned variant of its pipeline, which has the shader's
//! text only in a game that grows anything ([`crate::graph::Graph::grown`]).

use crate::skin::{MOST_JOINTS, ROW, SKIN_BITS, TEXEL};

/// The first word of joints that is a grown draw's and no joint's: `GROWN` in `grown.wgsl`.
pub const GROWN: u32 = (1 << SKIN_BITS) - 4096;
const _: () = assert!(MOST_JOINTS < GROWN as usize);

/// Texels in a row of the cover.
pub const COVER_ROW: usize = ROW as usize;

/// The most rows of cover a frame has: 8 MB of the card's memory.
pub const COVER_ROWS: usize = 512;

/// Texels a [`Growth`] is.
pub const GROWTH: usize = 7;

/// Samples a side of a page: 16 cells of ground.
pub const PAGE: usize = 17;

/// The cover a frame draws from: its texels, and by row what it was last written as. A row
/// goes to the device when its stamp is another than the one written there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cover<'a> {
    /// [`Growth`]s, then pages: one texel (where its first sample is, and metres between
    /// samples), then each sample's.
    pub texels: &'a [[f32; 4]],
    /// A stamp for each [`COVER_ROW`] texels, never 0.
    pub stamps: &'a [u32],
}

/// How the copies of one part of a kind, at one level of its model, are grown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Growth {
    /// Corners a copy has in the patch's mesh.
    pub corners: u32,
    /// Copies a patch has where all of the kind stands.
    pub copies: f32,
    /// The part of those that are drawn at most, 0 to 1 (a budget's).
    pub kept: f32,
    /// What its kind's places come from, under 2^24.
    pub seed: u32,
    /// Which of a sample's shares is its kind's, texels a sample has and patches a page's
    /// side.
    pub share: u32,
    /// See `share`.
    pub texels: u32,
    /// See `share`.
    pub across: u32,
    /// Whether both its sides are drawn.
    pub double_sided: bool,
    /// Half its ground's size across x and z.
    pub half: [f32; 2],
    /// Metres it is sunk, times its size.
    pub sink: f32,
    /// Metres from the eye it fades out over, and in over.
    pub far: [f32; 2],
    /// See `far`.
    pub near: [f32; 2],
    /// Its size's range, its height's beside that, and its turn's in radians.
    pub scale: [f32; 2],
    /// See `scale`.
    pub tall: [f32; 2],
    /// See `scale`.
    pub turn: [f32; 2],
    /// How far it leans to the ground's normal, and with the wind.
    pub tilt: f32,
    /// See `tilt`.
    pub sway: f32,
    /// How much of its height it has where its share nears none.
    pub thin: f32,
    /// How much of the ground's colour and slope it takes on.
    pub blend: f32,
    /// How tall its model is.
    pub height: f32,
    /// Its part's corners' average colour, linear (its picture's the device has).
    pub mean: [f32; 3],
    /// Metres between the lines it stands in, which run the way `turn` begins at; 0: none.
    pub rows: f32,
}

impl Growth {
    /// Its texels, as `grown.wgsl` reads them.
    pub fn texels(&self) -> [[f32; 4]; GROWTH] {
        let which = self.share | self.texels << 4 | self.across << 8 | u32::from(self.double_sided) << 13;
        let kept = self.kept.clamp(1e-3, 1.0);
        let mean = self.mean;
        [
            [self.corners.max(1) as f32, self.copies, kept, self.seed as f32],
            [which as f32, self.half[0], self.half[1], self.sink],
            [self.far[0], self.far[1], self.near[0], self.near[1]],
            [self.scale[0], self.scale[1], self.tall[0], self.tall[1]],
            [self.turn[0], self.turn[1], self.tilt, self.sway],
            [self.thin, self.blend, self.height, 1.0 / kept.sqrt()],
            [mean[0], mean[1], mean[2], self.rows],
        ]
    }
}

/// The rows `cover` takes.
pub(crate) fn rows(cover: &Cover<'_>) -> u32 {
    cover.texels.len().div_ceil(COVER_ROW) as u32
}

/// Writes the rows of `cover` the device does not have (`written`, a stamp a row) into the
/// frame's picture `joints` of `tall` rows, its first the picture's last.
pub(crate) fn write<D: crate::run::Device + ?Sized>(
    device: &mut D,
    (joints, tall): (u32, u32),
    cover: &Cover<'_>,
    written: &mut Vec<u32>,
    scratch: &mut Vec<u8>,
) {
    let rows = rows(cover) as usize;
    written.resize(rows.max(written.len()), 0);
    let stale = |written: &[u32], row: usize| row < rows && cover.stamps.get(row) != Some(&written[row]);
    let mut row = 0;
    while row < rows {
        let first = row;
        while stale(written, row) {
            written[row] = cover.stamps.get(row).copied().unwrap_or(0);
            row += 1;
        }
        if row == first {
            row += 1;
            continue;
        }
        // The run upside down, as it lies in the picture.
        scratch.clear();
        for at in (first..row).rev() {
            let texels = &cover.texels[at * COVER_ROW..cover.texels.len().min((at + 1) * COVER_ROW)];
            scratch.extend(texels.iter().flatten().flat_map(|value| value.to_le_bytes()));
            scratch.resize(scratch.len().next_multiple_of(COVER_ROW * TEXEL), 0);
        }
        device.write_joints(joints, tall - row as u32, scratch);
        frost_profile::count("cover_bytes", scratch.len() as u64);
    }
}

#[cfg(feature = "3d")]
impl crate::graph::Graph {
    /// This graph for a game that grows cover round the eye: the skinned variants of its
    /// lit modules then place it (`grown.wgsl`).
    pub fn grown(mut self) -> Self {
        self.raster.grown = true;
        self
    }
}

/// The shader's text, in such modules alone.
#[cfg(feature = "3d")]
const TEXT: &str = crate::shipped::shipped!(include_str!("grown.wgsl"));

/// In a game with cover the corners of everything lit are the same sums on every backend, none
/// folded another way: a blade, or a leaf of a far tree, is thinner than a pixel, and a hair
/// moves its edge past a sample.
#[cfg(feature = "3d")]
const PLACED: [&str; 2] =
    ["@builtin(position) position: vec4<f32>,", "@builtin(position) @invariant position: vec4<f32>,"];

/// The lines of the lit module it is hooked in at, each there as often as said.
#[cfg(feature = "3d")]
pub(crate) const HOOKS: [(&str, &str, usize); 4] = [
    (
        "corner_uv = uvs.xy + shift;\n",
        "corner_uv = uvs.xy + select(shift, vec2<f32>(0.0), is_grown(skin));\ngrown_at = shift;\ngrown_rows = array<vec4<f32>, 3>(row0, row1, row2);\n",
        2,
    ),
    (
        "let skin = word & 0x7ffffu;\n",
        "let skin = word & 0x7ffffu;\nif skin >= GROWN { return grown(corner, skin - GROWN, position, normal, tangent); }\n",
        1,
    ),
    // Its normal is the eye's side's already.
    ("uvs.zw, then, vec4<f32>(origin, hand));", "uvs.zw, then, vec4<f32>(origin, select(hand, 2.0, is_grown(skin))));", 1),
    (
        "front != (corner.origin.w > 0.0)",
        "corner.origin.w < 1.5 && front != (corner.origin.w > 0.0)",
        1,
    ),
];

/// `wgsl`, a lit module as written or as carried, with what grows in it where `mode` is a
/// skinned one's of a game that has any. Fur is no cover's, and has a vertex stage of its own.
#[cfg(feature = "3d")]
pub(crate) fn hooked(mut wgsl: String, mode: crate::raster::Mode) -> String {
    if !mode.grown || wgsl.contains("fn fur_vertex(") {
        return wgsl;
    }
    wgsl = wgsl.replace(PLACED[0], PLACED[1]);
    debug_assert!(wgsl.contains(PLACED[1]), "a lit module's corner has a place");
    if !mode.skin {
        return wgsl;
    }
    for (line, hooked, times) in HOOKS {
        debug_assert_eq!(wgsl.matches(line).count(), times, "the shader has this line: {line:?}");
        wgsl = wgsl.replace(line, hooked);
    }
    wgsl + TEXT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_growth_is_whole_numbers_and_floats_the_shader_takes_apart_again() {
        let growth = Growth {
            corners: 40,
            copies: 67.2,
            kept: 0.25,
            seed: 31,
            share: 9,
            texels: 2,
            across: 16,
            double_sided: true,
            ..Growth::default()
        };
        let texels = growth.texels();
        assert_eq!(texels[0], [40.0, 67.2, 0.25, 31.0]);
        let which = texels[1][0] as u32;
        assert_eq!((which & 15, which >> 4 & 15, which >> 8 & 31, which >> 13), (9, 2, 16, 1));
        assert_eq!(texels[5][3], 2.0, "a quarter kept, twice as wide");
        // The shader's text says the same numbers.
        let text = include_str!("grown.wgsl");
        assert!(text.contains(&format!("const GROWN: u32 = {GROWN}u;")));
        assert!(text.contains(&format!("code * {GROWTH}u")) && text.contains(&format!("i.y * {PAGE}u")));
    }
}
