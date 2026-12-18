//! Navigation: paths round what stands still, found on a grid baked from the colliders.
//!
//! The world is cut into square cells ([`NavSettings::cell`] world units a side) and the
//! cells into tiles of 32 by 32. A cell is closed when an agent of the project's radius
//! standing anywhere in it would touch a collider that never moves; a tile is baked the
//! first time a search looks into it and baked again after a collider under it changed.
//! A path is searched for over the open cells, eight ways, never cutting a corner, and
//! then pulled straight where the cells between two of its points are open.
//!
//! # The same path on every machine
//!
//! A script asks at step N ([`frost_core::nav_ask`], kept in the world). The asks are
//! answered inside the physics stage of a later step, oldest first, each search whole
//! within one step and counted in cells looked at: a step answers asks until it has
//! spent [`NavSettings::budget`], and one search spends at most that (it then answers
//! the part of the way it found). So the step an answer arrives at follows from the asks
//! and the colliders alone, never from how fast a machine is, and no thread is involved:
//! a worker could only work an answer out early, not change the step it is handed over
//! at. The search itself is whole numbers: cells, costs of 10 and 14, ties broken by the
//! order cells were met. Floating point is used twice, each a fixed sequence of
//! single IEEE operations: once to say which cells a collider closes (the bake), once to
//! turn cells back into world units. Baking a tile early or late gives the same tile, so
//! what was baked before a snapshot does not matter after it is put back.

use std::collections::{BinaryHeap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

use frost_core::{NavAsk, NavPath};

#[cfg(feature = "nav3d")]
pub(crate) mod deep;
pub(crate) mod flat;
#[cfg(test)]
mod tests;

/// What a project sets about its navigation: the `[navigation]` table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavSettings {
    /// How many world units a cell of the grid is across.
    pub cell: f32,
    /// How far an agent's middle stays from a collider, in world units.
    pub radius: f32,
    /// How many cells the searches of one step may look at, and one search at most.
    pub budget: u32,
}

impl Default for NavSettings {
    fn default() -> Self {
        Self { cell: 8.0, radius: 8.0, budget: 4096 }
    }
}

/// How many cells a tile is across.
pub(crate) const SIDE: i32 = 32;

/// How far from the middle of the world a cell can be: beyond it a place is read as the
/// last cell, so every sum below fits its type.
const FAR: i32 = 1 << 20;

/// A cell is 256 of the units a line between two places is walked in.
const FINE: i64 = 256;

/// One tile's cells: bit `x` of row `y` is set when the cell is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tile(pub(crate) [u32; SIDE as usize]);

/// What says which cells are closed.
pub(crate) trait Ground {
    /// Bakes the tile whose first cell is `(tx * 32, ty * 32)`.
    fn bake(&self, tx: i32, ty: i32) -> Tile;
}

/// The tiles baked so far.
#[derive(Default)]
pub(crate) struct Grid {
    tiles: HashMap<(i32, i32), Tile, Quick>,
    /// The tile asked for last, since the next cell asked about is nearly always in it.
    last: Option<((i32, i32), Tile)>,
    /// How many tiles were baked: for tests and measuring.
    pub(crate) baked: u64,
}

impl Grid {
    /// Whether a cell is closed, baking its tile when it is not baked.
    fn closed(&mut self, ground: &dyn Ground, x: i32, y: i32) -> bool {
        let at = (x.div_euclid(SIDE), y.div_euclid(SIDE));
        let tile = match self.last {
            Some((last, tile)) if last == at => tile,
            _ => {
                let tile = match self.tiles.get(&at) {
                    Some(tile) => *tile,
                    None => {
                        let tile = ground.bake(at.0, at.1);
                        self.baked += 1;
                        self.tiles.insert(at, tile);
                        tile
                    }
                };
                self.last = Some((at, tile));
                tile
            }
        };
        tile.0[y.rem_euclid(SIDE) as usize] >> x.rem_euclid(SIDE) & 1 == 1
    }

    /// Forgets every tile that has a cell from `(x0, y0)` to `(x1, y1)`, both counted.
    pub(crate) fn forget(&mut self, [x0, y0, x1, y1]: [i32; 4]) {
        let tiles = [x0, y0, x1, y1].map(|cell| cell.div_euclid(SIDE));
        self.tiles.retain(|&(x, y), _| x < tiles[0] || x > tiles[2] || y < tiles[1] || y > tiles[3]);
        self.last = None;
    }
}

/// A hash for keys that are already well spread whole numbers: one multiply. Nothing is
/// ever walked in the order of a table, so no answer depends on it.
#[derive(Default)]
pub(crate) struct Mixed(u64);

impl Hasher for Mixed {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, key: u64) {
        self.0 = (self.0.rotate_left(29) ^ key).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_i32(&mut self, key: i32) {
        self.write_u64(u64::from(key as u32));
    }
}

type Quick = BuildHasherDefault<Mixed>;

/// The eight ways out of a cell: the four straight ones first.
const WAYS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];

/// What a search knows of a cell it met.
#[derive(Clone, Copy)]
struct Met {
    /// The cheapest way found to it from the start: 10 a straight step, 14 a slanted one.
    cost: u32,
    /// Which of [`WAYS`] was taken into it; 8 for the start.
    way: u8,
    /// Whether its neighbours were looked at.
    done: bool,
}

/// A cell to look at: its cost so far and the least left, the least left alone, when it
/// was met, and where it is.
type Next = (u32, u32, u32, i32, i32);

/// One search's memory, kept between searches so that a search allocates little.
#[derive(Default)]
pub(crate) struct Search {
    met: HashMap<(i32, i32), Met, Quick>,
    /// The cells to look at next: least `cost + guess` first, then least guess, then the
    /// one met first. `std::cmp::Reverse` makes the heap give the least.
    open: BinaryHeap<std::cmp::Reverse<Next>>,
}

/// What a search found.
pub(crate) struct Way {
    /// The cells from the start to the end, each next to the one before.
    pub(crate) cells: Vec<(i32, i32)>,
    /// Whether the last cell is the goal.
    pub(crate) reached: bool,
    /// How many cells were looked at.
    pub(crate) looked: u32,
}

/// The least a way from one cell to another can cost.
fn guess(from: (i32, i32), to: (i32, i32)) -> u32 {
    let (dx, dy) = ((from.0 - to.0).unsigned_abs(), (from.1 - to.1).unsigned_abs());
    10 * dx.max(dy) + 4 * dx.min(dy)
}

impl Search {
    /// The cheapest way from `start` to `goal` over open cells, looking at `most` cells at
    /// most: when the goal is not reached by then, or cannot be, the way to the cell
    /// looked at that is nearest the goal. `start` is taken to be open.
    pub(crate) fn find(
        &mut self,
        grid: &mut Grid,
        ground: &dyn Ground,
        start: (i32, i32),
        goal: (i32, i32),
        most: u32,
    ) -> Way {
        self.met.clear();
        self.open.clear();
        let mut order = 0u32;
        self.met.insert(start, Met { cost: 0, way: 8, done: false });
        self.open.push(std::cmp::Reverse((guess(start, goal), guess(start, goal), order, start.0, start.1)));
        let mut nearest = (u32::MAX, u32::MAX, start);
        let (mut looked, mut reached) = (0u32, false);
        while let Some(std::cmp::Reverse((_, left, _, x, y))) = self.open.pop() {
            let Some(here) = self.met.get_mut(&(x, y)).filter(|here| !here.done) else { continue };
            here.done = true;
            let cost = here.cost;
            looked += 1;
            if (left, cost) < (nearest.0, nearest.1) {
                nearest = (left, cost, (x, y));
            }
            if (x, y) == goal {
                reached = true;
                break;
            }
            if looked >= most {
                break;
            }
            let mut open = [false; 4];
            for (at, (dx, dy)) in WAYS.into_iter().enumerate() {
                let next = (x + dx, y + dy);
                let free = match at {
                    0..4 => {
                        open[at] = next.0.abs() <= FAR
                            && next.1.abs() <= FAR
                            && !grid.closed(ground, next.0, next.1);
                        open[at]
                    }
                    // A slanted step needs both cells beside it open: no corner is cut.
                    _ => {
                        open[if dx > 0 { 0 } else { 2 }]
                            && open[if dy > 0 { 1 } else { 3 }]
                            && !grid.closed(ground, next.0, next.1)
                    }
                };
                if !free {
                    continue;
                }
                let cost = cost + if at < 4 { 10 } else { 14 };
                let known = self.met.get(&next);
                if known.is_some_and(|known| known.done || known.cost <= cost) {
                    continue;
                }
                self.met.insert(next, Met { cost, way: at as u8, done: false });
                order += 1;
                let left = guess(next, goal);
                self.open.push(std::cmp::Reverse((cost + left, left, order, next.0, next.1)));
            }
        }
        let mut cells = vec![nearest.2];
        while let Some(&(x, y)) = cells.last() {
            let Some((dx, dy)) = self.met.get(&(x, y)).and_then(|met| WAYS.get(usize::from(met.way))) else {
                break;
            };
            cells.push((x - dx, y - dy));
        }
        cells.reverse();
        Way { cells, reached, looked }
    }
}

/// Whether every cell the straight line from `a` to `b` goes through after the one it
/// starts in is open. The points are in 256ths of a cell. Where the line passes exactly
/// through a corner, both cells beside the corner must be open too.
fn clear(grid: &mut Grid, ground: &dyn Ground, a: (i64, i64), b: (i64, i64)) -> bool {
    let cell = |fine: i64| fine.div_euclid(FINE) as i32;
    let (mut x, mut y) = (cell(a.0), cell(a.1));
    let (mut left_x, mut left_y) = ((cell(b.0) - x).unsigned_abs(), (cell(b.1) - y).unsigned_abs());
    let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
    let (step_x, step_y) = (if b.0 > a.0 { 1 } else { -1 }, if b.1 > a.1 { 1 } else { -1 });
    // How far, in 256ths, to the next line between cells along each axis.
    let to_edge = |at: i64, step: i32| match step > 0 {
        true => (at.div_euclid(FINE) + 1) * FINE - at,
        false => at - at.div_euclid(FINE) * FINE,
    };
    let (mut near_x, mut near_y) = (to_edge(a.0, step_x), to_edge(a.1, step_y));
    while left_x + left_y > 0 {
        // The line meets the next x edge at near_x / dx of its length and the next y edge
        // at near_y / dy: compared without dividing.
        let (by_x, by_y) = (near_x * dy, near_y * dx);
        let (go_x, go_y) = match (left_x > 0, left_y > 0) {
            (true, false) => (true, false),
            (false, true) => (false, true),
            _ => (by_x <= by_y, by_y <= by_x),
        };
        if go_x && go_y && (grid.closed(ground, x + step_x, y) || grid.closed(ground, x, y + step_y)) {
            return false;
        }
        if go_x {
            x += step_x;
            near_x += FINE;
            left_x -= 1;
        }
        if go_y {
            y += step_y;
            near_y += FINE;
            left_y -= 1;
        }
        if grid.closed(ground, x, y) {
            return false;
        }
    }
    true
}

/// The navigation of one world: its grid and its searches.
pub(crate) struct Nav {
    pub(crate) settings: NavSettings,
    pub(crate) grid: Grid,
    search: Search,
}

impl Nav {
    pub(crate) fn new(settings: NavSettings) -> Self {
        let fit = |given: f32, least: f32, otherwise: f32| match given.is_finite() && given >= least {
            true => given,
            false => otherwise,
        };
        let settings = NavSettings {
            cell: fit(settings.cell, 1.0 / 64.0, NavSettings::default().cell),
            radius: fit(settings.radius, 0.0, 0.0),
            budget: settings.budget.clamp(1, 1 << 20),
        };
        Self { settings, grid: Grid::default(), search: Search::default() }
    }

    /// The cell a place along one axis is in.
    pub(crate) fn cell(&self, at: f32) -> i32 {
        let cell = (at / self.settings.cell).floor();
        if cell.is_nan() {
            return 0;
        }
        (cell.clamp(-(FAR as f32), FAR as f32)) as i32
    }

    /// A place along one axis in 256ths of a cell.
    fn fine(&self, at: f32) -> i64 {
        let fine = (at / self.settings.cell * FINE as f32).floor();
        let far = (i64::from(FAR) * FINE) as f32;
        if fine.is_nan() {
            return 0;
        }
        fine.clamp(-far, far) as i64
    }

    /// The open cell nearest a cell, itself when it is open: looked for ring by ring, each
    /// ring from its lower left corner anticlockwise, as far as an agent's radius can put
    /// a place an agent may stand into a closed cell, and two cells more.
    fn stand(&mut self, ground: &dyn Ground, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        if !self.grid.closed(ground, x, y) {
            return Some((x, y));
        }
        let rings = (self.settings.radius / self.settings.cell).ceil() as i32 + 2;
        for ring in 1..=rings.min(64) {
            let mut best: Option<(i32, (i32, i32))> = None;
            let side = 2 * ring;
            let around = (0..side)
                .map(|at| (x - ring + at, y - ring))
                .chain((0..side).map(|at| (x + ring, y - ring + at)))
                .chain((0..side).map(|at| (x + ring - at, y + ring)))
                .chain((0..side).map(|at| (x - ring, y + ring - at)));
            for (cx, cy) in around {
                let far = (cx - x) * (cx - x) + (cy - y) * (cy - y);
                if best.is_none_or(|(least, _)| far < least) && !self.grid.closed(ground, cx, cy) {
                    best = Some((far, (cx, cy)));
                }
            }
            if let Some((_, found)) = best {
                return Some(found);
            }
        }
        None
    }

    /// Answers one ask: the path, and how many cells were looked at for it.
    pub(crate) fn path(&mut self, ground: &dyn Ground, ask: &NavAsk) -> (NavPath, u32) {
        let asked = [ask.from, ask.to].map(|at| (self.cell(at[0]), self.cell(at[1])));
        let Some(start) = self.stand(ground, asked[0]) else {
            return (NavPath { partial: true, points: Vec::new() }, 1);
        };
        let goal = self.stand(ground, asked[1]).unwrap_or(asked[1]);
        let way = self.search.find(&mut self.grid, ground, start, goal, self.settings.budget);
        let size = self.settings.cell;
        let middle = |cell: (i32, i32)| {
            let fine = (i64::from(cell.0) * FINE + FINE / 2, i64::from(cell.1) * FINE + FINE / 2);
            (fine, [(cell.0 as f32 + 0.5) * size, (cell.1 as f32 + 0.5) * size, ask.from[2]])
        };
        // The points to pull straight between: where the path starts when that is in the
        // start's own cell, each cell at which the way turns, and where it should end when
        // that is in the last cell.
        let mut marks: Vec<((i64, i64), [f32; 3])> = Vec::new();
        if start == asked[0] {
            marks.push(((self.fine(ask.from[0]), self.fine(ask.from[1])), ask.from));
        }
        let cells = &way.cells;
        for (at, cell) in cells.iter().enumerate() {
            let turns = at == 0
                || at + 1 == cells.len()
                || (cell.0 - cells[at - 1].0, cell.1 - cells[at - 1].1)
                    != (cells[at + 1].0 - cell.0, cells[at + 1].1 - cell.1);
            if turns {
                marks.push(middle(*cell));
            }
        }
        if way.reached && goal == asked[1] {
            marks.push(((self.fine(ask.to[0]), self.fine(ask.to[1])), ask.to));
        }
        let mut kept = vec![0];
        for next in 1..marks.len() - 1 {
            let from = marks[*kept.last().unwrap_or(&0)].0;
            if !clear(&mut self.grid, ground, from, marks[next + 1].0) {
                kept.push(next);
            }
        }
        if marks.len() > 1 {
            kept.push(marks.len() - 1);
        }
        let mut points: Vec<[f32; 3]> = Vec::with_capacity(kept.len() + 1);
        if start != asked[0] {
            points.push(ask.from);
        }
        points.extend(kept.into_iter().map(|at| marks[at].1));
        points.dedup();
        (NavPath { partial: !way.reached, points }, way.looked)
    }
}
