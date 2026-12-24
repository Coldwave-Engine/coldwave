//! 2D shadows: what an `Occluder` casts, and each shadowed light's map (`lit2d::shadows`).
//!
//! `Occluder = { shape }` gives a thing's outline: `"collider"` its `Collider` (read by name:
//! a box, a circle as 16 sides, a capsule, a polygon, scaled and turned as the physics places
//! it) or, on a `Tilemap`, its `TileCollider`'s solid tiles; `"alpha"` the outline of the
//! pictures it draws where their alpha is half or more, traced on whole pixels and
//! simplified to at most 32 edges (a `Rect`, or a picture with no pixels here, its box);
//! `"auto"` the collider when it has one, else the alpha. A map's tiles are joined into
//! long edges (`outline.rs`), so a wall of forty tiles is four.
//!
//! What is kept from one picture to the next is kept with the bytes it was made from and
//! compared with them each time, never trusted by a version or a slot: a picture's outline
//! with its part's alpha, a map's with its text, a light's map with its place, reach and
//! every edge it was made from. However the world got to a state (a seek, a restore, a
//! reset, a slot used again), the shadows are those a fresh game draws.

use frost_core::{ComponentId, Entity, Rows, Schema, Value, World};
use frost_gfx::lit2d::shadows::{map, Edge, Map, EDGES2D, SHADOWED2D};
use frost_gfx::{Light2d, Quad, Texels};

use super::outline::{self, Corner};
use crate::pictures::Picture;

/// The schema of `Occluder`.
pub(crate) fn schema() -> Schema {
    Schema::new("Occluder")
        .field("shape", Value::Str("auto".to_owned()))
        .words("shape", &["auto", "alpha", "collider"])
}

/// What the renderer keeps for shadows.
#[derive(Debug, Default)]
pub(crate) struct Shadows {
    /// `Occluder`, once a scene names one.
    pub(crate) occluder: Option<ComponentId>,
    /// `Collider`, `TileCollider` and `Tilemap` this picture, read by name.
    named: [Option<ComponentId>; 3],
    /// Whether a light of this picture casts shadows: else no occluder is looked at.
    wanted: bool,
    /// The quads things that cast by what they draw drew this picture, in the world's units.
    drawn: Vec<Quad>,
    /// Pictures' outlines, each with its part and the part's alpha it was traced from.
    traced: Vec<Traced>,
    /// Maps' outlines, each with the text and the solid characters it was made from.
    tiled: Vec<Tiled>,
    /// Each map made, with the numbers it was made from and whether this picture used it.
    kept: Vec<(Vec<i32>, Map, bool)>,
    /// A light's edges and the numbers its map is made from, kept for their memory.
    mine: Vec<Edge>,
    key: Vec<i32>,
    /// This picture's maps, a row a shadowed light.
    pub(crate) maps: Vec<Map>,
    /// This picture's occluders: the box round each one's edges and where they are.
    pieces: Vec<([i32; 4], std::ops::Range<usize>)>,
    edges: Vec<Edge>,
}

#[derive(Debug)]
struct Traced {
    image: u32,
    part: [u32; 4],
    solid: Vec<bool>,
    loops: Vec<Vec<Corner>>,
    used: bool,
}

#[derive(Debug)]
struct Tiled {
    rows: String,
    solid: String,
    loops: Vec<Vec<Corner>>,
    used: bool,
}

/// A thing's place, turn (degrees) and scale.
pub(crate) type Pose<'a> = &'a dyn Fn(Entity) -> Option<([f64; 2], f64, [f64; 2])>;

/// A number of world units in 16ths, held where the maps' products stay whole.
fn sixteenths(v: f64) -> i32 {
    (v * 16.0).round().clamp(-f64::from(1 << 30), f64::from(1 << 30)) as i32
}

/// Pushes the edges of the loop `points` (world units) to `edges`, the other way round when
/// `reverse`, an edge of no length left out.
fn ring(points: &[[f64; 2]], reverse: bool, edges: &mut Vec<Edge>) {
    let whole: Vec<[i32; 2]> = points.iter().map(|p| [sixteenths(p[0]), sixteenths(p[1])]).collect();
    let n = whole.len();
    for i in 0..n {
        let (a, b) = (whole[i], whole[(i + 1) % n]);
        let (a, b) = if reverse { (b, a) } else { (a, b) };
        if a != b {
            edges.push([a[0], a[1], b[0], b[1]]);
        }
    }
}

/// `local` points turned by `turn` (radians) and moved to `at`.
fn placed(local: &[[f64; 2]], at: [f64; 2], turn: f64) -> Vec<[f64; 2]> {
    let (s, c) = (frost_core::math::sin(turn), frost_core::math::cos(turn));
    local.iter().map(|p| [at[0] + p[0] * c - p[1] * s, at[1] + p[0] * s + p[1] * c]).collect()
}

/// Twice the area of `points`, anticlockwise above 0.
fn area(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    (0..n).map(|i| points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1]).sum()
}

/// `count` corners round an ellipse of half-sizes `half` about `centre`, a sixteenth of a
/// turn apart, anticlockwise from the angle `from`.
fn round(count: u32, half: [f64; 2], from: f64, centre: [f64; 2]) -> impl Iterator<Item = [f64; 2]> {
    (0..count).map(move |k| {
        let a = from + std::f64::consts::PI * f64::from(k) / 8.0;
        [centre[0] + half[0] * frost_core::math::cos(a), centre[1] + half[1] * frost_core::math::sin(a)]
    })
}

/// A collider's outline about its thing, in the world's units, anticlockwise.
fn collider(world: &World, collider: ComponentId, row: usize, scale: [f64; 2]) -> Vec<[f64; 2]> {
    let number = |field| world.column_f32(collider, field).and_then(|c| c.get(row)).map_or(0.0, f64::from);
    let (w, h) = (number("w"), number("h"));
    let shape = world.column_str(collider, "shape").and_then(|c| c.get(row)).map_or("box", String::as_str);
    let mut points: Vec<[f64; 2]> = match shape {
        "circle" => round(16, [w * scale[0].abs() / 2.0; 2], 0.0, [0.0; 2]).collect(),
        "capsule" => {
            let (w, h) = (w * scale[0].abs(), h * scale[0].abs());
            let r = w.min(h) / 2.0;
            let pi = std::f64::consts::PI;
            if h >= w {
                let reach = (h - w) / 2.0;
                round(9, [r; 2], 0.0, [0.0, reach]).chain(round(9, [r; 2], pi, [0.0, -reach])).collect()
            } else {
                let reach = (w - h) / 2.0;
                round(9, [r; 2], -pi / 2.0, [reach, 0.0])
                    .chain(round(9, [r; 2], pi / 2.0, [-reach, 0.0]))
                    .collect()
            }
        }
        "polygon" => {
            let points =
                world.column_str(collider, "points").and_then(|c| c.get(row)).map_or("", String::as_str);
            points
                .split_whitespace()
                .filter_map(|corner| {
                    let (x, y) = corner.split_once(',')?;
                    Some([x.parse::<f64>().ok()? * scale[0], y.parse::<f64>().ok()? * scale[1]])
                })
                .collect()
        }
        _ => {
            let (x, y) = (w * scale[0].abs() / 2.0, h * scale[1].abs() / 2.0);
            vec![[-x, -y], [x, -y], [x, y], [-x, y]]
        }
    };
    if area(&points) < 0.0 {
        points.reverse();
    }
    points
}

impl Shadows {
    /// Declares `Occluder`, once.
    pub(crate) fn declare(&mut self, world: &mut World) -> Result<(), frost_core::WorldError> {
        if self.occluder.is_none() {
            self.occluder = Some(world.declare(schema())?);
        }
        Ok(())
    }

    /// Takes this picture's occluders that the world places (a collider, a map's solid
    /// tiles), `pose` placing each thing, when one of `lights` asks for shadows (its
    /// [`Light2d::shadow`] 1); the quads things draw follow ([`Self::take`]).
    pub(crate) fn place(&mut self, world: &World, pose: Pose<'_>, lights: &[Light2d]) {
        self.edges.clear();
        self.pieces.clear();
        self.traced.iter_mut().for_each(|traced| traced.used = false);
        self.tiled.iter_mut().for_each(|tiled| tiled.used = false);
        self.named = ["Collider", "TileCollider", "Tilemap"].map(|name| world.component(name));
        self.wanted = lights.iter().any(|light| light.shadow > 0);
        self.drawn.clear();
        let Some(occluder) = self.occluder.filter(|_| self.wanted) else { return };
        let shapes = world.column_str(occluder, "shape").unwrap_or_default();
        let [collider, tiles, tilemap] = self.named;
        let row =
            |entity: Entity, component: Option<ComponentId>| component.and_then(|c| world.row(entity, c));
        for (at, entity) in world.entities(occluder).enumerate() {
            let shape = shapes.get(at).map_or("auto", String::as_str);
            let start = self.edges.len();
            if let (Some(map), Some((place, _, scale))) = (row(entity, tilemap), pose(entity)) {
                let solid = match row(entity, tiles).filter(|_| shape != "alpha") {
                    Some(at) => {
                        tiles.and_then(|c| world.column_str(c, "solid")).and_then(|c| c.get(at)).cloned()
                    }
                    None if shape == "collider" => None,
                    // A map with no collider: every tile it draws.
                    None => Some(String::new()),
                };
                if let Some(solid) = solid {
                    self.tiles(world, tilemap, map, &solid, (place, scale));
                }
            } else if let (Some(at), true) = (row(entity, collider), shape != "alpha") {
                if let Some((place, turn, scale)) = pose(entity) {
                    let local = self::collider(world, collider.expect("a row of it"), at, scale);
                    ring(&placed(&local, place, turn.to_radians()), false, &mut self.edges);
                }
            }
            self.piece(start);
        }
    }

    /// Takes a quad `entity` drew, in the world's units, when it occludes by what it draws
    /// (`row_of` its row in a component): a picture's outline or a rectangle, not a map's
    /// tiles, which cast by cell, and not a thing that casts by its collider.
    pub(crate) fn take(
        &mut self,
        world: &World,
        (entity, quad): (Entity, &Quad),
        row_of: &dyn Fn(Entity, ComponentId) -> Option<usize>,
    ) {
        let Some(occluder) = self.occluder.filter(|_| self.wanted && quad.shape.is_none()) else { return };
        let Some(at) = row_of(entity, occluder) else { return };
        let [collider, _, tilemap] = self.named.map(|c| c.and_then(|c| row_of(entity, c)));
        let shape =
            world.column_str(occluder, "shape").and_then(|c| c.get(at)).map_or("auto", String::as_str);
        if tilemap.is_some() || shape == "collider" || (shape == "auto" && collider.is_some()) {
            return;
        }
        self.drawn.push(*quad);
    }

    /// Makes this picture's maps and gives each shadowed light of `lights` its row: those
    /// whose [`Light2d::shadow`] asks (1), at their places `at` (world units and reach),
    /// among the occluders taken ([`Self::place`], [`Self::take`]).
    pub(crate) fn cast(&mut self, (lights, at): (&mut [Light2d], &[[f32; 3]]), pictures: &[Picture]) {
        self.maps.clear();
        let drawn = std::mem::take(&mut self.drawn);
        for quad in &drawn {
            let start = self.edges.len();
            self.quad(quad, pictures);
            self.piece(start);
        }
        self.drawn = drawn;
        self.traced.retain(|traced| traced.used);
        self.tiled.retain(|tiled| tiled.used);
        if self.occluder.is_none() {
            lights.iter_mut().for_each(|light| light.shadow = 0);
            return;
        }
        self.kept.iter_mut().for_each(|kept| kept.2 = false);
        let (mut used, mut left_out) = (0usize, 0usize);
        let (mut mine, mut key) = (std::mem::take(&mut self.mine), std::mem::take(&mut self.key));
        for (light, at) in lights.iter_mut().zip(at) {
            if light.shadow == 0 {
                continue;
            }
            let [x, y, range] = at.map(f64::from);
            let (x, y, reach) = (sixteenths(x), sixteenths(y), sixteenths(range).max(0));
            let reached = [
                x.saturating_sub(reach),
                y.saturating_sub(reach),
                x.saturating_add(reach),
                y.saturating_add(reach),
            ];
            let meets = |b: &[i32; 4]| {
                b[0] <= reached[2] && reached[0] <= b[2] && b[1] <= reached[3] && reached[1] <= b[3]
            };
            mine.clear();
            for (bounds, range) in &self.pieces {
                if meets(bounds) {
                    mine.extend(self.edges[range.clone()].iter().filter(|e| meets(&bounding(e))));
                }
            }
            // Past the bound: the edges nearest the light, the rest counted.
            let room = EDGES2D - used;
            if mine.len() > room {
                let away = |e: &Edge| {
                    let b = bounding(e);
                    let d = |low: i32, high: i32, v: i32| i64::from((low - v).max(v - high).max(0));
                    d(b[0], b[2], x).pow(2) + d(b[1], b[3], y).pow(2)
                };
                // The edge itself in the key: two that compare equal are the same edge, so an
                // unstable sort (a third of a stable one's code) gives what a stable one does.
                mine.sort_unstable_by_key(|e| (away(e), *e));
                left_out += mine.len() - room;
                mine.truncate(room);
            }
            used += mine.len();
            key.clear();
            key.extend([x, y, reach].iter().chain(mine.iter().flatten()));
            let at = match self.kept.iter().position(|(was, _, taken)| !taken && *was == key) {
                Some(at) => at,
                None => {
                    frost_profile::count("lights2d.maps_made", 1);
                    self.kept.push((key.clone(), map([x, y], reach, &mine), false));
                    self.kept.len() - 1
                }
            };
            self.kept[at].2 = true;
            self.maps.push(self.kept[at].1);
            light.shadow = self.maps.len() as u8;
        }
        self.kept.retain(|kept| kept.2);
        (self.mine, self.key) = (mine, key);
        frost_profile::count("lights2d.edges", used as u64);
        frost_profile::count("lights2d.edges_left_out", left_out as u64);
    }

    /// The edges from `start` on as one piece with its box.
    fn piece(&mut self, start: usize) {
        let edges = &self.edges[start..];
        if edges.is_empty() {
            return;
        }
        let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for edge in edges {
            let b = bounding(edge);
            bounds = [bounds[0].min(b[0]), bounds[1].min(b[1]), bounds[2].max(b[2]), bounds[3].max(b[3])];
        }
        self.pieces.push((bounds, start..self.edges.len()));
    }

    /// The edges of a map's solid tiles (`solid` its solid characters, or empty for every
    /// tile drawn), its corner at `place`, scaled by `scale`.
    fn tiles(
        &mut self,
        world: &World,
        tilemap: Option<ComponentId>,
        row: usize,
        solid: &str,
        (place, scale): ([f64; 2], [f64; 2]),
    ) {
        let Some(tilemap) = tilemap else { return };
        let text =
            |field| world.column_str(tilemap, field).and_then(|c| c.get(row)).map_or("", String::as_str);
        let whole = |field| world.column_i32(tilemap, field).and_then(|c| c.get(row)).unwrap_or(0);
        let rows = text("rows");
        let wide = whole("tile");
        let tall = match whole("tile_h") {
            0 => wide,
            tall => tall,
        };
        if wide <= 0 || tall <= 0 {
            return;
        }
        let at = match self.tiled.iter().position(|tiled| tiled.rows == rows && tiled.solid == solid) {
            Some(at) => at,
            None => {
                // A character a tile, past ASCII too.
                let lines: Vec<Vec<char>> = rows.lines().rev().map(|line| line.chars().collect()).collect();
                let columns = lines.iter().map(Vec::len).max().unwrap_or(0) as i32;
                let is_solid = |c: i32, r: i32| {
                    let tile = lines[r as usize].get(c as usize).copied().unwrap_or(' ');
                    if solid.is_empty() {
                        tile != ' ' && tile != '.'
                    } else {
                        solid.contains(tile)
                    }
                };
                let loops = outline::loops(columns, lines.len() as i32, &is_solid);
                self.tiled.push(Tiled { rows: rows.to_owned(), solid: solid.to_owned(), loops, used: false });
                self.tiled.len() - 1
            }
        };
        self.tiled[at].used = true;
        let cell = [f64::from(wide) * scale[0], f64::from(tall) * scale[1]];
        let reverse = cell[0] * cell[1] < 0.0;
        for corners in &self.tiled[at].loops {
            let points: Vec<[f64; 2]> = corners
                .iter()
                .map(|c| [place[0] + f64::from(c[0]) * cell[0], place[1] + f64::from(c[1]) * cell[1]])
                .collect();
            ring(&points, reverse, &mut self.edges);
        }
    }

    /// The edges of a quad a thing drew: its picture's outline where it has pixels here,
    /// else its box.
    fn quad(&mut self, quad: &Quad, pictures: &[Picture]) {
        let (w, h) = (f64::from(quad.w), f64::from(quad.h));
        let (at, turn) = ([f64::from(quad.x), f64::from(quad.y)], f64::from(quad.rotation));
        if let Some(traced) = quad.image.and_then(|image| self.traced(image, quad.uv, pictures)) {
            let (image, [x0, _, _, y1], uv) = traced;
            let spread = pictures[image as usize].spread();
            let (sw, sh) = (f64::from(spread.0), f64::from(spread.1));
            let uv = uv.map(f64::from);
            let a = w / ((uv[2] - uv[0]) * sw);
            let b = -h / ((uv[1] - uv[3]) * sh);
            let at_traced = self.traced.iter().position(|t| t.image == image && t.part == traced.1);
            let Some(index) = at_traced else { return };
            for corners in &self.traced[index].loops {
                let local: Vec<[f64; 2]> = corners
                    .iter()
                    .map(|c| {
                        let u = (f64::from(x0) + f64::from(c[0])) / sw;
                        let v = (f64::from(y1) - f64::from(c[1])) / sh;
                        [((u - uv[0]) / (uv[2] - uv[0]) - 0.5) * w, ((v - uv[3]) / (uv[1] - uv[3]) - 0.5) * h]
                    })
                    .collect();
                ring(&placed(&local, at, turn), a * b < 0.0, &mut self.edges);
            }
            return;
        }
        let (x, y) = (w / 2.0, h / 2.0);
        let local = [[-x, -y], [x, -y], [x, y], [-x, y]];
        ring(&placed(&local, at, turn), w * h < 0.0, &mut self.edges);
    }

    /// The outline of the part `uv` of picture `image`, traced when first asked and again
    /// when its alpha is not what it was traced from: its picture, part and uv, or None
    /// when the picture has no pixels here or the part is empty.
    fn traced(
        &mut self,
        image: u32,
        uv: [f32; 4],
        pictures: &[Picture],
    ) -> Option<(u32, [u32; 4], [f32; 4])> {
        let picture = pictures.get(image as usize)?;
        let (width, height) = (picture.width, picture.height);
        let rgba = picture.texels == Texels::Rgba8 && picture.pixels.len() == (width * height * 4) as usize;
        if !rgba && picture.alpha.len() != (width * height) as usize {
            return None;
        }
        let alpha = |x: u32, y: u32| match rgba {
            true => picture.pixels[((y * width + x) * 4 + 3) as usize],
            false => picture.alpha[(y * width + x) as usize],
        };
        let spread = picture.spread();
        let side = |a: f32, b: f32, size: u32, most: u32| {
            let edge = |v: f32| ((f64::from(v) * f64::from(size)).round().max(0.0) as u32).min(most);
            (edge(a.min(b)), edge(a.max(b)))
        };
        let (x0, x1) = side(uv[0], uv[2], spread.0, width);
        let (y0, y1) = side(uv[1], uv[3], spread.1, height);
        if x1 <= x0 || y1 <= y0 || uv[0] == uv[2] || uv[1] == uv[3] {
            return None;
        }
        let part = [x0, y0, x1, y1];
        let (columns, rows) = (x1 - x0, y1 - y0);
        // The part's cells, row 0 at its bottom: solid where alpha is half or more.
        let solid: Vec<bool> = (0..rows)
            .flat_map(|r| (0..columns).map(move |c| (c, r)))
            .map(|(c, r)| alpha(x0 + c, y1 - 1 - r) >= 128)
            .collect();
        match self.traced.iter_mut().find(|t| t.image == image && t.part == part) {
            Some(traced) if traced.solid == solid => traced.used = true,
            found => {
                let loops = outline::simplified(&outline::loops(columns as i32, rows as i32, &|c, r| {
                    solid[(r as u32 * columns + c as u32) as usize]
                }));
                let traced = Traced { image, part, solid, loops, used: true };
                match found {
                    Some(was) => *was = traced,
                    None => self.traced.push(traced),
                }
            }
        }
        Some((image, part, uv))
    }
}

/// Of the picture's lights `ranked` (brightest first), the first [`SHADOWED2D`] that ask
/// cast shadows; the rest light unshadowed.
pub(super) fn ration(ranked: &mut [super::Ranked]) {
    let mut casting = 0;
    for ranked in ranked {
        casting += usize::from(ranked.2.shadow);
        if casting > SHADOWED2D {
            ranked.2.shadow = 0;
        }
    }
    frost_profile::count("lights2d.shadowed", casting.min(SHADOWED2D) as u64);
    frost_profile::count("lights2d.unshadowed", casting.saturating_sub(SHADOWED2D) as u64);
}

impl super::Lit {
    /// Takes the occluders the world places for this picture's shadows: `xs`, `ys` the
    /// things' places by their row of `Transform`, `turned` a composed turn and scale.
    pub(super) fn place(
        &mut self,
        eyes: &frost_core::Eyes,
        (xs, ys): (crate::placed::Coords<'_>, crate::placed::Coords<'_>),
        turned: &dyn Fn(Entity) -> Option<(f32, f32, f32)>,
    ) {
        let world = eyes.world();
        let (transform, rotation) = (self.transform, self.rotation);
        let scale = world.component("Scale");
        let column =
            |c: Option<ComponentId>, field| c.and_then(|c| world.column_f32(c, field)).unwrap_or_default();
        let (angles, wide, tall) = (column(rotation, "angle"), column(scale, "x"), column(scale, "y"));
        let pose = |entity: Entity| {
            let row = world.row(entity, transform?).filter(|_| eyes.see(entity))?;
            let own = |c: Option<ComponentId>, column: Rows<'_, f32>, or: f32| {
                c.and_then(|c| world.row(entity, c)).and_then(|at| column.get(at)).unwrap_or(or)
            };
            let (turn, x, y) = turned(entity).unwrap_or_else(|| {
                (own(rotation, angles, 0.0), own(scale, wide, 1.0), own(scale, tall, 1.0))
            });
            let place = [f64::from(xs.at(row)), f64::from(ys.at(row))];
            Some((place, f64::from(turn), [f64::from(x), f64::from(y)]))
        };
        self.shadows.place(world, &pose, &self.list);
    }
}

impl crate::Renderer {
    /// How many lights of a 2D world cast shadows and how many edges its occluders have at
    /// most (`frost check` holds them to `lit2d::shadows::SHADOWED2D` and `EDGES2D`).
    pub fn shadows_counted(world: &World) -> (usize, usize) {
        counted(world)
    }

    /// Declares `Occluder` in this 2D world, for a game with 2D lights whose scenes give a
    /// thing one: what it draws, its collider or its map's solid tiles cast shadows.
    pub fn declare_occluders(&mut self, world: &mut World) -> Result<(), frost_core::WorldError> {
        self.lit.shadows.declare(world)
    }
}

/// The box round an edge.
fn bounding(e: &Edge) -> [i32; 4] {
    [e[0].min(e[2]), e[1].min(e[3]), e[0].max(e[2]), e[1].max(e[3])]
}

/// How many lights of `world` cast shadows and how many edges its occluders have at most,
/// for `frost check` (a picture's alpha counted at its most, 32).
pub(crate) fn counted(world: &World) -> (usize, usize) {
    let shadowed = world
        .component("Light")
        .and_then(|light| world.column_bool(light, "shadows"))
        .map_or(0, |shadows| shadows.iter().filter(|s| *s).count());
    let Some(occluder) = world.component("Occluder") else { return (shadowed, 0) };
    let mut shadows = Shadows { occluder: Some(occluder), ..Shadows::default() };
    let [collider, tilemap, tiles] =
        ["Collider", "Tilemap", "TileCollider"].map(|name| world.component(name));
    let mut edges = 0;
    for entity in world.entities(occluder) {
        let row = |c: Option<ComponentId>| c.and_then(|c| world.row(entity, c));
        if let Some(map) = row(tilemap) {
            let solid = row(tiles)
                .and_then(|at| {
                    tiles.and_then(|c| world.column_str(c, "solid")).and_then(|c| c.get(at)).cloned()
                })
                .unwrap_or_default();
            let before = shadows.edges.len();
            shadows.tiles(world, tilemap, map, &solid, ([0.0; 2], [1.0; 2]));
            edges += shadows.edges.len() - before;
        } else if let Some(at) = row(collider) {
            edges += self::collider(world, collider.expect("a row of it"), at, [1.0; 2]).len();
        } else {
            edges += outline::MOST;
        }
    }
    (shadowed, edges)
}
