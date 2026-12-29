//! Levels of detail and the far cut, the picture's alone: a model `x.glb` with `x.lod1.glb`
//! and `x.lod2.glb` beside it is drawn by the level its thing's size in the picture asks
//! for (the project's `[lods] sizes`: the part of the picture's height, by the longest side
//! of its box, below which level 1, then level 2, is drawn), and a thing past its far cut
//! (`Mesh.far`, else `[lods] far`; 0 none) is not drawn at all, nor in a shadow.
//!
//! Nothing pops, and nothing stays half way: in the pictures that follow one another a thing goes
//! from one level to another, or out at its cut, in a quarter of a second, the two drawn through a
//! screen door (`frost_gfx`'s `shaders/screen.wgsl`) that keeps for each its share of the pixels.
//! It goes once its size is past the size by a band (`[lods] band` of it either way, [`BAND`]
//! unless said), so an eye that wavers there changes nothing (`lods/pace.rs`). A picture read back
//! (a shot of `frost run`, a `frame.capture {step}`) has each thing whole, by its size alone: it is the
//! same whatever pictures came before it. Shadows and the distance pass draw what the picture
//! draws whole (both levels of a change), so no hole of the door shows in them. A thing under
//! another (`Parent`) goes with the farthest of what it is under, so a sword stays in its far
//! figure's hand. The world is not read for any of it but places, and nothing of it is written:
//! checksums do not move, and every backend draws the same.

use frost_core::{Entity, World};
use frost_gfx::{MeshDraw, View3};

use crate::Renderer;

/// How far past a size, as a part of it, a thing's own is before it goes to that size's other
/// level, unless the project says (`[lods] band`): a tenth.
pub const BAND: f32 = 0.10;

/// The level under every size, a model's far pictures (`far.rs`).
pub(crate) const FAR: usize = 3;

/// What the renderer keeps of levels: the project's sizes and far cut, each model's levels
/// by name, and what the last picture drew of each thing.
#[derive(Debug)]
pub(crate) struct Lods {
    sizes: [f32; 2],
    far: f32,
    band: f32,
    /// Whether a shadow map draws a scatter's place at the level its size in that map
    /// asks for (`[lods] shadows`).
    pub(crate) shadows: bool,
    /// How many pixels a ground's coarser square may be off its finest (`[lods] ground`).
    pub(crate) ground: f64,
    /// A model's file, and its levels 1 and 2 by the names their models were kept by.
    pub(crate) levels: Vec<(String, [String; 2])>,
    /// By thing's slot: the level drawn (its model's place) and its door, and the second
    /// drawn as it changes (or none); what `frame.at` says is drawn at a pixel.
    pub(crate) cache: cache::Cache,
    /// How far the pictures have come, by which a change of level goes on.
    pub(crate) pace: pace::Pace,
    pub(crate) table: Option<Vec<Model>>,
    /// The models drawn from pictures far off (`far.rs`).
    pub(crate) fars: crate::far::Fars,
    /// The box round each model's corners, by its place: kept while models are only added.
    pub(crate) boxes: Vec<([f32; 3], [f32; 3])>,
}

impl Default for Lods {
    fn default() -> Self {
        Self {
            sizes: [0.25, 0.08],
            far: 0.0,
            band: BAND,
            shadows: false,
            ground: crate::grounds::Rule::default().pixels,
            levels: Vec::new(),
            cache: cache::Cache::default(),
            pace: pace::Pace::default(),
            table: None,
            fars: Default::default(),
            boxes: Vec::new(),
        }
    }
}

/// One model as `apply` reads it: its meshes on the device (first, how many) and its place
/// among the renderer's at each level, and its box at rest.
#[derive(Debug)]
pub(crate) struct Model {
    ranges: [(u32, u32); 3],
    places: [usize; 3],
    /// Its far pictures as one place of them (`far.rs`): its mesh on the device, its place
    /// among the renderer's, and the part of the picture's height it is drawn under.
    far: Option<(u32, usize, f32)>,
    low: [f32; 3],
    high: [f32; 3],
    /// Each of its parts' material's name, which a `Tints` entry names it by.
    materials: Vec<Option<String>>,
}

impl Model {
    /// A model whose box is `low` to `high`, with these meshes on the device at its three
    /// levels.
    #[cfg(test)]
    pub(crate) fn of(ranges: [(u32, u32); 3], low: [f32; 3], high: [f32; 3]) -> Self {
        Self { ranges, places: [0, 1, 2], far: None, low, high, materials: Vec::new() }
    }

    /// The longest side of its box at rest, in metres.
    pub(crate) fn long(&self) -> f32 {
        (0..3).map(|a| self.high[a] - self.low[a]).fold(0.0, f32::max)
    }

    /// The meshes level `level` is drawn from, the model at `place` among the renderer's.
    fn drawn(&self, place: usize) -> (usize, (u32, u32)) {
        match self.far.filter(|(_, far, _)| *far == place) {
            Some((mesh, ..)) => (FAR, (mesh, 1)),
            None => {
                let level = self.places.iter().position(|known| *known == place).unwrap_or(0);
                (level, self.ranges[level])
            }
        }
    }

    /// The longest side of its box at rest as `rows` place it, in metres.
    pub(crate) fn longest(&self, rows: &[[f32; 4]; 3]) -> f32 {
        let along = |a: usize| rows.iter().map(|row| row[a] * row[a]).sum::<f32>().sqrt();
        (0..3).map(|a| along(a) * (self.high[a] - self.low[a])).fold(0.0, f32::max)
    }

    /// A ball round its box as `rows` place it, about the box's middle.
    pub(crate) fn round(&self, rows: &[[f32; 4]; 3]) -> ([f32; 3], f32) {
        let middle: [f32; 3] = std::array::from_fn(|a| (self.low[a] + self.high[a]) / 2.0);
        let along = |a: usize| rows.iter().map(|row| row[a] * row[a]).sum::<f32>().sqrt();
        let reach = (0..3).map(|a| along(a) * (self.high[a] - self.low[a])).sum::<f32>() / 2.0;
        (rows.map(|r| r[0] * middle[0] + r[1] * middle[1] + r[2] * middle[2] + r[3]), reach)
    }

    /// Its size in the picture seen through `clip`, a part of the picture's height: its longest
    /// side as if it stood upright where its middle, `centre`, is. So a gun held level or a cat
    /// asleep is as large as one on its end, and nothing changes level by turning or by the eye
    /// looking down on it. 1 beside or behind the eye.
    pub(crate) fn share(&self, rows: &[[f32; 4]; 3], centre: [f32; 3], clip: &[f32; 16]) -> f32 {
        let row = |r: usize| [clip[r], clip[4 + r], clip[8 + r]];
        let depth = (0..3).map(|a| row(3)[a] * centre[a]).sum::<f32>() + clip[15];
        if depth <= 0.0 {
            return 1.0;
        }
        let up = row(1).iter().map(|c| c * c).sum::<f32>().sqrt();
        self.longest(rows) * up / depth / 2.0
    }

    /// The first of its levels that is the model `level` is; [`FAR`] is itself.
    pub(crate) fn same(&self, level: usize) -> usize {
        let place = self.places.get(level);
        place.and_then(|place| self.places.iter().position(|known| known == place)).unwrap_or(level)
    }

    /// Its meshes on the device at `level` (0, 1 or 2): the first and how many.
    pub(crate) fn range(&self, level: usize) -> (u32, u32) {
        self.ranges[level.min(2)]
    }

    /// Its box at rest: its least corner and its most.
    #[cfg(feature = "fur")]
    pub(crate) fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        (self.low, self.high)
    }

    /// The ball round its box at rest: its middle and how far a corner is from it.
    #[cfg(feature = "fur")]
    pub(crate) fn ball(&self) -> ([f32; 3], f32) {
        let middle = std::array::from_fn(|a| (self.low[a] + self.high[a]) / 2.0);
        let half = (0..3).map(|a| (self.high[a] - self.low[a]).powi(2)).sum::<f32>().sqrt() / 2.0;
        (middle, half)
    }

    /// How far from its origin its box reaches, at rest.
    pub(crate) fn reach(&self) -> f32 {
        (0..3).map(|a| self.low[a].abs().max(self.high[a].abs()).powi(2)).sum::<f32>().sqrt()
    }

    /// Its box made that of `positions` again: a mesh a script wrote over.
    pub(crate) fn fit(&mut self, (low, high): ([f32; 3], [f32; 3])) {
        (self.low, self.high) = (low, high);
    }
}

/// The box round `corners`: at the middle and of no size for none.
pub(crate) fn around<'a>(corners: impl IntoIterator<Item = &'a [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in corners {
        for axis in 0..3 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    if low[0] > high[0] {
        return ([0.0; 3], [0.0; 3]);
    }
    (low, high)
}

impl Renderer {
    /// Draws a model's level 1 and level 2 below these parts of the picture's height
    /// (`[lods] sizes`), a thing going from one to the next once its size is past the size by
    /// `band` (`[lods] band`), and nothing past `far` metres from the eye (`[lods] far`; 0: no cut).
    pub fn set_lods(&mut self, sizes: [f32; 2], far: f32, band: f32) {
        self.lods.cache.forget();
        (self.lods.sizes, self.lods.far, self.lods.band) = (sizes, far.max(0.0), band.clamp(0.0, 0.45));
        // What grows is thinned to its budget by these sizes.
        self.grow_anew();
    }

    /// Whether each of the sun's shadow maps draws a scatter's place at the level its height
    /// as a part of that map's asks for, by `sizes`, in place of the picture's level
    /// (`[lods] shadows`): a tree beside the eye is then its lowest level in a far cascade.
    /// And whether they draw a ground's squares as finely as their texels ask (`grounds.rs`).
    pub fn set_shadow_levels(&mut self, by_map: bool) {
        self.lods.shadows = by_map;
    }

    /// Draws a ground's squares coarser where that moves their surface less than `pixels` of
    /// the picture (`[lods] ground`; half a pixel unless said).
    pub fn set_ground_pixels(&mut self, pixels: f32) {
        self.lods.ground = f64::from(pixels);
    }

    /// The models drawn in place of the one `file` names, at levels 1 and 2, by the names
    /// they were kept by ([`Self::set_model`]); a level with none is drawn by the nearest
    /// present: the coarser where there is one, else the finer. With neither, by `file` alone.
    pub fn set_levels(&mut self, file: &str, levels: [Option<String>; 2]) {
        self.lods.table = None;
        self.lods.cache.forget();
        self.lods.levels.retain(|(known, _)| known != file);
        let [one, two] = levels;
        if let (Some(one), Some(two)) = (one.clone().or(two.clone()), two.or(one)) {
            self.lods.levels.push((file.to_owned(), [one, two]));
        }
        self.grow_anew();
    }

    /// The model drawn at the pixel `at` (from the target's top left) of the thing `entity`
    /// in the last picture, and its level: the level whose screen door keeps that pixel.
    /// None for a thing drawn at its one level or not drawn.
    pub fn level_at(&self, entity: Entity, at: (u32, u32)) -> Option<(usize, u8)> {
        let [(first, door), (second, _)] = self.lods.cache.drawn(entity)?;
        let keeps = frost_gfx::door_keeps(at, door);
        let place = if keeps || second == usize::MAX { first } else { second };
        Some((place, self.level_of(place)))
    }

    /// The model `file` is drawn as at its last level: itself, where it has one.
    pub(crate) fn last_level<'a>(&'a self, file: &'a str) -> &'a str {
        let levels = self.lods.levels.iter().find(|(known, _)| known == file);
        levels.map_or(file, |(_, [_, last])| last)
    }

    /// The level (0, 1 or 2) the model at `place` is drawn as, of the first model it is a level of.
    fn level_of(&self, place: usize) -> u8 {
        let name = self.model_called(place).unwrap_or_default();
        let found =
            self.lods.levels.iter().find_map(|(_, levels)| levels.iter().position(|level| level == name));
        found.map_or(0, |at| at as u8 + 1)
    }

    /// Every model on the device with its levels and box, for [`apply`].
    pub(crate) fn level_table(&mut self) -> Vec<Model> {
        for (_, parts) in &self.meshes[self.lods.boxes.len().min(self.meshes.len())..] {
            self.lods.boxes.push(around(parts.iter().flat_map(|(data, _)| &data.positions)));
        }
        let mut firsts = Vec::with_capacity(self.meshes.len());
        let mut count = 0;
        for (_, parts) in &self.meshes {
            firsts.push((count, parts.len() as u32));
            count += parts.len() as u32;
        }
        let place_of = |name: &str| self.meshes.iter().position(|(known, _)| known == name);
        let mut table = Vec::with_capacity(self.meshes.len());
        for (place, (name, parts)) in self.meshes.iter().enumerate() {
            let levels = self.lods.levels.iter().find(|(file, _)| file == name).map(|(_, levels)| levels);
            let at = |level: Option<&String>| level.and_then(|name| place_of(name)).unwrap_or(place);
            let places = [place, at(levels.map(|l| &l[0])), at(levels.map(|l| &l[1]))];
            let (low, high) = self.lods.boxes[place];
            let materials =
                parts.iter().map(|(_, look)| look.material.as_ref().map(|(_, name)| name.clone())).collect();
            let size = self.far_of(name);
            let far = self.far_shape(name).filter(|_| size > 0.0);
            let far = far.and_then(|_| place_of(&crate::far::far_level(name)));
            let far = far.map(|at| (firsts[at].0, at, size));
            table.push(Model { ranges: places.map(|at| firsts[at]), places, far, low, high, materials });
        }
        table
    }

    /// Whether the thing `entity`, `away` metres from the eye, is drawn no more: past its far cut
    /// (its `Mesh.far`, else the project's `[lods] far`; 0: it has none), and gone out there.
    pub fn is_cut(&self, world: &World, entity: Entity, away: f32) -> bool {
        let own = self.solid.as_ref().and_then(|solid| {
            let row = world.row(entity, solid.mesh)?;
            world.column_f32(solid.mesh, "far")?.get(row).filter(|far| *far > 0.0)
        });
        let far = own.unwrap_or(self.lods.far);
        far > 0.0 && away >= far && self.lods.cache.drawn(entity).is_none()
    }

    /// Whether any model has levels or the project cuts far things: the pictures of such a
    /// game change things through a screen door.
    pub fn has_lods(&self) -> bool {
        !self.lods.levels.is_empty()
            || self.lods.far > 0.0
            || (self.lods.fars.size > 0.0 && self.far_models().next().is_some())
    }
}

/// What `build` hands [`apply`]: the models with their levels, the sizes and far cut, and
/// where to keep what each thing was drawn as.
pub(crate) type Levels<'a> = (&'a [Model], ([f32; 2], f32, f32), &'a mut cache::Cache);

impl Lods {
    /// The models `file` is drawn by, the finest first: itself, and its levels when it has any.
    pub(crate) fn levels_named<'a>(&'a self, file: &'a str) -> Vec<&'a str> {
        let levels = self.levels.iter().find(|(known, _)| known == file).map(|(_, levels)| levels);
        std::iter::once(file).chain(levels.into_iter().flatten().map(String::as_str)).collect()
    }

    /// The sizes and the far cut.
    pub(crate) fn rule(&self) -> ([f32; 2], f32, f32) {
        (self.sizes, self.far, self.band)
    }
}

/// The levels `model` may be drawn at at this `size` in the picture: the finest it stays at when it is
/// at it, the one the size alone asks for, and the coarsest it stays at. Within `band` of one of
/// `sizes`, or of the size its far pictures stand for it under (`far`; 0: never), both that
/// size's levels are.
pub(crate) fn asked(model: &Model, size: f32, ((sizes, band), far): (([f32; 2], f32), f32)) -> [usize; 3] {
    let level = |size: f32| match size < far {
        true => FAR,
        false => model.same(sizes.iter().filter(|under| size < **under).count()),
    };
    [level(size / (1.0 - band)), level(size), level(size / (1.0 + band))]
}

/// What is drawn of a thing that shows its `finer` and its `coarser` level, `share` of its pixels the
/// finer ([`pace::Turn::shown`]): each with its door (0: whole), nothing of what is past its cut.
/// The door of a model with `far` pictures is strewn (`impostor::GRAIN`).
pub(crate) fn doors((finer, coarser, share): (usize, usize, f32), far: bool) -> [Option<(usize, f32)>; 2] {
    let drawn = |level: usize, door: f32| (level != pace::GONE).then_some((level, door));
    let door = if far { frost_gfx::impostor::GRAIN + share } else { share };
    match finer == coarser {
        true => [drawn(finer, 0.0), None],
        false => [drawn(finer, door), drawn(coarser, -door)],
    }
}

/// What one thing is drawn as: its level, through a door, and a second level as it changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    first: (usize, f32),
    second: Option<(usize, f32)>,
}

/// One mesh the frame draws: the record it is drawn from, by its place in the list
/// `build` made, and what its level has in place of the record's own. A record is copied
/// once, when the frame's draws are put in order, and never by a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub(crate) at: u32,
    pub(crate) mesh: u32,
    pub(crate) color: frost_gfx::Color,
    pub(crate) dither: f32,
    /// It is its model's far pictures, drawn as such (`MeshDraw::impostors`).
    pub(crate) far: bool,
    /// What it is ordered by: its key, its thing's slot, and whether it is seen through.
    pub(crate) key: u32,
    pub(crate) slot: u32,
    pub(crate) through: bool,
}

/// Whether a mesh on the device is blended by its own paint.
pub(crate) type Blended<'a> = &'a (dyn Fn(u32) -> bool + Sync);

impl Part {
    /// The record at `at` as it is.
    pub(crate) fn whole(at: usize, (key, slot, draw): &(u32, u32, MeshDraw), blended: Blended<'_>) -> Self {
        let (key, slot, through) = (*key, *slot, through(draw, draw.mesh, blended));
        let (at, far) = (at as u32, draw.impostors);
        Self { at, mesh: draw.mesh, color: draw.color, dither: draw.dither, far, key, slot, through }
    }

    /// What is drawn of it, as `meshes/order.rs` puts it together.
    #[cfg(test)]
    pub(crate) fn draw(&self, (_, _, draw): &(u32, u32, MeshDraw)) -> MeshDraw {
        MeshDraw { mesh: self.mesh, color: self.color, dither: self.dither, ..*draw }
    }
}

/// Whether `mesh` drawn as `draw` is seen through: by its opacity, its look or its paint.
fn through(draw: &MeshDraw, mesh: u32, blended: Blended<'_>) -> bool {
    draw.look[3] < 1.0 || draw.look[2] > 0.5 || (blended(mesh) && draw.look[2] > -0.5)
}

pub(crate) mod cache;
pub(crate) mod pace;

/// The `Mesh` component and each thing's own far cut, whether nothing was rebuilt and
/// whether what was kept its places in the list, and the changes since the last frame: every
/// one, and those of a surface (all but a place).
pub(crate) type Things<'a> = (
    frost_core::ComponentId,
    Option<frost_core::Rows<'a, f32>>,
    (bool, bool),
    [&'a crate::changes::Changes; 2],
);

/// The frame things are drawn in: what it is seen through, how far the pictures have come, and which
/// meshes are blended.
pub(crate) type Frame<'a> = (&'a View3, &'a pace::Turn, Blended<'a>);

/// What is drawn of `draws` once each thing's level is chosen, as the cache keeps it, and
/// whether any of it differs from the last frame's. Its records from the number beside
/// it on (a scatter's places, whose levels are chosen already) are drawn as they came.
pub(crate) fn apply<'a>(
    world: &World,
    mesh: Things<'_>,
    (table, rule, cache): Levels<'a>,
    frame: Frame<'_>,
    draws: (&[(u32, u32, MeshDraw)], usize),
) -> (bool, &'a [Part]) {
    cache.apply(world, mesh, table, rule, frame, draws)
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_gfx::Color;

    /// A gun a metre long and a tenth high, six metres off: as large in the picture lying,
    /// turned to its end or seen from above, half that at twice the way, and twice that
    /// at twice the scale. Behind the eye it is drawn whole.
    #[test]
    fn a_long_low_thing_is_as_large_however_it_lies() {
        let gun = Model::of([(0, 1); 3], [-0.5, -0.05, -0.05], [0.5, 0.05, 0.05]);
        let view = View3 {
            clip: frost_core::Mat4::seen(
                &frost_core::Place::ORIGIN,
                frost_core::Mat4::lens(50.0, 16.0 / 9.0, 0.1, 0.0),
            )
            .0,
            ..View3::default()
        };
        let lying = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -6.0]];
        let on_end = [[0.0, -1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, -6.0]];
        let pointed = [[0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [-1.0, 0.0, 0.0, -6.0]];
        let share = |rows: [[f32; 4]; 3], z: f32| gun.share(&rows, [0.0, 0.0, z], &view.clip);
        // A metre at six, through a lens of 50 degrees: 1 / (2 * 6 * tan 25).
        let size = 1.0 / (12.0 * 25.0_f32.to_radians().tan());
        for rows in [lying, on_end, pointed] {
            assert!((share(rows, -6.0) - size).abs() < 1e-5, "{}", share(rows, -6.0));
        }
        assert!((share(lying, -12.0) - size / 2.0).abs() < 1e-5);
        let twice = lying.map(|row| [row[0] * 2.0, row[1] * 2.0, row[2] * 2.0, row[3]]);
        assert!((share(twice, -6.0) - size * 2.0).abs() < 1e-5);
        assert_eq!(share(lying, 1.0), 1.0, "behind the eye");
    }

    /// A model at level 0 whose parts are `body` then `seal`, and its level 1 with them the
    /// other way round: a thing tinted on its seal keeps the seal's colour at level 1, and
    /// its seal alone, of clear wax, is seen through.
    #[test]
    fn a_part_s_own_colour_and_blend_follow_its_material_to_another_level() {
        let name = |text: &str| Some(text.to_owned());
        let model = |ranges: [(u32, u32); 3], materials: Vec<Option<String>>| Model {
            ranges,
            places: [0, 1, 1],
            far: None,
            low: [-0.5, 0.0, -0.5],
            high: [0.5, 1.0, 0.5],
            materials,
        };
        let table = [
            model([(0, 2), (2, 2), (2, 2)], vec![name("body"), name("seal")]),
            model([(2, 2), (2, 2), (2, 2)], vec![name("seal"), name("body")]),
        ];
        let draw = |mesh: u32, color: u32| MeshDraw {
            mesh,
            rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -30.0]],
            color: Color::rgb(color),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: frost_gfx::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        };
        // Body white, seal red, as `build` made them at level 0; far enough for level 1.
        let mut source = vec![(0, 7, draw(0, 0xffffff)), (1, 7, draw(1, 0xff2020))];
        source[1].2.look[2] = MeshDraw::BLEND;
        let view = View3 {
            clip: frost_core::Mat4::seen(
                &frost_core::Place::ORIGIN,
                frost_core::Mat4::lens(50.0, 1.0, 0.1, 0.0),
            )
            .0,
            ..View3::default()
        };
        let mut drawn = cache::Cache::default();
        let mut world = World::new();
        let mesh =
            world.declare(frost_core::Schema::new("Mesh").field("far", frost_core::Value::F32(0.0))).unwrap();
        let mut changes = crate::changes::Changes::default();
        changes.read(&world, &["Mesh"]);
        let (_, parts) = apply(
            &world,
            (mesh, None, (false, false), [&changes; 2]),
            (&table, ([0.25, 0.01], 0.0, 0.0), &mut drawn),
            (&view, &pace::Pace::default().turn(view.clip, 0.0), &|_| false),
            (&source, source.len()),
        );
        assert_eq!(parts.iter().map(|part| part.through).collect::<Vec<_>>(), [true, false]);
        let colours: Vec<(u32, u32, f32)> = parts
            .iter()
            .map(|part| part.draw(&source[part.at as usize]))
            .map(|draw| {
                (
                    draw.mesh,
                    u32::from(draw.color.r) << 16 | u32::from(draw.color.g) << 8 | u32::from(draw.color.b),
                    draw.look[2],
                )
            })
            .collect();
        assert_eq!(colours, [(2, 0xff2020, 1.0), (3, 0xffffff, 0.0)], "level 1's first part is its seal");
    }
}

#[cfg(test)]
mod cache_tests;

#[cfg(test)]
mod reference;
