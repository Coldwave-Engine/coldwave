//! What the hills of a world's grounds hide of them. A ground's squares are drawn when their
//! boxes are in the view, and from a road in a valley most of those stand behind the first
//! ridge: the card then works out every corner of land no pixel shows. So, once a picture,
//! the land is walked outward from the eye along [`WAYS`] ways round it (those in the view),
//! and how steeply up it has hidden everything so far is kept at each step; a square whose
//! whole box is under that, along every way it spans, is not drawn in the picture. It still
//! casts its shadow.
//!
//! It never leaves out what shows: the land is taken as the lowest it is in blocks of
//! [`BLOCK`] metres, and a margin of the picture's own fineness is kept. A way ends where
//! the land does, or steps up from one ground to the next, for the eye may look in under an
//! edge; and an eye under the land, one with no perspective and a small world are given
//! none. A flat mirror's eye stands straight under the picture's, and what a hill hides from
//! the one it hides from the other.

use std::f64::consts::{PI, TAU};

use frost_gfx::View3;

use super::{Tiled, TILE};

/// The ways looked along all round the eye: a step of 6 m a kilometre off, under a block.
const WAYS: usize = 1024;

/// About how many metres a side the blocks are whose lowest height is kept.
const BLOCK: f32 = 8.0;

/// The metres to the first place looked at, and past the last nothing more is.
const REACH: [f64; 2] = [8.0, 2048.0];

/// Under this many tiles too little stands behind a world's hills to pay for the look.
const LEAST: usize = 64;

/// How far up the next ground's edge may stand over the last's, in metres, for the two to be
/// one land.
const STEP: f64 = 0.25;

/// The lowest height of each block of a ground's cells.
#[derive(Debug)]
pub(crate) struct Low {
    /// Cells a side of a block, and blocks a side of the ground.
    cells: usize,
    across: usize,
    heights: Vec<f32>,
}

impl Low {
    /// Of a ground of `last` cells a side, the longer side of each `cell` metres.
    pub(super) fn of(last: usize, cell: f32, height: impl Fn(usize, usize) -> f32) -> Self {
        let fewest = last.div_ceil(512).max(1);
        let cells = ((BLOCK / cell.max(f32::MIN_POSITIVE)).round() as usize).clamp(fewest, TILE.max(fewest));
        let across = last.div_ceil(cells).max(1);
        let block = |at: usize| at * cells..=((at + 1) * cells).min(last);
        let lowest = |i: usize, j: usize| {
            block(j)
                .flat_map(|z| block(i).map(move |x| (x, z)))
                .fold(f32::MAX, |low, (x, z)| low.min(height(x, z)))
        };
        let heights = (0..across * across).map(|at| lowest(at % across, at / across)).collect();
        Self { cells, across, heights }
    }
}

/// A ground as it lies in the world, not turned.
pub(crate) struct Lying<'a> {
    tiled: &'a Tiled,
    /// Its corner of least x and z, and a cell's size, in metres of the world.
    corner: [f64; 2],
    cell: [f64; 2],
    /// How many times as high it is, and where its nought is.
    up: [f64; 2],
}

impl<'a> Lying<'a> {
    /// None for a ground that is turned or put the other way round.
    pub(super) fn of(tiled: &'a Tiled, rows: &[[f32; 4]; 3]) -> Option<Self> {
        let turned =
            (0..3).any(|r| (0..3).any(|c| if r == c { rows[r][c] <= 0.0 } else { rows[r][c] != 0.0 }));
        let [dx, dz, half_x, half_z] = tiled.grid;
        let at = |axis: usize, cell: f32, half: f32| {
            let [scale, middle] = [rows[axis][axis], rows[axis][3]].map(f64::from);
            (middle - scale * f64::from(half), scale * f64::from(cell))
        };
        let ((x, along), (z, down)) = (at(0, dx, half_x), at(2, dz, half_z));
        (!turned && along > 0.0 && down > 0.0).then_some(Self {
            tiled,
            corner: [x, z],
            cell: [along, down],
            up: [rows[1][1], rows[1][3]].map(f64::from),
        })
    }

    /// How many cells into it a place is each way; None off it.
    fn cells(&self, at: [f64; 2]) -> Option<[f64; 2]> {
        let last = f64::from(self.tiled.last);
        let into = [0, 1].map(|axis| (at[axis] - self.corner[axis]) / self.cell[axis]);
        into.iter().all(|cells| (0.0..=last).contains(cells)).then_some(into)
    }

    /// The lowest it is in the block of a place on it.
    fn lowest(&self, at: [f64; 2]) -> Option<f64> {
        let low = &self.tiled.low;
        let [i, j] = self.cells(at)?.map(|cells| (cells as usize / low.cells).min(low.across - 1));
        Some(self.up[0] * f64::from(low.heights[j * low.across + i]) + self.up[1])
    }

    /// Its surface at a place on it, its cells split as they are drawn; a hair off it is on
    /// its edge.
    fn surface(&self, at: [f64; 2]) -> Option<f64> {
        let last = f64::from(self.tiled.last);
        let into = [0, 1].map(|axis| (at[axis] - self.corner[axis]) / self.cell[axis]);
        if !into.iter().all(|cells| (-0.01..=last + 0.01).contains(cells)) {
            return None;
        }
        let [u, v] = into.map(|cells| cells.clamp(0.0, last));
        let cell = [u, v].map(|cells| cells.min(last - 1.0).floor());
        let (x, z, fx, fz) = (cell[0] as usize, cell[1] as usize, u - cell[0], v - cell[1]);
        let h = |i: usize, j: usize| f64::from(self.tiled.height(x + i, z + j));
        let height = if fx >= fz {
            h(0, 0) + fx * (h(1, 0) - h(0, 0)) + fz * (h(1, 1) - h(1, 0))
        } else {
            h(0, 0) + fz * (h(0, 1) - h(0, 0)) + fx * (h(1, 1) - h(0, 1))
        };
        Some(self.up[0] * height + self.up[1])
    }

    /// How far from a place on it the way `along` leaves it.
    fn leaves(&self, from: [f64; 2], along: [f64; 2]) -> f64 {
        let last = f64::from(self.tiled.last);
        let to = |axis: usize| {
            let far = self.corner[axis] + if along[axis] > 0.0 { last * self.cell[axis] } else { 0.0 };
            if along[axis] == 0.0 {
                f64::MAX
            } else {
                (far - from[axis]) / along[axis]
            }
        };
        to(0).min(to(1)).max(0.0)
    }
}

/// How steeply up the land hides everything, by the way looked and how far out.
pub(crate) struct Hills {
    eye: [f64; 3],
    /// The first way looked along, from +x toward +z, in whole ways; and how many were.
    first: i64,
    ways: usize,
    /// How far out each step is, in metres.
    steps: Vec<f64>,
    /// Of each way, at each step, the steepest climb (metres up a metre out) hidden there.
    climbs: Vec<f64>,
    /// How much under a climb a thing must be.
    margin: f64,
}

impl Hills {
    /// What `lands` hide of themselves in `view`, whose picture draws them with their
    /// surface at most `margin` (metres up a metre out) lower than it is.
    pub(super) fn of(lands: &[Lying<'_>], view: &View3, margin: f64) -> Option<Self> {
        let tiles: usize = lands.iter().map(|land| land.tiled.boxes.len()).sum();
        if tiles < LEAST || !super::seen::perspective(&view.clip.map(f64::from)) {
            return None;
        }
        let eye = view.eye.map(f64::from);
        let from = [eye[0], eye[2]];
        let home = lands.iter().position(|land| land.cells(from).is_some())?;
        // Under a ground, or as good as in it, an eye sees through it from behind.
        if lands.iter().any(|land| land.surface(from).is_some_and(|height| height + 0.1 > eye[1])) {
            return None;
        }
        let (first, ways) = across(&view.clip.map(f64::from));
        let mut steps = vec![REACH[0]];
        while let Some(&step) = steps.last().filter(|step| **step < REACH[1]) {
            steps.push(step + (step * 0.03).max(f64::from(BLOCK)));
        }
        let mut climbs = Vec::with_capacity(ways * steps.len());
        for way in 0..ways {
            let turn = (first + way as i64) as f64 * TAU / WAYS as f64;
            let along = [turn.cos(), turn.sin()];
            let (mut on, mut climb) = (Some(home), f64::MIN);
            for &step in &steps {
                let at = [0, 1].map(|axis| from[axis] + step * along[axis]);
                on = on.and_then(|on| next(lands, on, (from, along), at));
                if let Some(low) = on.and_then(|on| lands[on].lowest(at)) {
                    climb = climb.max((low - eye[1]) / step);
                }
                climbs.push(climb);
            }
        }
        Some(Self { eye, first, ways, steps, climbs, margin })
    }

    /// Whether the land hides all of the box from `low` to `high`.
    pub(super) fn hide(&self, low: [f64; 3], high: [f64; 3]) -> bool {
        let eye = self.eye;
        let off = [0, 2].map(|k| (low[k] - eye[k]).max(eye[k] - high[k]).max(0.0));
        let near = off[0].hypot(off[1]);
        let past = self.steps.partition_point(|step| *step < near);
        if past == 0 {
            return false;
        }
        let up = high[1] - eye[1];
        let far = [0, 2].map(|k| (low[k] - eye[k]).abs().max((high[k] - eye[k]).abs()));
        let climb = up / if up > 0.0 { near } else { far[0].hypot(far[1]) } + self.margin;
        // The ways it spans, about the one to its middle.
        let turn = |x: f64, z: f64| (z - eye[2]).atan2(x - eye[0]);
        let middle = turn((low[0] + high[0]) / 2.0, (low[2] + high[2]) / 2.0);
        let (mut least, mut most) = (0.0_f64, 0.0_f64);
        for (x, z) in [(low[0], low[2]), (high[0], low[2]), (low[0], high[2]), (high[0], high[2])] {
            let from = wrapped(turn(x, z) - middle);
            (least, most) = (least.min(from), most.max(from));
        }
        let way = |turn: f64| (middle + turn) * WAYS as f64 / TAU;
        (way(least).floor() as i64..=way(most).ceil() as i64).all(|way| {
            let way = (way - self.first).rem_euclid(WAYS as i64) as usize;
            // Out of the view, a way shows none of it.
            way >= self.ways || self.climbs[way * self.steps.len() + past - 1] > climb
        })
    }
}

/// The ground a way is over at `at`, having been over `on`: that one still, or the one that
/// goes on where it ends, at its height or lower; None where the land ends.
fn next(lands: &[Lying<'_>], on: usize, (from, along): ([f64; 2], [f64; 2]), at: [f64; 2]) -> Option<usize> {
    if lands[on].cells(at).is_some() {
        return Some(on);
    }
    let end = lands[on].leaves(from, along);
    let edge = [0, 1].map(|axis| from[axis] + end * along[axis]);
    let height = lands[on].surface(edge)?;
    lands.iter().position(|land| {
        land.cells(at).is_some() && land.surface(edge).is_some_and(|other| other <= height + STEP)
    })
}

/// The angle within half a turn either way.
fn wrapped(turn: f64) -> f64 {
    (turn + PI).rem_euclid(TAU) - PI
}

/// The ways a view's picture spans: the first, and how many; all of them when it looks
/// straight up or down anywhere in it.
fn across(clip: &[f64; 16]) -> (i64, usize) {
    // Along these the picture's x, y and the way ahead grow.
    let [x, y, ahead] = [0, 1, 3].map(|r| [clip[r], clip[4 + r], clip[8 + r]]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let holds = |way: [f64; 3]| dot(ahead, way) >= dot(x, way).abs().max(dot(y, way).abs()) * 0.98;
    if holds([0.0, 1.0, 0.0]) || holds([0.0, -1.0, 0.0]) {
        return (0, WAYS);
    }
    let middle = ahead[2].atan2(ahead[0]);
    let (mut least, mut most) = (0.0_f64, 0.0_f64);
    for (right, up) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        // The picture's corner: where both its edges' planes meet.
        let [a, b] = [(x, right), (y, up)].map(|(of, side)| std::array::from_fn(|k| ahead[k] - side * of[k]));
        let [a, b]: [[f64; 3]; 2] = [a, b];
        let way = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let side = dot(ahead, way).signum();
        let from = wrapped((side * way[2]).atan2(side * way[0]) - middle);
        (least, most) = (least.min(from), most.max(from));
    }
    let way = |turn: f64| (middle + turn) * WAYS as f64 / TAU;
    let (first, last) = (way(least).floor() as i64, way(most).ceil() as i64);
    (first, ((last - first + 1) as usize).min(WAYS))
}

#[cfg(test)]
mod tests {
    use frost_core::{quat, Mat4, Place};
    use frost_gfx::{MeshDraw, Shadow};

    use super::super::Rule;
    use super::*;

    const FAR: f64 = 3000.0;

    /// A land of `side` metres and as many cells, of ridges up to 45 m high.
    fn ridges(side: usize) -> Tiled {
        let height = |x: usize, z: usize| {
            let (x, z) = (x as f32, z as f32);
            let fold = (x * 0.021 + (z * 0.013).sin() * 1.7).sin() * (z * 0.017 + 0.6).cos();
            fold * 45.0 + (x * 0.31).sin() * (z * 0.27).cos() * 0.8
        };
        let n = side + 1;
        let heights: Vec<f32> = (0..n * n).map(|at| height(at % n, at / n)).collect();
        Tiled::of(n as u32, [side as f32; 2], &heights).0
    }

    fn rows(at: [f32; 3]) -> [[f32; 4]; 3] {
        std::array::from_fn(|r| std::array::from_fn(|c| if c == 3 { at[r] } else { f32::from(r == c) }))
    }

    fn view(at: [f32; 3], (yaw, pitch): (f64, f64)) -> View3 {
        let eye = Place { at: at.map(f64::from), turn: quat::turn(yaw, pitch, 0.0), scale: [1.0; 3] };
        View3 { clip: Mat4::seen(&eye, Mat4::lens(55.0, 1.6, 0.1, FAR)).0, eye: at, ..View3::default() }
    }

    fn base(at: [f32; 3]) -> MeshDraw {
        MeshDraw {
            mesh: 0,
            rows: rows(at),
            color: frost_gfx::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }
    }

    /// The tiles of `land` at `at` that `view` draws, `hills` left out.
    fn drawn(
        land: &Tiled,
        at: [f32; 3],
        (view, hills): (&View3, Option<&Hills>),
        rule: Rule,
    ) -> Vec<MeshDraw> {
        let mut out = Vec::new();
        land.draws(base(at), (view, hills), 1080.0, rule, &mut out);
        out
    }

    fn tiles(draws: &[MeshDraw]) -> Vec<u32> {
        draws.iter().filter_map(|draw| draw.tile).filter(|tile| tile.seen).map(|tile| tile.at).collect()
    }

    /// Whether the line from the eye to `to` goes under the land on its way.
    fn blocked(lands: &[Lying<'_>], eye: [f32; 3], to: [f64; 3]) -> bool {
        let eye = eye.map(f64::from);
        let way: [f64; 3] = std::array::from_fn(|k| to[k] - eye[k]);
        let steps = (way[0].hypot(way[2]) / 1.5) as usize;
        (1..steps).any(|step| {
            let at: [f64; 3] = std::array::from_fn(|k| eye[k] + way[k] * step as f64 / steps as f64);
            lands.iter().any(|land| land.surface([at[0], at[2]]).is_some_and(|height| height > at[1]))
        })
    }

    /// From eyes low and high, every way round: of every tile left out no place shows, over
    /// two lands that meet; and of all the views hold a quarter is left out.
    #[test]
    fn what_the_hills_hide_shows_nowhere() {
        let land = ridges(768);
        let spots = [[-384.0, 0.0, 0.0], [384.0, 0.0, 0.0]];
        let lands: Vec<_> = spots.iter().filter_map(|at| Lying::of(&land, &rows(*at))).collect();
        let (mut all, mut left) = (0, 0);
        for (x, z, up) in
            [(-300.0, 40.0, 1.7), (-20.0, -200.0, 1.7), (210.0, 90.0, 6.0), (-420.0, 250.0, 40.0)]
        {
            let ground = lands.iter().find_map(|land| land.surface([x, z])).unwrap() as f32;
            let eye = [x as f32, ground + up, z as f32];
            for turn in [(20.0, 0.0), (110.0, -8.0), (200.0, 12.0), (290.0, -50.0)] {
                let view = view(eye, turn);
                let hills = Hills::of(&lands, &view, 0.002).unwrap();
                for at in spots {
                    let rule = Rule::default();
                    let whole = tiles(&drawn(&land, at, (&view, None), rule));
                    let some = tiles(&drawn(&land, at, (&view, Some(&hills)), rule));
                    all += whole.len();
                    for tile in whole.into_iter().filter(|tile| !some.contains(tile)) {
                        left += 1;
                        let (column, row) =
                            (tile as usize % land.across * TILE, tile as usize / land.across * TILE);
                        for place in 0..81 {
                            let (i, j) = (column + place % 9 * 8, row + place / 9 * 8);
                            let to = [
                                f64::from(at[0]) + i as f64 - 384.0,
                                f64::from(land.height(i, j)),
                                f64::from(at[2]) + j as f64 - 384.0,
                            ];
                            let [x, y, z] = Mat4(view.clip).project(to.map(|at| at as f32));
                            if z <= 0.0 || x.abs() > 1.0 || y.abs() > 1.0 {
                                continue;
                            }
                            assert!(
                                blocked(&lands, eye, to),
                                "from {eye:?} by {turn:?}, tile {tile} shows at {to:?}"
                            );
                        }
                    }
                }
            }
        }
        assert!(left * 4 > all, "of {all} tiles in the views {left} were left out");
    }

    /// An eye may look in under land that starts past a gap or up a step, and out from under
    /// it: nothing is left out then.
    #[test]
    fn land_that_starts_in_the_air_hides_nothing() {
        let side = 577;
        let wall: Vec<f32> =
            (0..side * side).map(|at| if (40..60).contains(&(at % side)) { 90.0 } else { 0.0 }).collect();
        let far = Tiled::of(side as u32, [576.0; 2], &wall).0;
        let flat = Tiled::of(side as u32, [576.0; 2], &vec![0.0; side * side]).0;
        let eye = [100.0, 2.0, 0.0];
        let view = view(eye, (-90.0, 0.0));
        let hides = |at: [f32; 3]| {
            let lands = [Lying::of(&flat, &rows([0.0; 3])).unwrap(), Lying::of(&far, &rows(at)).unwrap()];
            let hills = Hills::of(&lands, &view, 0.0).unwrap();
            tiles(&drawn(&far, at, (&view, None), Rule::default())).len()
                > tiles(&drawn(&far, at, (&view, Some(&hills)), Rule::default())).len()
        };
        assert!(hides([576.0, 0.0, 0.0]), "joined to the land before it");
        assert!(!hides([580.0, 0.0, 0.0]), "past a gap");
        assert!(!hides([576.0, 3.0, 0.0]), "up a step");
        let under = [Lying::of(&flat, &rows([0.0, 5.0, 0.0])).unwrap()];
        assert!(Hills::of(&under, &view, 0.0).is_none(), "from under the land");
    }

    /// With `[lods] shadows` a tile the picture draws in full is drawn into a wide map of the
    /// sun's at the level its texels ask for, by a draw of its own, and without it by the one;
    /// and with `[lods] ground` more tiles are coarser.
    #[test]
    fn the_sun_s_maps_draw_the_ground_by_their_own_texels() {
        let land = ridges(768);
        let mut view = view([0.0, 60.0, 0.0], (0.0, -30.0));
        // The whole land from straight above, its texels 0.8 m.
        let above = Place { at: [0.0, 400.0, 0.0], turn: quat::turn(0.0, -90.0, 0.0), scale: [1.0; 3] };
        let flat = 1.0 / 400.0;
        let mut lens = [0.0; 16];
        (lens[0], lens[5], lens[10], lens[14], lens[15]) = (flat, flat, 1.0 / 800.0, 1.0, 1.0);
        view.shadow = Some(Shadow { clip: Mat4::seen(&above, lens).0, lift: 1.2, bias: 0.0 });
        let of = |pixels: f64, by_map: bool| {
            let draws = drawn(&land, [0.0; 3], (&view, None), Rule { pixels, by_map });
            let cells = |casts: bool| -> usize {
                let tiles = draws.iter().filter_map(|draw| draw.tile);
                tiles
                    .filter(|tile| if casts { tile.casts } else { tile.seen })
                    .map(|tile| 8192 >> (2 * tile.level))
                    .sum()
            };
            let casting = draws.iter().filter(|draw| draw.tile.is_some_and(|tile| tile.casts)).count();
            (draws.len(), casting, cells(false), cells(true))
        };
        let (plain, by_map, coarser) = (of(0.5, false), of(0.5, true), of(2.0, false));
        assert_eq!((plain.0, plain.1), (144, 144), "one draw a tile, each in the map");
        assert!(
            by_map.0 > 144 && by_map.1 == 144,
            "some are two draws, and each tile once in the map: {by_map:?}"
        );
        assert_eq!(plain.2, by_map.2, "the picture's are the same");
        assert!(by_map.3 < plain.3, "the map's are fewer: {} and {}", by_map.3, plain.3);
        assert!(coarser.2 < plain.2, "at two pixels fewer: {} and {}", coarser.2, plain.2);
    }
}
