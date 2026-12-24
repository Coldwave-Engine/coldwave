//! The lights past the strongest ([`crate::View3::more`]) as the lit pipelines of a game that
//! can have them ([`crate::Raster::many_lights`]) read them: a tail of the view's block, after
//! its last field (`shaders/lamps.wgsl`'s `Lamps`), written only in a frame that has them.
//! Such a game's one set of pipelines has them from its load on: a second set, made when a
//! frame first had more, was hundreds of pipelines in the middle of a fight.
//!
//! The view is cut into cells: [`ACROSS`] by [`DOWN`] tiles of the picture, each through
//! [`SLICES`] slices of depth over the span the lights reach. Each tile and each slice has a
//! mask with a bit for each light whose sphere of reach can meet it, and a pixel adds only
//! the lights in both its tile's mask and its slice's. Nothing here decides what a light
//! gives a pixel: a light in the cell but out of the pixel's reach gives nothing by the
//! shader's own `fade`, as in the strongest's loop. So the masks only have to hold every
//! light that reaches the point, and they are made with room to spare (a hundredth of a
//! tile or slice, a little more than the sphere), in `f64`, so a card that rounds the
//! point's tile or slice another way still finds every light that reaches it there: every
//! backend adds the same lights in the same order, and the sum is the twin's
//! (`lit/lights.rs`), which loops over them all.
//!
//! A tile is found from the shaded point's place through the view's own clip, kept in the
//! tail (a view model's block has its own lens in `clip`); a slice from its distance along
//! the view's depth plane: the clip's `w` row with a lens that has perspective, its `z` row
//! (turned) with one that has none.

use crate::view3::{PointLight, View3, MORE_LIGHTS};

/// Tiles across the picture.
pub(crate) const ACROSS: usize = 16;
/// Tiles down the picture.
pub(crate) const DOWN: usize = 8;
/// Slices of depth.
pub(crate) const SLICES: usize = 32;
/// Words of a mask: a bit for each light past the strongest.
const WORDS: usize = MORE_LIGHTS / 32;

/// Bytes of the tail: the clip, the depth plane, the slices' start and how many a unit, the
/// lights (three vectors each, as the view's own), each tile's mask and each slice's.
pub(crate) const TAIL_BYTES: u64 =
    (16 + 4 + 4 + MORE_LIGHTS as u64 * 12 + (ACROSS * DOWN) as u64 * 4 + SLICES as u64 * 4) * 4;

/// How much room a mask leaves past a sphere's tiles and slices, in tiles and slices.
pub(crate) const MARGIN: f64 = 0.01;

/// The cells of a view and which lights each can meet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grid {
    /// The world to clip space, its columns one after another.
    pub(crate) clip: [f32; 16],
    /// The depth plane: a point's depth is `plane.xyz · point + plane.w`.
    pub(crate) plane: [f32; 4],
    /// Where the first slice starts, and how many slices a unit of depth is.
    pub(crate) start: f32,
    pub(crate) per: f32,
    pub(crate) tiles: [[u32; WORDS]; ACROSS * DOWN],
    pub(crate) slices: [[u32; WORDS]; SLICES],
}

impl crate::graph::Graph {
    /// This graph for a game that can be lit by more than the strongest [`crate::LIGHTS`] at
    /// once: its lit modules add those past them (`shaders/many.wgsl`), in a frame that has any.
    pub fn many_lit(mut self) -> Self {
        self.raster.many_lights = true;
        self
    }
}

impl Grid {
    /// The cells of the view seen through `clip`, and the lights of `more` (at most
    /// [`MORE_LIGHTS`]) each can meet.
    pub(crate) fn of(clip: &[f32; 16], more: &[(u32, PointLight)]) -> Self {
        let more = &more[..more.len().min(MORE_LIGHTS)];
        let (plane, _) = depth_plane(clip);
        let long = (plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2]).sqrt();
        let depth = |at: [f64; 3]| plane[0] * at[0] + plane[1] * at[1] + plane[2] * at[2] + plane[3];
        // Each light's reach: a little more than its range, as `lamps::seen` takes it.
        let reach = |light: &PointLight| f64::from(light.range) * 1.001 + 1e-4;
        let spans: Vec<(f64, f64)> = more
            .iter()
            .map(|(_, light)| {
                let (at, r) = (light.at.map(f64::from), reach(light));
                (depth(at) - r * long, depth(at) + r * long)
            })
            .collect();
        let near = spans.iter().map(|span| span.0).fold(f64::INFINITY, f64::min);
        let far = spans.iter().map(|span| span.1).fold(f64::NEG_INFINITY, f64::max);
        let start = if near.is_finite() { near } else { 0.0 };
        let per = if far > start { SLICES as f64 / (far - start) } else { 0.0 };
        let mut grid = Self {
            clip: *clip,
            plane: plane.map(|n| n as f32),
            start: start as f32,
            per: per as f32,
            tiles: [[0; WORDS]; ACROSS * DOWN],
            slices: [[0; WORDS]; SLICES],
        };
        // What the card works out from `start` and `per` as they are in `f32`.
        let (start, per) = (f64::from(grid.start), f64::from(grid.per));
        for (j, ((_, light), (low, high))) in more.iter().zip(&spans).enumerate() {
            let bit = (j / 32, 1u32 << (j % 32));
            let cells = |from: f64, to: f64, most: usize| {
                let first = (from - MARGIN).floor().clamp(0.0, (most - 1) as f64) as usize;
                let last = (to + MARGIN).floor().clamp(0.0, (most - 1) as f64) as usize;
                first..=last
            };
            for slice in cells((low - start) * per, (high - start) * per, SLICES) {
                grid.slices[slice][bit.0] |= bit.1;
            }
            let [left, right, bottom, top] = seen_box(clip, light.at.map(f64::from), reach(light));
            let across = |x: f64| (x * 0.5 + 0.5) * ACROSS as f64;
            let down = |y: f64| (y * 0.5 + 0.5) * DOWN as f64;
            for y in cells(down(bottom), down(top), DOWN) {
                for x in cells(across(left), across(right), ACROSS) {
                    grid.tiles[y * ACROSS + x][bit.0] |= bit.1;
                }
            }
        }
        grid
    }

    /// The tail's bytes, after the view's own block: as `shaders/lamps.wgsl`'s `Lamps`.
    pub(crate) fn tail(&self, more: &[(u32, PointLight)], out: &mut Vec<u8>) {
        let more = &more[..more.len().min(MORE_LIGHTS)];
        let mut floats = |values: &[f32]| out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        floats(&self.clip);
        floats(&self.plane);
        floats(&[self.start, self.per, more.len() as f32, 0.0]);
        for at in 0..MORE_LIGHTS {
            let light = more.get(at).map_or(PointLight::default(), |(_, light)| *light);
            floats(&crate::view3::light_floats(&light));
        }
        for mask in self.tiles.iter().chain(&self.slices) {
            out.extend(mask.iter().flat_map(|word| word.to_le_bytes()));
        }
    }
}

/// Writes into `out` (emptied first) the tail of the view's block, for a buffer with `room` for
/// one past that (`run/views.rs`): when the frame has lights past the strongest, what the lit
/// pipelines of a game that can have them read after the view's own block, or a lamp that
/// lights the fog, whose cells are then after it (`fog_cells.rs`); whether it has.
pub(crate) fn tail_of(view: &View3, room: u64, out: &mut Vec<u8>) -> bool {
    out.clear();
    let foggy = room > TAIL_BYTES && view.lamps_light_fog();
    if room == 0 || (view.more.is_empty() && !foggy) {
        return false;
    }
    Grid::of(&view.clip, &view.more).tail(&view.more, out);
    if foggy {
        crate::fog_cells::Cells::of(view).tail(view, out);
    }
    true
}

/// The depth plane of the view seen through `clip` ([`Grid::plane`]), and whether its lens has no
/// perspective.
pub(crate) fn depth_plane(clip: &[f32; 16]) -> ([f64; 4], bool) {
    let row = |r: usize| [0, 1, 2, 3].map(|c| f64::from(clip[c * 4 + r]));
    let (w, z) = (row(3), row(2));
    let flat = w[0] == 0.0 && w[1] == 0.0 && w[2] == 0.0;
    (if flat { z.map(|n| -n) } else { w }, flat)
}

/// Where in clip space (x and y from -1 to 1) the ball `radius` round `at` can be seen:
/// left, right, bottom and top of the box its bounding cube's corners make. The whole
/// picture when a corner is not ahead of the eye.
fn seen_box(clip: &[f32; 16], at: [f64; 3], radius: f64) -> [f64; 4] {
    let column = |c: usize| [0, 1, 2, 3].map(|r| f64::from(clip[c * 4 + r]));
    let (c0, c1, c2, c3) = (column(0), column(1), column(2), column(3));
    let mut found = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for corner in 0..8 {
        let side = |bit: usize| if corner & (1 << bit) != 0 { radius } else { -radius };
        let p = [at[0] + side(0), at[1] + side(1), at[2] + side(2)];
        let seen: [f64; 4] = std::array::from_fn(|r| c0[r] * p[0] + c1[r] * p[1] + c2[r] * p[2] + c3[r]);
        // Not ahead (a NaN too): the whole picture.
        if seen[3].is_nan() || seen[3] <= 1e-6 {
            return [-1.0, 1.0, -1.0, 1.0];
        }
        let (x, y) = (seen[0] / seen[3], seen[1] / seen[3]);
        found = [found[0].min(x), found[1].max(x), found[2].min(y), found[3].max(y)];
    }
    found
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The world to clip space of an eye at `at` turned by `yaw` about y and then `pitch`
    /// about x (degrees), looking down its -z through `lens`, depth reversed, as the engine's
    /// lenses make it: `w` the distance ahead.
    pub(crate) fn seen(at: [f64; 3], yaw: f64, pitch: f64, lens: [[f64; 4]; 4]) -> [f32; 16] {
        let (sy, cy, sp, cp) = (
            yaw.to_radians().sin(),
            yaw.to_radians().cos(),
            pitch.to_radians().sin(),
            pitch.to_radians().cos(),
        );
        // The eye's axes in the world: right, up, back.
        let right = [cy, 0.0, -sy];
        let up = [sy * sp, cp, cy * sp];
        let back = [sy * cp, -sp, cy * cp];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        // Rows of the view: the world into the eye's axes.
        let view = [right, up, back].map(|axis| [axis[0], axis[1], axis[2], -dot(axis, at)]);
        let view = [view[0], view[1], view[2], [0.0, 0.0, 0.0, 1.0]];
        let mut clip = [0.0f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                clip[c * 4 + r] = (0..4).map(|k| lens[r][k] * view[k][c]).sum::<f64>() as f32;
            }
        }
        clip
    }

    /// A lens with perspective, rows: `fov` degrees bottom to top, depth reversed from `near`
    /// with no far end.
    pub(crate) fn lens(fov: f64, aspect: f64, near: f64) -> [[f64; 4]; 4] {
        let f = 1.0 / (fov.to_radians() / 2.0).tan();
        [[f / aspect, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0], [0.0, 0.0, 0.0, near], [0.0, 0.0, -1.0, 0.0]]
    }

    /// A lens with none: 40 by 20 units, depth from 0.1 to 100 reversed.
    pub(crate) fn flat() -> [[f64; 4]; 4] {
        [
            [1.0 / 20.0, 0.0, 0.0, 0.0],
            [0.0, 1.0 / 10.0, 0.0, 0.0],
            [0.0, 0.0, 0.01, 1.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    /// The tile and slice of a world point as `lamps_in_tile` and `more_lights` find them,
    /// in `f32`, and moved by `nudge` of a tile and of a slice: a card that rounds otherwise.
    fn cell(grid: &Grid, p: [f32; 3], nudge: f32) -> ([u32; WORDS], [u32; WORDS]) {
        let c = &grid.clip;
        let seen: [f32; 4] =
            std::array::from_fn(|r| c[r] * p[0] + c[4 + r] * p[1] + c[8 + r] * p[2] + c[12 + r]);
        let tile = if seen[3] > 0.0 {
            let x =
                ((seen[0] / seen[3] * 0.5 + 0.5) * ACROSS as f32 + nudge).floor().clamp(0.0, 15.0) as usize;
            let y = ((seen[1] / seen[3] * 0.5 + 0.5) * DOWN as f32 + nudge).floor().clamp(0.0, 7.0) as usize;
            grid.tiles[y * ACROSS + x]
        } else {
            [u32::MAX; WORDS]
        };
        let d = grid.plane[0] * p[0] + grid.plane[1] * p[1] + grid.plane[2] * p[2] + grid.plane[3];
        let s = ((d - grid.start) * grid.per + nudge).floor().clamp(0.0, 31.0) as usize;
        (tile, grid.slices[s])
    }

    /// A small random source, the same every run.
    pub(crate) struct Draw(pub(crate) u64);
    impl Draw {
        pub(crate) fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }
        pub(crate) fn within(&mut self, low: f32, high: f32) -> f32 {
            low + (high - low) * self.next()
        }
    }

    #[test]
    fn every_light_that_reaches_a_point_is_in_its_cell_however_a_card_rounds_it() {
        let mut draw = Draw(7);
        let lenses = [lens(65.0, 16.0 / 9.0, 0.1), lens(90.0, 1.0, 0.05), lens(30.0, 2.0, 1.0), flat()];
        let mut checked = 0;
        for (round, lens) in lenses.iter().cycle().take(12).enumerate() {
            let at = [draw.within(-5.0, 5.0).into(), 2.0, draw.within(-5.0, 5.0).into()];
            let clip = seen(at, draw.within(-180.0, 180.0).into(), draw.within(-30.0, 30.0).into(), *lens);
            let more: Vec<(u32, PointLight)> = (0..MORE_LIGHTS as u32)
                .map(|slot| {
                    let at = [draw.within(-60.0, 60.0), draw.within(-2.0, 8.0), draw.within(-60.0, 60.0)];
                    (
                        slot,
                        PointLight {
                            at,
                            range: draw.within(0.5, 12.0),
                            color: [1.0; 3],
                            cone: None,
                            fog: 0.0,
                        },
                    )
                })
                .collect();
            let grid = Grid::of(&clip, &more);
            for _ in 0..3000 {
                // A point near a light, inside its reach most of the time.
                let (_, light) = more[(draw.next() * MORE_LIGHTS as f32) as usize % MORE_LIGHTS];
                let p = light.at.map(|c| c + draw.within(-light.range, light.range));
                for nudge in [0.0, MARGIN as f32 / 2.0, -(MARGIN as f32) / 2.0] {
                    let (tile, slice) = cell(&grid, p, nudge);
                    for (j, (_, lamp)) in more.iter().enumerate() {
                        let d = (0..3).map(|k| (lamp.at[k] - p[k]).powi(2)).sum::<f32>().sqrt();
                        if 1.0 - d / lamp.range <= 0.0 {
                            continue;
                        }
                        let (word, bit) = (j / 32, 1u32 << (j % 32));
                        assert!(
                            tile[word] & bit != 0 && slice[word] & bit != 0,
                            "round {round}: light {j} at {:?} reaches {p:?} ({d} of {}) but is not in its cell",
                            lamp.at,
                            lamp.range
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 30_000, "{checked} reaching lights checked");
    }

    #[test]
    fn a_cell_holds_few_of_many_lights_down_a_street() {
        // A street's lamps 2 m apart, the eye down it: a cell holds a few of them.
        let clip = seen([0.0, 3.2, 8.0], 0.0, 0.0, lens(65.0, 16.0 / 9.0, 0.1));
        let more: Vec<(u32, PointLight)> = (0..MORE_LIGHTS as u32)
            .map(|i| {
                let side = if i % 2 == 0 { -3.2 } else { 3.2 };
                (
                    i,
                    PointLight {
                        at: [side, 2.9, -40.0 - i as f32 * 2.0],
                        range: 6.0,
                        color: [1.0; 3],
                        cone: None,
                        fog: 0.0,
                    },
                )
            })
            .collect();
        let grid = Grid::of(&clip, &more);
        let ones = |mask: &[u32; WORDS]| mask.iter().map(|w| w.count_ones()).sum::<u32>();
        let most = grid
            .tiles
            .iter()
            .flat_map(|tile| {
                grid.slices
                    .iter()
                    .map(move |slice| std::array::from_fn::<u32, WORDS, _>(|w| tile[w] & slice[w]))
            })
            .map(|cell| ones(&cell))
            .max()
            .unwrap();
        assert!(most <= 16, "the fullest cell holds {most} of {MORE_LIGHTS}");
    }

    #[test]
    fn the_tail_is_as_long_as_its_struct() {
        let more =
            vec![(3, PointLight { at: [0.0, 0.0, -5.0], range: 2.0, color: [1.0; 3], cone: None, fog: 0.0 })];
        let view = View3 { more, ..View3::default() };
        let mut out = vec![9];
        assert!(tail_of(&view, TAIL_BYTES, &mut out));
        assert_eq!(out.len() as u64, TAIL_BYTES);
        // How many there are is in the view's block itself (`wind.w`), which a pixel asks first.
        let count = |view: &View3| {
            let block = view.uniform();
            let end = block.len() - crate::view3::BAKED_HEAD as usize * 4 - 16;
            f32::from_le_bytes(block[end - 4..end].try_into().unwrap())
        };
        assert_eq!((count(&view), count(&View3::default())), (1.0, 0.0));
        assert!(!tail_of(&View3::default(), TAIL_BYTES, &mut out), "none in a frame with none");
        assert!(out.is_empty());
        assert!(!tail_of(&view, 0, &mut out), "nor in a game that has no room for it");
        // A lamp that lights fog a game's modules do not draw adds no cells of it.
        let mut foggy = view.clone();
        foggy.more[0].1.fog = 1.0;
        assert!(tail_of(&foggy, TAIL_BYTES, &mut out));
        assert_eq!(out.len() as u64, TAIL_BYTES);
    }
}
