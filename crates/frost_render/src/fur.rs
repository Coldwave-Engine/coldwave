//! Fur: a `Fur` beside a `Mesh` (`frost_core::fur_schema`) grows hair on its model, drawn as
//! tufts: ribbons of a few hairs each, rooted on the skin and bent by the thing's own joints
//! (`frost_gfx`'s `shaders/fur.wgsl`). A model's coat is worked out once (`fur/coat.rs`) and
//! shared by every thing drawn with it; how long, flat, curly, thick and wet it is are the
//! thing's own numbers, so a script changes them and nothing is made again. Drawing alone:
//! nothing of the world is written, and checksums do not move.
//!
//! A thing that fills the picture has its coat drawn several times over, each copy's tufts
//! moved a little over the skin ([`COPIES`]), so what is near costs drawing and no memory.
//! A thing far off is drawn with fewer tufts, the first by rank, each wider, so a tuft is
//! never finer than a few pixels; and where its hair would be shorter than a pixel, with
//! none: its body's own colour is what is left, reached by fading. Fur casts no shadow of
//! its own; its body does.
//!
//! A coat takes some 70 ms to work out on a desktop, so a played game grows it in pieces of a
//! frame ([`PIECE`]), those of the things there first, the nearest first, and then those it is
//! told it will show ([`crate::Renderer::grow_ahead`]). A picture read back waits for its own.

mod coat;
mod stands;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use frost_core::{Entity, Mat4, World, FUR};
use frost_gfx::{Color, MeshDraw, View3};

use crate::meshes::{Parts, DECLARED};
pub use stands::Hair;

/// What the name of a model's coat ends in, after the model's own.
const MODEL: &str = "#fur";

/// The tufts of a coat of density 1, and on a phone.
const TUFTS: [f32; 2] = [12_000.0, 5_000.0];

/// How many times over a coat is drawn at most, and on a phone, each time with its tufts moved
/// a little over the skin: a body that fills the picture has that many times its tufts.
const COPIES: [f32; 2] = [8.0, 2.0];

/// The most tufts a coat has, whatever its density: a skinned mesh's corners have an end.
const MOST: f32 = 50_000.0;

/// How many pixels wide a tuft is drawn at least, and on a phone: under it there are fewer.
const WIDE: [f32; 2] = [7.0, 10.0];

/// How many tufts lie over each place of the skin: enough that none of it shows.
const LAYERS: f32 = 5.0;

/// A coat that is made: whose, for which `comb`, how many tufts it was asked for, and what
/// its draws need of it ([`coat::Coat`]). None: no hair grows on that model.
#[derive(Debug)]
struct Made {
    file: String,
    comb: String,
    asked: usize,
    grown: Option<Grown>,
}

#[derive(Clone, Copy, Debug)]
struct Grown {
    count: usize,
    each: f32,
    long: f32,
    reach: f32,
}

/// The longest a frame of a played game spends growing coats, by the clock and not by a count
/// of tufts: a phone does less in a frame and takes more frames.
const PIECE: Duration = Duration::from_millis(4);

/// A coat a thing's `Mesh` and `Fur` ask for: the model, the `comb`, and the coat's density and
/// length ([`crate::Renderer::coats_shown`], [`crate::Renderer::grow_ahead`]).
#[derive(Clone, Debug, PartialEq)]
pub struct CoatOf {
    /// The `Mesh.file` it grows on.
    pub file: String,
    /// `Fur.comb`, a picture's name or none.
    pub comb: String,
    /// `Fur.density`.
    pub density: f32,
    /// `Fur.length`.
    pub length: f32,
}

/// What the renderer keeps of fur: the coats made, the one being made, and those a game shows
/// at some time, made ahead while it is played.
#[derive(Debug, Default)]
pub(crate) struct Coats {
    made: Vec<Made>,
    growing: Option<Growing>,
    ahead: Vec<CoatOf>,
    /// Whether a frame grows a piece of a coat ([`PIECE`]) and not all it shows.
    pieces: bool,
    /// Whether a splash covers the frame: then a program's first grows a piece too.
    covered: bool,
}

impl Coats {
    /// Whether the coat `of` is made, of `asked` tufts or more.
    fn has(&self, (file, comb): (&str, &str), asked: usize) -> bool {
        self.made.iter().any(|made| made.file == file && made.comb == comb && made.asked >= asked)
    }

    /// The picture `comb` is another: the coats combed by it are grown again, each shown as it
    /// was until then.
    pub(crate) fn comb_anew(&mut self, comb: &str) {
        self.made.iter_mut().filter(|made| made.comb == comb).for_each(|made| made.asked = 0);
        self.growing.take_if(|growing| growing.of.comb == comb);
    }

    /// Whether a coat grown, which may be asked to be thicker, or still to be grown ahead is
    /// combed by the picture `name`.
    pub(crate) fn needs(&self, name: &str) -> bool {
        self.ahead.iter().any(|of| of.comb == name) || self.made.iter().any(|made| made.comb == name)
    }
}

/// A comb before it is read: its size, and its pixels or the KTX2 file it is in.
type Unread = (u32, u32, Vec<u8>, Option<Arc<[u8]>>);

/// The size and the pixels of a comb; none for a file that does not read.
fn read((wide, high, pixels, file): Unread) -> Option<(u32, u32, Vec<u8>)> {
    match file {
        None => Some((wide, high, pixels)),
        #[cfg(feature = "basis")]
        Some(file) => frost_assets::ktx2::decode(&file).ok(),
        #[cfg(not(feature = "basis"))]
        Some(_) => None,
    }
}

/// A coat on its way ([`coat::grow`]), a piece at a time.
struct Growing {
    of: CoatOf,
    asked: usize,
    /// The model it is grown on, as it was.
    body: Arc<Parts>,
    work: Pin<Box<dyn Future<Output = Option<coat::Coat>> + Send + Sync>>,
}

impl std::fmt::Debug for Growing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Growing").field("of", &self.of).field("asked", &self.asked).finish_non_exhaustive()
    }
}

impl Growing {
    fn new(of: CoatOf, asked: usize, body: Arc<Parts>, comb: Option<Unread>) -> Self {
        let (on, length) = (body.clone(), of.length);
        let work = Box::pin(async move {
            let comb = comb.and_then(read);
            let comb = comb.as_ref().map(|(wide, high, pixels)| (*wide, *high, &pixels[..]));
            coat::grow(&on, (asked, length), comb).await
        });
        Self { of, asked, body, work }
    }

    /// Goes on until the coat is there (Some: with None for a body no hair grows on), or
    /// `until`; to its end with None.
    fn on(&mut self, until: Option<Instant>) -> Option<Option<coat::Coat>> {
        let mut nobody = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(coat) = self.work.as_mut().poll(&mut nobody) {
                return Some(coat);
            }
            if until.is_some_and(|until| Instant::now() >= until) {
                return None;
            }
        }
    }
}

/// The name a coat's meshes are kept by.
fn name(file: &str, comb: &str) -> String {
    format!("{file}{MODEL}{comb}")
}

impl crate::Renderer {
    /// The coats the things of `world` ask for, each once.
    pub fn coats_shown(&self, world: &World) -> Vec<CoatOf> {
        self.coats_of(world, false).into_iter().map(|(of, _)| of).collect()
    }

    /// The coats a game shows at some time, to be made while others are played: after those
    /// the world asks for, in this order.
    pub fn grow_ahead(&mut self, coats: Vec<CoatOf>) {
        if let Some(solid) = &mut self.solid {
            solid.coats.ahead = coats;
        }
    }

    /// Has the next frames grow coats a piece each (`pieces`: a game that is played, whose
    /// frame waits for nothing), a thing whose coat is not there yet being drawn without; or
    /// each all it shows, as a picture read back must have it, and as a new renderer starts.
    /// The first frame of a program has them all in either, but under a splash
    /// ([`Self::cover`]).
    pub fn grow_in_pieces(&mut self, pieces: bool) {
        if let Some(solid) = &mut self.solid {
            solid.coats.pieces = pieces;
        }
    }

    /// Says whether a splash covers the next frames, which nobody sees a thing without its coat
    /// in: a program's first frame then waits for no coat either.
    pub fn cover(&mut self, covered: bool) {
        if let Some(solid) = &mut self.solid {
            solid.coats.covered = covered;
        }
    }

    /// Each coat the things of `world` ask for and the most tufts any asks of it, by where the
    /// nearest of them to the last frame's eye comes: the nearest first. With `lacking` those
    /// that are not made yet alone.
    fn coats_of(&self, world: &World, lacking: bool) -> Vec<(CoatOf, usize)> {
        let Some(solid) = &self.solid else { return Vec::new() };
        let Some(part) = world.component(FUR).filter(|part| world.len(*part) > 0) else { return Vec::new() };
        let files = world.column_str(solid.mesh, "file").expect(DECLARED);
        let combs = world.column_str(part, "comb").expect(DECLARED);
        let [densities, lengths] =
            ["density", "length"].map(|field| world.column_f32(part, field).expect(DECLARED));
        let mut wanted: Vec<(CoatOf, usize, f64)> = Vec::new();
        for (row, entity) in world.entities(part).enumerate() {
            let Some(at) = world.row(entity, solid.mesh) else { continue };
            let (file, comb, density) = (&files[at], &combs[row], densities.at(row).max(0.0));
            let asked = self.tufts_of(density);
            if asked == 0 || lacking && solid.coats.has((file, comb), asked) {
                continue;
            }
            let known = wanted.iter().position(|(of, ..)| of.file == *file && of.comb == *comb);
            let known = known.unwrap_or_else(|| {
                let length = lengths.at(row).max(0.0);
                let of = CoatOf { file: file.clone(), comb: comb.clone(), density, length };
                wanted.push((of, asked, f64::MAX));
                wanted.len() - 1
            });
            let (of, most, near) = &mut wanted[known];
            if asked > *most {
                (*most, of.density) = (asked, density);
            }
            if let (Some(eye), Some(place)) = (self.wanted_from(), world.place(entity)) {
                let far = place.at.iter().zip(eye).map(|(a, b)| (a - f64::from(b)).powi(2));
                *near = near.min(far.sum());
            }
        }
        wanted.sort_by(|a, b| a.2.total_cmp(&b.2));
        wanted.into_iter().map(|(of, asked, _)| (of, asked)).collect()
    }

    /// How many tufts a coat of `density` is asked for here.
    fn tufts_of(&self, density: f32) -> usize {
        let phone = self.solid.as_ref().is_some_and(|solid| solid.grass.phone());
        (TUFTS[usize::from(phone)] * density.max(0.0)).min(MOST) as usize
    }

    /// Makes the coat of each model a `Fur` is on that has none yet, or one of fewer tufts
    /// than are now asked for: all of them, or the next piece ([`Self::grow_in_pieces`]).
    pub(crate) fn grow_fur(&mut self, world: &World) {
        let Some(solid) = &self.solid else { return };
        let first = !solid.coats.covered && self.on_device.is_empty() && self.handed.is_empty();
        let until = (solid.coats.pieces && !first).then(|| Instant::now() + PIECE);
        let mut wanted = self.coats_of(world, true);
        // Those of a later moment wait while a picture is read back.
        if until.is_some() {
            let ahead = solid.coats.ahead.iter().map(|of| (of, self.tufts_of(of.density)));
            let ahead = ahead.filter(|(of, asked)| !solid.coats.has((&of.file, &of.comb), *asked));
            wanted.extend(ahead.map(|(of, asked)| (of.clone(), asked)));
        }
        let mut wanted = wanted.into_iter();
        loop {
            let going = self.solid.as_mut().and_then(|solid| solid.coats.growing.take());
            let going = going.or_else(|| {
                wanted.find_map(|(of, asked)| {
                    let body = self.shared_model(&of.file)?;
                    let comb = self.named.get(&of.comb).map(|at| &self.pictures[*at as usize]);
                    let comb = comb.map(|comb| {
                        let pixels = if comb.cooked.is_none() { comb.pixels.clone() } else { Vec::new() };
                        (comb.width, comb.height, pixels, comb.cooked.clone())
                    });
                    let made =
                        self.solid.as_ref().is_some_and(|solid| solid.coats.has((&of.file, &of.comb), asked));
                    (!made).then(|| Growing::new(of, asked, body, comb))
                })
            });
            let Some(mut going) = going else { return };
            let _span = frost_profile::span("render.fur.grow");
            let Some(coat) = going.on(until) else {
                if let Some(solid) = &mut self.solid {
                    solid.coats.growing = Some(going);
                }
                return;
            };
            let Growing { of: CoatOf { file, comb, .. }, asked, body, .. } = going;
            // Its model was read again meanwhile: the next frame begins anew.
            if !self.shared_model(&file).is_some_and(|now| Arc::ptr_eq(&now, &body)) {
                continue;
            }
            let grown = coat.as_ref().map(|coat| Grown {
                count: coat.count,
                each: coat.each,
                long: coat.long,
                reach: coat.reach,
            });
            if let Some(coat) = coat {
                self.set_model(&name(&file, &comb), coat.parts);
            }
            if let Some(solid) = &mut self.solid {
                solid.coats.made.retain(|made| made.file != file || made.comb != comb);
                solid.coats.made.push(Made { file, comb, asked, grown });
            }
            // One coat put on the device is enough for a frame.
            if until.is_some() {
                return;
            }
        }
    }
}

impl crate::Renderer {
    /// Takes over the coats `before` grew on the models the two share ([`Self::take_over`]).
    pub(crate) fn take_coats(&mut self, before: &mut crate::Renderer) {
        let theirs = before.solid.as_mut().map(|solid| std::mem::take(&mut solid.coats));
        let Some(Coats { made: theirs, growing, .. }) = theirs else { return };
        // One begun goes on: whether its model is the same is asked when it is there.
        if let Some(solid) = &mut self.solid {
            solid.coats.growing = growing;
        }
        for made in theirs {
            let bodies = [self.shared_model(&made.file), before.shared_model(&made.file)];
            if !matches!(bodies, [Some(own), Some(theirs)] if std::sync::Arc::ptr_eq(&own, &theirs)) {
                continue;
            }
            if let Some(coat) = before.shared_model(&name(&made.file, &made.comb)) {
                self.set_model(&name(&made.file, &made.comb), coat);
            }
            if let Some(solid) = &mut self.solid {
                solid.coats.made.push(made);
            }
        }
    }
}

/// Wets the skin under wet fur: `draws`' (of its body's, `rows` by the row of its `Mesh`) are
/// darker and smoother, as its hair is.
pub(crate) fn wet_skin(
    world: &World,
    mesh: frost_core::ComponentId,
    rows: &[usize],
    draws: &mut [(u32, u32, MeshDraw)],
) {
    let Some(part) = world.component(FUR) else { return };
    let wets = world.column_f32(part, "wet").expect(DECLARED);
    for (entity, wet) in world.entities(part).zip(wets.iter()) {
        let wet = wet.clamp(0.0, 1.0);
        let Some(row) = world.row(entity, mesh).filter(|_| wet > 0.0) else { continue };
        let Some(own) = rows.get(row).zip(rows.get(row + 1)).and_then(|(a, b)| draws.get_mut(*a..*b)) else {
            continue;
        };
        for (_, _, draw) in own {
            let c = &mut draw.color;
            for channel in [&mut c.r, &mut c.g, &mut c.b] {
                *channel = (f32::from(*channel) * (1.0 - 0.32 * wet)).round() as u8;
            }
            draw.look[0] = if draw.look[0] < 0.0 { 1.0 } else { draw.look[0] } * (1.0 - 0.5 * wet);
        }
    }
}

/// How much of a coat whose longest hair is `pixels` long a pass of how far ahead draws. Under
/// this `ao` shows no difference, and each coat costs that pass as much as the last. A camera's
/// lens (`lens`) shows it much later: it takes hair the pass does not know for what is behind
/// it, and blurs its ends into a rim of the coat's colour.
fn far_seen(pixels: f32, lens: bool) -> f32 {
    let (none, whole) = if lens { (10.0, 14.0) } else { (50.0, 70.0) };
    ((pixels - none) / (whole - none)).clamp(0.0, 1.0)
}

/// What a thing's fur is drawn with that is its mesh's: its colour, how much of it covers what
/// is behind it, and its own light.
pub(crate) type Look<'a> = &'a dyn Fn(Entity) -> (Color, f32, [f32; 4]);

/// The first of a model's meshes and how many it has, by its name.
pub(crate) type MeshOf<'a> = &'a dyn Fn(&str) -> Option<(u32, u32)>;

/// The world's `Fur` parts' draws, after its scatter's and grass's and numbered beside them:
/// of each thing in view, its model's coat at the level its size in the picture asks for
/// (`tall`: the picture's height in pixels).
pub(crate) fn fur_draws(
    world: &World,
    solid: &crate::meshes::Components,
    (mesh_of, models): (MeshOf<'_>, &[crate::lods::Model]),
    (posed, place_of): (&crate::posed::Posing, &dyn Fn(Entity) -> Option<frost_core::Place>),
    (view, tall): (&View3, f64),
    look_of: Look<'_>,
    (draws, numbers): (&mut Vec<(u32, u32, MeshDraw)>, &mut Vec<u32>),
) {
    let Some(part) = world.component(FUR).filter(|part| world.len(*part) > 0) else { return };
    let number = |field: &str| world.column_f32(part, field).expect(DECLARED);
    let [lengths, densities, thicks, lies, curls, clumps, wets] =
        ["length", "density", "thick", "lie", "curl", "clump", "wet"].map(number);
    let combs = world.column_str(part, "comb").expect(DECLARED);
    let files = world.column_str(solid.mesh, "file").expect(DECLARED);
    let shifts = ["u", "v"].map(|field| world.column_f32(solid.mesh, field).expect(DECLARED));
    let phone = usize::from(solid.grass.phone());
    // How much of the world a pixel spans one unit ahead of the eye.
    let up = (view.clip[1].powi(2) + view.clip[5].powi(2) + view.clip[9].powi(2)).sqrt();
    let unit = 2.0 / (up * if tall > 0.0 { tall as f32 } else { 1080.0 }).max(f32::MIN_POSITIVE);
    let mut tufts = 0u64;
    for (row, entity) in world.entities(part).enumerate() {
        let Some(at) = world.row(entity, solid.mesh) else { continue };
        let (file, comb) = (&files[at], &combs[row]);
        let made = solid.coats.made.iter().find(|made| made.file == *file && made.comb == *comb);
        let Some(coat) = made.and_then(|made| made.grown) else { continue };
        let (Some((first, meshes)), Some((body, _)), Some(place)) =
            (mesh_of(&name(file, comb)), mesh_of(file), place_of(entity))
        else {
            continue;
        };
        let Some(model) = models.iter().find(|model| model.range(0).0 == body) else { continue };
        let m = Mat4::of(&place).0;
        let rows: [[f32; 4]; 3] = std::array::from_fn(|r| [m[r], m[4 + r], m[8 + r], m[12 + r]]);
        let scale = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
        let length = lengths.at(row).max(0.0) * scale;
        // The ball round it, half as large again for its pose (`casting::reach`).
        let (middle, radius) = model.ball();
        let middle: [f32; 3] =
            std::array::from_fn(|r| (0..3).map(|k| rows[r][k] * middle[k]).sum::<f32>() + rows[r][3]);
        let radius = radius * scale;
        if !crate::lamps::seen(middle.map(f64::from), f64::from(radius * 1.5 + length), &view.clip) {
            continue;
        }
        // A pixel's breadth at its near side.
        let w = |at: [f32; 3]| (0..3).map(|k| view.clip[k * 4 + 3] * at[k]).sum::<f32>() + view.clip[15];
        let ahead = [view.clip[3], view.clip[7], view.clip[11]].map(|n| n * n).iter().sum::<f32>().sqrt();
        let pixel = unit * (w(middle) - radius * 0.6 * ahead).max(1e-3);
        // Hair that is not two pixels long is not drawn, having faded (`fur.wgsl`).
        if 3.0 * length * coat.long < 2.0 * pixel {
            continue;
        }
        // What reads how far ahead a pixel is sees no hair this small.
        let long = length / (unit * w([rows[0][3], rows[1][3], rows[2][3]]).max(1e-3));
        let far = far_seen(long, view.lens.is_some());
        // As many of its tufts as its density says, each as wide as they then close with (one
        // covers its breadth by some two thirds of its length); and of those as many as are a
        // few pixels wide, each wider by as much, and fewer still as it is far, where its body's
        // own picture is most of what is seen.
        let dense = densities.at(row).max(0.0) * TUFTS[phone] / coat.count as f32;
        let dense = dense.clamp(0.0, 1.0);
        let copies = COPIES[phone];
        let half = LAYERS * coat.each / copies * scale / (1.3 * lengths.at(row).max(1e-6) * dense.max(0.01));
        let share =
            (2.0 * half * coat.long.sqrt() / (WIDE[phone] * pixel)).clamp(1.0 / coat.count as f32, 1.0);
        let (color, opacity, emission) = look_of(entity);
        if opacity <= 0.0 || dense <= 0.0 {
            continue;
        }
        // The last fifth of the tufts drawn are on their way in (`fur.wgsl`).
        let count = coat.count as f32;
        let shown = count * copies * dense * share * share.sqrt() * 1.25;
        let levels = coat::ROWS.len() as u32;
        let level = (1..levels).rev().find(|level| shown <= (coat.count >> (2 * level)) as f32).unwrap_or(0);
        let skin = posed.of(entity.index()).map_or(0, |(skin, _)| skin);
        // Each copy goes on with the ranks where the one before ends (`fur.wgsl`).
        let copies = (shown / coat.count as f32).ceil().min(copies) as u32;
        let pieces = coat::PIECES as u32;
        let each = (coat.count >> (2 * level)) as f32 / pieces as f32;
        for part in 0..meshes / (levels * pieces) * copies * pieces {
            let (look, copy, piece) = (part / (copies * pieces), part / pieces % copies, part % pieces);
            let left = shown - count * copy as f32;
            // A piece past the last tuft shown is not drawn.
            if left <= each * piece as f32 {
                continue;
            }
            let mesh = first + (look * levels + level) * pieces + piece;
            let draw = MeshDraw {
                mesh,
                rows,
                color,
                material: frost_gfx::graph::FUR,
                own: [
                    lengths.at(row).max(0.0),
                    lies.at(row).clamp(0.0, 1.0),
                    curls.at(row).clamp(0.0, 1.0),
                    clumps.at(row).clamp(0.0, 1.0),
                ],
                look: [wets.at(row).clamp(0.0, 1.0), half / share, MeshDraw::BLEND, opacity],
                emission,
                tile: None,
                skin,
                dither: 0.0,
                outline: [far, thicks.at(row).clamp(0.0, 8.0) + 16.0 * copy as f32, left, coat.reach],
                uv: shifts.map(|column| column.at(at)),
                solid: false,
                impostors: false,
            };
            let number = crate::grounds::grass::number((mesh - first + copy * meshes) as usize);
            draws.push((frost_gfx::graph::FUR << 24 | mesh, entity.index(), draw));
            numbers.push(number);
        }
        tufts += shown.min(count * copies as f32) as u64;
    }
    frost_profile::count("fur_tufts", tufts);
}
