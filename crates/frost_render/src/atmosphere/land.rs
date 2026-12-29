//! The shade a wide land lays on itself and on what stands on it, however far off
//! (`Sky.land_shadow`): the sun's shadow map ends at `Sky.reach`, and past it a valley behind its
//! mountain was as sunlit as the mountain's other side. For [`SkyData::LAND_SIDE`] places a side
//! of the ground the atlas holds how high its shade stands there: the highest any land towards
//! the sun reaches, less what the sun has come down by then. What is under that is in the shade
//! (`SkyData::land_shadow` and its fragment twin), softly, whatever it is.
use super::params::Params;
use frost_core::math::sqrt;
use frost_gfx::SkyData;
use std::sync::Arc;

const SIDE: usize = SkyData::LAND_SIDE as usize;

/// Where there is no land, or nothing shades: far under any.
const NONE: f64 = -1.0e6;

/// A ground's heights, no finer than its far shade is worked out from.
#[derive(Debug)]
pub(crate) struct Heights {
    side: usize,
    size: [f64; 2],
    samples: Vec<f32>,
}

impl Heights {
    /// Of a ground whose height at a column and row of its `last + 1` a side is `height`.
    pub fn of(last: usize, size: [f32; 2], height: impl Fn(usize, usize) -> f32) -> Self {
        let cells = last.clamp(1, SIDE);
        let place = |at: usize| (at * last + cells / 2) / cells;
        let all = (0..=cells).flat_map(|z| (0..=cells).map(move |x| (x, z)));
        let samples = all.map(|(x, z)| height(place(x), place(z))).collect();
        Self { side: cells + 1, size: size.map(f64::from), samples }
    }

    /// The height at a place, a share of the way across x and z, each 0 to 1.
    fn at(&self, u: f64, v: f64) -> f64 {
        let last = (self.side - 1) as f64;
        let (x, z) = (u * last, v * last);
        let (i, j) = ((x as usize).min(self.side - 2), (z as usize).min(self.side - 2));
        let (fx, fz) = (x - i as f64, z - j as f64);
        let h = |i: usize, j: usize| f64::from(self.samples[j * self.side + i]);
        let row = |j: usize| h(i, j) * (1.0 - fx) + h(i + 1, j) * fx;
        row(j) * (1.0 - fz) + row(j + 1) * fz
    }
}

/// A ground where it stands in the world: its middle, and how many times as large it is each way.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub heights: Arc<Heights>,
    pub middle: [f64; 3],
    pub scale: [f64; 3],
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.heights, &other.heights) && (self.middle, self.scale) == (other.middle, other.scale)
    }
}

impl Piece {
    /// Its low corner and its size, along x and z.
    fn covers(&self) -> ([f64; 2], [f64; 2]) {
        let size = [self.heights.size[0] * self.scale[0], self.heights.size[1] * self.scale[2]];
        ([self.middle[0] - size[0] / 2.0, self.middle[2] - size[1] / 2.0], size)
    }
}

/// The world's land: every ground of it that is not turned, put together as one, for a valley
/// laid in tiles has its mountain in one and its village in the next.
#[derive(Clone, Debug)]
pub(crate) struct Land {
    pieces: Arc<[Piece]>,
    corner: [f64; 2],
    size: [f64; 2],
    /// The highest ground over each of its places; [`NONE`] in a gap.
    heights: Arc<[f64]>,
}

impl PartialEq for Land {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.heights, &other.heights) || self.pieces == other.pieces
    }
}

impl Land {
    /// Whether it is laid in just these, so it need not be put together again.
    pub fn is_of(&self, pieces: impl Iterator<Item = Piece>) -> bool {
        pieces.eq(self.pieces.iter().cloned())
    }

    pub fn of(pieces: Vec<Piece>) -> Option<Self> {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for (corner, size) in pieces.iter().map(Piece::covers) {
            for c in 0..2 {
                low[c] = low[c].min(corner[c]);
                high[c] = high[c].max(corner[c] + size[c]);
            }
        }
        let size = [high[0] - low[0], high[1] - low[1]];
        if !size.iter().all(|long| *long > 0.0) {
            return None;
        }
        let last = (SIDE - 1) as f64;
        let mut heights = vec![NONE; SIDE * SIDE];
        for piece in &pieces {
            let (corner, long) = piece.covers();
            // Each place it covers, as a share of the way across it.
            let spans = [0, 1].map(|c| {
                let share = move |at: usize| (low[c] + at as f64 / last * size[c] - corner[c]) / long[c];
                let inside = move |at: &usize| (-1e-9..=1.0 + 1e-9).contains(&share(*at));
                (0..SIDE).filter(inside).map(move |at| (at, share(at).clamp(0.0, 1.0)))
            });
            let [across, down] = spans;
            for (z, v) in down {
                for (x, u) in across.clone() {
                    let height = piece.heights.at(u, v) * piece.scale[1] + piece.middle[1];
                    let place = &mut heights[z * SIDE + x];
                    *place = place.max(height);
                }
            }
        }
        Some(Self { pieces: pieces.into(), corner: low, size, heights: heights.into() })
    }

    /// How high the shade stands at each place with the sun towards `sun`. Row by row from the
    /// sun's side on, each from the row before it: a place's shade is the higher of what stands
    /// two rows on towards the sun and the shade one row on, less the sun's fall between. One row
    /// is left out, so a slope does not shade itself: which way it faces says that.
    fn shade(&self, sun: [f64; 3]) -> Vec<f64> {
        let flat = sqrt(sun[0] * sun[0] + sun[2] * sun[2]);
        let mut shade = vec![NONE; SIDE * SIDE];
        if flat < 1e-3 {
            return shade;
        }
        let falls = sun[1].max(0.02) / flat;
        // How many places the sun's way crosses a metre, along x and z; rows are walked along the
        // one it crosses more of.
        let way = [0, 1].map(|c| sun[2 * c] / flat * (SIDE - 1) as f64 / self.size[c]);
        let main = usize::from(way[1].abs() > way[0].abs());
        let metres = 1.0 / way[main].abs();
        let (drift, ahead) = (way[1 - main] * metres, way[main] > 0.0);
        let index = |row: usize, at: usize| if main == 0 { at * SIDE + row } else { row * SIDE + at };
        // Between two places of a row; the other's where one has none, none past its ends.
        let read = |from: &[f64], row: usize, at: f64| {
            if !(0.0..=(SIDE - 1) as f64).contains(&at) {
                return NONE;
            }
            let i = (at as usize).min(SIDE - 2);
            let (a, b, f) = (from[index(row, i)], from[index(row, i + 1)], at - i as f64);
            if a.min(b) <= NONE / 2.0 {
                return a.max(b);
            }
            a * (1.0 - f) + b * f
        };
        for step in 1..SIDE {
            let row = |on: usize| if ahead { SIDE - 1 - (step - on) } else { step - on };
            for at in 0..SIDE {
                let place = at as f64;
                let mut most = read(&shade, row(1), place + drift) - metres * falls;
                if step > 1 {
                    most = most.max(read(&self.heights, row(2), place + drift * 2.0) - metres * falls * 2.0);
                }
                shade[index(row(0), at)] = most.max(NONE);
            }
        }
        shade
    }
}

/// Writes the block of [`SkyData::LANDS`]' `now`: where the land is, then its shade, four places
/// a texel; zeros with no land, which shade nothing.
pub(super) fn write(data: &mut SkyData, p: &Params) {
    let [x0, y0, wide, tall] = SkyData::LANDS[0];
    let row = data.size()[0];
    let texels = data.texels_mut();
    let mut put = |at: u32, texel: [f32; 4]| {
        texels[((y0 + at / wide) * row + x0 + at % wide) as usize] = texel;
    };
    let Some(land) = &p.land else {
        (0..wide * tall).for_each(|at| put(at, [0.0; 4]));
        return;
    };
    let last = (SIDE - 1) as f64;
    let head = [land.corner[0], land.corner[1], last / land.size[0], last / land.size[1]];
    put(0, head.map(|v| v as f32));
    let shade = land.shade(crate::sky::day(p.time, p.turn).towards);
    for (at, four) in shade.chunks(4).enumerate() {
        put(at as u32 + 1, std::array::from_fn(|k| four.get(k).map_or(0.0, |v| *v as f32)));
    }
}

#[cfg(test)]
#[path = "land_tests.rs"]
mod tests;
