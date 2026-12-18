//! Baking a 2D game's tiles: which cells the colliders that never move close.
//!
//! A cell is closed when a collider comes nearer than the agent's radius to any point of
//! the cell's square: an agent standing anywhere in an open cell touches nothing. With a
//! radius of 0 a cell is closed when a collider covers part of it; one that only touches
//! its edge does not close it, so a wall that ends on a line of the grid leaves the cells
//! beside it open.
//!
//! Every comparison here is of 32-bit floats made by single multiplications, additions,
//! subtractions and divisions, in one fixed order, with no function of the machine's C
//! library: the same bits on every machine, so the same cells.

use super::{Ground, Tile, SIDE};

/// One thing that stands still, in world units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Obstacle {
    /// The corners of a convex outline in order (either way round), or one point (a
    /// circle's middle) or two (a capsule's), with a radius round them.
    Round(Vec<[f32; 2]>, f32),
    /// A tilemap's solid tiles: its lower left corner, a tile's width and height, and
    /// its rows, the bottom one first.
    Tiles([f32; 2], [f32; 2], Vec<Vec<bool>>),
}

impl Obstacle {
    /// The box round it: left, bottom, right, top.
    pub(crate) fn bounds(&self) -> [f32; 4] {
        match self {
            Obstacle::Round(points, radius) => {
                let mut bounds = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
                for [x, y] in points {
                    bounds = [bounds[0].min(*x), bounds[1].min(*y), bounds[2].max(*x), bounds[3].max(*y)];
                }
                [bounds[0] - radius, bounds[1] - radius, bounds[2] + radius, bounds[3] + radius]
            }
            Obstacle::Tiles(at, tile, rows) => {
                let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
                [at[0], at[1], at[0] + wide as f32 * tile[0], at[1] + rows.len() as f32 * tile[1]]
            }
        }
    }

    /// The part of the box round it that differs from `other`: all of both, but for two
    /// tilemaps laid the same way, where it is the box round the tiles that differ.
    /// None when they are the same.
    pub(crate) fn differs(&self, other: &Obstacle) -> Option<[f32; 4]> {
        if self == other {
            return None;
        }
        let (a, b) = (self.bounds(), other.bounds());
        let both = [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
        let (Obstacle::Tiles(at, tile, rows), Obstacle::Tiles(at2, tile2, rows2)) = (self, other) else {
            return Some(both);
        };
        if (at, tile) != (at2, tile2) {
            return Some(both);
        }
        let solid = |rows: &[Vec<bool>], x: usize, y: usize| {
            rows.get(y).and_then(|row| row.get(x)).copied() == Some(true)
        };
        let wide = rows.iter().chain(rows2).map(Vec::len).max().unwrap_or(0);
        let mut found: Option<[usize; 4]> = None;
        for y in 0..rows.len().max(rows2.len()) {
            for x in (0..wide).filter(|&x| solid(rows, x, y) != solid(rows2, x, y)) {
                let was = found.unwrap_or([x, y, x, y]);
                found = Some([was[0].min(x), was[1].min(y), was[2].max(x), was[3].max(y)]);
            }
        }
        found.map(|[x0, y0, x1, y1]| {
            [
                at[0] + x0 as f32 * tile[0],
                at[1] + y0 as f32 * tile[1],
                at[0] + (x1 + 1) as f32 * tile[0],
                at[1] + (y1 + 1) as f32 * tile[1],
            ]
        })
    }
}

/// The squared distance from a point to the line between two points.
fn to_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx * dx + dy * dy;
    let along = match long > 0.0 {
        true => (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / long).clamp(0.0, 1.0),
        false => 0.0,
    };
    let (x, y) = (a[0] + dx * along - p[0], a[1] + dy * along - p[1]);
    x * x + y * y
}

/// Which side of the line from `a` to `b` a point is on: above 0 to its left.
fn side(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// The squared distance between two lines, each between two points: 0 when they cross.
fn between(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> f32 {
    let (s1, s2, s3, s4) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    if (s1 > 0.0) != (s2 > 0.0) && (s3 > 0.0) != (s4 > 0.0) {
        return 0.0;
    }
    to_line(a, c, d).min(to_line(b, c, d)).min(to_line(c, a, b)).min(to_line(d, a, b))
}

/// Whether two convex outlines cover some area together: no line along a side of either
/// has them on two sides of it. Outlines that only touch do not.
fn overlap(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
    let apart = |of: &[[f32; 2]], other: &[[f32; 2]]| {
        (0..of.len()).any(|at| {
            let (from, to) = (of[at], of[(at + 1) % of.len()]);
            let normal = [to[1] - from[1], from[0] - to[0]];
            let span = |points: &[[f32; 2]]| {
                points
                    .iter()
                    .map(|p| p[0] * normal[0] + p[1] * normal[1])
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(least, most), at| {
                        (least.min(at), most.max(at))
                    })
            };
            let ((a0, a1), (b0, b1)) = (span(of), span(other));
            a1 <= b0 || b1 <= a0
        })
    };
    !apart(a, b) && !apart(b, a)
}

/// Whether an outline with `radius` round it comes nearer than `reach` to the square
/// from `(x0, y0)` to `(x1, y1)`, or covers part of it.
fn near(points: &[[f32; 2]], radius: f32, reach: f32, [x0, y0, x1, y1]: [f32; 4]) -> bool {
    let square = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    if points.len() >= 3 && overlap(points, &square) {
        return true;
    }
    let reach = reach + radius;
    if reach <= 0.0 {
        return false;
    }
    if points.iter().any(|p| p[0] >= x0 && p[0] <= x1 && p[1] >= y0 && p[1] <= y1) {
        return true;
    }
    let sides = if points.len() < 3 { 1 } else { points.len() };
    let mut least = f32::INFINITY;
    for at in 0..sides {
        let (a, b) = (points[at], points[(at + 1) % points.len()]);
        for edge in 0..4 {
            least = least.min(between(a, b, square[edge], square[(edge + 1) % 4]));
        }
    }
    least < reach * reach
}

/// Whether a solid tile of a map comes nearer than `reach` to a square, or covers part of
/// it.
fn near_tiles(
    at: &[f32; 2],
    tile: &[f32; 2],
    rows: &[Vec<bool>],
    reach: f32,
    [x0, y0, x1, y1]: [f32; 4],
) -> bool {
    if !(tile[0] > 0.0 && tile[1] > 0.0) {
        return false;
    }
    let first =
        |edge: f32, origin: f32, size: f32| (((edge - reach - origin) / size).floor().max(0.0)) as usize;
    let last = |edge: f32, origin: f32, size: f32, count: usize| {
        let last = ((edge + reach - origin) / size).floor();
        (last >= 0.0 && count > 0).then(|| (last as usize).min(count - 1))
    };
    let Some(top) = last(y1, at[1], tile[1], rows.len()) else { return false };
    for (row, line) in rows.iter().enumerate().take(top + 1).skip(first(y0, at[1], tile[1])) {
        let Some(right) = last(x1, at[0], tile[0], line.len()) else { continue };
        for (column, _) in line
            .iter()
            .enumerate()
            .take(right + 1)
            .skip(first(x0, at[0], tile[0]))
            .filter(|(_, solid)| **solid)
        {
            let (left, bottom) = (at[0] + column as f32 * tile[0], at[1] + row as f32 * tile[1]);
            let (right, top) = (at[0] + (column + 1) as f32 * tile[0], at[1] + (row + 1) as f32 * tile[1]);
            if left < x1 && x0 < right && bottom < y1 && y0 < top {
                return true;
            }
            let dx = (left - x1).max(x0 - right).max(0.0);
            let dy = (bottom - y1).max(y0 - top).max(0.0);
            if dx * dx + dy * dy < reach * reach {
                return true;
            }
        }
    }
    false
}

/// What stands still in a 2D world, as the tiles are baked from it.
#[derive(Default)]
pub(crate) struct Flat {
    /// How many world units a cell is across.
    pub(crate) cell: f32,
    /// The agent's radius.
    pub(crate) radius: f32,
    /// Each obstacle with the box round it, by the slot of its entity.
    known: Vec<Option<(Obstacle, [f32; 4])>>,
}

impl Flat {
    /// Takes in what stands still now, each with its entity's slot, and answers the
    /// boxes in which something changed since the last time.
    pub(crate) fn take(&mut self, now: Vec<(usize, Obstacle)>) -> Vec<[f32; 4]> {
        let slots = now.iter().map(|(slot, _)| slot + 1).max().unwrap_or(0).max(self.known.len());
        let mut next: Vec<Option<(Obstacle, [f32; 4])>> = Vec::new();
        next.resize_with(slots, || None);
        for (slot, obstacle) in now {
            let bounds = obstacle.bounds();
            next[slot] = Some((obstacle, bounds));
        }
        let mut changed = Vec::new();
        for (slot, now) in next.iter().enumerate() {
            match (self.known.get(slot).and_then(Option::as_ref), now) {
                (None, None) => {}
                (Some((_, bounds)), None) | (None, Some((_, bounds))) => changed.push(*bounds),
                (Some((was, _)), Some((now, _))) => changed.extend(was.differs(now)),
            }
        }
        self.known = next;
        changed
    }
}

impl Ground for Flat {
    fn bake(&self, tx: i32, ty: i32) -> Tile {
        let (cell, reach) = (self.cell, self.radius);
        let edge = |at: i32| at as f32 * cell;
        let (left, bottom) = (tx * SIDE, ty * SIDE);
        let tile = [
            edge(left) - reach,
            edge(bottom) - reach,
            edge(left + SIDE) + reach,
            edge(bottom + SIDE) + reach,
        ];
        let mut baked = Tile::default();
        for (obstacle, bounds) in self.known.iter().flatten() {
            if bounds[0] > tile[2] || bounds[2] < tile[0] || bounds[1] > tile[3] || bounds[3] < tile[1] {
                continue;
            }
            for y in 0..SIDE {
                let (y0, y1) = (edge(bottom + y), edge(bottom + y + 1));
                if bounds[1] > y1 + reach || bounds[3] < y0 - reach {
                    continue;
                }
                for x in 0..SIDE {
                    let (x0, x1) = (edge(left + x), edge(left + x + 1));
                    if baked.0[y as usize] >> x & 1 == 1 || bounds[0] > x1 + reach || bounds[2] < x0 - reach {
                        continue;
                    }
                    let closed = match obstacle {
                        Obstacle::Round(points, radius) => near(points, *radius, reach, [x0, y0, x1, y1]),
                        Obstacle::Tiles(at, size, rows) => {
                            near_tiles(at, size, rows, reach, [x0, y0, x1, y1])
                        }
                    };
                    if closed {
                        baked.0[y as usize] |= 1 << x;
                    }
                }
            }
        }
        baked
    }
}
