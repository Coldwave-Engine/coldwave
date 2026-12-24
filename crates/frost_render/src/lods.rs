//! Levels of detail and the far cut, the picture's alone: a model `x.glb` with `x.lod1.glb`
//! and `x.lod2.glb` beside it is drawn by the level its thing's size in the picture asks
//! for (the project's `[lods] sizes`: the part of the picture's height, by the longest side
//! of its box, below which level 1, then level 2, is drawn), and a thing past its far cut (`Mesh.far`, else `[lods] far`; 0
//! none) is not drawn at all, nor in a shadow.
//!
//! Nothing pops and no picture depends on the history of earlier pictures: within a band round each
//! size (`[lods] band` of it either way, [`BAND`] unless said) the two levels are both drawn, each through a screen door
//! (`frost_gfx`'s `shaders/screen.wgsl`) that keeps its share of the pixels, the finer more as
//! the thing grows; over the last `FADE` of the far cut a thing fades out through the same
//! door. A picture is the same whatever pictures came before it (a shot of `frost run`, a
//! `frame.capture {step}`, a live frame), on every backend. Shadows and the distance pass
//! draw what the picture draws whole (both levels in a band), so no hole of the door shows
//! in them. A thing under another (`Parent`) is cut and faded with the farthest of what it
//! is under, so a sword stays in its far figure's hand. The world is not read for any of
//! it but places, and nothing of it is written: checksums do not move.

use frost_core::{Entity, World};
use frost_gfx::{MeshDraw, View3};

use crate::Renderer;

/// How far either way of a size the two levels are both drawn, as a part of the size,
/// unless the project says (`[lods] band`): a tenth, so a thing walked past at 6 m/s is
/// two levels for about 15 frames at a size of 0.3.
pub const BAND: f32 = 0.10;

/// The level under every size, a model's far pictures (`far.rs`).
pub(crate) const FAR: usize = 3;

/// The last part of the far cut over which a thing fades out.
pub const FADE: f32 = 0.10;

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
    /// A model's file, and its levels 1 and 2 by the names their models were kept by.
    levels: Vec<(String, [String; 2])>,
    /// By thing's slot: the level drawn (its model's place) and its door, and the second
    /// drawn in a band (or none); what `frame.at` says is drawn at a pixel.
    pub(crate) cache: cache::Cache,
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
            levels: Vec::new(),
            cache: cache::Cache::default(),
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

    /// Its size in the picture, a part of the picture's height: its longest side as if it
    /// stood upright where its middle, `centre`, is. So a gun held level or a cat asleep is
    /// as large as one on its end, and nothing changes level by turning or by the eye
    /// looking down on it. 1 beside or behind the eye.
    pub(crate) fn share(&self, rows: &[[f32; 4]; 3], centre: [f32; 3], view: &View3) -> f32 {
        let row = |r: usize| [view.clip[r], view.clip[4 + r], view.clip[8 + r]];
        let depth = (0..3).map(|a| row(3)[a] * centre[a]).sum::<f32>() + view.clip[15];
        if depth <= 0.0 {
            return 1.0;
        }
        let up = row(1).iter().map(|c| c * c).sum::<f32>().sqrt();
        self.longest(rows) * up / depth / 2.0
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
    /// (`[lods] sizes`), both through a screen door within `band` of each size either way
    /// (`[lods] band`), and nothing past `far` metres from the eye (`[lods] far`; 0: no cut).
    pub fn set_lods(&mut self, sizes: [f32; 2], far: f32, band: f32) {
        self.lods.cache.forget();
        (self.lods.sizes, self.lods.far, self.lods.band) = (sizes, far.max(0.0), band.clamp(0.0, 0.45));
    }

    /// Whether each of the sun's shadow maps draws a scatter's place at the level its height
    /// as a part of that map's asks for, by `sizes`, in place of the picture's level
    /// (`[lods] shadows`): a tree beside the eye is then its lowest level in a far cascade.
    pub fn set_shadow_levels(&mut self, by_map: bool) {
        self.lods.shadows = by_map;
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
            let size = self.far_size(name, "", None);
            let far = self.far_shape(name).filter(|_| size > 0.0);
            let far = far.and_then(|_| place_of(&crate::far::far_level(name)));
            let far = far.map(|at| (firsts[at].0, at, size));
            table.push(Model { ranges: places.map(|at| firsts[at]), places, far, low, high, materials });
        }
        table
    }

    /// How far from the eye the thing `entity` is drawn, in metres: its `Mesh.far`, else
    /// the project's `[lods] far`; 0 for no end.
    pub fn far_cut(&self, world: &World, entity: Entity) -> f32 {
        let own = self.solid.as_ref().and_then(|solid| {
            let row = world.row(entity, solid.mesh)?;
            world.column_f32(solid.mesh, "far")?.get(row).filter(|far| *far > 0.0)
        });
        own.unwrap_or(self.lods.far)
    }

    /// Whether any model has levels or the project cuts far things: the pictures of such a
    /// game fade things through a screen door.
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
    /// The sizes and the far cut.
    pub(crate) fn rule(&self) -> ([f32; 2], f32, f32) {
        (self.sizes, self.far, self.band)
    }
}

/// The levels `model` placed by `rows` is drawn at in `view`, each (0, 1, 2 or [`FAR`], under
/// `size_far` of the picture's height, 0: never) with its door (0: whole): one, or two within a
/// band of a size. The things' own rule ([`apply`]), for what is drawn and is no thing: a
/// scatter's place.
pub(crate) fn levels_of(
    model: &Model,
    rows: [[f32; 4]; 3],
    ((sizes, band), size_far): (([f32; 2], f32), f32),
    view: &View3,
) -> [Option<(usize, f32)>; 2] {
    let (_, level, share) = cache::own(model, rows, (0.0, size_far), (sizes, band), view);
    // Where two levels are one model, once, whole.
    let same = |a: usize, b: usize| b < FAR && model.places[a] == model.places[b];
    let first = |level: usize| if level < FAR { model.drawn(model.places[level]).0 } else { level };
    match cache::pair(share) {
        Some((finer, coarser, _)) if same(finer, coarser) => [Some((first(finer), 0.0)), None],
        Some((finer, coarser, share)) => {
            let door = cache::door(share, size_far > 0.0);
            [Some((first(finer), door)), Some((first(coarser), -door))]
        }
        None => [Some((first(level), 0.0)), None],
    }
}

/// What one thing is drawn as: its level, through a door, and a second level in a band.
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

/// The `Mesh` component and each thing's own far cut, whether nothing was rebuilt and
/// whether what was kept its places in the list, and the changes since the last frame: every
/// one, and those of a surface (all but a place).
pub(crate) type Things<'a> = (
    frost_core::ComponentId,
    Option<frost_core::Rows<'a, f32>>,
    (bool, bool),
    [&'a crate::changes::Changes; 2],
);

/// What is drawn of `draws` once each thing's level is chosen, as the cache keeps it, and
/// whether any of it differs from the last frame's. Its records from the number beside
/// it on (a scatter's places, which fade by their own distance) are drawn as they came.
pub(crate) fn apply<'a>(
    world: &World,
    mesh: Things<'_>,
    (table, rule, cache): Levels<'a>,
    (view, blended): (&View3, Blended<'_>),
    draws: (&[(u32, u32, MeshDraw)], usize),
) -> (bool, &'a [Part]) {
    cache.apply(world, mesh, table, rule, (view, blended), draws)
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
        let share = |rows: [[f32; 4]; 3], z: f32| gun.share(&rows, [0.0, 0.0, z], &view);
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
            (&view, &|_| false),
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
