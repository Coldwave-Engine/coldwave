//! What a frame would draw finer: the wants a view ring reads (`frost_remote`'s `ring`),
//! and a picture that arrived put in place of the one drawn.
//!
//! A model's picture that comes by level ([`Renderer::set_streamed_picture`]) is drawn
//! from whatever levels are on the device: a complete smaller picture, sampled as any is.
//! How fine it would have to be for the frame just built is worked out here, on the CPU,
//! from the frame's draws alone, so it is the same with no device: for each draw of a part
//! painted with it, the texels of its level 0 that one pixel of the picture covers at the
//! part's nearest point,
//!
//! ```text
//! fine = metres a pixel there × texels a metre
//!      = (distance × off × 2 / (lens × pixels tall)) × (uv a metre × the picture's shorter side / the draw's scale)
//! ```
//!
//! and the least of them over every draw is the picture's want. Below 2 its level 0 is
//! read; from 2 on level 1 does as well; from 4 on level 2. It is a bound from below, so
//! that hardly a pixel reads a level finer than the want: *uv a metre* is one number a part
//! ([`density`]), the least any of its triangles stretches its uvs along any line of it
//! (where a pixel covers the fewest texels), a hundredth of its surface left out; *off* is
//! the square of the cosine of how far off the middle of the picture the draw's ball
//! reaches (a lens draws a thing off its middle larger, along the line from the middle
//! most, and a sampler that takes more than one sample a pixel reads by the narrow side of
//! a pixel's print), no further than the picture's corner; a part bent by joints is taken
//! by its model's reach; and what a first-person game holds is seen through its own lens.
//! What a material's own shader does to the uvs is not known here. A want also carries how
//! large the nearest such draw is in the picture, which is what ranks it against the others
//! when memory is short.
//!
//! The eye may be asked to look ahead ([`Asked::ahead`]): the nearer of where it is and
//! where it will be counts, so what it flies towards is asked for before it is there.

use frost_gfx::{Gfx, GfxError, Image, MeshData, MeshDraw, View3};

use crate::Renderer;

/// What a view ring asks of each frame's wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    /// Metres from the eye past which a draw wants nothing finer than what is always there.
    pub reach: f32,
    /// Where the eye will be, from where it is: its velocity times the seconds looked ahead.
    pub ahead: [f32; 3],
}

/// One picture's want of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    /// The picture, by its place among the renderer's ([`Renderer::picture_place`]).
    pub picture: u32,
    /// The texels of its level 0 a pixel covers at its nearest use: level
    /// `floor(log2(fine))` is as fine as the frame reads, 0 below 2.
    pub fine: f32,
    /// How many pixels across the largest thing drawn with it is.
    pub size: f32,
    /// How far its nearest use is, in metres.
    pub near: f32,
}

/// No picture.
const NONE: u32 = u32::MAX;

/// The renderer's side of the view ring.
#[derive(Debug, Default)]
pub(crate) struct Wants {
    asked: Option<Asked>,
    /// Which pictures come by level, by their place; and which of those were given what
    /// is on the device, and whether one given was put there again with nothing (the
    /// pictures were all put on the device anew, as a change of the game's filter does).
    streamed: Vec<bool>,
    given: Vec<bool>,
    lost: bool,
    /// Of each part on the device, in their order: the uv it spans a metre, and the
    /// pictures it is painted with. Made again when the models or the pictures change.
    density: Vec<f32>,
    painted: Vec<[u32; 5]>,
    named: usize,
    /// Of each part, this frame: the least distance over scale of its draws, the most
    /// pixels one spans, and its nearest. Then of each picture: its want.
    least: Vec<[f32; 3]>,
    /// How many of [`TURNS`] parts of the draws `least` has seen.
    turn: usize,
    wanted: Vec<[f32; 3]>,
    list: Vec<Want>,
    /// Where the last frame's eye was.
    eye: Option<[f32; 3]>,
    /// Pictures that arrived before the device had their place: taken as they go up.
    arrived: Vec<(u32, Image)>,
    /// The parts to paint again, and the pictures they were painted with, let go when the
    /// last of them is.
    repaint: Vec<u32>,
    retired: Vec<Image>,
    /// The parts on the device whose picture was handed over anew: painted again all at the
    /// next draw, once that picture is there ([`Renderer::paint_anew`]).
    anew: Vec<u32>,
}

impl crate::Look {
    /// The names of the pictures it is painted with.
    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        let pictures = [&self.base, &self.normal, &self.surface, &self.occlusion, &self.glow];
        pictures.into_iter().filter_map(|picture| picture.as_deref())
    }
}

/// In how many frames a played game goes through its draws once: tens of thousands of them
/// cost a millisecond, and a picture asked for three frames later is not seen to be late.
const TURNS: usize = 4;

impl Wants {
    /// The models changed: the parts are other parts.
    pub(crate) fn forget(&mut self) {
        self.density.clear();
        self.painted.clear();
        self.repaint.clear();
        self.anew.clear();
        self.turn = 0;
    }

    /// The device is another: nothing that arrived is on it.
    pub(crate) fn device_changed(&mut self) {
        self.given.clear();
        self.arrived.clear();
        self.repaint.clear();
        self.anew.clear();
        self.retired.clear();
    }

    /// The picture at `at` was handed over anew: it comes by level only if it is said to
    /// again, and nothing of the one it was is given.
    pub(crate) fn renewed(&mut self, at: u32) {
        let Some(streamed) = self.streamed.get_mut(at as usize).filter(|streamed| **streamed) else { return };
        *streamed = false;
        if let Some(given) = self.given.get_mut(at as usize) {
            *given = false;
        }
        self.arrived.retain(|(known, _)| *known != at);
        self.named = usize::MAX;
    }

    /// The picture at `at` that arrived before its place was on the device, taken. With
    /// none, it is put there white: one that had been given its levels has lost them.
    pub(crate) fn arrived(&mut self, at: u32) -> Option<Image> {
        let found = self.arrived.iter().position(|(known, _)| *known == at);
        if found.is_none() && self.given.get(at as usize) == Some(&true) {
            (self.given[at as usize], self.lost) = (false, true);
        }
        Some(self.arrived.swap_remove(found?).1)
    }

    /// Whether what the picture at `at` is on the device has come and waits for its place.
    pub(crate) fn waits(&self, at: u32) -> bool {
        self.arrived.iter().any(|(known, _)| *known == at)
    }

    /// Has the picture at `at` go up as `image`, which is on the device already.
    pub(crate) fn wait(&mut self, at: u32, image: Image) {
        self.arrived.retain(|(known, _)| *known != at);
        self.arrived.push((at, image));
    }

    /// The parts yet to be painted again, by their places.
    pub(crate) fn unpainted(&self) -> &[u32] {
        &self.repaint
    }

    /// Notes that the picture at `at` was given what is on the device.
    fn give(&mut self, at: u32) {
        if self.given.len() <= at as usize {
            self.given.resize(at as usize + 1, false);
        }
        self.given[at as usize] = true;
    }

    /// Whether the picture at `at` comes by level: Some, and what arrived of it since.
    pub(crate) fn arrived_later(&self, at: u32) -> Option<bool> {
        let streamed = self.streamed.get(at as usize) == Some(&true);
        streamed.then(|| self.waits(at))
    }
}

/// The share of a part's surface that may be read finer than its want: the least dense
/// hundredth of it is left out, so a few triangles with no uvs to speak of (a cap, a face
/// nobody sees) do not ask for a whole picture.
const LEFT_OUT: f64 = 0.01;

/// The uv a part spans a metre of itself, at least: the least any of its triangles
/// stretches its uvs along any line in it (the smaller stretch of the map from the
/// triangle to its uvs), over all of its surface but the least dense [`LEFT_OUT`] of it.
/// Where it is least dense a pixel covers the fewest texels, which is where the picture is
/// read finest. 0 for a part with no uvs or no area, and for one painted from a point or
/// a line of its picture (a palette): that reads its picture whole however far it is.
pub(crate) fn density(data: &MeshData) -> f32 {
    let corner = |at: u32| Some((data.positions.get(at as usize)?, data.uvs.get(at as usize)?));
    // A triangle's area and the square of its smaller stretch.
    let stretch = |three: &[u32; 3]| -> Option<(f64, f64)> {
        let [(a, ta), (b, tb), (c, tc)] = [corner(three[0])?, corner(three[1])?, corner(three[2])?];
        let side = |p: &[f32; 3], q: &[f32; 3]| [0, 1, 2].map(|k| f64::from(p[k]) - f64::from(q[k]));
        let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
        let (u, v) = (side(b, a), side(c, a));
        // The sides' lengths and angle (g), and the uvs they span (s, t).
        let (g11, g12, g22) = (dot(u, u), dot(u, v), dot(v, v));
        let det = g11 * g22 - g12 * g12;
        if det <= 0.0 {
            return None;
        }
        let flat = |p: &[f32; 2], q: &[f32; 2]| {
            [f64::from(p[0]) - f64::from(q[0]), f64::from(p[1]) - f64::from(q[1])]
        };
        let (s, t) = (flat(tb, ta), flat(tc, ta));
        // J Jᵀ of the map J from a metre in the triangle to uv, which is [s t] g⁻¹ [s t]ᵀ.
        let m11 = (s[0] * s[0] * g22 - 2.0 * s[0] * t[0] * g12 + t[0] * t[0] * g11) / det;
        let m22 = (s[1] * s[1] * g22 - 2.0 * s[1] * t[1] * g12 + t[1] * t[1] * g11) / det;
        let m12 = (s[0] * s[1] * g22 - (s[0] * t[1] + t[0] * s[1]) * g12 + t[0] * t[1] * g11) / det;
        let (half, apart) = ((m11 + m22) / 2.0, (m11 - m22) / 2.0);
        Some((det.sqrt() / 2.0, (half - (apart * apart + m12 * m12).sqrt()).max(0.0)))
    };
    let mut triangles: Vec<(f64, f64)> = data.indices.as_chunks::<3>().0.iter().filter_map(stretch).collect();
    let whole: f64 = triangles.iter().map(|(area, _)| area).sum();
    if whole <= 0.0 {
        return 0.0;
    }
    triangles.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    let mut passed = 0.0;
    for (area, least) in triangles {
        passed += area;
        if passed > whole * LEFT_OUT {
            return least.sqrt() as f32;
        }
    }
    0.0
}

impl Renderer {
    /// Keeps the name and size of a model's picture that comes by level: no bytes are
    /// handed over. It is drawn white until [`Renderer::swap_picture`] gives it what is on
    /// the device, and is among each frame's [`Renderer::wants`] while a view ring asks
    /// ([`Renderer::want_within`]). A name a sprite's picture has is left as it is: false.
    pub fn set_streamed_picture(&mut self, name: &str, width: u32, height: u32) -> Result<bool, GfxError> {
        if width == 0 || height == 0 {
            return Err(GfxError::BadSize { width, height, max: u32::MAX });
        }
        if self.reads_pixels(name) {
            return Ok(false);
        }
        self.keep_streamed(name, width, height);
        let at = self.named[name] as usize;
        if self.wants.streamed.len() <= at {
            self.wants.streamed.resize(at + 1, false);
        }
        self.wants.streamed[at] = true;
        self.wants.named = usize::MAX;
        Ok(true)
    }

    /// Keeps one more model, after those there, whose meshes stay on the device where they
    /// are, with what waits to be written over or painted again among them.
    /// So is what was worked out from the corners of those there.
    pub(crate) fn add_model(&mut self, name: &str, parts: std::sync::Arc<crate::meshes::Parts>) {
        self.meshes.push((name.to_owned(), parts));
        let on_device = std::mem::take(&mut self.on_device);
        let handed = std::mem::take(&mut self.handed);
        let rewritten = std::mem::take(&mut self.held.rewritten);
        let repaint = std::mem::take(&mut self.wants.repaint);
        let anew = std::mem::take(&mut self.wants.anew);
        let balls = std::mem::take(&mut self.casting.balls);
        let boxes = std::mem::take(&mut self.lods.boxes);
        self.models_changed();
        (self.on_device, self.handed) = (on_device, handed);
        (self.held.rewritten, self.wants.repaint, self.wants.anew) = (rewritten, repaint, anew);
        (self.casting.balls, self.lods.boxes) = (balls, boxes);
    }

    /// Whether a picture by level that had its levels was put on the device again with
    /// none since this was last asked (every picture was put there anew): whoever gives
    /// the levels gives them again.
    pub fn streamed_lost(&mut self) -> bool {
        std::mem::take(&mut self.wants.lost)
    }

    /// The place of the picture `name` among the renderer's, which a [`Want`] names it by.
    pub fn picture_place(&self, name: &str) -> Option<u32> {
        self.named.get(name).copied()
    }

    /// Asks every frame from now on for its wants, within `asked`; None: for none.
    pub fn want_within(&mut self, asked: Option<Asked>) {
        self.wants.asked = asked;
        if asked.is_none() {
            self.wants.list.clear();
        }
    }

    /// The wants of the last frame built: one for each picture by level that a draw within
    /// reach is painted with, in the order of their places. Empty while nothing asks.
    pub fn wants(&self) -> &[Want] {
        &self.wants.list
    }

    /// Where the eye of the last frame built was: None in a 2D game, or before a frame.
    pub fn wanted_from(&self) -> Option<[f32; 3]> {
        self.wants.eye
    }

    /// The wants of the frame `camera` describes, drawn `target` pixels across and down,
    /// with nothing drawn and no device: what a picture a tool takes is settled by before
    /// it is drawn. Empty in a 2D game.
    pub fn wants_of(
        &mut self,
        world: &frost_core::World,
        camera: frost_gfx::Camera,
        target: (u32, u32),
    ) -> &[Want] {
        if self.solid.is_none() {
            self.wants.list.clear();
            return &self.wants.list;
        }
        self.pixels = crate::fit::pixels(camera, target, self.pixel());
        self.batch(world, camera);
        let pixel = self.pixel();
        let fitted = crate::fit::fit(camera, target, frost_gfx::Color::rgb(0), &mut Vec::new(), pixel);
        self.target_tall = target.1;
        let view = self.solid(world, camera, fitted);
        self.want(&view, true);
        &self.wants.list
    }

    /// Works out the wants of the frame whose draws were just built, seen through `view`:
    /// `whole`, of all its draws; else of the next of [`TURNS`] parts of them, and the list
    /// is made anew when the last was gone through.
    pub(crate) fn want(&mut self, view: &View3, whole: bool) {
        self.wants.eye = self.solid.is_some().then_some(view.eye);
        let Some(asked) = self.wants.asked else { return };
        let _span = frost_profile::span("stream.want");
        self.want_tables();
        let Renderer { wants, draws, casting, pictures, target_tall, view_model, .. } = self;
        if whole {
            wants.turn = 0;
        }
        if wants.turn == 0 || wants.least.len() != wants.painted.len() {
            wants.turn = 0;
            wants.least.clear();
            wants.least.resize(wants.painted.len(), [f32::INFINITY, 0.0, f32::INFINITY]);
        }
        let part = |turn: usize| draws.len() * turn / TURNS;
        let these = if whole { 0..draws.len() } else { part(wants.turn)..part(wants.turn + 1) };
        wants.turn = if whole { 0 } else { (wants.turn + 1) % TURNS };
        // With no perspective a pixel is as many metres anywhere.
        let clip = &view.clip;
        let row = |clip: &[f32; 16], row: usize| [clip[row], clip[4 + row], clip[8 + row]];
        let long = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let lens = long(row(clip, 1)).max(f32::MIN_POSITIVE);
        let ahead = row(clip, 3);
        let flat = ahead == [0.0; 3];
        let pixel = 2.0 / (lens * (*target_tall).max(1) as f32);
        // The square of the cosine at the picture's corner, the farthest off its middle.
        let corner = match flat {
            true => 1.0,
            false => 1.0 / (1.0 + long(row(clip, 0)).max(f32::MIN_POSITIVE).powi(-2) + lens.powi(-2)),
        };
        let seen = Seen {
            eyes: [view.eye, [0, 1, 2].map(|k| view.eye[k] + asked.ahead[k])],
            ahead: ahead.map(|n| n / long(ahead).max(f32::MIN_POSITIVE)),
            corner,
            reach: asked.reach,
            // What is held is seen through its own lens: as much larger as that is longer.
            held: view.held.map_or(1.0, |held| lens / long(row(&held, 1)).max(f32::MIN_POSITIVE)),
        };
        let held = &view_model.at[view_model.at.partition_point(|at| *at < these.start)..];
        nearest((draws, these), (&casting.balls, held), &seen, &wants.painted, &mut wants.least);
        if wants.turn != 0 {
            return;
        }
        wants.wanted.clear();
        wants.wanted.resize(pictures.len(), [f32::INFINITY, 0.0, f32::INFINITY]);
        for (part, [least, large, near]) in wants.least.iter().enumerate() {
            if !least.is_finite() {
                continue;
            }
            let metres = if flat { pixel } else { least * pixel };
            for picture in wants.painted[part].into_iter().filter(|picture| *picture != NONE) {
                let of = &pictures[picture as usize];
                let fine = metres * wants.density[part] * of.width.min(of.height) as f32;
                let wanted = &mut wants.wanted[picture as usize];
                *wanted = [wanted[0].min(fine), wanted[1].max(large / pixel), wanted[2].min(*near)];
            }
        }
        wants.list.clear();
        for (at, [fine, size, near]) in
            wants.wanted.iter().enumerate().filter(|(_, want)| want[0].is_finite())
        {
            let size = if flat { *size } else { size / near.max(f32::MIN_POSITIVE) };
            wants.list.push(Want { picture: at as u32, fine: *fine, size, near: *near });
        }
    }

    /// Each part's uv a metre and the pictures by level it is painted with, made again
    /// when the models or the pictures named changed.
    fn want_tables(&mut self) {
        let parts = self.meshes.iter().map(|(_, parts)| parts.len()).sum::<usize>();
        let wants = &mut self.wants;
        // Read by a view ring's wants alone, and dear to work out: with none asked there is none.
        let dense = wants.asked.is_none() || wants.density.len() == parts;
        if dense && wants.painted.len() == parts && wants.named == self.named.len() {
            return;
        }
        let place = |name: &Option<String>| {
            let at = name.as_deref().and_then(|name| self.named.get(name)).copied();
            at.filter(|at| wants.streamed.get(*at as usize) == Some(&true)).unwrap_or(NONE)
        };
        let all = || self.meshes.iter().flat_map(|(_, parts)| parts.iter());
        wants.painted.clear();
        wants.painted.extend(all().map(|(_, look)| {
            [&look.base, &look.normal, &look.surface, &look.occlusion, &look.glow].map(place)
        }));
        if !dense {
            wants.density.clear();
            // A part no picture by level paints is never asked for its uvs.
            wants.density.extend(all().zip(&wants.painted).map(|((data, look), painted)| {
                match painted.iter().all(|picture| *picture == NONE) {
                    true => 0.0,
                    false => density(data) * look.uv[3].abs().min(look.uv[4].abs()),
                }
            }));
        }
        wants.named = self.named.len();
        wants.list.reserve(self.pictures.len());
    }

    /// Draws the picture `name`, one by level, from `image` from the next frame on: the
    /// parts on the device painted with it are painted again a few a frame
    /// ([`Renderer::repaint`]), and what it was drawn from is let go once they all are.
    /// An image for a name that is not such a picture (a sprite took it) is dropped.
    pub fn swap_picture(&mut self, name: &str, image: Image) {
        let Some(&at) = self.named.get(name) else { return };
        if self.wants.streamed.get(at as usize) != Some(&true) || !self.pictures[at as usize].model {
            return;
        }
        self.wants.give(at);
        if at as usize >= self.uploaded.len() {
            self.wants.wait(at, image);
            return;
        }
        // What it is drawn from is here: nothing of it waits to be put on the device.
        self.stale.retain(|known| *known != at);
        self.wants.retired.push(std::mem::replace(&mut self.uploaded[at as usize], image));
        self.want_tables();
        let wants = &mut self.wants;
        let on_device = self.on_device.len();
        for (part, painted) in wants.painted.iter().enumerate().take(on_device) {
            if painted.contains(&at) && !wants.repaint.contains(&(part as u32)) {
                wants.repaint.push(part as u32);
            }
        }
        if wants.repaint.is_empty() {
            wants.retired.clear();
        }
    }

    /// Paints again at most `most` of the parts whose picture was swapped, and says how
    /// many still wait.
    pub fn repaint(&mut self, gfx: &mut Gfx, most: usize) -> Result<usize, GfxError> {
        let left = self.wants.repaint.len().saturating_sub(most);
        let parts = self.wants.repaint.split_off(left);
        self.paint_parts(gfx, &parts)?;
        if self.wants.repaint.is_empty() {
            self.wants.retired.clear();
        }
        Ok(self.wants.repaint.len())
    }

    /// The picture `name` was handed over anew: the parts painted with it are painted again at
    /// the next draw, and every other part stays on the device as it is.
    pub(crate) fn paint_anew(&mut self, name: &str) {
        // A painted ground reads pictures of its own beside its parts'.
        let of_ground = |tiled: &crate::grounds::Tiled| {
            tiled.painted.as_ref().is_some_and(|(_, names)| names.iter().any(|known| known == name))
        };
        if self.grounds.iter().any(|(_, tiled)| of_ground(tiled)) {
            return self.on_device.clear();
        }
        for (at, (_, look)) in self.meshes.iter().flat_map(|(_, parts)| parts.iter()).enumerate() {
            if !look.pictures().any(|picture| picture == name) {
                continue;
            }
            if at < self.on_device.len() {
                self.wants.anew.push(at as u32);
            } else if let Some(handed) = self.handed.get_mut(at) {
                *handed = None;
            }
        }
    }

    /// Paints the parts [`Self::paint_anew`] named, whose pictures are on the device now.
    pub(crate) fn painted_anew(&mut self, gfx: &mut Gfx) -> Result<(), GfxError> {
        let mut parts = std::mem::take(&mut self.wants.anew);
        parts.sort_unstable();
        parts.dedup();
        self.paint_parts(gfx, &parts)
    }

    /// Paints `these` of the parts on the device with their pictures as they are now. A
    /// ground's is put there anew.
    fn paint_parts(&mut self, gfx: &mut Gfx, these: &[u32]) -> Result<(), GfxError> {
        // The parts are taken out while they are painted: a paint borrows the pictures.
        let mut on_device = std::mem::take(&mut self.on_device);
        let mut done = Ok(());
        for part in these {
            let mut parts =
                self.meshes.iter().flat_map(|(name, parts)| parts.iter().map(move |part| (name, part)));
            let (Some((name, (data, look))), Some(mesh)) =
                (parts.nth(*part as usize), on_device.get_mut(*part as usize))
            else {
                continue;
            };
            let paint = self.paint_of(look);
            // A ground's part and its grass's are painted with the ground's own too.
            let ground = self.grounds.iter().any(|(known, _)| name.starts_with(known.as_str()));
            if ground || !gfx.repaint(mesh, data, &paint) {
                match self.part_on(name, (data, &paint), gfx) {
                    Ok(made) => *mesh = made,
                    Err(error) => done = Err(error),
                }
            }
        }
        self.on_device = on_device;
        done
    }
}

/// How a frame's draws are seen.
struct Seen {
    /// Where the eye is, and where it will be.
    eyes: [[f32; 3]; 2],
    /// Where it looks, one long; nothing with no perspective.
    ahead: [f32; 3],
    /// The square of the cosine at the picture's corner: 1 with no perspective.
    corner: f32,
    /// Metres from an eye past which a draw wants nothing.
    reach: f32,
    /// How much larger than the world a held draw is seen: its lens over the world's.
    held: f32,
}

/// For each part, over `these` of the `draws` within reach of either eye: the least of the distance
/// to the draw's nearest point over the draw's scale, made less by how far off the middle
/// of the picture the draw reaches (see the top of this file), the most of its radius, and
/// the least distance. `held` are the draws a first-person game holds, in order, from the
/// first of `these` on.
fn nearest(
    (draws, these): (&[MeshDraw], std::ops::Range<usize>),
    (balls, held): (&[crate::casting::Balls], &[usize]),
    seen: &Seen,
    painted: &[[u32; 5]],
    least: &mut [[f32; 3]],
) {
    let mut held = held.iter().copied().peekable();
    for (at, draw) in these.clone().zip(&draws[these]) {
        let lens = if held.next_if_eq(&at).is_some() { seen.held } else { 1.0 };
        let part = draw.mesh as usize;
        let (Some(slot), Some(pictures)) = (least.get_mut(part), painted.get(part)) else { continue };
        if pictures.iter().all(|picture| *picture == NONE) {
            continue;
        }
        // A part bent by joints is anywhere its model reaches.
        let ball = balls.get(part).and_then(|(own, reach)| if draw.skin != 0 { *reach } else { *own });
        let [x, y, z, radius] = ball.unwrap_or([0.0; 4]);
        let rows = &draw.rows;
        let middle = [0, 1, 2].map(|k| rows[k][0] * x + rows[k][1] * y + rows[k][2] * z + rows[k][3]);
        let scale = (0..3)
            .map(|column| rows[0][column].powi(2) + rows[1][column].powi(2) + rows[2][column].powi(2))
            .fold(0.0, f32::max)
            .sqrt();
        if scale <= 0.0 || !scale.is_finite() {
            continue;
        }
        let radius = radius * scale;
        let from = |eye: [f32; 3]| [0, 1, 2].map(|k| middle[k] - eye[k]);
        let long = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let (now, then) = (from(seen.eyes[0]), from(seen.eyes[1]));
        let far = [long(now), long(then)];
        // Never nearer than a hundredth of a metre: a part the eye is inside wants its whole picture.
        let near = (far[0].min(far[1]) - radius).max(0.01);
        if near > seen.reach {
            continue;
        }
        // At the picture's corner it would be read finest: most draws are done with here.
        let per = lens * scale;
        if near * seen.corner >= slot[0] * per && radius <= slot[1] && near >= slot[2] {
            continue;
        }
        // The cosine of the angle between where the eye looks and the ball's far side.
        let off = |to: [f32; 3], far: f32| {
            if far <= radius {
                return seen.corner;
            }
            let along = (to[0] * seen.ahead[0] + to[1] * seen.ahead[1] + to[2] * seen.ahead[2]) / far;
            let (wide, across) = (radius / far, (1.0 - along * along).max(0.0).sqrt());
            let cosine = along * (1.0 - wide * wide).sqrt() - across * wide;
            if cosine <= 0.0 {
                return seen.corner;
            }
            (cosine * cosine).clamp(seen.corner, 1.0)
        };
        let fine = ((far[0] - radius).max(0.01) * off(now, far[0]))
            .min((far[1] - radius).max(0.01) * off(then, far[1]));
        *slot = [slot[0].min(fine / per), slot[1].max(radius), slot[2].min(near)];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::{Space, Value, World};
    use frost_gfx::Camera;

    /// A board 2 by 2 standing on the ground, its picture across it once.
    fn board() -> MeshData {
        MeshData {
            positions: vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 2.0, 0.0], [-1.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            colors: vec![[255; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            ..MeshData::default()
        }
    }

    fn set(world: &mut World, entity: frost_core::Entity, component: &str, field: &str, value: Value) {
        let component = world.component(component).unwrap();
        if world.row(entity, component).is_none() {
            world.insert(entity, component).unwrap();
        }
        world.set(entity, component, field, value).unwrap();
    }

    /// A world with an eye at `z` looking down the lane at a board at the origin and one
    /// 50 further, and a renderer that knows the board's picture by level. No device.
    fn lane(z: f32) -> (World, Renderer) {
        let mut world = World::new();
        let mut renderer = Renderer::in_space(&mut world, false, Space::Three).unwrap();
        let look = crate::Look { base: Some("board.png".to_owned()), ..crate::Look::default() };
        renderer.set_model("board", vec![(board(), look)]);
        assert!(renderer.set_streamed_picture("board.png", 1024, 1024).unwrap());
        let eye = world.spawn();
        set(&mut world, eye, "Transform", "y", Value::F32(1.0));
        set(&mut world, eye, "Transform", "z", Value::F32(z));
        set(&mut world, eye, "Camera", "fov", Value::F32(50.0));
        for (name, z) in [("near", 0.0), ("far", -50.0)] {
            let thing = world.spawn();
            world.name(thing, name).unwrap();
            set(&mut world, thing, "Transform", "z", Value::F32(z));
            set(&mut world, thing, "Mesh", "file", Value::Str("board".into()));
        }
        (world, renderer)
    }

    const FRAME: Camera = Camera { left: -320.0, right: 320.0, bottom: -180.0, top: 180.0 };

    fn wanted(renderer: &mut Renderer, world: &World, asked: Asked) -> Vec<Want> {
        renderer.want_within(Some(asked));
        renderer.wants_of(world, FRAME, (640, 360)).to_vec()
    }

    #[test]
    fn a_board_spans_half_its_picture_a_metre_and_a_hundredth_of_it_does_not_count() {
        assert!((density(&board()) - 0.5).abs() < 1e-6);
        // A small cap painted from one point of the picture is left out: under a hundredth
        // of the surface.
        let mut capped = board();
        capped.positions.extend([[5.0, 0.0, 0.0], [5.1, 0.0, 0.0], [5.0, 0.1, 0.0]]);
        capped.normals.extend([[0.0, 0.0, 1.0]; 3]);
        capped.uvs.extend([[0.5, 0.5]; 3]);
        capped.colors.extend([[255; 4]; 3]);
        capped.indices.extend([4, 5, 6]);
        assert!((density(&capped) - 0.5).abs() < 1e-6);
        // A part painted from one point of its picture (a palette) reads it whole.
        let mut palette = board();
        palette.uvs = vec![[0.25, 0.75]; 4];
        assert_eq!(density(&palette), 0.0);
        assert_eq!(density(&MeshData::default()), 0.0);
    }

    #[test]
    fn a_picture_is_wanted_as_fine_as_its_nearest_use_reads_it_with_no_device() {
        let far = Asked { reach: 1000.0, ahead: [0.0; 3] };
        let (world, mut renderer) = lane(10.0);
        let wants = wanted(&mut renderer, &world, far);
        assert_eq!(wants.len(), 1, "one picture, two things drawn with it");
        let want = wants[0];
        assert_eq!(Some(want.picture), renderer.picture_place("board.png"));
        // The nearer board's ball is its middle (1 up) and half its diagonal: from an eye
        // level with it, 10 away less the square root of 2.
        let near = 10.0 - 2f32.sqrt();
        assert!((want.near - near).abs() < 0.01, "{want:?}");
        // 512 texels a metre; a pixel of 360 down a 50 degree lens is 2 tan 25 / 360 of
        // the distance; and the ball's rim is off the middle of the picture by the angle
        // whose sine is its radius over its distance.
        let pixel = 512.0 * 2.0 * 25f32.to_radians().tan() / 360.0;
        let fine = pixel * near * (1.0 - 2.0 / 100.0);
        assert!((want.fine / fine - 1.0).abs() < 0.01, "{want:?} against {fine}");
        // Twice as far reads it at twice the texels a pixel, and half the size.
        let (world, mut renderer) = lane(20.0 - 2f32.sqrt());
        let further = wanted(&mut renderer, &world, far)[0];
        let fine = pixel * 2.0 * near * (1.0 - 2.0 / (20.0 - 2f32.sqrt()).powi(2));
        assert!((further.fine / fine - 1.0).abs() < 0.01 && (want.size / further.size - 2.0).abs() < 0.02);
    }

    #[test]
    fn past_the_reach_nothing_is_wanted_and_the_eyes_flight_is_asked_ahead() {
        let (world, mut renderer) = lane(30.0);
        assert!(wanted(&mut renderer, &world, Asked { reach: 20.0, ahead: [0.0; 3] }).is_empty());
        let still = wanted(&mut renderer, &world, Asked { reach: 40.0, ahead: [0.0; 3] });
        assert!((still[0].near - (30.0 - 2f32.sqrt())).abs() < 0.01);
        // Flying at the board: asked for as from where the eye will be.
        let flying = wanted(&mut renderer, &world, Asked { reach: 40.0, ahead: [0.0, 0.0, -20.0] });
        assert!((flying[0].near - (10.0 - 2f32.sqrt())).abs() < 0.01);
        assert!(flying[0].fine < still[0].fine / 2.5);
        // Nobody asks: nothing is worked out.
        renderer.want_within(None);
        assert!(renderer.wants_of(&world, FRAME, (640, 360)).is_empty());
    }

    #[test]
    fn off_the_middle_of_the_picture_a_thing_is_read_finer_and_no_finer_than_at_its_corner() {
        let far = Asked { reach: 1000.0, ahead: [0.0; 3] };
        let (mut world, mut renderer) = lane(10.0);
        let ahead = wanted(&mut renderer, &world, far)[0];
        // The same board as far from the eye, 30 degrees to the side: a lens draws it larger.
        let near = world.named("near").unwrap();
        set(&mut world, near, "Transform", "x", Value::F32(10.0 * 30f32.to_radians().sin()));
        set(&mut world, near, "Transform", "z", Value::F32(10.0 - 10.0 * 30f32.to_radians().cos()));
        let aside = wanted(&mut renderer, &world, far)[0];
        assert!((aside.near - ahead.near).abs() < 0.01, "{ahead:?} {aside:?}");
        let rim = (30f32.to_radians() + (2f32.sqrt() / 10.0).asin()).cos().powi(2);
        assert!((aside.fine / ahead.fine - rim / 0.98).abs() < 0.01, "{ahead:?} {aside:?}");
        // Behind the eye it is asked for as at the picture's corner, where it would be read
        // finest were it seen: 640 by 360 through a 50 degree lens.
        set(&mut world, near, "Transform", "x", Value::F32(0.0));
        set(&mut world, near, "Transform", "z", Value::F32(20.0));
        let behind = wanted(&mut renderer, &world, far)[0];
        let tan = 25f32.to_radians().tan();
        let corner = 1.0 / (1.0 + tan * tan * (1.0 + (640.0f32 / 360.0).powi(2)));
        assert!((behind.fine / ahead.fine - corner / 0.98).abs() < 0.01, "{ahead:?} {behind:?}");
    }

    #[test]
    fn a_stretched_picture_is_read_by_its_less_dense_side() {
        // The board's picture three times across it and once up: a half a metre up it,
        // where a pixel covers the fewest texels.
        let mut stretched = board();
        for uv in &mut stretched.uvs {
            uv[0] *= 3.0;
        }
        assert!((density(&stretched) - 0.5).abs() < 1e-5);
        // And sheared, by the smaller stretch of the two: no line of it is less dense.
        let mut sheared = board();
        for (uv, place) in sheared.uvs.iter_mut().zip(&board().positions) {
            uv[0] += place[1] / 2.0;
        }
        let least = ((3.0 - 5f32.sqrt()) / 2.0).sqrt() / 2.0;
        assert!((density(&sheared) - least).abs() < 1e-5, "{}", density(&sheared));
    }

    #[test]
    fn a_larger_thing_reads_its_picture_coarser_and_a_picture_a_sprite_reads_is_not_by_level() {
        let (mut world, mut renderer) = lane(10.0);
        let far = Asked { reach: 1000.0, ahead: [0.0; 3] };
        let plain = wanted(&mut renderer, &world, far)[0];
        let near = world.named("near").unwrap();
        for field in ["sx", "sy", "sz"] {
            set(&mut world, near, "Transform", field, Value::F32(2.0));
        }
        let doubled = wanted(&mut renderer, &world, far)[0];
        // Twice the board: half the texels a metre, its ball nearer the eye, and its rim
        // further off the middle of the picture (its middle is 1 above the eye's line now).
        let (away, radius) = (101f32.sqrt(), 2.0 * 2f32.sqrt());
        let rim = (0.1f32.atan() + (radius / away).asin()).cos().powi(2);
        let ratio = (doubled.fine / doubled.near) / (plain.fine / plain.near);
        assert!((ratio - 0.5 * rim / 0.98).abs() < 0.01, "{plain:?} {doubled:?}");
        // A sprite's picture keeps its pixels: a model painted with it does not take it by level.
        renderer.set_image("sprite.png", 2, 2, vec![255; 16]).unwrap();
        assert!(!renderer.set_streamed_picture("sprite.png", 2, 2).unwrap());
    }
}
