//! The surface of a field as triangles, by dual contouring: space is cut into cells of
//! one size; on every cell edge the surface crosses, the crossing and the surface's
//! direction there are found; each cell the surface passes through gets one corner, put
//! where the planes of its crossings meet (so an edge or a point the text made sharp stays
//! sharp, a corner of the mesh lying on it); and every crossed edge gives the four-sided
//! face between the four cells round it. The cells are visited in one order and every sum
//! is `+ - * /` and square roots, so the same field gives the same triangles everywhere.

use std::collections::HashMap;

use super::field::Field;
use super::solid::Bounds;
use super::V3;
use crate::SHAPE_MAKES;

/// A surface: its corners, and its triangles by three corners each, counter-clockwise
/// seen from outside.
pub(super) struct Raw {
    pub points: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
}

impl Raw {
    /// Each corner's triangles.
    pub(super) fn fans(&self) -> Vec<Vec<u32>> {
        let mut fans = vec![Vec::new(); self.points.len()];
        for (at, three) in self.triangles.iter().enumerate() {
            three.iter().for_each(|corner| fans[*corner as usize].push(at as u32));
        }
        fans
    }

    /// The three places of a triangle's corners, and its middle.
    pub(super) fn places(&self, three: [u32; 3]) -> ([V3; 3], V3) {
        let [a, b, c] = three.map(|corner| self.points[corner as usize]);
        ([a, b, c], std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.0))
    }
}

/// Cells a side of the blocks that are passed over whole where no surface can be.
const BLOCK: usize = 4;
/// The planes of a cell hold its corner along a direction when that has this share of them:
/// when they turn by some ten degrees across it.
const HELD: f64 = 0.005;
/// The most cells: a finer shape is refused, with the detail that fits.
const MOST: usize = 6_000_000;
/// The most cells from the origin to any other: farther out, neither these sums nor a model's
/// places in 32 bits tell the corners of one cell well apart.
const FAR: f64 = 1e6;
/// The coarsest detail a file can ask for, in metres.
pub(super) const COARSEST: f64 = 10.0;

struct Grid<'a> {
    field: &'a Field<'a>,
    size: f64,
    /// The whole number of the first corner along each axis: a corner `k` is at
    /// `(k + 0.5) * size`, so the cells mirror about every plane through the origin.
    first: V3,
    cells: [usize; 3],
    /// Each corner's distance once asked (NaN before).
    corners: Vec<f32>,
    /// Each cell's corner of the mesh once made.
    made: Vec<u32>,
    crossings: HashMap<(usize, u8), (V3, V3)>,
    points: Vec<V3>,
}

impl Grid<'_> {
    fn place(&self, at: [usize; 3]) -> V3 {
        std::array::from_fn(|axis| (self.first[axis] + at[axis] as f64 + 0.5) * self.size)
    }

    fn corner(&self, at: [usize; 3]) -> usize {
        (at[2] * (self.cells[1] + 1) + at[1]) * (self.cells[0] + 1) + at[0]
    }

    /// Whether the corner `at` is inside the surface.
    fn inside(&mut self, at: [usize; 3]) -> bool {
        let index = self.corner(at);
        if self.corners[index].is_nan() {
            self.corners[index] = self.field.distance(self.place(at)) as f32;
        }
        self.corners[index] <= 0.0
    }

    /// Where the surface crosses the edge from corner `at` along `axis`, and its way out there.
    fn crossing(&mut self, at: [usize; 3], axis: usize) -> (V3, V3) {
        let key = (self.corner(at), axis as u8);
        if let Some(found) = self.crossings.get(&key) {
            return *found;
        }
        let mut next = at;
        next[axis] += 1;
        let (mut a, mut b) = (self.place(at), self.place(next));
        if !self.inside(at) {
            (a, b) = (b, a);
        }
        // `a` is inside and `b` outside: halved fourteen times, to a 16,000th of a cell.
        for _ in 0..14 {
            let middle: V3 = std::array::from_fn(|i| (a[i] + b[i]) / 2.0);
            if self.field.distance(middle) <= 0.0 {
                a = middle;
            } else {
                b = middle;
            }
        }
        let point: V3 = std::array::from_fn(|i| (a[i] + b[i]) / 2.0);
        let found = (point, self.field.normal(point, self.size * 1e-3));
        self.crossings.insert(key, found);
        found
    }

    /// The corner of the mesh in cell `cell`, made when first asked for.
    fn vertex(&mut self, cell: [usize; 3]) -> u32 {
        let index = (cell[2] * self.cells[1] + cell[1]) * self.cells[0] + cell[0];
        if self.made[index] != u32::MAX {
            return self.made[index];
        }
        let mut planes = Vec::with_capacity(12);
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for (du, dv) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let mut from = cell;
                from[u] += du;
                from[v] += dv;
                let mut to = from;
                to[axis] += 1;
                if self.inside(from) != self.inside(to) {
                    planes.push(self.crossing(from, axis));
                }
            }
        }
        let low = self.place(cell);
        let high = low.map(|x| x + self.size);
        let point = meet(&planes, low, high);
        self.made[index] = self.points.len() as u32;
        self.points.push(point);
        self.made[index]
    }
}

/// The point of the box nearest every plane of `planes` (a point and a direction each):
/// their common point where they agree, and as near the middle of their points as they let it.
fn meet(planes: &[(V3, V3)], low: V3, high: V3) -> V3 {
    if planes.is_empty() {
        return std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0);
    }
    let count = planes.len() as f64;
    let mut middle = [0.0; 3];
    for (point, _) in planes {
        (0..3).for_each(|axis| middle[axis] += point[axis] / count);
    }
    // The sums of n nᵀ (a symmetric matrix) and of n (n · (p - middle)).
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [0.0f64; 3];
    for (point, normal) in planes {
        let off: f64 = (0..3).map(|axis| normal[axis] * (point[axis] - middle[axis])).sum();
        for row in 0..3 {
            b[row] += normal[row] * off;
            for column in 0..3 {
                a[row][column] += normal[row] * normal[column];
            }
        }
    }
    // While it is out of the box, the axis it is farthest out along is settled at the box's
    // side, and the planes are asked again for the others.
    let mut settled = [None; 3];
    loop {
        let free = least(a, b, HELD * count);
        let point: V3 = std::array::from_fn(|axis| middle[axis] + settled[axis].unwrap_or(free[axis]));
        let inside: V3 = std::array::from_fn(|axis| point[axis].clamp(low[axis], high[axis]));
        let out = |axis: &usize| (point[*axis] - inside[*axis]).abs();
        let open = (0..3).filter(|axis| settled[*axis].is_none());
        let Some(axis) =
            open.max_by(|one, other| out(one).total_cmp(&out(other))).filter(|axis| out(axis) > 0.0)
        else {
            return inside;
        };
        let side = inside[axis] - middle[axis];
        settled[axis] = Some(side);
        for row in 0..3 {
            b[row] -= a[row][axis] * side;
            (a[row][axis], a[axis][row]) = (0.0, 0.0);
        }
        b[axis] = 0.0;
    }
}

/// The least `x` for which `a x` is nearest `b`, `a` symmetric: nought along each of `a`'s own
/// directions whose weight is not over `held`.
fn least(mut a: [V3; 3], b: V3, held: f64) -> V3 {
    // Those directions and their weights, by Jacobi's turns: eight rounds of the three pairs.
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0f64]];
    for _ in 0..8 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-300 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = if theta >= 0.0 { 1.0 } else { -1.0 } / (theta.abs() + (theta * theta + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in &mut a {
                let (akp, akq) = (row[p], row[q]);
                (row[p], row[q]) = (c * akp - s * akq, s * akp + c * akq);
            }
            let (above, below) = (a[p], a[q]);
            for k in 0..3 {
                (a[p][k], a[q][k]) = (c * above[k] - s * below[k], s * above[k] + c * below[k]);
            }
            for row in &mut v {
                let (vp, vq) = (row[p], row[q]);
                (row[p], row[q]) = (c * vp - s * vq, s * vp + c * vq);
            }
        }
    }
    let mut x = [0.0; 3];
    for k in (0..3).filter(|k| a[*k][*k] > held) {
        let along = (0..3).map(|row| v[row][k] * b[row]).sum::<f64>() / a[k][k];
        (0..3).for_each(|row| x[row] += v[row][k] * along);
    }
    x
}

/// The cells of `size` metres that hold a box: the whole number of the first corner along
/// each axis, and how many there are, two clear of the box on each side and in whole blocks.
fn cells(bounds: &Bounds, size: f64) -> (V3, V3) {
    let first = bounds.low.map(|low| (low / size - 0.5).floor() - 2.0);
    let last = bounds.high.map(|high| (high / size - 0.5).ceil() + 2.0);
    (first, std::array::from_fn(|axis| ((last[axis] - first[axis]) / BLOCK as f64).ceil() * BLOCK as f64))
}

/// The refusal of a box of too many cells at `size`: the least detail, in whole
/// millimetres, that has few enough.
fn too_fine(bounds: &Bounds, size: f64) -> String {
    let all = |size: f64| cells(bounds, size).1.iter().product::<f64>();
    let mut fits = (size * 1000.0).floor() + 1.0;
    while all(fits / 1000.0) > MOST as f64 {
        fits = (fits * 1.01).ceil();
    }
    let fits = fits / 1000.0;
    let fix = match fits <= COARSEST {
        true => format!("Write `detail = {fits}` or more"),
        false => "Write its parts smaller or nearer each other: every size and place is in metres".to_owned(),
    };
    format!(
        "{SHAPE_MAKES}{} cells at a detail of {size} m ({:.2} m on its longest side), over the {MOST} the cook meshes. {fix}",
        all(size),
        bounds.longest()
    )
}

/// The surface of `field` in cells of `size` metres.
pub(super) fn contour(field: &Field, size: f64) -> Result<Raw, String> {
    let (first, count) = cells(&field.bounds, size);
    // Near enough, every number of a cell is whole and each axis has a block or more: `MOST`
    // then holds each of them, and the corners are no more than twice the cells.
    if !(0..3).all(|axis| -FAR <= first[axis] && first[axis] + count[axis] <= FAR) {
        let far = field.bounds.low.iter().chain(&field.bounds.high).fold(0.0, |far, x| x.abs().max(far));
        return Err(format!(
            "{SHAPE_MAKES}a surface {far} m from the model's origin, over the {} m a cook goes out at a detail of {size} m. Write its parts smaller or nearer the origin: every size and place is in metres",
            FAR * size
        ));
    }
    if count.iter().product::<f64>() > MOST as f64 {
        return Err(too_fine(&field.bounds, size));
    }
    let cells = count.map(|count| count as usize);
    let mut grid = Grid {
        field,
        size,
        first,
        cells,
        corners: vec![f32::NAN; cells.iter().map(|count| count + 1).product()],
        made: vec![u32::MAX; cells.iter().product()],
        crossings: HashMap::new(),
        points: Vec::new(),
    };
    // From a block's middle to its corners, and a thousandth for what rounding loses.
    let reach = BLOCK as f64 * size * 3f64.sqrt() / 2.0 * 1.001;
    let mut triangles = Vec::new();
    for bz in (0..cells[2]).step_by(BLOCK) {
        for by in (0..cells[1]).step_by(BLOCK) {
            for bx in (0..cells[0]).step_by(BLOCK) {
                let middle = grid.place([bx + BLOCK / 2, by + BLOCK / 2, bz + BLOCK / 2]);
                // All of it outside the surface, or all of it inside.
                if field.over(middle, -reach) > 0.0 || field.over(middle, reach) < 0.0 {
                    continue;
                }
                for z in bz..bz + BLOCK {
                    for y in by..by + BLOCK {
                        for x in bx..bx + BLOCK {
                            faces(&mut grid, [x, y, z], &mut triangles);
                        }
                    }
                }
            }
        }
    }
    if triangles.is_empty() {
        return Err(format!(
            "{SHAPE_MAKES}no surface at a detail of {size} m: its parts are thinner than a cell, or cut away. Write a smaller `detail`, thicker parts, or take an `op` out"
        ));
    }
    Ok(Raw { points: grid.points, triangles })
}

/// The faces of the three edges that leave corner `at` along +x, +y and +z.
fn faces(grid: &mut Grid, at: [usize; 3], triangles: &mut Vec<[u32; 3]>) {
    let inside = grid.inside(at);
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut next = at;
        next[axis] += 1;
        if grid.inside(next) == inside || at[u] == 0 || at[v] == 0 {
            continue;
        }
        // The four cells round the edge, counter-clockwise seen from its far end.
        let cell = |du: usize, dv: usize| {
            let mut cell = at;
            cell[u] -= du;
            cell[v] -= dv;
            cell
        };
        let mut four = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)].map(|cell| grid.vertex(cell));
        if !inside {
            four.reverse();
        }
        // Cut along the shorter of its two diagonals.
        let long = |a: u32, b: u32| {
            let (a, b) = (grid.points[a as usize], grid.points[b as usize]);
            (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f64>()
        };
        let [a, b, c, d] = four;
        let cut = if long(a, c) <= long(b, d) { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
        for three in cut {
            if three[0] != three[1] && three[1] != three[2] && three[0] != three[2] {
                triangles.push(three);
            }
        }
    }
}
