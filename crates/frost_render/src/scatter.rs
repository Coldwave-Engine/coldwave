//! Scatters: a `Scatter` part names a cooked table of placements (`.scatter.toml`,
//! `frost_assets::scatter`), each kind a model drawn at each of its places in the thing's
//! frame. Drawing data alone: no place is a thing of the world, nothing of it is written,
//! and checksums do not move.
//!
//! Each frame a kind's cells (its places a `cell` of metres together) are gone through
//! only where they are within its `far` end of the eye and in the picture, or, for a kind
//! that casts, in a shadow's view: a cell out of them costs one test, not its places. A
//! place of a cell gone through is drawn after every other draw at the level of its model
//! its size in the picture asks for, by the rule things with a `Mesh` are (`lods.rs`: two
//! levels through the screen door within a band of a size, so nothing pops and a picture
//! does not depend on those before it), one run a mesh, the device culling each against the
//! view (`frost_gfx`'s `cull.wgsl`). Over the `far` band a place fades through the door
//! by its own distance; past it, it is not drawn. A kind that does not `cast` is drawn
//! into no shadow. In a world with a `Wind`, a kind that `sway`s leans with it (`swayed`),
//! its shadow too. Each place's draw has a number of its own among its thing's
//! ([`frost_gfx::MANY`]), so the device keeps what a still place wrote however others come
//! and go.
//!
//! A kind whose model has far pictures (`far.rs`) draws its far places as squares with them,
//! a block of cells a draw: `scatter/far.rs`.

mod far;

use frost_core::{ComponentId, Eyes, Mat4, Schema, Value, World};
use frost_gfx::{impostor, MeshDraw, View3};

/// The `Scatter` part: the `.scatter.toml` file whose places the thing draws.
pub(crate) fn schema() -> Schema {
    Schema::new("Scatter").field("file", Value::Str(String::new()))
}

/// A scatter as the renderer keeps it: each kind's model, by its name among the game's
/// models, with its places' matrices in the thing's frame, cell by cell.
#[derive(Debug, Default)]
pub(crate) struct Strewn {
    /// Metres a cell.
    side: f32,
    pub(crate) kinds: Vec<Kind>,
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
    /// Its far places, drawn as squares (`far.rs`); None: every place its model.
    pub(crate) flat: Option<far::Far>,
}

impl Strewn {
    /// `scatter`'s kinds, each model named from the folder `folder`.
    pub(crate) fn of(scatter: &frost_assets::Scatter, folder: &str) -> Self {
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
            flat: None,
        });
        Self { side: scatter.cell, kinds: kinds.collect() }
    }

    /// Its kinds' models.
    pub(crate) fn models(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(|kind| kind.model.as_str())
    }

    /// The materials its kinds are drawn with, each with its kind's model.
    pub(crate) fn materials(&self) -> impl Iterator<Item = (&str, &str)> {
        let named = self.kinds.iter().filter(|kind| !kind.material.is_empty());
        named.map(|kind| (kind.model.as_str(), kind.material.as_str()))
    }
}

impl crate::Renderer {
    /// Keeps the scatter cooked from the file `name` (a path from the game's folder), drawn
    /// by each thing whose `Scatter` names it; its kinds' models are named from that file's
    /// folder and loaded with the game's ([`Self::mesh_names`]).
    pub fn set_scatter(&mut self, name: &str, scatter: &frost_assets::Scatter) {
        let Some(solid) = &mut self.solid else { return };
        let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
        solid.strewn.retain(|(known, _)| known != name);
        solid.strewn.push((name.to_owned(), Strewn::of(scatter, folder)));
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
            for (at, kind) in strewn.kinds.iter().enumerate() {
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
    /// far cut ([`Self::has_lods`]), or a scatter, whose kinds fade over their bands and whose
    /// see-through models write depth.
    pub fn has_doors(&self) -> bool {
        self.has_lods() || self.solid.as_ref().is_some_and(|solid| !solid.strewn.is_empty())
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

/// The six planes of what a matrix sees (depth reversed), each made one long: a ball is out
/// of it when its middle is farther than its reach behind any (`frost_gfx`'s culling's own
/// planes and test, here for a whole cell before any of its places is written).
fn planes(clip: &[f32; 16]) -> [[f32; 4]; 6] {
    let row = |r: usize| std::array::from_fn::<_, 4, _>(|c| f64::from(clip[c * 4 + r]));
    let (x, y, z, w) = (row(0), row(1), row(2), row(3));
    let planes: [[f64; 4]; 6] = [
        std::array::from_fn(|c| w[c] + x[c]),
        std::array::from_fn(|c| w[c] - x[c]),
        std::array::from_fn(|c| w[c] + y[c]),
        std::array::from_fn(|c| w[c] - y[c]),
        std::array::from_fn(|c| w[c] - z[c]),
        z,
    ];
    planes.map(|p| {
        let long = p[..3].iter().map(|x| x * x).sum::<f64>().sqrt();
        // A plane with no direction holds everything.
        if long > 0.0 && long.is_finite() {
            p.map(|v| (v / long) as f32)
        } else {
            [0.0; 4]
        }
    })
}

/// Whether the ball round `middle` may be in what `planes` hold: never false for one that is
/// (a little is given for rounding).
fn held(planes: &[[f32; 4]; 6], middle: [f32; 3], reach: f32) -> bool {
    let give = reach + 1e-4 * (middle[0].abs() + middle[1].abs() + middle[2].abs() + reach + 1.0);
    planes.iter().all(|p| p[0] * middle[0] + p[1] * middle[1] + p[2] * middle[2] + p[3] >= -give)
}

/// The bits of the sun's maps among a draw's passes ([`frost_gfx::Batch::visibility`]): its
/// one map or nearest cascade, then each cascade past it.
const SUN: [u32; frost_gfx::CASCADES] = [1 << 17, 1 << 19, 1 << 20, 1 << 21];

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

/// What a picture sees and what its shadows are cast from: the view's planes, each shadow
/// map's (the sun's or its cascades', the spot's), and whether lamps cast too (the atlas's
/// faces, which are not gone through: a kind that casts is then drawn wherever it is).
struct Sight {
    seen: [[f32; 4]; 6],
    cast: Vec<[[f32; 4]; 6]>,
    /// How many of `cast` are the sun's: the first ones.
    sun: usize,
    lamps: bool,
}

impl Sight {
    fn of(view: &View3) -> Self {
        let mut cast: Vec<_> = view.sun_maps().map(|shadow| planes(&shadow.clip)).collect();
        let sun = cast.len();
        cast.extend(view.spot_shadow.map(|spot| planes(&spot.shadow.clip)));
        Self { seen: planes(&view.clip), cast, sun, lamps: view.faces.iter().any(Option::is_some) }
    }

    /// Whether a ball is in one of the sun's maps' views.
    fn casts(&self, middle: [f32; 3], reach: f32) -> bool {
        self.cast[..self.sun].iter().any(|planes| held(planes, middle, reach))
    }

    /// Whether a ball is in the picture, or, casting, in a shadow's view.
    fn holds(&self, middle: [f32; 3], reach: f32, casts: bool) -> bool {
        held(&self.seen, middle, reach)
            || (casts && (self.lamps || self.cast.iter().any(|planes| held(planes, middle, reach))))
    }
}

/// What a frame's scatters are drawn by: the picture's view and the clock, the models
/// with their levels and the sizes and band they are chosen by (`lods.rs`), and the game's
/// materials: their names, which a kind's `material` is one of, and how far each may move
/// a point (`visibility.rs`).
pub(crate) type Seen<'a> =
    (&'a View3, f32, &'a [crate::lods::Model], ([f32; 2], f32), (&'a [String], &'a [f32]));

/// Where a frame's scatters' draws go: the records, each one's number, and the passes of
/// those not in every pass.
pub(crate) type Out<'a> = (&'a mut Vec<(u32, u32, MeshDraw)>, &'a mut Vec<u32>, &'a mut Mapped);

/// The world's `Scatter` parts' draws, after `draws`, each with its number in `numbers`.
/// A cell of a kind (its places together, a ball round them) is gone through only when it is
/// within the kind's far end of the eye and in the picture or, casting, in a shadow's view;
/// each of its places is then drawn at the level its size in the picture asks for, by the
/// rule things are (`lods::levels_of`: two levels through the door within a band), fading
/// over the kind's far band, leaning with the wind at the clock where its kind sways. The
/// scatters are the renderer's by file (`strewn`), the models on the device as `mesh_of`
/// finds them.
pub(crate) fn scatter_draws(
    eyes: &Eyes,
    (scatter, strewn): (ComponentId, &[(String, Strewn)]),
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    place_of: &dyn Fn(frost_core::Entity) -> Option<frost_core::Place>,
    (view, clock, models, rule, (materials, moves)): Seen<'_>,
    (draws, numbers, mapped): Out<'_>,
) {
    mapped.passes.clear();
    let world = eyes.world();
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
        let places =
            |kind: &Kind| shape(kind).map_or(0, |(_, _, levels, wide)| kind.rows.len() * levels * wide);
        let after: usize = strewn.kinds.iter().map(places).sum();
        for kind in &strewn.kinds {
            let Some((whole, model, levels, wide)) = shape(kind) else { continue };
            // Its material's number: one more than its place among the game's (0: none).
            let material = materials.iter().position(|known| *known == kind.material);
            // How far it moves a point, where it says: its cells reach that much farther. One
            // that does not say has them measured as its models stand, not drawn everywhere.
            let moved = material.and_then(|at| moves.get(at)).filter(|moved| moved.is_finite());
            let moved = moved.copied().unwrap_or(0.0);
            let material = material.map_or(0, |at| at as u32 + 1);
            let grown = model.map_or(f32::INFINITY, |model| model.reach() * kind.most);
            let [start, end] = kind.far.map(|n| n * stretch);
            // Its far places, a block a draw, each place choosing itself on the device.
            let flat = model.and(kind.flat.as_ref());
            let flat =
                flat.and_then(|flat| Some((flat, mesh_of(&flat.model)?.0, far::ahead(flat.size, view))));
            if let Some((flat, first, ahead)) = flat {
                let cards = usize::from(kind.cast) + 1;
                let asked = impostor::Asked { ahead, band: crate::far::band(rule.1), far: [start, end] };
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
                            material,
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
                if end > 0.0 && distance(middle, eye) - reach * stretch > end {
                    continue;
                }
                let ball = (middle, (reach + grown) * stretch + moved);
                if !sight.holds(ball.0, ball.1, kind.cast) {
                    continue;
                }
                // Every place of it its square: none of its models is drawn.
                let past = |(_, _, ahead): (&far::Far, u32, f32), model: &crate::lods::Model| {
                    let long = model.long() * kind.most * stretch;
                    let ahead = ahead / (1.0 - crate::far::band(rule.1));
                    far::all_past((middle, reach * stretch), long, ahead, view)
                };
                if flat.zip(model).is_some_and(|(flat, model)| past(flat, model)) {
                    continue;
                }
                cells += 1;
                // The sun's maps the cell is in: its places are drawn at a map's level in those.
                let inside: [bool; frost_gfx::CASCADES] =
                    std::array::from_fn(|k| k < spans.len() && held(&sight.cast[k], ball.0, ball.1));
                for at in places.clone() {
                    let placed = world_of(&kind.rows[at]);
                    // Past its end not drawn; over its band, through the door by its distance.
                    let fade = if end > 0.0 {
                        let far = distance([placed[0][3], placed[1][3], placed[2][3]], eye);
                        if far >= end {
                            continue;
                        }
                        if far > start {
                            ((end - far) / (end - start).max(f32::MIN_POSITIVE)).max(1.0 / 32.0)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    // Its level by its size in the picture, as it stands (not as it leans);
                    // fading out, the one level through the fade's door, or shrinking into
                    // the ground where its far places are squares, which do too.
                    let size = flat.map_or(0.0, |(flat, ..)| flat.size);
                    let mut chosen = match model.filter(|_| levels > 1 || size > 0.0) {
                        Some(model) => crate::lods::levels_of(model, placed, (rule, size), view),
                        None => [Some((0, 0.0)), None],
                    };
                    // Its square is its block's draw.
                    chosen.iter_mut().for_each(|level| {
                        *level = level.filter(|(level, _)| *level != crate::lods::FAR);
                    });
                    if chosen[0].is_none() {
                        continue;
                    }
                    let mut stands = placed;
                    match flat {
                        Some(_) if fade > 0.0 => stands = far::shrunk(placed, fade),
                        _ if fade > 0.0 => chosen = [chosen[0].map(|(level, _)| (level, fade)), None],
                        _ => {}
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
                            let draw = MeshDraw {
                                mesh,
                                rows,
                                color: kind.tint,
                                material,
                                own: kind.own,
                                look: MeshDraw::MODEL_S,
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
mod tests {
    use super::*;

    #[test]
    fn a_place_s_matrix_is_its_turn_times_its_size_where_it_stands() {
        // A quarter turn about up, twice as tall.
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let place = frost_assets::scatter::Placed {
            at: [1.0, 2.0, 3.0],
            turn: [0.0, half, 0.0, half],
            scale: [1.0, 2.0, 1.0],
        };
        let rows = rows_of(&place);
        // Its own x goes to -z, its y up twice as long.
        let x = [rows[0][0], rows[1][0], rows[2][0]];
        let y = [rows[0][1], rows[1][1], rows[2][1]];
        assert!(distance(x, [0.0, 0.0, -1.0]) < 1e-6 && distance(y, [0.0, 2.0, 0.0]) < 1e-6);
        assert_eq!([rows[0][3], rows[1][3], rows[2][3]], [1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_draw_s_number_says_whether_it_casts_and_no_other_number_is_taken_for_one() {
        assert!(casts(number(41, true)) && !casts(number(41, false)));
        assert_ne!(number(41, true), number(42, true));
        assert!(casts(1) && casts(0x4000_0001) && casts(0x8000_0001), "a part, a tile, a speck");
    }

    #[test]
    fn a_swaying_place_leans_along_the_wind_by_its_height_and_its_root_stays() {
        // A place twice as large, turned a quarter about up, at (5, 1, -3).
        let rows = [[0.0, 0.0, 2.0, 5.0], [0.0, 2.0, 0.0, 1.0], [-2.0, 0.0, 0.0, -3.0]];
        let wind = frost_core::Wind::of(90.0, 5.0, 0.0);
        assert_eq!(swayed(rows, 0.0, (&wind, 1.0)), rows, "a kind that does not sway");
        assert_eq!(swayed(rows, 1.0, (&frost_core::Wind::default(), 1.0)), rows, "no wind");
        let leaned = swayed(rows, 1.0, (&wind, 1.0));
        let place = |r: &[[f32; 4]; 3], p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|row| r[row][0] * p[0] + r[row][1] * p[1] + r[row][2] * p[2] + r[row][3])
        };
        assert_eq!(place(&leaned, [0.0; 3]), place(&rows, [0.0; 3]), "its root stays");
        // Half a metre of its own up is a metre high: pushed toward -x, some centimetres.
        let (top, was) = (place(&leaned, [0.0, 0.5, 0.0]), place(&rows, [0.0, 0.5, 0.0]));
        let pushed = was[0] - top[0];
        assert!((0.02..0.1).contains(&pushed) && top[1] == was[1] && top[2] == was[2], "{top:?} {was:?}");
        assert!(place(&leaned, [0.0, 1.0, 0.0])[0] < top[0], "twice as high, twice as far");
    }

    /// A world whose one thing draws the scatter "s": one kind, the model "tree", at `places`.
    fn strewn(places: &[[f32; 3]], cast: bool, far: [f32; 2]) -> (World, ComponentId, Vec<(String, Strewn)>) {
        let mut world = World::new();
        let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
        let scatter = world.declare(schema()).unwrap();
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        world.insert(thing, scatter).unwrap();
        world.set(thing, scatter, "file", Value::Str("s".to_owned())).unwrap();
        let placed = places
            .iter()
            .map(|at| frost_assets::scatter::Placed { at: *at, turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] })
            .collect();
        let kind = frost_assets::scatter::Kind {
            model: "tree".to_owned(),
            far,
            cast,
            tint: 0xff_ffff,
            sway: 0.0,
            material: "blown".to_owned(),
            p: [0.0; 4],
            impostor: None,
            dropped: [0; 4],
            placed,
        };
        let table = frost_assets::Scatter { cell: 16.0, kinds: vec![kind] };
        (world, scatter, vec![("s".to_owned(), Strewn::of(&table, ""))])
    }

    /// A tree two metres tall: one mesh at level 0, two at level 1, one at level 2.
    fn tree() -> [crate::lods::Model; 1] {
        [crate::lods::Model::of([(0, 1), (1, 2), (3, 1)], [-0.5, 0.0, -0.5], [0.5, 2.0, 0.5])]
    }

    /// The picture's view from `at`, looking along -z.
    fn looking(at: [f64; 3]) -> View3 {
        let place = frost_core::Place { at, ..frost_core::Place::ORIGIN };
        let clip = Mat4::seen(&place, Mat4::lens(50.0, 1.0, 0.1, 0.0)).0;
        View3 { clip, eye: at.map(|n| n as f32), ..View3::default() }
    }

    /// Each draw of the scatter in `view`: its mesh, where it stands along z, its door and
    /// its number.
    fn drawn(
        found: &(World, ComponentId, Vec<(String, Strewn)>),
        view: &View3,
        models: &[crate::lods::Model],
    ) -> Vec<(u32, f32, f32, u32)> {
        mapped(found, view, models, false).0
    }

    /// A frame's draws (mesh, where along z, door, number) and the passes kept of them.
    type Told = (Vec<(u32, f32, f32, u32)>, Vec<((u32, u32), u32)>);

    /// The same, and each draw's passes that are not every one (`[lods] shadows` when `on`).
    fn mapped(
        found: &(World, ComponentId, Vec<(String, Strewn)>),
        view: &View3,
        models: &[crate::lods::Model],
        on: bool,
    ) -> Told {
        blown(found, view, models, on, 0.0)
    }

    /// The same, the kind's material moving a point as far as `moves`.
    fn blown(
        (world, scatter, strewn): &(World, ComponentId, Vec<(String, Strewn)>),
        view: &View3,
        models: &[crate::lods::Model],
        on: bool,
        moves: f32,
    ) -> Told {
        let (mut draws, mut numbers, mut mapped) =
            (Vec::new(), Vec::new(), Mapped { on, passes: Vec::new() });
        scatter_draws(
            &world.eyes(frost_core::PlayerId(0)),
            (*scatter, strewn),
            &|_| Some((0, 1)),
            &|entity| world.own_place(entity),
            (view, 0.0, models, ([0.25, 0.08], 0.1), (&["blown".to_owned()], &[moves])),
            (&mut draws, &mut numbers, &mut mapped),
        );
        let draws =
            draws.iter().zip(numbers).map(|((_, _, draw), n)| (draw.mesh, draw.rows[2][3], draw.dither, n));
        (draws.collect(), mapped.passes)
    }

    /// With `[lods] shadows` each of the sun's maps draws a place at the level its height
    /// as a part of the map's asks for: a tree beside the eye is its own meshes in the
    /// picture and in a near cascade, and level 2's in a far one, which the picture's draw
    /// is then left out of; a tree far off is level 2 in the picture and its own meshes in
    /// the near cascade that holds it. Without it every draw is in every pass.
    #[test]
    fn a_shadow_map_draws_a_place_at_the_level_its_size_in_the_map_asks_for() {
        // A map `reach` metres from its middle to its edge: a tree two metres tall is half
        // of one 2 metres out (level 0) and a hundredth of one 100 out (level 2).
        let map = |reach: f32| {
            let mut clip = [0.0; 16];
            (clip[0], clip[5], clip[10], clip[14], clip[15]) = (1.0 / reach, 1.0 / reach, 1e-4, 0.5, 1.0);
            Some(frost_gfx::ShadowFace {
                shadow: frost_gfx::Shadow { clip, lift: 0.0, bias: 0.0 },
                at: [0; 2],
                side: 1024,
            })
        };
        let mut view = looking([0.0, 1.0, 0.0]);
        view.cascades = [map(2.0), map(100.0), None, None];
        view.shadow = view.cascades[0].map(|face| face.shadow);
        let (near, far) = (SUN[0], SUN[1]);
        let id = |level: usize| (0, number(level * 2, true));
        let at = |z: f32, on: bool| mapped(&strewn(&[[0.0, 0.0, z]], true, [0.0; 2]), &view, &tree(), on);
        // Beside the eye: the model itself, not in the far cascade; level 2 in that alone.
        let (draws, passes) = at(-1.5, true);
        assert_eq!(draws.iter().map(|draw| draw.0).collect::<Vec<_>>(), [0, 3]);
        assert_eq!(passes, [(id(0), !far), (id(2), far)]);
        // Far off: level 2, not in the near cascade; the model itself in that alone.
        let (draws, passes) = at(-60.0, true);
        assert_eq!(draws.iter().map(|draw| (draw.0, draw.2)).collect::<Vec<_>>(), [(3, 0.0), (0, 0.0)]);
        assert_eq!(passes, [(id(0), near), (id(2), !near)]);
        // Not asked for: the picture's level in every pass, as it was.
        let (draws, passes) = at(-1.5, false);
        assert_eq!((draws.len(), passes.len()), (1, 0));
        // A kind that casts none is in no map either way.
        let quiet = mapped(&strewn(&[[0.0, 0.0, -1.5]], false, [0.0; 2]), &view, &tree(), true);
        assert_eq!((quiet.0.len(), quiet.1.len()), (1, 0));
    }

    /// A cell is gone through when it is in the picture, or, for a kind that casts, in a
    /// shadow's view: one behind the eye is not, until a shadow map holds it.
    #[test]
    fn a_cell_out_of_the_picture_is_gone_through_only_where_it_casts_into_a_shadow() {
        let places = [[0.0, 0.0, -6.0], [0.0, 0.0, 40.0]];
        let view = looking([0.0, 1.0, 0.0]);
        let zs = |cast: bool, view: &View3| -> Vec<f32> {
            drawn(&strewn(&places, cast, [0.0; 2]), view, &tree()).iter().map(|draw| draw.1).collect()
        };
        assert_eq!(zs(true, &view), [-6.0], "the one ahead; the one behind the eye is not drawn");
        // A shadow map that holds the place behind: it is drawn when its kind casts.
        let clip = looking([0.0, 1.0, 60.0]).clip;
        let shadowed =
            View3 { shadow: Some(frost_gfx::Shadow { clip, lift: 0.0, bias: 0.0 }), ..view.clone() };
        assert_eq!(zs(true, &shadowed), [-6.0, 40.0]);
        assert_eq!(zs(false, &shadowed), [-6.0], "a kind that casts none is the picture's alone");
        // Past its far end a cell is not gone through, in a shadow's view or not.
        let far = drawn(&strewn(&places, true, [20.0, 30.0]), &shadowed, &tree());
        assert_eq!(far.iter().map(|draw| draw.1).collect::<Vec<_>>(), [-6.0]);
    }

    /// A cell out of the picture is gone through while its kind's material may move a point
    /// of it into the picture; one whose material does not say how far is measured as its
    /// models stand.
    #[test]
    fn a_cell_reaches_as_far_out_as_its_material_moves_a_point() {
        let view = looking([0.0, 1.0, 0.0]);
        // Behind the eye: a tree there reaches 2.2 metres.
        let drawn = |z: f32, moves: f32| {
            blown(&strewn(&[[0.0, 0.0, z]], false, [0.0; 2]), &view, &tree(), false, moves).0.len()
        };
        assert_eq!([drawn(5.0, 0.0), drawn(5.0, 5.0), drawn(20.0, 5.0)], [0, 1, 0]);
        assert_eq!(drawn(5.0, f32::INFINITY), 0);
    }

    /// A place is drawn at the level its size in the picture asks for, by the sizes things
    /// are (a quarter of the picture's height, then 0.08 of it): its model's own meshes near,
    /// level 1's farther, level 2's far off, and both levels through the door, shares that
    /// add to one, within a band of a size. Each draw has a number no other has.
    #[test]
    fn a_place_is_drawn_at_the_level_its_size_in_the_picture_asks_for() {
        // Two metres tall through a 50 degree lens: a quarter of the picture at 8.6 metres,
        // 0.08 of it at 26.8.
        let view = looking([0.0, 1.0, 0.0]);
        let at = |z: f32| drawn(&strewn(&[[0.0, 0.0, z]], true, [0.0; 2]), &view, &tree());
        let meshes = |z: f32| at(z).iter().map(|draw| draw.0).collect::<Vec<_>>();
        assert_eq!(meshes(-4.0), [0], "near: the model itself");
        assert_eq!(meshes(-15.0), [1, 2], "farther: level 1, each of its parts");
        assert_eq!(meshes(-60.0), [3], "far off: level 2");
        let band = at(-8.6);
        assert_eq!(band.iter().map(|draw| draw.0).collect::<Vec<_>>(), [0, 1, 2], "in a band: both");
        let (finer, coarser) = (band[0].2, band[1].2);
        assert!(finer > 0.0 && finer < 1.0 && coarser == -finer, "doors that share the pixels: {band:?}");
        // The same place at each level, and two places: every number its own.
        let two = strewn(&[[0.0, 0.0, -8.6], [1.0, 0.0, -15.0]], true, [0.0; 2]);
        let mut numbers: Vec<u32> = drawn(&two, &view, &tree()).iter().map(|draw| draw.3).collect();
        let count = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!((count, numbers.len()), (5, 5));
        // A model with no levels is drawn as it was: one number a part a place.
        let plain = drawn(&strewn(&[[0.0, 0.0, -60.0]], true, [0.0; 2]), &view, &[]);
        assert_eq!(plain.iter().map(|draw| (draw.0, draw.3)).collect::<Vec<_>>(), [(0, number(0, true))]);
    }

    /// A kind with far places: a place smaller in the picture than its size is not drawn
    /// by its cell (its block's draw draws its square, in the picture alone, and its card,
    /// in the sun's maps alone), one larger is its model as before, and one in the band of
    /// that size its model through the door beside its block. A block is one draw however
    /// many places it holds, and its numbers follow every place's.
    #[test]
    fn a_far_place_is_its_block_s_draw_and_no_draw_of_its_own() {
        // Two metres tall through a 50 degree lens: 0.05 of the picture at 42.9 metres.
        let view = looking([0.0, 1.0, 0.0]);
        let at = |places: &[[f32; 3]], cast: bool, far: [f32; 2], view: &View3| {
            let mut found = strewn(places, cast, far);
            let kind = &mut found.2[0].1.kinds[0];
            let (low, high) = ([-0.5, 0.0, -0.5], [0.5, 2.0, 0.5]);
            let shape = crate::far::Shape {
                kind: impostor::Kind { low, high, reach: 1.2, frames: 8, alpha: 255 },
                card: [0.5; 5],
                look: crate::Look::default(),
            };
            kind.flat = Some(far::Far::of((&shape, 0.05), (&kind.rows, 16.0, cast), "#far".to_owned()).0);
            let (mut draws, mut numbers, mut mapped) =
                (Vec::new(), Vec::new(), Mapped { on: false, passes: Vec::new() });
            scatter_draws(
                &found.0.eyes(frost_core::PlayerId(0)),
                (found.1, &found.2),
                // The kind's own model is meshes 0 to 3, its far places' 10 on.
                &|model| Some(if model.contains("#far") { (10, 2) } else { (0, 1) }),
                &|entity| found.0.own_place(entity),
                (view, 0.0, &tree(), ([0.25, 0.08], 0.1), (&[], &[])),
                (&mut draws, &mut numbers, &mut mapped),
            );
            let told: Vec<(u32, bool, f32, u32)> = draws
                .iter()
                .zip(numbers)
                .map(|((_, _, draw), number)| (draw.mesh, draw.impostors, draw.dither, number))
                .collect();
            (told, mapped.passes, draws)
        };
        // Far off, three places of one block: the block's squares, and nothing of the cell.
        let far = [[0.0, 0.0, -90.0], [3.0, 0.0, -95.0], [-4.0, 0.0, -99.0]];
        let (draws, passes, _) = at(&far, false, [0.0; 2], &view);
        // Three places, each three levels of at most two parts: the block's number is next.
        assert_eq!(draws, [(10, true, 0.0, number(3 * 3 * 2, false))]);
        assert!(passes.is_empty() && !casts(draws[0].3), "the squares cast nothing");
        // Near: the block's draw (the device draws none of it) and the model as it was.
        let (draws, ..) = at(&[[0.0, 0.0, -4.0]], false, [0.0; 2], &view);
        assert_eq!(
            draws.iter().map(|draw| (draw.0, draw.1, draw.2)).collect::<Vec<_>>(),
            [(10, true, 0.0), (0, false, 0.0)]
        );
        // In the band of the size: the model through the door, its share of the pixels.
        let (draws, ..) = at(&[[0.0, 0.0, -42.9]], false, [0.0; 2], &view);
        assert_eq!((draws.len(), draws[1].0, draws[1].1), (2, 3, false));
        let grain = impostor::GRAIN;
        assert!(draws[1].2 > grain && draws[1].2 < grain + 1.0, "strewn: {draws:?}");
        // Near its kind's end a model is whole and shrunk, never through a door.
        let (told, _, draws) = at(&[[0.0, 0.0, -15.0]], false, [10.0, 20.0], &view);
        assert!(told[1..].iter().all(|draw| draw.2 == 0.0) && told.len() == 3, "{told:?}");
        assert!((draws[1].2.rows[1][1] - 0.5).abs() < 0.01, "half way through the band");
        // A kind that casts: its cards too, once a map of the sun's holds the block, in the
        // sun's maps and no other pass.
        assert_eq!(at(&far, true, [0.0; 2], &view).0.len(), 1, "no shadow is cast: no card is drawn");
        let shadow = Some(frost_gfx::Shadow { clip: view.clip, lift: 0.0, bias: 0.0 });
        let (draws, passes, _) = at(&far, true, [0.0; 2], &View3 { shadow, ..view.clone() });
        let cards = number(3 * 3 * 2 + 1, true);
        assert_eq!(draws, [(10, true, 0.0, number(3 * 3 * 2, false)), (11, true, 0.0, cards)]);
        assert_eq!(passes, [((0, cards), SUN.iter().fold(0, |all, map| all | map))]);
    }
}
