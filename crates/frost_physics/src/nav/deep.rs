//! Navigation in 3D: paths over a mesh of polygons baked from what stands still, by
//! Recast, and searched by Detour (`recast.rs`).
//!
//! The world is cut, seen from above, into square cells ([`NavSettings3d::cell`] across,
//! half that high) and the cells into tiles of 32 by 32. A tile's mesh is baked from the
//! triangles of every collider that never moves and reaches into it: where an agent of
//! the project's height and radius can stand, on ground no steeper than its slope, over
//! steps no higher than its climb.
//!
//! # The same path on every machine
//!
//! As in 2D (`nav.rs`): asks are answered inside the physics stage of a later step,
//! oldest first, each search whole within one step and counted, here in polygons looked
//! at, against [`NavSettings3d::budget`]. What differs is the bake. Detour only searches
//! the tiles it has, so before a step answers anything every tile that a collider
//! reaches is baked, and a tile under a collider that changed is baked again: the mesh
//! is then a function of the colliders alone. It is also put together the same way
//! whatever happened before: after any tile changed, an empty mesh is given every tile
//! in the order of their places, so the order Detour joins neighbours in, which decides
//! between two paths of one length, never depends on which tile was baked first. So
//! what was baked before a snapshot does not matter after it is put back. The bake is
//! not counted and not timed: it delays no answer, it only makes its step longer.
//!
//! The triangles are made here, in single IEEE operations in a fixed order (a round
//! shape is sixteen flat sides from a table of numbers, not from a sine), and which of
//! them can be walked on is decided here, with the engine's own cosine. Recast and
//! Detour are built to give the same bits from the same triangles everywhere
//! (`recast.cpp` says how), and the `mesh` example holds a native build, an x86-64 one
//! and the web's to one line.

use std::collections::{BTreeMap, BTreeSet};

use frost_core::{NavAsk, NavPath};

use crate::jolt::Form;
use crate::recast::{self, Mesh, Stages, Tile};

#[cfg(test)]
mod tests;

/// What a 3D project sets about its navigation: the `[navigation]` table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavSettings3d {
    /// How many world units a cell is across. It is half that high.
    pub cell: f32,
    /// How far an agent's middle stays from a wall and from an edge, in world units.
    pub radius: f32,
    /// How tall an agent is: it walks only where that much is free above the ground.
    pub height: f32,
    /// The highest step an agent walks up or down.
    pub climb: f32,
    /// The steepest ground an agent walks on, in degrees from level. Ground is cut into
    /// cells, so a slope is steps to the mesh: ground that rises more than `climb` over
    /// two cells is not walked however steep this says, which is 48 degrees with the
    /// values a project starts with.
    pub slope: f32,
    /// How many polygons the searches of one step may look at, and one search at most.
    pub budget: u32,
}

impl Default for NavSettings3d {
    fn default() -> Self {
        Self { cell: 0.2, radius: 0.3, height: 1.8, climb: 0.45, slope: 40.0, budget: 4096 }
    }
}

/// What the navigation of a 3D world has baked: for tests, for measuring, and for the
/// proof that a mesh is the same bits on every machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavBaked {
    /// How many tiles the mesh has.
    pub tiles: usize,
    /// How many polygons they have together.
    pub polygons: usize,
    /// How many bytes they are together.
    pub bytes: usize,
    /// How many tiles were baked since the world was made, counting each time.
    pub bakes: u64,
    /// A sum of every tile's place and bytes, and of the mesh as it joined them.
    pub sum: u64,
    /// With [`crate::Physics3d::nav_prove`]: sums over every tile of each stage of its
    /// bake (the solid cells, the open ones with their regions, the outlines, the
    /// polygons, their detail, the tile's bytes), to find where two machines part.
    pub stages: [u64; 6],
}

/// How many cells a tile is across.
const SIDE: i32 = 32;

/// How far from the middle of the world a cell can be, as in 2D.
const FAR: i32 = 1 << 20;

/// Most tiles a mesh has: beyond it nothing is baked and no path is found (`W1117`).
const MOST_TILES: usize = 4096;

/// The cosines of 0, 22.5, 45, 67.5 and 90 degrees: a round shape's sixteen sides.
const TURNS: [f32; 5] = [1.0, 0.923_879_5, 0.707_106_77, 0.382_683_43, 0.0];

/// How much wider a ring of sixteen flat sides is drawn than its circle, so that the
/// sides touch the circle and the corners stand outside it: 1 / cos(11.25 degrees).
const OUTSIDE: f32 = 1.019_591_2;

/// The direction of corner `at` of 16 round a ring: its cosine and sine.
fn ring(at: usize) -> (f32, f32) {
    let (c, s) = (TURNS[at % 4], TURNS[4 - at % 4]);
    match at / 4 % 4 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// One thing that stands still: its shape in world units about its middle, standing
/// along y, and where its middle is and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Solid {
    /// The shape, with its sizes in world units (a ground: its place among the grounds).
    pub(crate) form: Form,
    pub(crate) at: [f32; 3],
    /// A quaternion: x, y, z, w.
    pub(crate) turn: [f32; 4],
}

/// The grounds a [`Form::Ground`] names, as the space keeps them (a name, samples a side,
/// metres between samples along x and z, and the heights in metres, rows from -z), how
/// many world units a metre is, and the models a [`Form::Mesh`] or a [`Form::Hull`] names.
pub(crate) type Grounds<'a> =
    (&'a [(String, u32, [f32; 2], Vec<f32>)], f32, &'a [std::sync::Arc<crate::jolt::Model>]);

impl Solid {
    /// A point of the shape's own space, turned and put in the world.
    fn place(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [qx, qy, qz, qw] = self.turn;
        // v + 2w(q × v) + 2 q × (q × v), each product and sum one operation.
        let t = [2.0 * (qy * z - qz * y), 2.0 * (qz * x - qx * z), 2.0 * (qx * y - qy * x)];
        [
            self.at[0] + (x + qw * t[0] + (qy * t[2] - qz * t[1])),
            self.at[1] + (y + qw * t[1] + (qz * t[0] - qx * t[2])),
            self.at[2] + (z + qw * t[2] + (qx * t[1] - qy * t[0])),
        ]
    }

    /// Whether it is turned at all.
    fn upright(&self) -> bool {
        self.turn == [0.0, 0.0, 0.0, 1.0]
    }

    /// Adds its triangles to `out`, nine numbers each, their corners anticlockwise seen
    /// from outside. A ground that is not turned adds only those of its cells that reach
    /// into `within` (x0, z0, x1, z1), when that is given.
    pub(crate) fn triangles(&self, grounds: Grounds<'_>, within: Option<[f32; 4]>, out: &mut Vec<f32>) {
        let mut add = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
            for corner in [a, b, c] {
                out.extend(self.place(corner));
            }
        };
        // A shape turned round y from its outline: `(radius, y)` from its foot to its top.
        let mut turned = |outline: &[(f32, f32)]| {
            for side in 0..16 {
                let ((c0, s0), (c1, s1)) = (ring(side), ring(side + 1));
                for pair in outline.windows(2) {
                    let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
                    let (r0, r1) = (r0 * OUTSIDE, r1 * OUTSIDE);
                    let low = [[r0 * c0, y0, r0 * s0], [r0 * c1, y0, r0 * s1]];
                    let high = [[r1 * c0, y1, r1 * s0], [r1 * c1, y1, r1 * s1]];
                    if r1 > 0.0 {
                        add(low[0], high[0], high[1]);
                    }
                    if r0 > 0.0 {
                        add(low[0], high[1], low[1]);
                    }
                }
            }
        };
        match self.form {
            Form::Box([x, y, z]) => {
                let corner = |at: usize| {
                    [
                        if at & 1 == 0 { -x } else { x },
                        if at & 2 == 0 { -y } else { y },
                        if at & 4 == 0 { -z } else { z },
                    ]
                };
                // Each side by its four corners, anticlockwise seen from outside.
                for [a, b, c, d] in
                    [[2, 6, 7, 3], [0, 1, 5, 4], [1, 3, 7, 5], [0, 4, 6, 2], [4, 5, 7, 6], [0, 2, 3, 1]]
                {
                    add(corner(a), corner(b), corner(c));
                    add(corner(a), corner(c), corner(d));
                }
            }
            Form::Sphere(radius) => {
                let outline: Vec<(f32, f32)> = (0..=8).map(|at| arc(radius, at, 0.0)).collect();
                turned(&outline);
            }
            Form::Capsule(radius, half) => {
                let foot = (0..=4).map(|at| arc(radius, at, -half));
                let outline: Vec<(f32, f32)> = foot.chain((4..=8).map(|at| arc(radius, at, half))).collect();
                turned(&outline);
            }
            Form::Cylinder(radius, half) => {
                turned(&[(0.0, -half), (radius, -half), (radius, half), (0.0, half)]);
            }
            // A hull is baked as the triangles of its model, which it holds.
            Form::Mesh(key, scale) | Form::Hull(key, scale) => {
                let (_, unit, models) = grounds;
                let Some(model) = models.iter().find(|model| model.key == key) else { return };
                let point = |at: u32| {
                    let corner = model.points[at as usize];
                    [0, 1, 2].map(|side| corner[side] * unit * scale[side])
                };
                let mirrored = scale.iter().filter(|side| **side < 0.0).count() % 2 == 1;
                for &[a, b, c] in &model.triangles {
                    match mirrored {
                        false => add(point(a), point(b), point(c)),
                        true => add(point(a), point(c), point(b)),
                    }
                }
            }
            Form::Ground(at) => {
                let (grounds, unit, _) = grounds;
                let Some((_, side, cell, heights)) = grounds.get(at as usize) else { return };
                let (side, cell) = (*side as usize, cell.map(|metres| metres * unit));
                if side < 2 || heights.len() < side * side {
                    return;
                }
                let middle = (side - 1) as f32 / 2.0;
                let point = |i: usize, j: usize| {
                    [
                        (i as f32 - middle) * cell[0],
                        heights[j * side + i] * unit,
                        (j as f32 - middle) * cell[1],
                    ]
                };
                // The cells that reach into the box asked for, when it can be said simply.
                let mut cells = [0, 0, side - 1, side - 1];
                if let (Some([x0, z0, x1, z1]), true) = (within, self.upright()) {
                    let first = |edge: f32, at: f32, cell: f32| {
                        (((edge - at) / cell + middle).floor().max(0.0) as usize).min(side - 1)
                    };
                    let last = |edge: f32, at: f32, cell: f32| {
                        (((edge - at) / cell + middle).ceil().max(0.0) as usize).min(side - 1)
                    };
                    if cell[0] > 0.0 && cell[1] > 0.0 {
                        cells = [
                            first(x0, self.at[0], cell[0]),
                            first(z0, self.at[2], cell[1]),
                            last(x1, self.at[0], cell[0]),
                            last(z1, self.at[2], cell[1]),
                        ];
                    }
                }
                for j in cells[1]..cells[3] {
                    for i in cells[0]..cells[2] {
                        add(point(i, j), point(i + 1, j + 1), point(i + 1, j));
                        add(point(i, j), point(i, j + 1), point(i + 1, j + 1));
                    }
                }
            }
        }
    }

    /// The box round it: its lowest corner, then its highest.
    fn bounds(&self, grounds: Grounds<'_>) -> [f32; 6] {
        let mut corners = Vec::new();
        self.triangles(grounds, None, &mut corners);
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for corner in corners.as_chunks::<3>().0 {
            for axis in 0..3 {
                bounds[axis] = bounds[axis].min(corner[axis]);
                bounds[axis + 3] = bounds[axis + 3].max(corner[axis]);
            }
        }
        bounds
    }
}

/// Point `at` of 8 along half a circle of `radius` from its foot to its top, as a
/// distance from the axis and a height, lifted by `lift`.
fn arc(radius: f32, at: usize, lift: f32) -> (f32, f32) {
    let (out, up) = match at {
        0..=4 => (TURNS[4 - at], -TURNS[at]),
        _ => (TURNS[at - 4], TURNS[8 - at]),
    };
    (radius * out, radius * up + lift)
}

/// The navigation of one 3D world.
pub(crate) struct Deep {
    pub(crate) settings: NavSettings3d,
    /// Each thing that stands still with the box round it, by the slot of its entity.
    known: Vec<Option<(Solid, [f32; 6])>>,
    /// The tiles baked, by their place (x, z), with the sums of their stages when
    /// proving. A place with a collider and nothing to walk on has no tile.
    tiles: BTreeMap<(i32, i32), (Tile, Stages)>,
    /// The places to bake before the next answer.
    stale: BTreeSet<(i32, i32)>,
    /// The tiles joined, made again after any of them changed. None with no tile, or
    /// when the tiles do not fit one mesh.
    mesh: Option<Mesh>,
    joined: bool,
    bakes: u64,
    /// Whether each bake keeps the sums of its stages.
    pub(crate) proving: bool,
    /// Said once: the mesh is too large (`W1117`).
    pub(crate) warned: Option<String>,
    points: Vec<[f32; 3]>,
}

impl Deep {
    pub(crate) fn new(settings: NavSettings3d) -> Self {
        let fit = |given: f32, least: f32, otherwise: f32| match given.is_finite() && given >= least {
            true => given,
            false => otherwise,
        };
        let usual = NavSettings3d::default();
        let cell = fit(settings.cell, 1.0 / 64.0, usual.cell);
        let settings = NavSettings3d {
            cell,
            // Recast wears the mesh away by whole cells, 255 at most.
            radius: fit(settings.radius, 0.0, 0.0).min(cell * 200.0),
            height: fit(settings.height, 0.0, usual.height).min(cell * 100.0),
            climb: fit(settings.climb, 0.0, 0.0).min(cell * 100.0),
            slope: fit(settings.slope, 0.0, usual.slope).min(89.0),
            budget: settings.budget.clamp(1, 1 << 20),
        };
        Self {
            settings,
            known: Vec::new(),
            tiles: BTreeMap::new(),
            stale: BTreeSet::new(),
            mesh: None,
            joined: true,
            bakes: 0,
            proving: false,
            warned: None,
            points: Vec::new(),
        }
    }

    /// Forgets every tile, so that the next answer bakes them all again.
    pub(crate) fn forget(&mut self) {
        self.known.clear();
        self.tiles.clear();
        self.stale.clear();
        self.mesh = None;
        self.joined = true;
    }

    /// How many cells beyond its own a tile is baked with on each side.
    fn border(&self) -> i32 {
        (self.settings.radius / self.settings.cell).ceil() as i32 + 3
    }

    /// The cell a place along x or z is in.
    fn cell(&self, at: f32) -> i32 {
        let cell = (at / self.settings.cell).floor();
        if cell.is_nan() {
            return 0;
        }
        cell.clamp(-(FAR as f32), FAR as f32) as i32
    }

    /// The tiles whose own cells, with `more` cells round them, a box reaches into.
    fn tiles_of(&self, bounds: &[f32; 6], more: i32) -> [i32; 4] {
        let low = |at: f32| (self.cell(at) - more).div_euclid(SIDE);
        let high = |at: f32| (self.cell(at) + more).div_euclid(SIDE);
        [low(bounds[0]), low(bounds[2]), high(bounds[3]), high(bounds[5])]
    }

    /// Takes in what stands still now, each with its entity's slot, bakes every tile
    /// that something changed in, and joins the tiles again when one changed.
    pub(crate) fn take(&mut self, now: Vec<(usize, Solid)>, grounds: Grounds<'_>) {
        let slots = now.iter().map(|(slot, _)| slot + 1).max().unwrap_or(0).max(self.known.len());
        let mut next: Vec<Option<(Solid, [f32; 6])>> = vec![None; slots];
        let mut changed: Vec<[f32; 6]> = Vec::new();
        for (slot, solid) in now {
            next[slot] = Some(match self.known.get(slot).copied().flatten() {
                Some((was, bounds)) if was == solid => (solid, bounds),
                _ => (solid, solid.bounds(grounds)),
            });
        }
        for (slot, now) in next.iter().enumerate() {
            match (self.known.get(slot).and_then(Option::as_ref), now) {
                (None, None) => {}
                (Some((_, bounds)), None) | (None, Some((_, bounds))) => changed.push(*bounds),
                (Some((was, old)), Some((now, new))) if was != now => changed.extend([*old, *new]),
                _ => {}
            }
        }
        self.known = next;
        let border = self.border();
        for bounds in changed.iter().filter(|bounds| bounds[0] <= bounds[3]) {
            let [x0, z0, x1, z1] = self.tiles_of(bounds, border);
            let many = (i64::from(x1 - x0) + 1) * (i64::from(z1 - z0) + 1);
            if many as usize + self.stale.len() > MOST_TILES * 4 {
                self.too_large();
                return;
            }
            self.stale.extend((x0..=x1).flat_map(|x| (z0..=z1).map(move |z| (x, z))));
        }
        if self.stale.is_empty() {
            return;
        }
        for at in std::mem::take(&mut self.stale) {
            self.tiles.remove(&at);
            if let Some(baked) = self.bake(at, grounds) {
                self.tiles.insert(at, baked);
            }
            self.joined = false;
        }
        if self.tiles.len() > MOST_TILES {
            self.too_large();
        }
        if !self.joined {
            self.join();
        }
    }

    /// Bakes nothing more and finds no path: the colliders that stand still cover more
    /// tiles than a mesh has.
    fn too_large(&mut self) {
        let across = self.settings.cell * SIDE as f32;
        self.warned.get_or_insert_with(|| format!(
            "W1117 navigation: the colliders that stand still cover more than {MOST_TILES} tiles of {across} by {across} units (32 cells of `[navigation] cell`), which is more than one mesh holds, so no path is found. Make `cell` larger, or the ground the colliders cover smaller."
        ));
        self.stale.clear();
        self.tiles.clear();
        self.mesh = None;
        self.joined = true;
    }

    /// Bakes the tile at a place from every solid that reaches into it or its border.
    fn bake(&mut self, (tx, tz): (i32, i32), grounds: Grounds<'_>) -> Option<(Tile, Stages)> {
        let set = self.settings;
        let (cell, high, border) = (set.cell, set.cell / 2.0, self.border());
        let edge = |at: i32| at as f32 * cell;
        let own = [edge(tx * SIDE), edge(tz * SIDE), edge((tx + 1) * SIDE), edge((tz + 1) * SIDE)];
        let reach = border as f32 * cell;
        let wide = [own[0] - reach, own[1] - reach, own[2] + reach, own[3] + reach];
        let mut corners: Vec<f32> = Vec::new();
        let mut inside = false;
        for (solid, bounds) in self.known.iter().flatten() {
            if bounds[0] > wide[2] || bounds[3] < wide[0] || bounds[2] > wide[3] || bounds[5] < wide[1] {
                continue;
            }
            inside |=
                bounds[0] <= own[2] && bounds[3] >= own[0] && bounds[2] <= own[3] && bounds[5] >= own[1];
            solid.triangles(grounds, Some(wide), &mut corners);
        }
        if !inside || corners.is_empty() {
            return None;
        }
        // Which triangles can be walked on: those whose face looks up more steeply than
        // the slope. 63 is Recast's mark for ground, 0 for what only stands in the way.
        let level = frost_core::math::cos(f64::from(set.slope).to_radians()) as f32;
        let mut lowest = f32::INFINITY;
        let areas: Vec<u8> = corners
            .as_chunks::<9>()
            .0
            .iter()
            .map(|&[ax, ay, az, bx, by, bz, cx, cy, cz]| {
                lowest = lowest.min(ay).min(by).min(cy);
                let (e, f) = ([bx - ax, by - ay, bz - az], [cx - ax, cy - ay, cz - az]);
                let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
                let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if long > 0.0 && n[1] / long > level {
                    63
                } else {
                    0
                }
            })
            .collect();
        self.bakes += 1;
        // Heights are counted in cells from the tile's floor. The floor is put on a line
        // 1024 cells of height apart, so tiles side by side nearly always count from the
        // same one, and then give the ground they share the same heights to the bit.
        let floor = (lowest / (high * 1024.0)).floor() * (high * 1024.0);
        let sizes =
            [cell, high, set.height, set.radius, set.climb, 1.3, cell * 6.0, high, own[0], floor, own[1]];
        let counts = [
            tx,
            tz,
            SIDE,
            border,
            ((set.height / high).ceil() as i32).max(1),
            (set.climb / high).floor() as i32,
            (set.radius / cell).ceil() as i32,
            48,
            64,
            400,
        ];
        let mut stages = Stages::default();
        let tile = recast::bake(&sizes, &counts, &corners, &areas, self.proving.then_some(&mut stages))?;
        Some((tile, stages))
    }

    /// Makes the mesh again from every tile, in the order of their places.
    fn join(&mut self) {
        self.joined = true;
        self.mesh = None;
        let most = self.tiles.values().map(|(tile, _)| tile.polygons()).max().unwrap_or(0);
        if most == 0 {
            return;
        }
        let across = self.settings.cell * SIDE as f32;
        let nodes = self.settings.budget.saturating_mul(4).clamp(64, 65535);
        let Some(mut mesh) = Mesh::new(across, self.tiles.len() as u32, most, nodes) else {
            return self.too_large();
        };
        for (tile, _) in self.tiles.values() {
            mesh.add(tile);
        }
        self.mesh = Some(mesh);
    }

    /// Answers one ask: the path, and how many polygons were looked at for it.
    pub(crate) fn path(&mut self, ask: &NavAsk) -> (NavPath, u32) {
        let (Some(mesh), Some((first, _)), Some((last, _))) =
            (self.mesh.as_mut(), self.tiles.first_key_value(), self.tiles.last_key_value())
        else {
            return (NavPath { partial: true, points: Vec::new() }, 1);
        };
        let set = self.settings;
        let near = [set.radius + 2.0 * set.cell, set.height, set.radius + 2.0 * set.cell];
        // A goal that is not on the mesh is looked for from the nearest point of the box
        // round every tile, as far as that box is across.
        let across = set.cell * SIDE as f32;
        let (z0, z1) =
            self.tiles.keys().fold((i32::MAX, i32::MIN), |(low, high), at| (low.min(at.1), high.max(at.1)));
        let low = [first.0 as f32 * across, z0 as f32 * across];
        let high = [(last.0 + 1) as f32 * across, (z1 + 1) as f32 * across];
        let far = [high[0] - low[0], 1.0e6, high[1] - low[1]];
        let held = |at: f32, low: f32, high: f32| if at.is_nan() { low } else { at.clamp(low, high) };
        let from_box = [held(ask.to[0], low[0], high[0]), ask.to[1], held(ask.to[2], low[1], high[1])];
        let found = mesh.path([ask.from, ask.to, from_box], [near, far], set.budget, &mut self.points);
        (NavPath { partial: found.partial, points: self.points.clone() }, found.looked.max(1))
    }

    /// How many tiles were baked so far, counting each time.
    pub(crate) fn bakes(&self) -> u64 {
        self.bakes
    }

    /// What is baked now.
    pub(crate) fn baked(&self) -> NavBaked {
        let mut sum = 0xcbf2_9ce4_8422_2325u64;
        let mut fold = |bytes: &[u8]| {
            for byte in bytes {
                sum = (sum ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        let mut stages = [0u64; 6];
        for ((x, z), (tile, sums)) in &self.tiles {
            fold(&x.to_le_bytes());
            fold(&z.to_le_bytes());
            fold(tile.bytes());
            for (stage, of_tile) in stages.iter_mut().zip(sums) {
                *stage = (stage.rotate_left(7) ^ of_tile).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        fold(&self.mesh.as_ref().map_or(0, Mesh::sum).to_le_bytes());
        NavBaked {
            tiles: self.tiles.len(),
            polygons: self.tiles.values().map(|(tile, _)| tile.polygons() as usize).sum(),
            bytes: self.tiles.values().map(|(tile, _)| tile.bytes().len()).sum(),
            bakes: self.bakes,
            sum,
            stages,
        }
    }
}
