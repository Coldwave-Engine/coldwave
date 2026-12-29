//! Scatters: a `Scatter` part names a cooked table of placements (`.scatter.toml`,
//! `frost_assets::scatter`), each kind a model drawn at each of its places in the thing's
//! frame. Drawing data alone: no place is a thing of the world, nothing of it is written,
//! and checksums do not move.
//!
//! Each frame a kind's cells (its places a `cell` of metres together) are gone through
//! only where they are within its `far` end of the eye and in the picture, or, for a kind
//! that casts, in a shadow's view: a cell out of them costs one test, not its places. A
//! place of a cell gone through is drawn after every other draw at the level of its model
//! its size in the picture asks for, by the rule things with a `Mesh` are (`lods.rs`: whole
//! at one level, and from one to the next in a quarter of a second through the screen door,
//! what each shows kept from picture to picture in `lods/pace.rs`), one run a mesh, the
//! device culling each against the view (`frost_gfx`'s `cull.wgsl`). Over the `far` band a
//! kind thins out place by place, each with an end of its own there where it goes as a thing
//! does at its far cut; past the band none is drawn. A kind that does not `cast` is drawn
//! into no shadow. In a world with a `Wind`, a kind that `sway`s leans with it (`swayed`),
//! its shadow too. Each place's draw has a number of its own among its thing's
//! ([`frost_gfx::MANY`]), so the device keeps what a still place wrote however others come
//! and go.
//!
//! A kind whose model has far pictures (`far.rs`) draws its far places as squares with them,
//! a block of cells a draw: `scatter/far.rs`.

mod far;

pub(crate) mod grown;

use std::collections::HashMap;
use std::sync::Arc;

use frost_core::{ComponentId, Entity, Eyes, Mat4, Schema, Value, World};
use frost_gfx::{impostor, MeshDraw, View3};

use crate::lods::pace::{self, Shown};
use crate::visibility::{held, Sight, SUN};

/// The `Scatter` part: the `.scatter.toml` file whose places the thing draws.
pub(crate) fn schema() -> Schema {
    Schema::new("Scatter").field("file", Value::Str(String::new()))
}

/// The most parts a kind's model has for its places' draws to be numbered apart from what
/// its scatter grows.
const MOST_PARTS: usize = 16;

/// A scatter as the renderer keeps it: each kind's model, by its name among the game's
/// models, with its places' matrices in the thing's frame, cell by cell.
#[derive(Debug, Default)]
pub(crate) struct Strewn {
    /// Metres a cell.
    side: f32,
    pub(crate) kinds: Vec<Kind>,
    /// What its grown kinds grow on, when it has any (`scatter/grown.rs`).
    cover: Option<((String, Arc<frost_assets::Ground>), frost_assets::scatter::Cover)>,
}

#[derive(Debug)]
pub(crate) struct Kind {
    pub(crate) model: String,
    far: [f32; 2],
    cast: bool,
    tint: frost_gfx::Color,
    sway: f32,
    /// The material it is drawn with, by name (empty: none), and its own four numbers.
    pub(crate) material: String,
    own: [f32; 4],
    /// The largest size of any of its places, along any of its axes.
    most: f32,
    /// Each cell's middle, its reach (from the middle to its farthest place) and its places.
    cells: Vec<([f32; 3], f32, std::ops::Range<usize>)>,
    pub(crate) rows: Vec<[[f32; 4]; 3]>,
    /// The part of the picture's height it says its places are drawn from its model's far
    /// pictures under; 0: never; None: the project's.
    pub(crate) impostor: Option<f32>,
    /// How its see-through parts are blended: over what is behind, writing depth or not.
    through: f32,
    /// Its far places, drawn as squares (`far.rs`); None: every place its model.
    pub(crate) flat: Option<far::Far>,
    /// Its rules, when it is grown round the eye and has no places.
    grown: Option<frost_assets::scatter::Grown>,
}

impl Strewn {
    /// `scatter`'s kinds, each model named from the folder of the scatter's file, `folder`;
    /// those grown grow on `ground`.
    pub(crate) fn of(
        scatter: &frost_assets::Scatter,
        folder: &str,
        ground: Option<(String, Arc<frost_assets::Ground>)>,
    ) -> Self {
        let kinds = scatter.kinds.iter().map(|kind| Kind {
            model: if folder.is_empty() { kind.model.clone() } else { format!("{folder}/{}", kind.model) },
            far: kind.far,
            cast: kind.cast,
            tint: frost_gfx::Color::rgb(kind.tint),
            sway: kind.sway,
            material: kind.material.clone(),
            own: kind.p,
            most: kind.placed.iter().flat_map(|place| place.scale).fold(0.0, f32::max),
            cells: cells(scatter.cell, &kind.placed),
            rows: kind.placed.iter().map(rows_of).collect(),
            impostor: kind.impostor,
            through: MeshDraw::BLEND + if kind.writes_depth { MeshDraw::WRITES_DEPTH } else { 0.0 },
            flat: None,
            grown: kind.grown,
        });
        let cover = ground.map(|ground| (ground, scatter.cover.clone()));
        Self { side: scatter.cell, kinds: kinds.collect(), cover }
    }

    /// Whether a kind of it is grown round the eye.
    pub(crate) fn grows(&self) -> bool {
        self.kinds.iter().any(|kind| kind.grown.is_some())
    }

    /// The numbers its places' draws are under: what it grows is numbered past them.
    fn places(&self) -> usize {
        let far = |kind: &Kind| kind.flat.as_ref().map_or(0, |flat| flat.blocks.len() * 2);
        self.kinds.iter().map(|kind| kind.rows.len() * 3 * MOST_PARTS + far(kind)).sum()
    }

    /// Its kinds' models.
    pub(crate) fn models(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(|kind| kind.model.as_str())
    }

    /// The kinds that cast a shadow, each its model, its tint and its places in the thing's
    /// frame: what the light round the eye bounces off (`bake/scene.rs`).
    #[cfg(feature = "baked")]
    pub(crate) fn casting(&self) -> impl Iterator<Item = (&str, frost_gfx::Color, &[[[f32; 4]; 3]])> {
        let cast = self.kinds.iter().filter(|kind| kind.cast);
        cast.map(|kind| (kind.model.as_str(), kind.tint, kind.rows.as_slice()))
    }

    /// The materials its kinds are drawn with, each with its kind's model.
    pub(crate) fn materials(&self) -> impl Iterator<Item = (&str, &str)> {
        let named = self.kinds.iter().filter(|kind| !kind.material.is_empty());
        named.map(|kind| (kind.model.as_str(), kind.material.as_str()))
    }

    /// Whether a kind of it stands at places of its own: what is grown never fades, and its
    /// models draw whole.
    fn stands(&self) -> bool {
        self.kinds.iter().any(|kind| kind.grown.is_none())
    }
}

impl crate::Renderer {
    /// Keeps the scatter cooked from the file `name` (a path from the game's folder), drawn
    /// by each thing whose `Scatter` names it; its kinds' models are named from that file's
    /// folder and loaded with the game's ([`Self::mesh_names`]). Those it grows round the eye
    /// grow on `ground`, the one its file names.
    pub fn set_scatter(
        &mut self,
        name: &str,
        scatter: &frost_assets::Scatter,
        ground: Option<(String, Arc<frost_assets::Ground>)>,
    ) {
        let Some(solid) = &mut self.solid else { return };
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        solid.strewn.retain(|(known, _)| known != name);
        solid.strewn.push((name.to_owned(), Strewn::of(scatter, folder, ground)));
        self.grow_anew();
        self.strew_far();
    }

    /// Every scatter kept, by its file.
    pub(crate) fn strewn(&self) -> impl Iterator<Item = &(String, Strewn)> {
        self.solid.iter().flat_map(|solid| &solid.strewn)
    }

    /// Makes the meshes of the far places of every kind whose model has far pictures.
    pub(crate) fn strew_far(&mut self) {
        let mut made = Vec::new();
        for (file, strewn) in self.strewn() {
            for (at, kind) in strewn.kinds.iter().enumerate().filter(|(_, kind)| kind.grown.is_none()) {
                let size = self.far_size(&kind.model, &kind.material, kind.impostor);
                let Some(shape) = self.far_shape(&kind.model).filter(|_| size > 0.0) else { continue };
                let stands = (kind.rows.as_slice(), strewn.side, kind.cast);
                made.push((file.clone(), at, far::Far::of((shape, size), stands, format!("{file}#far{at}"))));
            }
        }
        let strewn = self.solid.iter_mut().flat_map(|solid| &mut solid.strewn);
        strewn.flat_map(|(_, strewn)| &mut strewn.kinds).for_each(|kind| kind.flat = None);
        for (file, at, (flat, parts)) in made {
            self.set_model(&flat.model, parts);
            let mut strewn = self.solid.iter_mut().flat_map(|solid| &mut solid.strewn);
            if let Some((_, strewn)) = strewn.find(|(known, _)| *known == file) {
                strewn.kinds[at].flat = Some(flat);
            }
        }
    }

    /// Whether the scatter cooked from the file `name` is kept.
    pub fn has_scatter(&self, name: &str) -> bool {
        self.solid.as_ref().is_some_and(|solid| solid.strewn.iter().any(|(known, _)| known == name))
    }

    /// The scatter files the world's `Scatter` parts name, each once, in entity order.
    pub fn scatter_names<'a>(&self, world: &'a World) -> Vec<&'a str> {
        let Some(solid) = &self.solid else { return Vec::new() };
        let mut names: Vec<&str> = Vec::new();
        for name in world.column_str(solid.scatter, "file").into_iter().flatten() {
            if !name.is_empty() && !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names
    }

    /// Whether the pictures draw what fades (`frost_gfx::Warm::doors`): by levels of detail or a
    /// far cut ([`Self::has_lods`]), or a scatter with places, which fade out at their kind's end
    /// and whose see-through models write depth.
    pub fn has_doors(&self) -> bool {
        self.has_lods()
            || self.solid.as_ref().is_some_and(|solid| solid.strewn.iter().any(|(_, s)| s.stands()))
    }
}

/// A place's matrix, its turn times its size, and where it stands.
fn rows_of(place: &frost_assets::scatter::Placed) -> [[f32; 4]; 3] {
    let [x, y, z, w] = place.turn;
    let [sx, sy, sz] = place.scale;
    let [px, py, pz] = place.at;
    [
        [(1.0 - 2.0 * (y * y + z * z)) * sx, 2.0 * (x * y - w * z) * sy, 2.0 * (x * z + w * y) * sz, px],
        [2.0 * (x * y + w * z) * sx, (1.0 - 2.0 * (x * x + z * z)) * sy, 2.0 * (y * z - w * x) * sz, py],
        [2.0 * (x * z - w * y) * sx, 2.0 * (y * z + w * x) * sy, (1.0 - 2.0 * (x * x + y * y)) * sz, pz],
    ]
}

/// The runs of `placed` that share a cell of `side` metres (they come in cell order), each
/// with its middle and reach.
fn cells(
    side: f32,
    placed: &[frost_assets::scatter::Placed],
) -> Vec<([f32; 3], f32, std::ops::Range<usize>)> {
    let cell_of = |p: &frost_assets::scatter::Placed| [(p.at[0] / side).floor(), (p.at[2] / side).floor()];
    let mut out = Vec::new();
    let mut first = 0;
    while first < placed.len() {
        let key = cell_of(&placed[first]);
        let end = first + placed[first..].iter().take_while(|p| cell_of(p) == key).count();
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &placed[first..end] {
            for axis in 0..3 {
                (low[axis], high[axis]) = (low[axis].min(p.at[axis]), high[axis].max(p.at[axis]));
            }
        }
        let middle: [f32; 3] = std::array::from_fn(|a| (low[a] + high[a]) / 2.0);
        let reach = placed[first..end].iter().map(|p| distance(p.at, middle)).fold(0.0, f32::max);
        out.push((middle, reach, first..end));
        first = end;
    }
    out
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The number of a place's draw among its thing's: its place among its scatter's draws
/// (`at`, each place's parts counted, kind after kind), four times (a grass patch's has its
/// second bit, `grass::number`), and one more when it casts no shadow, which the shadows
/// read back ([`casts`]).
pub(crate) fn number(at: usize, cast: bool) -> u32 {
    frost_gfx::MANY | (at as u32) << 2 | u32::from(!cast)
}

/// A place's `rows` (its matrix to the world) leaning with `wind` at `clock` seconds by
/// `sway` times a flower's: each of its points pushed along the wind there by its height
/// above the place's origin (a shear), a little more and less as it flutters, less than the
/// wind the harder it blows. A flower of sway 1 and half a metre bends some centimetres in a
/// 5-metre-a-second wind. Not swaying, or with no wind, the rows as they are.
fn swayed(rows: [[f32; 4]; 3], sway: f32, (wind, clock): (&frost_core::Wind, f32)) -> [[f32; 4]; 3] {
    if sway <= 0.0 || wind.strength() <= 0.0 {
        return rows;
    }
    let [x, z] = wind.at([rows[0][3], rows[2][3]], clock);
    let flutter =
        1.0 + 0.25 * frost_core::math::sin(f64::from(2.7 * clock + 0.7 * (rows[0][3] + rows[2][3]))) as f32;
    let lean = sway * 0.02 * flutter / (1.0 + 0.05 * x.hypot(z));
    let [mut row0, row1, mut row2] = rows;
    for column in 0..3 {
        row0[column] += lean * x * row1[column];
        row2[column] += lean * z * row1[column];
    }
    [row0, row1, row2]
}

/// Whether the draw numbered `number` casts a shadow: false only for a scatter's place of a
/// kind that does not.
pub(crate) fn casts(number: u32) -> bool {
    number >> 29 != 1 || number & 1 == 0
}

/// `[lods] shadows`: whether each of the sun's maps draws a place at the level its size in
/// that map asks for, and the passes of each of the frame's draws that is not in every
/// pass, by its thing's slot and its number, in their order.
#[derive(Debug, Default)]
pub(crate) struct Mapped {
    pub(crate) on: bool,
    pub(crate) passes: Vec<((u32, u32), u32)>,
}

impl Mapped {
    /// The passes of the draw numbered `id` of its thing: every one where none is kept.
    pub(crate) fn of(&self, id: (u32, u32)) -> u32 {
        let found = self.passes.binary_search_by_key(&id, |(id, _)| *id);
        found.map_or(u32::MAX, |at| self.passes[at].1)
    }
}

/// What a frame's scatters are drawn by: the picture's view and the clock, the models
/// with their levels and the sizes and band they are chosen by (`lods.rs`), and the game's
/// materials: their names, which a kind's `material` is one of, how far each may move a point
/// (`visibility.rs`) and which a part has of its own.
pub(crate) type Seen<'a> =
    (&'a View3, f32, &'a [crate::lods::Model], ([f32; 2], f32), crate::meshes::Materials<'a>);

/// Where a frame's scatters' draws go: the records, each one's number, and the passes of
/// those not in every pass.
pub(crate) type Out<'a> = (&'a mut Vec<(u32, u32, MeshDraw)>, &'a mut Vec<u32>, &'a mut Mapped);

/// The world's `Scatter` parts' draws, after `draws`, each with its number in `numbers`.
/// A cell of a kind (its places together, a ball round them) is gone through only when it is
/// within the kind's far end of the eye and in the picture or, casting, in a shadow's view;
/// each of its places is then drawn at the level its size in the picture asks for, or as it
/// goes from one to another, by the rule things are (`lods::asked`): what each showed in the
/// picture before is in `places`, and this one's `turn` says how far it goes on. It leans with
/// the wind at the clock where its kind sways. The scatters are the renderer's by file
/// (`strewn`), the models on the device as `mesh_of` finds them.
pub(crate) fn scatter_draws(
    eyes: &Eyes,
    (scatter, strewn, see_through): (ComponentId, &[(String, Strewn)], crate::lods::Blended<'_>),
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    place_of: &dyn Fn(frost_core::Entity) -> Option<frost_core::Place>,
    (view, clock, models, rule, materials): Seen<'_>,
    (turn, places): (&pace::Turn, &mut HashMap<Entity, Vec<Shown>>),
    (draws, numbers, mapped): Out<'_>,
) {
    mapped.passes.clear();
    let world = eyes.world();
    places.retain(|entity, _| world.row(*entity, scatter).is_some());
    let Some(files) = world.column_str(scatter, "file") else { return };
    // Of each of the sun's maps, what part of its height a metre is (`[lods] shadows`).
    // Kept in place: a frame's draws ask for no memory.
    let mut spans = [0.0f32; frost_gfx::CASCADES];
    let mut maps = 0;
    if mapped.on {
        for (span, map) in spans.iter_mut().zip(view.sun_maps()) {
            *span = distance([map.clip[1], map.clip[5], map.clip[9]], [0.0; 3]) / 2.0;
            maps += 1;
        }
    }
    let spans = &spans[..maps];
    let wind = crate::sky::wind(eyes);
    let (eye, sight) = (view.eye, Sight::of(view));
    let before = draws.len();
    let mut cells = 0;
    for (entity, file) in world.entities(scatter).zip(files) {
        let (Some(place), Some((_, strewn))) =
            (place_of(entity), strewn.iter().find(|(known, _)| known == file))
        else {
            continue;
        };
        let m = Mat4::of(&place).0;
        let world_of = |r: &[[f32; 4]; 3]| -> [[f32; 4]; 3] {
            std::array::from_fn(|row| {
                std::array::from_fn(|column| {
                    let own = |k: usize| m[k * 4 + row];
                    let moved = if column == 3 { own(3) } else { 0.0 };
                    own(0) * r[0][column] + own(1) * r[1][column] + own(2) * r[2][column] + moved
                })
            })
        };
        let at_of = |p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|row| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row])
        };
        // How far its frame stretches: its cells' reaches and the bands are in its own metres.
        let stretch = (0..3).map(|c| m[c * 4..c * 4 + 3].iter().map(|n| n * n).sum::<f32>().sqrt());
        let stretch = stretch.fold(0.0, f32::max);
        // A kind's model on the device, the same among the renderer's for its levels and its
        // reach (one not there, as none is in a test of this alone, is its one level, held
        // wherever it is), how many levels it has and how many parts its widest level.
        let shape = |kind: &Kind| {
            let whole = mesh_of(&kind.model)?;
            let model = models.iter().find(|model| model.range(0) == whole);
            let levels =
                model.map_or(
                    1,
                    |model| if model.range(1) == whole && model.range(2) == whole { 1 } else { 3 },
                );
            let wide = (0..levels).map(|level| model.map_or(whole, |model| model.range(level)).1).max();
            Some((whole, model, levels, wide.unwrap_or(whole.1) as usize))
        };
        // The draws of the kinds before: each place has a number for each part of each
        // level; the far draws' numbers follow every place's.
        let (mut counted, mut far_counted) = (0, 0);
        let drawn =
            |kind: &Kind| shape(kind).map_or(0, |(_, _, levels, wide)| kind.rows.len() * levels * wide);
        let after: usize = strewn.kinds.iter().map(drawn).sum();
        // What its places show, kind after kind.
        let shown = places.entry(entity).or_default();
        let count = strewn.kinds.iter().map(|kind| kind.rows.len()).sum();
        if shown.len() != count {
            shown.clear();
            shown.resize(count, Shown::NEW);
        }
        let mut shown = shown.as_mut_slice();
        for kind in &strewn.kinds {
            let kept;
            (kept, shown) = shown.split_at_mut(kind.rows.len());
            let Some((whole, model, levels, wide)) = shape(kind) else { continue };
            let named = materials.number(&kind.material);
            // How far it moves a point, where it says: its cells reach that much farther. One
            // that does not say has them measured as its models stand, not drawn everywhere.
            let moved = materials.moved(named, whole);
            let grown = model.map_or(f32::INFINITY, |model| model.reach() * kind.most);
            let [start, end] = kind.far.map(|n| n * stretch);
            // Its far places, a block a draw, each place choosing itself on the device.
            let flat = model.and(kind.flat.as_ref());
            let flat = flat.and_then(|flat| {
                let (ahead, band) = (far::ahead(flat.size, view), crate::far::band(rule.1 * turn.open));
                let asked = impostor::Asked { ahead, band, door: turn.open > 0.0, far: [start, end] };
                Some((flat, mesh_of(&flat.model)?.0, asked))
            });
            if let Some((flat, first, asked)) = flat {
                let cards = usize::from(kind.cast) + 1;
                let (uv, emission) = asked.said();
                for (at, (middle, reach)) in flat.blocks.iter().enumerate() {
                    let (middle, reach) = (at_of(*middle), reach * stretch);
                    if end > 0.0 && distance(middle, eye) - reach > end {
                        continue;
                    }
                    let (seen, casting) = (held(&sight.seen, middle, reach), sight.casts(middle, reach));
                    for card in (0..cards).filter(|card| if *card == 0 { seen } else { casting }) {
                        let mesh = first + (at * cards + card) as u32;
                        let draw = MeshDraw {
                            mesh,
                            rows: world_of(&[
                                [1.0, 0.0, 0.0, 0.0],
                                [0.0, 1.0, 0.0, 0.0],
                                [0.0, 0.0, 1.0, 0.0],
                            ]),
                            color: kind.tint,
                            material: materials.whole(named, whole),
                            own: kind.own,
                            look: MeshDraw::MODEL_S,
                            emission,
                            tile: None,
                            skin: 0,
                            dither: 0.0,
                            outline: MeshDraw::NO_OUTLINE,
                            uv,
                            solid: false,
                            impostors: true,
                        };
                        draws.push((mesh, entity.index(), draw));
                        // The squares are in the picture alone, the cards in the sun's maps.
                        let number = self::number(after + far_counted + at * cards + card, card == 1);
                        numbers.push(number);
                        if card == 1 {
                            let sun = SUN.iter().fold(0, |all, map| all | map);
                            mapped.passes.push(((entity.index(), number), sun));
                        }
                    }
                }
                far_counted += flat.blocks.len() * cards;
            }
            for (middle, reach, places) in &kind.cells {
                let middle = at_of(*middle);
                // A little past its end too, where its last places still go.
                if end > 0.0 && distance(middle, eye) - reach * stretch > end * (1.0 + pace::NEARER) {
                    continue;
                }
                let ball = (middle, (reach + grown) * stretch + moved);
                if !sight.holds(ball.0, ball.1, kind.cast) {
                    continue;
                }
                // Every place of it its square: none of its models is drawn.
                let past = |asked: impostor::Asked, model: &crate::lods::Model| {
                    let long = model.long() * kind.most * stretch;
                    far::all_past((middle, reach * stretch), long, asked.ahead / (1.0 - asked.band), view)
                };
                if flat.zip(model).is_some_and(|((_, _, asked), model)| past(asked, model)) {
                    continue;
                }
                cells += 1;
                // The sun's maps the cell is in: its places are drawn at a map's level in those.
                let inside: [bool; frost_gfx::CASCADES] =
                    std::array::from_fn(|k| k < spans.len() && held(&sight.cast[k], ball.0, ball.1));
                for at in places.clone() {
                    let placed = world_of(&kind.rows[at]);
                    // Past its kind's end it is not drawn: toward it one that has a square shrinks
                    // into the ground as that does, and any other goes at an end of its own.
                    let (mut stands, mut away) = (placed, 0.0);
                    if end > 0.0 {
                        let far = distance(placed.map(|row| row[3]), eye);
                        if flat.is_none() {
                            let [.., own] = frost_gfx::lit::chance(kind.rows[at].map(|row| row[3]));
                            away = far / (start + (end - start) * own).max(f32::MIN_POSITIVE);
                        } else if far >= end {
                            continue;
                        } else if far > start {
                            stands = far::shrunk(placed, ((end - far) / (end - start)).max(1.0 / 32.0));
                        }
                    }
                    // Its level by its size in the picture, as it stands (not as it leans).
                    let size = |clip: &[f32; 16]| {
                        model.map_or(1.0, |model| model.share(&placed, model.round(&placed).0, clip))
                    };
                    let now = if levels > 1 || flat.is_some() { size(&view.clip) } else { 1.0 };
                    let asked = model.map_or([0; 3], |model| crate::lods::asked(model, now, (rule, 0.0)));
                    let cuts = || {
                        let sizes = turn.clips.each_ref().map(size);
                        model.is_none_or(|model| turn.cuts(model.round(&placed), sizes, rule.1))
                    };
                    let shows = turn.shown(&mut kept[at], pace::cut(asked, away), cuts);
                    let mut chosen = crate::lods::doors(shows, false);
                    // Its square is its block's draw: where that is drawn too, the door is theirs.
                    if let Some((flat, _, asked)) = flat {
                        let Some(door) = asked.model(now / flat.size) else { continue };
                        if door > 0.0 {
                            let last = chosen.into_iter().flatten().last();
                            chosen = [last.map(|(level, _)| (level, door)), None];
                        }
                    }
                    if chosen[0].is_none() {
                        continue;
                    }
                    let rows = swayed(stands, kind.sway, (&wind, clock));
                    // The level each of the sun's maps draws it at: by its size as a part
                    // of the map's, which is the same wherever the eye is, so none changes.
                    let by_map =
                        model.filter(|_| levels > 1 && kind.cast && !spans.is_empty()).map(|model| {
                            let long = model.longest(&placed);
                            let level =
                                |span: &f32| rule.0.iter().filter(|size| long * span < **size).count();
                            std::array::from_fn::<_, { frost_gfx::CASCADES }, _>(|k| {
                                inside[k].then(|| level(&spans[k]))
                            })
                        });
                    // A level's passes: every one but the sun's maps that draw another level.
                    let passes = |level: usize| {
                        let other = |k: usize| by_map.is_some_and(|by| by[k].is_some_and(|l| l != level));
                        (0..SUN.len()).filter(|k| other(*k)).fold(u32::MAX, |passes, k| passes & !SUN[k])
                    };
                    let mut draw = |level: usize, dither: f32, passes: u32| {
                        let (first, parts) = model.map_or(whole, |model| model.range(level));
                        for part in 0..parts {
                            let mesh = first + part;
                            // A see-through part says so itself, as a `Mesh`'s does: a distance
                            // pass leaves it out, or a cliff behind a fall would not be drawn.
                            let mut look = MeshDraw::MODEL_S;
                            if see_through(mesh) {
                                look[2] = kind.through;
                            }
                            let draw = MeshDraw {
                                mesh,
                                rows,
                                color: kind.tint,
                                material: materials.of(named, mesh),
                                own: kind.own,
                                look,
                                emission: [0.0; 4],
                                tile: None,
                                skin: 0,
                                dither,
                                outline: MeshDraw::NO_OUTLINE,
                                uv: [0.0; 2],
                                solid: true,
                                impostors: false,
                            };
                            draws.push((mesh, entity.index(), draw));
                            let number = counted + (at * levels + level) * wide + part as usize;
                            let number = self::number(number, kind.cast);
                            numbers.push(number);
                            if passes != u32::MAX {
                                mapped.passes.push(((entity.index(), number), passes));
                            }
                        }
                    };
                    for (level, dither) in chosen.into_iter().flatten() {
                        draw(level, dither, passes(level));
                    }
                    // A level a map asks for and the picture does not: drawn into those maps alone.
                    for level in 0..levels {
                        let asks = |k: &usize| by_map.is_some_and(|by| by[*k] == Some(level));
                        let maps = (0..SUN.len()).filter(asks).fold(0, |maps, k| maps | SUN[k]);
                        if maps != 0 && !chosen.iter().flatten().any(|(seen, _)| *seen == level) {
                            draw(level, 0.0, maps);
                        }
                    }
                }
            }
            counted += kind.rows.len() * levels * wide;
        }
    }
    mapped.passes.sort_unstable_by_key(|(id, _)| *id);
    frost_profile::count("scatter_cells", cells);
    frost_profile::count("scatter_draws", (draws.len() - before) as u64);
}

#[cfg(test)]
mod tests;
