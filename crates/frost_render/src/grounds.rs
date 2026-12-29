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
//! corner of a coarser level is the finest level's corner there, with its normal). Past
//! those a ground of more than 1024 samples a side is kept in wider squares too, each level's twice as wide
//! as the one before with as many corners as a tile's coarsest (every 8th corner of 2 by 2
//! tiles, every 16th of 4 by 4, until one square holds the whole ground), so land far from
//! the eye costs a few triangles and a few draws however large it is. A square is drawn at
//! the coarsest level whose surface is nowhere further from the finest's than half a pixel
//! of the picture, seen from the eye at its nearest; a coarser one has a skirt, a strip
//! hanging from each edge (a metre; a wide square's by twice its own most distance more),
//! which hides a crack its neighbour drawn finer might leave. How many pixels, a project may
//! say (`[lods] ground`); with `[lods] shadows` the sun's maps draw a square as finely as
//! their own texels ask, not as the picture does; and what stands behind the hills is left
//! out of the picture (`hills.rs`).
//!
//! What is drawn is decided on the CPU in `f64`, from the view the picture is drawn with: it
//! moves no world value and no checksum.

use frost_core::{Mat4, World};
use frost_gfx::{GfxError, MeshData, MeshDraw, TileLevel, View3};

use crate::meshes::{GroundLayer, Look};

pub(crate) mod flowers;
pub(crate) mod grass;
mod hills;
mod seen;

/// Cells a side of a tile.
pub(crate) const TILE: usize = 64;

/// The levels a tile is kept at: the columns between two of its corners at each.
const STEPS: [usize; 3] = [1, 2, 4];

/// Corners a side of a tile's coarsest level, and of every wider square.
const COARSE: usize = TILE / 4 + 1;

/// The most cells a side of a ground drawn by its tiles alone, as every ground was while none
/// could be larger: only a larger one is kept in wider squares too, so no picture of a game
/// made before them moves (a flat floor as one square is lit a level of 255 apart in places).
const TILES_ALONE: usize = 1023;

/// How far a coarser tile's skirt hangs below its edges, in metres.
const SKIRT: f32 = 1.0;

/// How finely a project asks for its grounds to be drawn (`[lods] ground` and `shadows`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rule {
    /// How many pixels of the picture a coarser square's surface may be off the finest's.
    pub(crate) pixels: f64,
    /// Whether the sun's maps draw a square by their own texels, not as the picture does.
    pub(crate) by_map: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self { pixels: 0.5, by_map: false }
    }
}

/// One level of squares wider than a tile: `span` cells a side each, `across` of them a side.
#[derive(Debug)]
struct Wide {
    span: usize,
    across: usize,
    /// Each square's box, as a tile's (its skirt included).
    boxes: Vec<[f64; 6]>,
    /// Each square's most distance from the finest level's surface, in metres.
    errors: Vec<f64>,
}

/// A ground cut into tiles, as it goes to the device and as its tiles are culled.
#[derive(Debug)]
pub(crate) struct Tiled {
    /// Its levels, finest first: a tile's three, then each wider square's.
    pub(crate) levels: Vec<TileLevel>,
    /// Tiles a side.
    across: usize,
    /// Each tile's box in the ground's own frame (a skirt's metre below included): lowest x,
    /// y and z, then highest.
    boxes: Vec<[f64; 6]>,
    /// For each of a tile's levels, each tile's most distance from the finest level's
    /// surface, in metres.
    errors: [Vec<f64>; 3],
    /// The levels of squares wider than a tile, narrowest first; none for a ground one tile
    /// holds.
    wide: Vec<Wide>,
    /// The lowest height of each block of it, for what its hills hide.
    low: hills::Low,
    /// In its picture layers, each tiled every so many metres; None: in its colour.
    pub(crate) layers: Option<[f32; 4]>,
    /// In its painted layers: its draws' own four numbers (`PaintedGround::numbers`) and its
    /// atlases' names; None: it is not painted.
    pub(crate) painted: Option<([f32; 4], [String; 2])>,
    /// The distance between two corners along x and z, and half its size along x and z:
    /// the paint's `grid`, which the device works its corners' places out from.
    pub(crate) grid: [f32; 4],
    /// Its last column (and row).
    last: u32,
    /// Its heights, no finer than its far shade needs (`atmosphere/land.rs`).
    pub(crate) shape: std::sync::Arc<crate::atmosphere::land::Heights>,
    /// Its lowest and highest heights, in metres: a painted ground's field's (its grass
    /// reads its heights between them, `grass.rs`).
    pub(crate) heights: [f32; 2],
    /// A painted ground's tints as its draws say them: its two (`Painted::tints`, each as
    /// a number, never 0), and the layers they colour, a bit each; zeros: none. Then from where
    /// to where it comes to show what is grown on it (`scatter/grown/afar.rs`), 0: nowhere.
    pub(crate) tints: [f32; 4],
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
        // The squares of `span` cells with a corner every `step`, each hung with a skirt of
        // `skirt(its most distance)` metres (None: none), into a level; and those distances.
        let squares = |span: usize, step: usize, skirt: Option<&dyn Fn(f64) -> f32>| {
            let (width, across) = (span / step + 1, last.div_ceil(span));
            let corners = width * width + if skirt.is_some() { 4 * width } else { 0 };
            let mut level = TileLevel { corners: corners as u32, ..TileLevel::default() };
            level.packed.reserve(across * across * corners * 8);
            let mut errors = Vec::with_capacity(across * across);
            for tz in 0..across {
                for tx in 0..across {
                    let from = (tx * span, tz * span);
                    let place =
                        |i: usize, j: usize| ((from.0 + i * step).min(last), (from.1 + j * step).min(last));
                    // Its height and normal: the device works out its x and z (and so its
                    // uv, the ground's own x and z) by the same sums the one mesh's were.
                    for j in 0..width {
                        for i in 0..width {
                            let (x, z) = place(i, j);
                            level.push(h(x, z), normal(x, z));
                        }
                    }
                    let moved = if skirt.is_some() { error(&h, from, (step, span), last) } else { 0.0 };
                    if let Some(skirt) = skirt {
                        let down = skirt(moved);
                        for edge in 0..4 {
                            for along in 0..width {
                                let (i, j) = edge_corner(edge, along, width);
                                let (x, z) = place(i, j);
                                level.push(h(x, z) - down, normal(x, z));
                            }
                        }
                    }
                    errors.push(moved);
                }
            }
            level.indices = triangles(width, skirt.is_some());
            (level, errors)
        };
        let mut levels = Vec::with_capacity(STEPS.len());
        let mut errors: [Vec<f64>; 3] = Default::default();
        for (k, step) in STEPS.into_iter().enumerate() {
            // The finest level has no skirt: four edges of corners a metre down at the others.
            let skirt: Option<&dyn Fn(f64) -> f32> = if step > 1 { Some(&|_| SKIRT) } else { None };
            let (level, moved) = squares(TILE, step, skirt);
            levels.push(level);
            errors[k] = moved;
        }
        // Each tile's lowest and highest heights, then each wider square's from those.
        let mut spans = Vec::with_capacity(across * across);
        for tz in 0..across {
            for tx in 0..across {
                let (mut low, mut high) = (f32::MAX, f32::MIN);
                for z in tz * TILE..=(tz * TILE + TILE).min(last) {
                    for x in tx * TILE..=(tx * TILE + TILE).min(last) {
                        (low, high) = (low.min(h(x, z)), high.max(h(x, z)));
                    }
                }
                spans.push((low, high));
            }
        }
        let along = |x: usize| f64::from(x.min(last) as f32 * dx - size[0] / 2.0);
        let down = |z: usize| f64::from(z.min(last) as f32 * dz - size[1] / 2.0);
        // The box of the square of `span` cells at column `tx` and row `tz` of its level,
        // its skirt `skirt` metres down.
        let around = |span: usize, (tx, tz): (usize, usize), skirt: f32| {
            let tiles = span / TILE;
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for z in tz * tiles..((tz + 1) * tiles).min(across) {
                for x in tx * tiles..((tx + 1) * tiles).min(across) {
                    let (l, h) = spans[z * across + x];
                    (low, high) = (low.min(l), high.max(h));
                }
            }
            let (x0, z0, x1, z1) =
                (along(tx * span), down(tz * span), along((tx + 1) * span), down((tz + 1) * span));
            [x0, f64::from(low - skirt), z0, x1, f64::from(high), z1]
        };
        let boxes: Vec<[f64; 6]> =
            (0..across * across).map(|at| around(TILE, (at % across, at / across), SKIRT)).collect();
        let mut wide = Vec::new();
        let mut span = 2 * TILE;
        while last > TILES_ALONE && span / 2 < last {
            let hung = |moved: f64| SKIRT + 2.0 * moved as f32;
            let (level, errors) = squares(span, span / (COARSE - 1), Some(&hung));
            levels.push(level);
            let across = last.div_ceil(span);
            let boxes = (0..across * across)
                .map(|at| around(span, (at % across, at / across), hung(errors[at])))
                .collect();
            wide.push(Wide { span, across, boxes, errors });
            span *= 2;
        }
        let mut whole = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
        for around in &boxes {
            for k in 0..3 {
                whole[k] = whole[k].min(if k == 1 { around[1] + f64::from(SKIRT) } else { around[k] });
                whole[k + 3] = whole[k + 3].max(around[k + 3]);
            }
        }
        let corner = |k: usize| [whole[k] as f32, whole[k + 1] as f32, whole[k + 2] as f32];
        let around = MeshData { positions: vec![corner(0), corner(3)], ..MeshData::default() };
        let grid = [dx, dz, size[0] / 2.0, size[1] / 2.0];
        let tiled = Self {
            levels,
            across,
            boxes,
            errors,
            wide,
            low: hills::Low::of(last, dx.max(dz), h),
            layers: None,
            painted: None,
            grid,
            last: last as u32,
            shape: std::sync::Arc::new(crate::atmosphere::land::Heights::of(last, size, h)),
            heights: [0.0; 2],
            tints: [0.0; 4],
        };
        (tiled, around)
    }

    /// Its height at a column and a row of its samples, as the device has it.
    fn height(&self, column: usize, row: usize) -> f32 {
        let tile = |at: usize| (at / TILE).min(self.across - 1);
        let (i, j) = (tile(column), tile(row));
        let corner = (row - j * TILE) * (TILE + 1) + column - i * TILE;
        let at = ((j * self.across + i) * (TILE + 1) * (TILE + 1) + corner) * 8;
        let bytes = self.levels[0].packed.get(at..at + 4).and_then(|bytes| bytes.try_into().ok());
        bytes.map_or(0.0, f32::from_le_bytes)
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

/// The most the surface of a square of `span` cells drawn with every `step`th corner (its
/// first corner at column and row `from`) is from the surface with every corner, in metres:
/// what the coarse triangles make of each finest corner's height, against the height. The two
/// surfaces are flat between the finest corners, so the most is at one of them.
fn error(
    h: &dyn Fn(usize, usize) -> f32,
    from: (usize, usize),
    (step, span): (usize, usize),
    last: usize,
) -> f64 {
    let mut most = 0.0_f64;
    let (x_end, z_end) = ((from.0 + span).min(last), (from.1 + span).min(last));
    let fraction = |at: usize, low: usize, high: usize| {
        if high > low {
            (at - low) as f64 / (high - low) as f64
        } else {
            0.0
        }
    };
    let corner = |x: usize, z: usize| f64::from(h(x, z));
    // Coarse cell by coarse cell, its far corners put on the ground's edge.
    for cz in (from.1..z_end.max(from.1 + 1)).step_by(step) {
        for cx in (from.0..x_end.max(from.0 + 1)).step_by(step) {
            let (cx1, cz1) = ((cx + step).min(last), (cz + step).min(last));
            let (h00, h10, h01, h11) = (corner(cx, cz), corner(cx1, cz), corner(cx, cz1), corner(cx1, cz1));
            for z in cz..=cz1 {
                for x in cx..=cx1 {
                    let (u, v) = (fraction(x, cx, cx1), fraction(z, cz, cz1));
                    // Split from (cx, cz) to (cx1, cz1), as every cell is.
                    let coarse = if u >= v {
                        h00 + u * (h10 - h00) + v * (h11 - h10)
                    } else {
                        h00 + v * (h01 - h00) + u * (h11 - h01)
                    };
                    most = most.max((coarse - corner(x, z)).abs());
                }
            }
        }
    }
    most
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

    /// Keeps a painted ground (`frost_assets::ground::painted`) as [`Self::set_ground`]
    /// keeps a ground, drawn in its painted layers (`frost_gfx`'s `shaders/painted.wgsl`):
    /// its weights, field and layers' atlases kept as a model's pictures are, named after
    /// it; its tiles and its grass bind its own atlases (`frost_gfx::Paint::own`), so every
    /// painted ground of a frame is drawn in its own layers. A ground that is not painted is
    /// kept as it is.
    pub fn set_painted_ground(&mut self, name: &str, ground: &frost_assets::Ground) -> Result<(), GfxError> {
        let Some(painted) = &ground.painted else {
            return self.set_ground(name, (ground.side, ground.size, &ground.heights), Vec::new());
        };
        let (mut tiled, around) = Tiled::of(ground.side, ground.size, &ground.heights);
        self.grounds.retain(|(known, _)| known != name);
        let mut keep = |named: String, picture: &frost_assets::Texture| {
            let levels = std::iter::once(picture.rgba.clone()).chain(picture.mips.iter().cloned()).collect();
            self.set_model_picture(&named, picture.width, picture.height, levels).map(|()| named)
        };
        let mut look = Look::default();
        let slots = [&mut look.base, &mut look.normal, &mut look.surface, &mut look.glow];
        for (at, (picture, slot)) in painted.pictures(ground.side).iter().zip(slots).enumerate() {
            *slot = Some(keep(format!("{name}#weights{at}"), picture)?);
        }
        let (field, heights) = frost_assets::ground::painted::field(ground);
        look.occlusion = Some(keep(format!("{name}#field"), &field)?);
        tiled.heights = heights;
        let [colours, surfaces] = painted.atlases();
        let atlases =
            [keep(format!("{name}#colours"), &colours)?, keep(format!("{name}#surfaces"), &surfaces)?];
        let codes = painted.codes();
        look.factors = [codes[0], codes[1], codes[2], codes[3]];
        // No cutoff (its fourth): a painted ground is never masked.
        look.glow_factor = [codes[4], codes[5], codes[6], 0.0];
        // Its count of layers, and 32 times how many times as wide it is read from afar.
        let count = (painted.layers.len() as u32 + 32 * painted.wide) as f32;
        let numbers = [codes[7], painted.blend, painted.variation, count];
        tiled.painted = Some((numbers, atlases));
        if painted.tints != frost_assets::ground::painted::NO_TINTS {
            let [low, high, which] = painted.tints;
            tiled.tints = [low.max(1) as f32, high.max(1) as f32, which as f32, 0.0];
        }
        self.set_model(name, vec![(around, look)]);
        self.grounds.push((name.to_owned(), tiled));
        self.grow_anew();
        Ok(())
    }

    /// The ground files the world's `Ground` parts name, each once, in entity order.
    pub fn ground_names<'a>(&self, world: &'a World) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        let Some(solid) = &self.solid else { return names };
        for name in
            world.column_str(solid.ground, "file").expect(crate::meshes::DECLARED).iter().map(String::as_str)
        {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// A part of the model `name` on the device, painted with `paint`: a ground's as its
    /// tiles (its one part their box), a ground's grass's read with the ground's `grid`, any
    /// other as it is.
    pub(crate) fn part_on(
        &self,
        name: &str,
        (data, paint): (&MeshData, &frost_gfx::Paint<'_>),
        gfx: &mut frost_gfx::Gfx,
    ) -> Result<frost_gfx::Mesh, GfxError> {
        let ground =
            |name: &str| self.grounds.iter().find(|(known, _)| known == name).map(|(_, tiled)| tiled);
        // A ground's own grid, and a painted one's own atlases: its tiles' and its grass's.
        let own = |tiled: &Tiled| {
            let picture = |name: &String| self.named.get(name).and_then(|at| self.uploaded.get(*at as usize));
            let own =
                tiled.painted.as_ref().map_or([None; 2], |(_, names)| [0, 1].map(|at| picture(&names[at])));
            frost_gfx::Paint { grid: tiled.grid, own, ..*paint }
        };
        if let Some(tiled) = ground(name) {
            return gfx.tiled(&tiled.levels, &own(tiled));
        }
        match name.strip_suffix(grass::MODEL).and_then(ground) {
            Some(tiled) => gfx.mesh(data, &own(tiled)),
            None => gfx.mesh(data, paint),
        }
    }

    /// Whether a painted ground is kept: the device then makes its pipelines as the game
    /// loads (`frost_gfx::Warm::painted`).
    pub fn has_painted_ground(&self) -> bool {
        self.grounds.iter().any(|(_, tiled)| tiled.painted.is_some())
    }

    /// How many ground tiles the last picture drew at each level, finest first: a tile's
    /// three levels, then each level of wider squares the grounds have.
    pub fn ground_tiles_drawn(&self) -> Vec<u32> {
        let levels = self.grounds.iter().map(|(_, tiled)| tiled.levels.len()).max().unwrap_or(0);
        let mut drawn = vec![0; levels.max(3)];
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
/// a picture `tall` pixels from top to bottom needs, by the project's `rule`: grounds the
/// renderer keeps by name (`tiled`), on the device as the model `mesh_of` finds.
pub(crate) fn ground_draws(
    world: &World,
    ground: frost_core::ComponentId,
    (mesh_of, tiled): crate::meshes::Found<'_>,
    place_of: &dyn Fn(frost_core::Entity) -> Option<frost_core::Place>,
    (view, tall, rule): (&View3, f64, Rule),
    draws: &mut Vec<(u32, u32, MeshDraw)>,
) {
    let grounds = world.column_str(ground, "file").expect(crate::meshes::DECLARED);
    let colors = world.column_i32(ground, "color").expect(crate::meshes::DECLARED);
    let mut lie = Vec::new();
    for (entity, (file, color)) in world.entities(ground).zip(grounds.iter().zip(colors)) {
        let (Some(place), Some((mesh, _)), Some(tiled)) = (place_of(entity), mesh_of(file), tiled(file))
        else {
            continue;
        };
        let m = Mat4::of(&place);
        let rows = [0, 1, 2].map(|r| [m.0[r], m.0[4 + r], m.0[8 + r], m.0[12 + r]]);
        lie.push((entity, tiled, mesh, color, rows));
    }
    let lying: Vec<_> = lie.iter().filter_map(|(_, tiled, .., rows)| hills::Lying::of(tiled, rows)).collect();
    // A coarser square may stand as far under the finest's as the rule lets it: twice that.
    let pixels = tall * seen::lens(&view.clip.map(f64::from))[1] / 2.0;
    let hills = (pixels > 0.0).then(|| hills::Hills::of(&lying, view, 2.0 * rule.pixels / pixels)).flatten();
    let mut tiles = Vec::new();
    for (entity, tiled, mesh, color, rows) in lie {
        // In its painted layers; else in its picture layers, each tiled every `own[i]`
        // metres, when it has them.
        let (material, own) = match (&tiled.painted, tiled.layers) {
            (Some((numbers, _)), _) => (frost_gfx::graph::PAINTED, *numbers),
            (None, Some(tiles)) => (frost_gfx::graph::GROUND, tiles),
            (None, None) => (frost_gfx::graph::GROUND_PLAIN, [0.0; 4]),
        };
        let color = frost_gfx::Color::rgb(color as u32 & 0xff_ffff);
        let base = MeshDraw {
            mesh,
            rows,
            color,
            material,
            own,
            look: MeshDraw::MODEL_S,
            // A painted ground's tints (`painted.wgsl` reads them; no other ground has any).
            emission: tiled.tints,
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: frost_gfx::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        };
        tiles.clear();
        tiled.draws(base, (view, hills.as_ref()), tall, rule, &mut tiles);
        draws.extend(tiles.iter().map(|draw| (material << 24 | mesh, entity.index(), *draw)));
    }
}
