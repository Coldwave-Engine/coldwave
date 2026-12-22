//! What is drawn at a point of the frame: the batch a frame is drawn from, asked
//! instead of drawn. No graphics device is needed, so a tool can say which entity put a
//! pixel on the screen without taking a picture.
//!
//! Only the protocol asks (`asks`, which `frost_remote`'s `protocol` turns on): a player
//! has the types and none of the asking.
#![cfg_attr(not(feature = "asks"), allow(dead_code, unused_imports))]

use frost_core::{Entity, World};
use frost_gfx::{Camera, Quad};

use crate::{Picture, Renderer};

/// What an entity draws with at a point: the component the pixel came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drawn {
    /// A `Rect`: one flat colour.
    Rect,
    /// A `Sprite`: a picture, or pieces of one.
    Sprite,
    /// A `Text`: a letter, or its shadow.
    Text,
    /// A `Tilemap`: a tile.
    Tilemap,
    /// A `Shape`: a ring, a disc or a line.
    Shape,
}

impl Drawn {
    /// The name of the component, as a scene file writes it.
    pub fn component(self) -> &'static str {
        match self {
            Self::Rect => "Rect",
            Self::Sprite => "Sprite",
            Self::Text => "Text",
            Self::Tilemap => "Tilemap",
            Self::Shape => "Shape",
        }
    }
}

/// One entity that draws at a point of the frame, or in a box of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The entity.
    pub entity: Entity,
    /// What it draws there with.
    pub drawn: Drawn,
    /// The layer it is drawn in.
    pub layer: i32,
    /// How much of what is behind it it covers there, 0 to 255: its colour's alpha, its
    /// `Opacity`, and its picture's alpha at that point. Never 0: what draws nothing at
    /// the point is not a hit. Asked of a box, its picture is left out.
    pub alpha: u8,
    /// Its picture's own alpha at the point, 1 to 255, and 255 where it draws with no
    /// picture. `None` when a box was asked, where no one point is meant.
    pub picture: Option<u8>,
    /// Whether it is added to what is behind it and hides nothing: a `Blend` with `add`.
    pub added: bool,
    /// For a tile at a point, its column, from 0 at the left, and its row, from 0 at
    /// the first line of the map's `rows`.
    pub cell: Option<(u32, u32)>,
    /// The share of the frame, 0 to 1, that the box around everything the entity draws
    /// with this component covers: near 1 for a backdrop.
    pub fills: f32,
    /// That box, in the frame's units: left, bottom, right, top. It stands upright
    /// around what is turned, is not cut at the frame's edges, and for a tilemap is
    /// around the tiles that touch the frame, the only ones drawn.
    pub bounds: [f32; 4],
    /// For what is turned: the box around the same quads measured along their own
    /// sides, as it would stand unturned about its own middle (left, bottom, right,
    /// top), and how far it is turned about that middle, in degrees anticlockwise,
    /// above -180 and up to 180. Turned so, it is where the entity is drawn: its
    /// scale and its pivot are in it. `None` when nothing is turned, and when the
    /// quads are not all turned alike, where no one box says it.
    pub turned: Option<([f32; 4], f32)>,
}

/// Each hit's place in the list of hits, by its thing's slot and what it draws with: a map
/// beside the list, so a quad finds its own hit at once and the list keeps its order.
type Found = std::collections::HashMap<(u32, Drawn), usize, std::hash::BuildHasherDefault<Mixed>>;

/// The hash of a slot and a component for [`Found`]: a multiply and a turn a word, as
/// rustc's own maps hash (the standard one, which resists a chosen key, cost more than
/// the rest of asking a quad at 100,000 things). No key here is chosen by a player.
#[derive(Default)]
struct Mixed(u64);

impl std::hash::Hasher for Mixed {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }

    fn write_isize(&mut self, word: isize) {
        self.write_u64(word as u64);
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// How much a quad covers at a point, in the batch's units, and its picture's own alpha
/// there (255 with no picture): `(0, 0)` outside it and where its picture is clear.
fn cover(quad: &Quad, pictures: &[Picture], at: (f32, f32)) -> (u8, u8) {
    if quad.w == 0.0 || quad.h == 0.0 {
        return (0, 0);
    }
    // The point as the quad sees it: turned back, counted from its centre.
    let (sin, cos) = quad.rotation.sin_cos();
    let (dx, dy) = (at.0 - quad.x, at.1 - quad.y);
    let (across, up) = ((dx * cos + dy * sin) / quad.w, (dy * cos - dx * sin) / quad.h);
    if !(-0.5..0.5).contains(&across) || !(-0.5..0.5).contains(&up) {
        return (0, 0);
    }
    let field = quad.shape.filter(|shape| shape.kind == frost_gfx::ShapeKind::Field);
    if let Some(shape) = quad.shape.filter(|_| field.is_none()) {
        let inside = shaped(&shape, (across * quad.w.abs(), up * quad.h.abs()), (quad.w.abs(), quad.h.abs()));
        return if inside { (quad.color.a, 255) } else { (0, 0) };
    }
    let Some(picture) = quad.image.and_then(|image| pictures.get(image as usize)) else {
        return (quad.color.a, 255);
    };
    let [left, top, right, bottom] = quad.uv;
    let (u, v) = (left + (right - left) * (across + 0.5), top + (bottom - top) * (0.5 - up));
    // A part is a share of the picture as the device holds it, which in blocks may run past it.
    let texel = |part: f32, size: u32, spread: u32| match quad.wrap {
        true => ((part.rem_euclid(1.0) * spread as f32) as u32).min(size.saturating_sub(1)),
        false => ((part * spread as f32) as u32).min(size.saturating_sub(1)),
    };
    let spread = picture.spread();
    let (x, y) = (texel(u, picture.width, spread.0), texel(v, picture.height, spread.1));
    let at = (y * picture.width + x) as usize;
    // A picture in blocks keeps its alpha apart, as does one whose pixels were let go
    // (`Renderer::let_go_of_pictures`); one in blocks with none kept is solid.
    let alpha = match picture.texels {
        frost_gfx::Texels::Rgba8 if picture.alpha.is_empty() => {
            picture.pixels.get(at * 4 + 3).copied().unwrap_or(0)
        }
        _ => picture.alpha.get(at).copied().unwrap_or(255),
    };
    // A field's alpha is its distance: the letter is where the edge, moved out, has it.
    if let Some(shape) = field {
        let inside = (0.5 - f32::from(alpha) / 255.0) * 2.0 * shape.to <= shape.width;
        return if inside { (quad.color.a, 255) } else { (0, 0) };
    }
    (((u16::from(alpha) * u16::from(quad.color.a) + 127) / 255) as u8, alpha)
}

/// Whether a point of a quad's rectangle, from its middle in its own units, is in the
/// shape drawn there: the shader's sums, without its smoothing of the edge.
fn shaped(shape: &frost_gfx::Shape, (x, y): (f32, f32), (w, h): (f32, f32)) -> bool {
    use frost_gfx::ShapeKind;
    let (half_x, half_y) = ((w / 2.0).max(1e-6), (h / 2.0).max(1e-6));
    let (inside, along) = match shape.kind {
        ShapeKind::Line => (y.abs() <= shape.width / 2.0, x + half_x),
        // A skin's triangle is asked as the box that holds it.
        ShapeKind::Triangle => (true, 0.0),
        kind => {
            let (qx, qy) = (x / half_x, y / half_y);
            let r = (qx * qx + qy * qy).sqrt();
            let grows =
                ((x / (half_x * half_x)).powi(2) + (y / (half_y * half_y)).powi(2)).sqrt() / r.max(1e-6);
            let distance = (r - 1.0) / grows.max(1e-6);
            let band = kind == ShapeKind::Disc || -distance <= shape.width;
            let turn = std::f32::consts::TAU;
            let angle = (qy.atan2(qx) - shape.from).rem_euclid(turn);
            let span = shape.to - shape.from;
            (distance <= 0.0 && band && (span >= turn || angle <= span), angle * (half_x + half_y) / 2.0)
        }
    };
    inside && (shape.dash <= 0.0 || along.rem_euclid(2.0 * shape.dash) < shape.dash)
}

/// The box around a quad, turned as it is: left, bottom, right, top.
fn bounds(quad: &Quad) -> [f32; 4] {
    let (sin, cos) = quad.rotation.sin_cos();
    let (w, h) = (quad.w.abs() / 2.0, quad.h.abs() / 2.0);
    let (across, up) = (w * cos.abs() + h * sin.abs(), w * sin.abs() + h * cos.abs());
    [quad.x - across, quad.y - up, quad.x + across, quad.y + up]
}

/// `around` grown to hold `other` too.
fn joined(around: [f32; 4], other: [f32; 4]) -> [f32; 4] {
    [around[0].min(other[0]), around[1].min(other[1]), around[2].max(other[2]), around[3].max(other[3])]
}

/// A turn in radians as degrees above -180 and up to 180.
fn degrees(turn: f32) -> f32 {
    let angle = turn.to_degrees().rem_euclid(360.0);
    if angle > 180.0 {
        angle - 360.0
    } else {
        angle
    }
}

/// The quads of one hit, seen along their own sides: the turn they share, and the box
/// around them where every point is turned back by it about the frame's origin.
#[derive(Clone, Copy)]
struct Along {
    turn: f32,
    around: [f32; 4],
    /// Whether every quad so far is turned by `turn`.
    alike: bool,
}

impl Along {
    fn add(along: &mut Option<Self>, quad: &Quad) {
        let turn = along.map_or(quad.rotation, |along| along.turn);
        let (sin, cos) = turn.sin_cos();
        // The quad's middle turned back; its own sides are then across and up.
        let (x, y) = (quad.x * cos + quad.y * sin, quad.y * cos - quad.x * sin);
        let (w, h) = (quad.w.abs() / 2.0, quad.h.abs() / 2.0);
        let own = [x - w, y - h, x + w, y + h];
        *along = Some(match *along {
            None => Self { turn, around: own, alike: true },
            Some(so_far) => Self {
                around: joined(so_far.around, own),
                alike: so_far.alike && quad.rotation == turn,
                ..so_far
            },
        });
    }

    /// The box as it stands unturned about its own middle, and the turn in degrees:
    /// none for quads that are not turned or not turned alike.
    fn turned(self) -> Option<([f32; 4], f32)> {
        let angle = degrees(self.turn);
        // Under what three places show, it is not turned: a whole turn is none. Nor
        // is a turn that is no number one.
        if !self.alike || !angle.is_finite() || angle.abs() < 0.0005 {
            return None;
        }
        let [left, bottom, right, top] = self.around;
        let (sin, cos) = self.turn.sin_cos();
        // The box's middle, turned forward again to where it is in the frame.
        let (x, y) = ((left + right) / 2.0, (bottom + top) / 2.0);
        let (x, y) = (x * cos - y * sin, x * sin + y * cos);
        let (w, h) = ((right - left) / 2.0, (top - bottom) / 2.0);
        Some(([x - w, y - h, x + w, y + h], angle))
    }
}

#[cfg(feature = "asks")]
impl Renderer {
    /// Every entity that draws at the point `at` of the frame `camera` describes, the one
    /// in front first: what [`Renderer::render`] would draw there, asked and not drawn.
    /// An entity is named once for each component it draws there with. A sprite counts
    /// only where its picture is not clear. Draws nothing and needs no graphics device.
    pub fn under(&mut self, world: &World, camera: Camera, at: (f32, f32)) -> Vec<Hit> {
        self.under_seeing(world, camera, at, None)
    }

    /// [`Renderer::under`] in the picture of the world's rectangle `seen` that
    /// [`Renderer::render_seeing`] draws, `at` in the frame's units as there.
    pub fn under_seeing(
        &mut self,
        world: &World,
        camera: Camera,
        at: (f32, f32),
        seen: Option<[f32; 4]>,
    ) -> Vec<Hit> {
        self.batch_to_ask(world, camera, seen);
        let point = |quad: &Quad| cover(quad, &self.pictures, at);
        // A mask cuts where its picture, times its colour, has half its alpha or more
        // (`mask.wgsl`): what it does not show there is not drawn there.
        let cuts = |quad: &Quad| {
            let (alpha, _) = point(quad);
            2 * u32::from(alpha) * 255 >= 255 * 255
        };
        let every = 0..self.order.places().len();
        let mut hits = self.hits(
            world,
            every.clone().rev(),
            |quad| Some(point(quad)).filter(|(alpha, _)| *alpha > 0),
            cuts,
        );
        for hit in hits.iter_mut().filter(|hit| hit.drawn == Drawn::Tilemap) {
            hit.cell = self.cell(world, camera, hit.entity, at);
        }
        self.fill(world, camera, &mut hits, every);
        hits
    }

    /// Every entity that draws something whose box touches the box `[left, bottom,
    /// right, top]` of the frame, the one in front first. Boxes only: a sprite is there
    /// though its picture is clear where the box is.
    pub fn within(&mut self, world: &World, camera: Camera, area: [f32; 4]) -> Vec<Hit> {
        self.within_seeing(world, camera, area, None)
    }

    /// [`Renderer::within`] in the picture of the world's rectangle `seen`.
    pub fn within_seeing(
        &mut self,
        world: &World,
        camera: Camera,
        area: [f32; 4],
        seen: Option<[f32; 4]>,
    ) -> Vec<Hit> {
        self.batch_to_ask(world, camera, seen);
        let every = 0..self.order.places().len();
        self.within_at(world, camera, area, every)
    }

    /// [`Renderer::within_seeing`] of the things `of` alone: what each of them draws whose
    /// box touches the box, the one in front first. It looks at their own quads and no
    /// others, whose places in the order drawn are found once for the batch: one thing is
    /// asked at the same cost in a world of any size, while the batch is kept. A thing not living draws nothing.
    pub fn within_of(
        &mut self,
        world: &World,
        camera: Camera,
        area: [f32; 4],
        seen: Option<[f32; 4]>,
        of: &[Entity],
    ) -> Vec<Hit> {
        self.batch_to_ask(world, camera, seen);
        let mut places: Vec<usize> = Vec::new();
        for thing in of.iter().filter(|thing| world.entity_at(thing.index()) == Some(**thing)) {
            let slot_at = |made: u32| self.sorted[made as usize].2;
            places.extend(self.order.places_of(thing.index(), slot_at).iter().map(|(_, at)| *at as usize));
        }
        places.sort_unstable();
        places.dedup();
        self.within_at(world, camera, area, places)
    }

    /// What the quads drawn at `places` (in the order drawn) draw whose box touches `area`.
    fn within_at(
        &self,
        world: &World,
        camera: Camera,
        area: [f32; 4],
        places: impl IntoIterator<Item = usize, IntoIter: DoubleEndedIterator + Clone>,
    ) -> Vec<Hit> {
        let places = places.into_iter();
        let touches = |quad: &Quad| {
            let [left, bottom, right, top] = bounds(quad);
            left < area[2] && right > area[0] && bottom < area[3] && top > area[1]
        };
        // A thing in a mask is there only where the mask's box touches the box too.
        let counts = |quad: &Quad| (quad.color.a > 0 && touches(quad)).then_some((quad.color.a, 0));
        let mut hits =
            self.hits(world, places.clone().rev(), counts, |quad| quad.color.a > 0 && touches(quad));
        for hit in &mut hits {
            hit.picture = None;
        }
        self.fill(world, camera, &mut hits, places);
        hits
    }

    /// The last batch's quad drawn at `at` with its keys: the batch's `at`th quad.
    fn drawn_at(&self, at: usize) -> &(i32, f32, u32, u32, Quad, u32) {
        &self.sorted[self.order.places()[at] as usize]
    }

    /// What a quad of the batch is drawn with. Tiles are made last; a picture of
    /// letters is the font's.
    fn drawn(&self, quad: &Quad, made: u32) -> Drawn {
        let letters = quad.image.is_some_and(|image| self.pictures[image as usize].fixed);
        if quad.shape.is_some() {
            return Drawn::Shape;
        }
        match quad.image {
            None => Drawn::Rect,
            Some(_) if made >= self.tiles_from => Drawn::Tilemap,
            Some(_) if letters => Drawn::Text,
            Some(_) => Drawn::Sprite,
        }
    }

    /// The quads drawn at `places` (the one in front first) that `counts` gives an alpha
    /// and a picture's alpha for, as one hit for each entity and component in the order
    /// first met; of a quad in masks, only where each has a quad that `cuts` (`masked.rs`).
    /// Each quad finds its hit by its slot and component, in a map beside the list.
    fn hits(
        &self,
        world: &World,
        places: impl Iterator<Item = usize>,
        counts: impl Fn(&Quad) -> Option<(u8, u8)>,
        cuts: impl Fn(&Quad) -> bool,
    ) -> Vec<Hit> {
        let mut hits: Vec<Hit> = Vec::new();
        let mut found = Found::default();
        let (mut asked, mut looked) = (0, 0);
        for at in places {
            asked += 1;
            let (layer, _, slot, made, quad, _) = self.drawn_at(at);
            let Some((alpha, picture)) = counts(quad) else { continue };
            if !self.unmasked(at, &cuts) {
                continue;
            }
            let Some(entity) = world.entity_at(*slot) else { continue };
            let drawn = self.drawn(quad, *made);
            looked += 1;
            match found.get(&(*slot, drawn)).map(|at| &mut hits[*at]) {
                Some(hit) if alpha > hit.alpha => (hit.alpha, hit.picture) = (alpha, Some(picture)),
                Some(_) => {}
                None => {
                    found.insert((*slot, drawn), hits.len());
                    hits.push(Hit {
                        entity,
                        drawn,
                        layer: *layer,
                        alpha,
                        picture: Some(picture),
                        added: quad.add > 0.0,
                        cell: None,
                        fills: 0.0,
                        bounds: [0.0; 4],
                        turned: None,
                    })
                }
            }
        }
        frost_profile::work("quads_asked", asked);
        frost_profile::work("hits_looked_at", looked);
        hits
    }

    /// Which tile of a map is at a point of the frame: its column and its row.
    fn cell(&self, world: &World, view: Camera, map: Entity, at: (f32, f32)) -> Option<(u32, u32)> {
        let (row, place) = (world.row(map, self.tilemap)?, world.row(map, self.transform)?);
        let number = |field| world.column_f32(self.transform, field).map(|column| column.at(place));
        let whole = |field| world.column_i32(self.tilemap, field).map(|column| column.at(row) as f32);
        let (side, tall) = (whole("tile")?, whole("tile_h")?);
        let rise = if tall == 0.0 { side } else { tall };
        // The point in the map's own units: a map on the screen is in the frame's.
        let (middle, eye, zoom) = self.eye(world, view);
        let seen = match world.row(map, self.screen) {
            Some(_) => at,
            None => ((at.0 - middle.0) / zoom + eye.0, (at.1 - middle.1) / zoom + eye.1),
        };
        // A map drawn scaled about its place: the point scaled back into its grid.
        let scale = |component: Option<frost_core::ComponentId>, field| {
            let component = component?;
            Some(world.column_f32(component, field)?.at(world.row(map, component)?))
        };
        let (own, taken) = (self.scale, world.component(crate::INHERIT));
        let by = |field| scale(own, field).unwrap_or(1.0) * scale(taken, field).unwrap_or(1.0);
        let (wide, high) = (by("x"), by("y"));
        if wide == 0.0 || high == 0.0 {
            return None;
        }
        let column = ((seen.0 - number("x")?) / wide / side).floor();
        let up = ((seen.1 - number("y")?) / high / rise).floor();
        let lines = self.lines.of(row, "").lines.len() as f32;
        (column >= 0.0 && up >= 0.0 && up < lines).then_some((column as u32, (lines - 1.0 - up) as u32))
    }

    /// The part of the world the frame `view` shows: the world's left, bottom, right
    /// and top at the frame's edges, as the camera in `world` looks. What is on the
    /// screen is placed in the frame's own units and is not moved by it. Draws nothing
    /// and needs no graphics device.
    pub fn seen(&self, world: &World, view: Camera) -> [f32; 4] {
        let (middle, eye, zoom) = self.eye(world, view);
        let across = |edge: f32| (edge - middle.0) / zoom + eye.0;
        let up = |edge: f32| (edge - middle.1) / zoom + eye.1;
        [across(view.left), up(view.bottom), across(view.right), up(view.top)]
    }

    /// Says of each hit how much of the frame the box around all its quads covers,
    /// and where that box is: all its quads among those drawn at `places`, in the order
    /// drawn, each finding its hit by its slot and component.
    fn fill(&self, world: &World, view: Camera, hits: &mut [Hit], places: impl Iterator<Item = usize>) {
        const NONE: [f32; 4] = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        if hits.is_empty() {
            return;
        }
        let mut boxes = vec![NONE; hits.len()];
        let mut along: Vec<Option<Along>> = vec![None; hits.len()];
        let of: Found =
            hits.iter().enumerate().map(|(at, hit)| ((hit.entity.index(), hit.drawn), at)).collect();
        let mut asked = 0;
        for place in places {
            asked += 1;
            let (_, _, slot, made, quad, _) = self.drawn_at(place);
            let drawn = self.drawn(quad, *made);
            // One hit looked at, the quad's own: `hits_looked_at`.
            let found = of.get(&(*slot, drawn)).copied();
            let Some(at) = found.filter(|at| world.entity_at(*slot) == Some(hits[*at].entity)) else {
                continue;
            };
            boxes[at] = joined(boxes[at], bounds(quad));
            // A frame turned on its page is drawn a quarter turn more than its sprite,
            // which is not turned so.
            let quad = match self.quarters.binary_search(made) {
                Ok(_) => &Quad {
                    w: quad.h,
                    h: quad.w,
                    rotation: quad.rotation - std::f32::consts::FRAC_PI_2,
                    ..*quad
                },
                Err(_) => quad,
            };
            Along::add(&mut along[at], quad);
        }
        frost_profile::work("quads_asked", asked);
        frost_profile::work("hits_looked_at", asked);
        let frame = (view.right - view.left).abs() * (view.top - view.bottom).abs();
        let low = (view.left.min(view.right), view.bottom.min(view.top));
        let high = (view.left.max(view.right), view.bottom.max(view.top));
        for ((hit, [left, bottom, right, top]), along) in hits.iter_mut().zip(boxes).zip(along) {
            let (wide, tall) = (right.min(high.0) - left.max(low.0), top.min(high.1) - bottom.max(low.1));
            hit.bounds = [left, bottom, right, top];
            hit.turned = along.and_then(Along::turned);
            hit.fills = if frame > 0.0 { (wide.max(0.0) * tall.max(0.0) / frame).min(1.0) } else { 0.0 };
        }
    }
}
