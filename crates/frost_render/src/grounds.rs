//! A ground as the device draws it: cut into square tiles of [`TILE`] cells that share their
//! edges' corners, each drawn on its own and only when its box is in the view (the sun's
//! shadow pass: in the sun's). Every tile of a level has as many corners as every other (the
//! last row and column of tiles have theirs past the ground's edge put on the edge, so the
//! triangles there have no area), so one list of triangles serves them all. Each corner's
//! place, uv and normal are worked out from the whole ground's heights, as one mesh of it
//! would have them, so the surface, its layers and its light are the same, tile edges
//! included.
//!
//! Each tile is kept at three levels: every corner, every second and every fourth (each
//! corner of a coarser level is the finest level's corner there, with its normal). A tile is
//! drawn at the coarsest level whose surface is nowhere further from the finest's than half
//! a pixel of the picture, seen from the eye at its nearest; a coarser tile has a skirt, a
//! strip a metre down each edge, which hides a crack its neighbour drawn finer might leave.
//!
//! What is drawn is decided on the CPU in `f64`, from the view the picture is drawn with: it
//! moves no world value and no checksum.

use frost_core::{Mat4, World};
use frost_gfx::{GfxError, MeshData, MeshDraw, Tile, TileLevel, View3};

use crate::meshes::{GroundLayer, Look};

/// Cells a side of a tile.
pub(crate) const TILE: usize = 64;

/// The levels a tile is kept at: the columns between two of its corners at each.
const STEPS: [usize; 3] = [1, 2, 4];

/// How far a coarser tile's skirt hangs below its edges, in metres.
const SKIRT: f32 = 1.0;

/// A ground cut into tiles, as it goes to the device and as its tiles are culled.
#[derive(Debug)]
pub(crate) struct Tiled {
    /// Its levels, finest first.
    pub(crate) levels: Vec<TileLevel>,
    /// Tiles a side.
    across: usize,
    /// Each tile's box in the ground's own frame (a skirt's metre below included): lowest x,
    /// y and z, then highest.
    boxes: Vec<[f64; 6]>,
    /// For each level, each tile's most distance from the finest level's surface, in metres.
    errors: [Vec<f64>; 3],
    /// In its picture layers, each tiled every so many metres; None: in its colour.
    pub(crate) layers: Option<[f32; 4]>,
    /// The distance between two corners along x and z, and half its size along x and z:
    /// the paint's `grid`, which the device works its corners' places out from.
    pub(crate) grid: [f32; 4],
    /// Its last column (and row).
    last: u32,
}

impl Tiled {
    /// The ground `side` by `side` heights, row by row from -z, over `size` metres across x
    /// and z, centred: tiles of [`TILE`] cells at each level, two triangles a cell split from
    /// the corner nearest -x and -z, as `frost_assets::Ground::at` and the physics split it,
    /// each corner's normal from its neighbours' heights; and the box around it all (for the
    /// model kept under its name).
    pub(crate) fn of(side: u32, size: [f32; 2], heights: &[f32]) -> (Self, MeshData) {
        let n = side.max(2) as usize;
        let last = n - 1;
        let (dx, dz) = (size[0] / last as f32, size[1] / last as f32);
        let h = |x: usize, z: usize| heights.get(z.min(last) * n + x.min(last)).copied().unwrap_or(0.0);
        let normal = |x: usize, z: usize| {
            let slope_x = (h(x + 1, z) - h(x.saturating_sub(1), z))
                / (dx * (x.min(n - 2) + 1 - x.saturating_sub(1)) as f32);
            let slope_z = (h(x, z + 1) - h(x, z.saturating_sub(1)))
                / (dz * (z.min(n - 2) + 1 - z.saturating_sub(1)) as f32);
            let normal = [-slope_x, 1.0, -slope_z];
            let long = (normal.iter().map(|c| c * c).sum::<f32>()).sqrt();
            normal.map(|c| c / long)
        };
        let across = last.div_ceil(TILE);
        let mut levels = Vec::with_capacity(STEPS.len());
        let mut errors: [Vec<f64>; 3] = Default::default();
        for (k, step) in STEPS.into_iter().enumerate() {
            let width = TILE / step + 1;
            // The finest level has no skirt: four edges of corners a metre down at the others.
            let skirted = step > 1;
            let corners = width * width + if skirted { 4 * width } else { 0 };
            let mut level = TileLevel { corners: corners as u32, ..TileLevel::default() };
            level.packed.reserve(across * across * corners * 8);
            for tz in 0..across {
                for tx in 0..across {
                    let place = |i: usize, j: usize| {
                        ((tx * TILE + i * step).min(last), (tz * TILE + j * step).min(last))
                    };
                    // Its height and normal: the device works out its x and z (and so its
                    // uv, the ground's own x and z) by the same sums the one mesh's were.
                    for j in 0..width {
                        for i in 0..width {
                            let (x, z) = place(i, j);
                            level.push(h(x, z), normal(x, z));
                        }
                    }
                    if skirted {
                        for edge in 0..4 {
                            for along in 0..width {
                                let (i, j) = edge_corner(edge, along, width);
                                let (x, z) = place(i, j);
                                level.push(h(x, z) - SKIRT, normal(x, z));
                            }
                        }
                    }
                    errors[k].push(if skirted { error(&h, (tx * TILE, tz * TILE), step, last) } else { 0.0 });
                }
            }
            level.indices = triangles(width, skirted);
            levels.push(level);
        }
        let mut boxes = Vec::with_capacity(across * across);
        let mut whole = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
        for tz in 0..across {
            for tx in 0..across {
                let (mut low, mut high) = (f32::MAX, f32::MIN);
                for z in tz * TILE..=(tz * TILE + TILE).min(last) {
                    for x in tx * TILE..=(tx * TILE + TILE).min(last) {
                        (low, high) = (low.min(h(x, z)), high.max(h(x, z)));
                    }
                }
                let along = |x: usize| f64::from(x.min(last) as f32 * dx - size[0] / 2.0);
                let down = |z: usize| f64::from(z.min(last) as f32 * dz - size[1] / 2.0);
                let (x0, z0) = (along(tx * TILE), down(tz * TILE));
                let (x1, z1) = (along(tx * TILE + TILE), down(tz * TILE + TILE));
                whole = [
                    whole[0].min(x0),
                    whole[1].min(f64::from(low)),
                    whole[2].min(z0),
                    whole[3].max(x1),
                    whole[4].max(f64::from(high)),
                    whole[5].max(z1),
                ];
                boxes.push([x0, f64::from(low - SKIRT), z0, x1, f64::from(high), z1]);
            }
        }
        let corner = |k: usize| [whole[k] as f32, whole[k + 1] as f32, whole[k + 2] as f32];
        let around = MeshData { positions: vec![corner(0), corner(3)], ..MeshData::default() };
        let grid = [dx, dz, size[0] / 2.0, size[1] / 2.0];
        let tiled = Self { levels, across, boxes, errors, layers: None, grid, last: last as u32 };
        (tiled, around)
    }

    /// Pushes a draw for each of its tiles that the view, or the sun's view, sees, placed by
    /// `rows` (the ground's matrix), with the `base` draw's colour, material and numbers: at
    /// the coarsest level that moves its surface under half a pixel of a picture `tall`
    /// pixels from top to bottom (0: every tile in full).
    pub(crate) fn draws(&self, base: MeshDraw, view: &View3, tall: f64, out: &mut Vec<MeshDraw>) {
        let clip = view.clip.map(f64::from);
        let sun: Vec<[f64; 16]> = view.sun_maps().map(|shadow| shadow.clip.map(f64::from)).collect();
        let rows = base.rows.map(|row| row.map(f64::from));
        // How many pixels a metre at the box's nearest moves at most, a metre from the eye
        // (with perspective) or anywhere (with none): the pixels a unit spans at a unit
        // ahead, more off the middle of the picture (as much as the corners' slant adds), and
        // more by as much as the ground's matrix stretches it.
        let pixels = tall * clip[5].abs() / 2.0;
        let perspective = clip[11] != 0.0;
        let slant = if perspective {
            let tan = |c: f64| if c != 0.0 { 1.0 / (c * c) } else { 0.0 };
            1.0 + tan(clip[0]) + tan(clip[5])
        } else {
            1.0
        };
        let stretch = (0..3)
            .map(|c| (rows[0][c] * rows[0][c] + rows[1][c] * rows[1][c] + rows[2][c] * rows[2][c]).sqrt())
            .fold(0.0, f64::max);
        let eye = view.eye.map(f64::from);
        for (at, around) in self.boxes.iter().enumerate().take(self.across * self.across) {
            let seen = inside(&clip, &rows, around);
            let casts = sun.iter().any(|sun| inside(sun, &rows, around))
                || view
                    .spot_shadow
                    .is_some_and(|spot| inside(&spot.shadow.clip.map(f64::from), &rows, around));
            if !(seen || casts) {
                continue;
            }
            let moved = |metres: f64| {
                let near = if perspective { nearest(&rows, around, eye) } else { 1.0 };
                metres * stretch * pixels * slant / near
            };
            let level =
                (1..STEPS.len()).rev().find(|&k| tall > 0.0 && moved(self.errors[k][at]) < 0.5).unwrap_or(0);
            let (column, row) = ((at % self.across * TILE) as f32, (at / self.across * TILE) as f32);
            let place = [column, row, STEPS[level] as f32, self.last as f32];
            let tile = Tile { level: level as u32, at: at as u32, seen, casts, place };
            out.push(MeshDraw { tile: Some(tile), ..base });
        }
    }
}

/// The tile's corner `along` an edge (0 its first row, 1 its last column, 2 its last row, 3
/// its first column) of a level `width` corners a side, as its column and row in the tile:
/// the order a skirt's corners follow the tile's (`ground_corner` in `mesh.wgsl`).
fn edge_corner(edge: usize, along: usize, width: usize) -> (usize, usize) {
    match edge {
        0 => (along, 0),
        1 => (width - 1, along),
        2 => (along, width - 1),
        _ => (0, along),
    }
}

/// A tile's triangles at a level `width` corners a side: two a cell, split from the corner
/// nearest -x and -z; with a skirt, two more for each step along each edge, down to the
/// skirt's corners after the tile's.
fn triangles(width: usize, skirted: bool) -> Vec<u16> {
    let at = |x: usize, z: usize| (z * width + x) as u16;
    let mut indices = Vec::new();
    for z in 0..width - 1 {
        for x in 0..width - 1 {
            indices.extend([at(x, z), at(x + 1, z + 1), at(x + 1, z)]);
            indices.extend([at(x, z), at(x, z + 1), at(x + 1, z + 1)]);
        }
    }
    if skirted {
        for edge in 0..4 {
            let below = |along: usize| (width * width + edge * width + along) as u16;
            for along in 0..width - 1 {
                let ((x, z), (x1, z1)) =
                    (edge_corner(edge, along, width), edge_corner(edge, along + 1, width));
                let (top, next) = (at(x, z), at(x1, z1));
                indices.extend([top, below(along), next, next, below(along), below(along + 1)]);
            }
        }
    }
    indices
}

/// The most the surface of a tile drawn with every `step`th corner (its first corner at
/// column and row `from`) is from the surface with every corner, in metres: what the coarse
/// triangles make of each finest corner's height, against the height. The two surfaces are
/// flat between the finest corners, so the most is at one of them.
fn error(h: &dyn Fn(usize, usize) -> f32, from: (usize, usize), step: usize, last: usize) -> f64 {
    let mut most = 0.0_f64;
    let (x_end, z_end) = ((from.0 + TILE).min(last), (from.1 + TILE).min(last));
    for z in from.1..=z_end {
        for x in from.0..=x_end {
            // The coarse cell it is in, its far corners put on the ground's edge.
            let (cx, cz) = (from.0 + (x - from.0) / step * step, from.1 + (z - from.1) / step * step);
            let (cx1, cz1) = ((cx + step).min(last), (cz + step).min(last));
            let fraction = |at: usize, low: usize, high: usize| {
                if high > low {
                    (at - low) as f64 / (high - low) as f64
                } else {
                    0.0
                }
            };
            let (u, v) = (fraction(x, cx, cx1), fraction(z, cz, cz1));
            let corner = |x: usize, z: usize| f64::from(h(x, z));
            let (h00, h10, h01, h11) = (corner(cx, cz), corner(cx1, cz), corner(cx, cz1), corner(cx1, cz1));
            // Split from (cx, cz) to (cx1, cz1), as every cell is.
            let coarse = if u >= v {
                h00 + u * (h10 - h00) + v * (h11 - h10)
            } else {
                h00 + v * (h01 - h00) + u * (h11 - h01)
            };
            most = most.max((coarse - f64::from(h(x, z))).abs());
        }
    }
    most
}

/// How far the eye at `eye` is from the nearest of the box `around` (in a frame `rows` places
/// in the world): the box round its eight corners placed, 0 from inside it.
fn nearest(rows: &[[f64; 4]; 3], around: &[f64; 6], eye: [f64; 3]) -> f64 {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for corner in 0..8 {
        let local = [0, 1, 2].map(|k| around[k + if corner >> k & 1 == 1 { 3 } else { 0 }]);
        let world = rows.map(|row| row[0] * local[0] + row[1] * local[1] + row[2] * local[2] + row[3]);
        for k in 0..3 {
            (low[k], high[k]) = (low[k].min(world[k]), high[k].max(world[k]));
        }
    }
    let off: f64 = (0..3).map(|k| (low[k] - eye[k]).max(eye[k] - high[k]).max(0.0).powi(2)).sum();
    off.sqrt()
}

/// Whether any of the box `around` (in a frame `rows` places in the world) may be inside
/// the volume the matrix `clip` sees, depth reversed: false only when all eight of its
/// corners are outside one of its planes.
fn inside(clip: &[f64; 16], rows: &[[f64; 4]; 3], around: &[f64; 6]) -> bool {
    let mut outside = [true; 6];
    for corner in 0..8 {
        let local = [0, 1, 2].map(|k| around[k + if corner >> k & 1 == 1 { 3 } else { 0 }]);
        let world = rows.map(|row| row[0] * local[0] + row[1] * local[1] + row[2] * local[2] + row[3]);
        let seen: [f64; 4] = std::array::from_fn(|r| {
            clip[r] * world[0] + clip[4 + r] * world[1] + clip[8 + r] * world[2] + clip[12 + r]
        });
        let [x, y, z, w] = seen;
        let out = [x < -w, x > w, y < -w, y > w, z < 0.0, z > w];
        for (plane, out) in outside.iter_mut().zip(out) {
            *plane &= out;
        }
    }
    !outside.iter().any(|plane| *plane)
}

impl crate::Renderer {
    /// Keeps a ground as the mesh `Ground` parts call `name`: `side` by `side` heights,
    /// row by row from -z, over `size` metres across x and z, centred; two triangles a
    /// cell, split from the corner nearest -x and -z, as `frost_assets::Ground::at` and the
    /// physics split it, each corner's normal from its neighbours' heights. It is drawn in
    /// tiles of 64 cells, each only when it is in view.
    ///
    /// With `layers` (at most four), it is drawn in them (`mesh.wgsl`'s `ground_fragment`,
    /// the rule `frost_assets::Ground::weights` gives): each layer's picture is kept as a
    /// model's is, named after the ground. With none, in its `Ground.color`.
    pub fn set_ground(
        &mut self,
        name: &str,
        (side, size, heights): (u32, [f32; 2], &[f32]),
        layers: Vec<GroundLayer>,
    ) -> Result<(), GfxError> {
        let (mut tiled, around) = Tiled::of(side, size, heights);
        self.grounds.retain(|(known, _)| known != name);
        let mut look = Look::default();
        if !layers.is_empty() {
            let (mut tiles, mut numbers, mut kinds) = ([1.0; 4], [0.0; 6], 0u32);
            let count = layers.len().min(4);
            for (at, layer) in layers.into_iter().take(4).enumerate() {
                let picture = format!("{name}#{at}");
                self.set_model_picture(&picture, layer.width, layer.height, layer.levels)?;
                *[&mut look.base, &mut look.normal, &mut look.surface, &mut look.glow][at] = Some(picture);
                tiles[at] = layer.tile;
                if at > 0 {
                    (numbers[2 * (at - 1)], numbers[2 * (at - 1) + 1]) = (layer.from, layer.to);
                    kinds |= u32::from(layer.by_slope) << at;
                }
            }
            look.factors = [numbers[0], numbers[1], numbers[2], numbers[3]];
            look.glow_factor = [numbers[4], numbers[5], kinds as f32, count as f32];
            tiled.layers = Some(tiles);
        }
        self.set_model(name, vec![(around, look)]);
        self.grounds.push((name.to_owned(), tiled));
        Ok(())
    }

    /// How many ground tiles the last picture drew at each level, finest first.
    pub fn ground_tiles_drawn(&self) -> [u32; 3] {
        let mut drawn = [0; 3];
        for tile in self.draws.iter().filter_map(|draw| draw.tile).filter(|tile| tile.seen) {
            if let Some(count) = drawn.get_mut(tile.level as usize) {
                *count += 1;
            }
        }
        drawn
    }

    /// The bytes of every buffer the meshes on the device hold, grounds included: none
    /// before the first draw, or after the device changed.
    pub fn mesh_device_bytes(&self) -> u64 {
        self.on_device.iter().map(frost_gfx::Mesh::device_bytes).sum()
    }
}

/// The world's `Ground` parts' draws, each by the tiles of its ground in view, at the level
/// a picture `tall` pixels from top to bottom needs: grounds the renderer keeps by name
/// (`tiled`), on the device as the model `mesh_of` finds.
pub(crate) fn ground_draws(
    world: &World,
    ground: frost_core::ComponentId,
    (mesh_of, tiled): crate::meshes::Found<'_>,
    place_of: &dyn Fn(frost_core::Entity) -> Option<frost_core::Place>,
    (view, tall): (&View3, f64),
    draws: &mut Vec<(u32, u32, MeshDraw)>,
) {
    let grounds = world.column_str(ground, "file").expect(crate::meshes::DECLARED);
    let colors = world.column_i32(ground, "color").expect(crate::meshes::DECLARED);
    let mut tiles = Vec::new();
    for (entity, (file, color)) in world.entities(ground).zip(grounds.iter().zip(colors)) {
        let (Some(place), Some((mesh, _)), Some(tiled)) = (place_of(entity), mesh_of(file), tiled(file))
        else {
            continue;
        };
        let m = Mat4::of(&place);
        let rows = [0, 1, 2].map(|r| [m.0[r], m.0[4 + r], m.0[8 + r], m.0[12 + r]]);
        // In its picture layers, each tiled every `own[i]` metres, when it has them.
        let (material, own) = tiled
            .layers
            .map_or((frost_gfx::graph::GROUND_PLAIN, [0.0; 4]), |tiles| (frost_gfx::graph::GROUND, tiles));
        let color = frost_gfx::Color::rgb(*color as u32 & 0xff_ffff);
        let base = MeshDraw {
            mesh,
            rows,
            color,
            material,
            own,
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: frost_gfx::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
        };
        tiles.clear();
        tiled.draws(base, view, tall, &mut tiles);
        draws.extend(tiles.iter().map(|draw| (material << 24 | mesh, entity.index(), *draw)));
    }
}
