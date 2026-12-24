//! A model's pictures on their way to the graphics device: what the view ring's ledger
//! (`ring.rs`) decides is read, decoded and put there here, a level at a time.
//!
//! Every model picture named is in the ledger. Before a frame is drawn the painter takes a
//! turn ([`Painter::pictures_turn`]):
//!
//! - A game with no view ring (no view key in its `[stream]`), and any picture whose
//!   levels cannot be told apart, is **whole**: read and decoded when something is first
//!   drawn and handed to the renderer with every level, waited for, a wave at a time (as
//!   many together as fit in the staging's bytes). A run that draws nothing reads none.
//! - With a view ring a picture comes **by level**. Its floor is there before the first
//!   frame. After that a live frame never waits: the frame before said what it would draw
//!   finer (`frost_render`'s `wants.rs`), the ledger decides, loads begin on the worker
//!   threads (`frost_platform::workers`, one level a job where a source's levels are
//!   apart), and one that is done is poured onto the device within the frame's allowance
//!   (`frost_gfx`'s `pour.rs`) and drawn with from the frame after it is whole. A browser
//!   has no threads: there a job runs in the frame's own turn, one picture's a frame.
//! - A picture a tool takes (`exact`), and a still wherever it is shown (`Session::still`: a
//!   step a player holds too), is drawn from the **settled set**: the ledger decides from
//!   that frame's own wants, with the eye still and nothing kept from before, and
//!   every load is waited for. So a shot is the same whatever came when.
//!
//! A picture a page fetches while the game plays (`later.rs`, docs/design/web-loading.md) is
//! drawn from the small levels its model carries until its file is here; then a live frame
//! takes it in as above, with a view ring or without, and wherever a picture gets more than
//! one level finer at once it is seen a level at a time ([`Painter::sharpen`]).
//!
//! Where a level comes from: a picture inside a model, in place in its blob (RGBA levels by
//! their place, a KTX2 file's by the transcoder, a level a call); a picture beside it
//! through the cook's cache, cooked there once with every level and read a level at a time
//! by a seek (a program with no cache decodes the file and halves it each time).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use frost_assets::{Head, Texture};
use frost_gfx::{Gfx, Pouring, Texels};
use frost_platform::workers;

use self::jobs::{make, Held, Made, What};
use super::meshes::Due;
use super::Painter;
use crate::error::RemoteError;
use crate::ring::{Ask, Ledger, View, NONE};
use crate::source::Source;

/// How many bytes of decoded pictures wait for the device at most, where the game gives no
/// `memory`: one picture over it goes alone. In a browser there is one thread and a heap
/// that never shrinks, so there each goes alone.
const STAGING: u64 = if cfg!(target_arch = "wasm32") { 0 } else { 128 << 20 };

/// How many loads run at once while a game plays, and how many pictures a frame swaps in
/// and parts it paints again.
const LOADS: usize = 4;
const SWAPS: usize = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
const REPAINTS: usize = 16;

/// How many turns a picture that sharpens is seen at each level: a tenth of a second at 60
/// frames a second.
const SHARPEN: u8 = 6;

/// How many of the pool's threads decode pictures at most: as many as the machine has
/// processors less the frame's own, and no more than this. The pool is made that large
/// when the first load is handed to it; without them a load would run only when waited for.
const DECODERS: usize = 7;

/// The view ring's pictures: the ledger, where each picture's bytes are, and the loads on
/// their way.
pub(crate) struct Levels {
    pub(crate) ledger: Ledger,
    pub(crate) view: Option<View>,
    /// By the ledger's entries: where its bytes are.
    from: Vec<From>,
    /// By the renderer's places: the entry of a picture by level.
    place: Vec<u32>,
    loads: Vec<Load>,
    sharpening: Vec<Sharpening>,
    /// The levels of detail taken in while the game plays that a picture is still on its way
    /// for ([`super::levels`]): the model, the level's file and the pictures' entries.
    pub(super) unpainted: Vec<(String, String, Vec<usize>)>,
    asks: Vec<Ask>,
    /// Where the eye was a turn ago, and when; where it will be `ahead` seconds on.
    eye: Option<([f32; 3], std::time::Instant)>,
    ahead: [f32; 3],
    /// The next frame drawn waits for the settled view: a still (`Session::still`), or the
    /// first of a game with `first = "whole"`.
    pub(super) still: bool,
    /// The device's best blocks, once a device was seen.
    best: Option<Texels>,
    /// The decoded bytes waiting for the device now.
    pub(crate) staged: u64,
    /// When a wait for the settled view gives up (`stream.await`); None: never.
    pub(crate) until: Option<std::time::Instant>,
    /// The order the loads of a played game land in, where a test says it.
    #[cfg(test)]
    pub(super) arrival: tests::Arrival,
}

/// Where a picture's bytes are.
#[derive(Clone, Debug)]
struct From {
    due: Due,
    /// The model that named it, and its place among that model's pictures.
    by: String,
    /// Whether a picture beside a model is a colour (averaged in linear light) or data.
    colour: bool,
    /// Whether it is a KTX2 file.
    ktx2: bool,
    /// Whether it came while the game plays and holds its level 0 as a picture's file, which is
    /// decoded whole for any level.
    packed: bool,
    /// A picture beside a model, once cooked: where the cache keeps it with its levels.
    kept: Option<PathBuf>,
}

/// A picture on the device that is not seen as fine as it is yet: its image, whose finest
/// level is `to`, the level it is seen from, and for how many turns.
struct Sharpening {
    entry: usize,
    image: frost_gfx::Image,
    to: u8,
    at: u8,
    turns: u8,
}

/// One picture on its way.
struct Load {
    entry: usize,
    jobs: Vec<(Option<workers::Handed>, Slot)>,
    /// What the jobs made, in the order of the levels, once all are done; and the texture
    /// it is poured into, with the level being poured.
    made: Vec<Made>,
    pouring: Option<(Pouring, usize)>,
    bytes: u64,
}

type Slot = Arc<Mutex<Option<Result<Made, String>>>>;

impl Levels {
    pub(crate) fn new(view: Option<View>) -> Self {
        let device = view.map_or(u64::MAX, |view| view.device);
        Self {
            ledger: Ledger::new(device, view.is_none()),
            view,
            from: Vec::new(),
            place: Vec::new(),
            loads: Vec::new(),
            sharpening: Vec::new(),
            unpainted: Vec::new(),
            asks: Vec::new(),
            eye: None,
            ahead: [0.0; 3],
            still: view.is_some_and(|view| view.whole_first),
            best: None,
            staged: 0,
            until: None,
            #[cfg(test)]
            arrival: tests::Arrival::default(),
        }
    }

    /// The staging's bytes.
    fn room(&self) -> u64 {
        self.view.map_or(STAGING, |view| view.memory)
    }

    /// The device was replaced: nothing is on it, and what was on its way is let go.
    pub(crate) fn lost(&mut self) {
        for (mut handed, _) in self.loads.drain(..).flat_map(|load| load.jobs) {
            wait(&mut handed);
        }
        self.sharpening.clear();
        (self.staged, self.best) = (0, None);
        self.ledger.lost();
    }

    /// Whether another model than `by` named the picture `named` and nothing of it was read
    /// since: it stays as that one said (whether its levels keep a coverage), whatever
    /// this one says of it.
    pub(super) fn names(&self, named: &str, by: &str) -> bool {
        self.ledger.entries.iter().position(|entry| entry.name == named).is_some_and(|at| {
            let entry = &self.ledger.entries[at];
            entry.have == NONE && entry.going == NONE && self.from[at].by != by
        })
    }

    /// `E0597` when what is always on the device does not fit the game's `device`.
    pub(crate) fn fits(&self, project: &Path) -> Result<(), RemoteError> {
        let (floors, budget) = (self.ledger.floors(), self.ledger.device);
        if floors <= budget {
            return Ok(());
        }
        let (name, bytes) = self.ledger.largest_floor().unwrap_or(("", 0));
        Err(RemoteError::Budget {
            path: project.to_owned(),
            floors,
            budget,
            largest: (name.to_owned(), bytes),
        })
    }

    /// `W0465` when one picture's floor is over a sixteenth of a budget.
    #[cfg(feature = "protocol")]
    pub(crate) fn floor_warning(&self) -> Option<String> {
        let view = self.view?;
        let (name, bytes) = self.ledger.largest_floor()?;
        let least = view.device.min(view.memory);
        (bytes > least / 16).then(|| {
            format!("W0465 {name}: what is always on the graphics device of this picture is {bytes} bytes, over a sixteenth of the least of `stream.memory` and `stream.device` ({least}): a few such leave the view ring no room. A picture is always whole when a sprite or a sky reads it too, or when its levels keep a cut-out's cover; give the budget more, or the model a picture of its own.")
        })
    }

    /// What the protocol says of the view ring: the bytes waiting for the device and on
    /// it, how many pictures are not as decided yet, and whether all of every picture is there.
    #[cfg(feature = "protocol")]
    pub(crate) fn read(&self) -> (u64, u64, usize, bool) {
        (self.staged, self.ledger.device_bytes(), self.ledger.pending(), self.ledger.whole())
    }

    /// One picture that is not as decided yet.
    pub(crate) fn waiting(&self) -> Option<&str> {
        let waiting = |entry: &&crate::ring::Entry| entry.going != NONE || entry.want != entry.have;
        self.ledger.entries.iter().find(waiting).map(|entry| entry.name.as_str())
    }

    /// The entries of the pictures of `parts` that have nothing on the device yet.
    pub(super) fn bare(&self, parts: &frost_render::Parts) -> Vec<usize> {
        let named = |name: &str| parts.iter().any(|(_, look)| look.pictures().any(|picture| picture == name));
        let entries = self.ledger.entries.iter().enumerate();
        entries.filter(|(_, entry)| entry.have == NONE && named(&entry.name)).map(|(at, _)| at).collect()
    }

    /// Whether every picture is as the ledger decided.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        self.loads.is_empty() && self.ledger.settled()
    }
}

impl Painter {
    /// Names a model's picture in the ledger, as `by` says it: `due` where its bytes are,
    /// `colour` whether one beside a model is a colour, `ktx2` how many levels it has where
    /// it is a KTX2 file. With a view ring, one whose levels can be told apart is the
    /// renderer's from now on, by level.
    pub(super) fn name_picture(
        &mut self,
        (named, by): (&str, String),
        due: Due,
        colour: bool,
        ktx2: Option<u32>,
    ) {
        let mut here = 0;
        let (size, count, whole, packed) = match &due {
            Due::Small { level, size, .. } => {
                here = *level;
                (*size, frost_assets::levels(size.0, size.1), false, false)
            }
            Due::Inside(cooked) => match Texture::head(cooked) {
                Some(head) => ((head.width, head.height), head.levels, false, matches!(head.format, 2 | 4)),
                None => ((1, 1), 1, true, false),
            },
            // One beside a model is cooked with every level, or has its file's; one whose
            // levels keep its coverage is made whole (`Texture::keep_coverage`).
            Due::Beside(_, size, kept) => {
                let levels = ktx2.unwrap_or_else(|| frost_assets::levels(size.0, size.1));
                (*size, levels, *kept != 0, false)
            }
        };
        let levels = &mut self.arriving;
        let whole = whole || self.renderer.reads_pixels(named);
        let at = levels.ledger.name(named, size, count.min(250) as u8, whole, packed);
        if here > 0 {
            (levels.ledger.entries[at].whole, levels.ledger.entries[at].here) = (whole, here);
        }
        let from = From { due, by, colour, ktx2: ktx2.is_some(), packed: false, kept: None };
        match levels.from.get_mut(at) {
            Some(slot) => *slot = from,
            None => levels.from.push(from),
        }
        // A load of the picture as it was is let go, and its bytes wait no longer.
        let staged = &mut levels.staged;
        levels.sharpening.retain(|seen| seen.entry != at);
        levels.loads.retain(|load| {
            if load.entry == at {
                *staged = staged.saturating_sub(load.bytes);
            }
            load.entry != at
        });
        self.by_level(at, named);
    }

    /// Has the picture `named`, at `at` in the ledger, come by level: the renderer's from now
    /// on, unless it is whole or a sprite's too.
    fn by_level(&mut self, at: usize, named: &str) {
        let levels = &mut self.arriving;
        if levels.ledger.entries[at].whole {
            return;
        }
        let size = levels.ledger.entries[at].size;
        match self.renderer.set_streamed_picture(named, size.0, size.1) {
            Ok(true) => {
                let place = self.renderer.picture_place(named).unwrap_or(u32::MAX) as usize;
                if levels.place.len() <= place {
                    levels.place.resize(place + 1, u32::MAX);
                }
                levels.place[place] = at as u32;
                levels.asks.reserve(levels.ledger.entries.len());
            }
            _ => levels.ledger.entries[at].whole = true,
        }
    }

    /// Takes in those of `files`, pictures named by a model just loaded, that were on their way
    /// and are here by now.
    pub(super) fn pictures_here(&mut self, files: &[PathBuf], source: &Source) -> Result<(), RemoteError> {
        let here = files.iter().filter(|file| source.arrived(file));
        here.filter_map(|file| self.picture_here(file, source)).collect()
    }

    /// Takes in the file of a model's picture that was on its way (`Due::Small`): the ledger
    /// may go as fine as it is from the next frame on. None for a file that is no such
    /// picture's; an error, and the small one stays, for one that is not the picture.
    pub(crate) fn picture_here(&mut self, file: &Path, source: &Source) -> Option<Result<(), RemoteError>> {
        let levels = &mut self.arriving;
        let mut ours = None;
        for (from, entry) in levels.from.iter_mut().zip(&mut levels.ledger.entries) {
            let Due::Small { file: known, size, .. } = &from.due else { continue };
            if known != file {
                continue;
            }
            let head = match source.head(file, Head::BYTES) {
                Ok(bytes) => Texture::head(&bytes).filter(|head| (head.width, head.height) == *size),
                Err(error) => return Some(Err(error)),
            };
            let Some(head) = head else {
                let reason = "it is not the picture its model was exported with. Export the game again";
                return Some(Err(RemoteError::Model { path: file.to_owned(), reason: reason.to_owned() }));
            };
            (from.ktx2, from.packed) = (head.format == 3, matches!(head.format, 2 | 4));
            from.due = Due::Beside(file.to_owned(), *size, 0);
            entry.here = 0;
            ours = Some(Ok(()));
        }
        ours
    }

    /// Takes the view ring's turn before a frame of `world` is drawn `target` pixels across
    /// and down (see the top of this file): `exact` for a picture a tool takes. Sprites'
    /// pictures in blocks are made for the device first.
    pub(crate) fn pictures_turn(
        &mut self,
        source: &Source,
        gfx: &mut Gfx,
        (world, target): (&frost_core::World, (u32, u32)),
        exact: bool,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "basis")]
        self.blocks_due(gfx)?;
        let still = exact || std::mem::take(&mut self.arriving.still);
        #[cfg(feature = "fur")]
        self.renderer.grow_in_pieces(!still);
        // A model's pictures are a 3D game's ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() || self.arriving.ledger.entries.is_empty() {
            return Ok(());
        }
        // Every picture was put on the device anew (the game's filter changed): the levels
        // given are not there.
        if self.renderer.streamed_lost() {
            self.arriving.lost();
        }
        if self.arriving.best.is_none() {
            let best = gfx.blocks().next().unwrap_or(Texels::Rgba8);
            self.arriving.best = Some(best);
        }
        let Some(view) = self.arriving.view else {
            // No ring: everything here, whole and once; what came since, as it comes.
            if self.arriving.ledger.all_here() && self.arriving.sharpening.is_empty() {
                return Ok(());
            }
            self.arriving.ledger.decide(&[], false);
            // Something is drawn with a new one at once, but for a level of detail's: its model
            // is drawn until each of them is here.
            let levels = &self.arriving;
            let waits = |at: usize| levels.unpainted.iter().any(|(.., of)| of.contains(&at));
            let bare = levels.ledger.entries.iter().enumerate();
            let mut new = bare.filter(|(_, entry)| entry.have == NONE && entry.going == NONE);
            match still || new.any(|(at, _)| !waits(at)) {
                true => self.settle(source, gfx)?,
                false => self.turn(source, gfx)?,
            }
            self.draw_painted_levels();
            return Ok(());
        };
        if still {
            self.renderer.want_within(Some(frost_render::Asked { reach: view.reach, ahead: [0.0; 3] }));
            self.renderer.wants_of(world, self.camera, target);
            self.ask(view.reach);
            // Again while a picture read for the first time was not what was thought: the
            // set is a function of what the pictures are, not of which were read before.
            loop {
                self.arriving.ledger.decide(&self.arriving.asks, false);
                self.arriving.ledger.learnt();
                self.settle(source, gfx)?;
                if !self.arriving.ledger.learnt() {
                    break;
                }
            }
        } else {
            let _span = frost_profile::span("stream.turn");
            self.ask(view.reach);
            self.arriving.ledger.decide(&self.arriving.asks, true);
            // A picture with nothing on the device (named since the last frame) is waited for.
            if self.arriving.ledger.entries.iter().any(|entry| entry.have == NONE && entry.going == NONE) {
                self.settle_floors(source, gfx)?;
            }
            self.turn(source, gfx)?;
        }
        // What the next frame is asked for: past the reach too, as far as it keeps, and
        // from where the eye will be.
        self.look_ahead(view);
        // What the ring holds, for whoever measures a frame (`frost bench --draw`, `profile.frames`).
        frost_profile::level("stream.device_bytes", self.arriving.ledger.device_bytes());
        frost_profile::level("stream.pending", self.arriving.ledger.pending() as u64);
        let (reach, ahead) = (view.reach * view.keep, self.arriving.ahead);
        self.renderer.want_within(Some(frost_render::Asked { reach, ahead }));
        Ok(())
    }

    /// The renderer's wants as the ledger's asks; past `reach`, kept.
    fn ask(&mut self, reach: f32) {
        let levels = &mut self.arriving;
        levels.asks.clear();
        for want in self.renderer.wants() {
            let Some(&entry) = levels.place.get(want.picture as usize).filter(|entry| **entry != u32::MAX)
            else {
                continue;
            };
            levels.asks.push(Ask { entry, fine: want.fine, size: want.size, kept: want.near > reach });
        }
    }

    /// Where the eye will be `view.ahead` seconds on, from how it moved since the last turn.
    fn look_ahead(&mut self, view: View) {
        let now = std::time::Instant::now();
        let Some(eye) = self.renderer.wanted_from() else { return };
        let levels = &mut self.arriving;
        if let Some((before, then)) = levels.eye {
            let seconds = now.duration_since(then).as_secs_f32().max(1e-3);
            let moved = [0, 1, 2].map(|k| (eye[k] - before[k]) / seconds * view.ahead);
            // A cut (the camera put elsewhere) is no flight: nothing is asked for ahead of it.
            let far = moved.iter().map(|m| m * m).sum::<f32>().sqrt();
            levels.ahead = if far.is_finite() && far <= view.reach { moved } else { [0.0; 3] };
        }
        levels.eye = Some((eye, now));
    }

    /// One live turn: begins loads while there is room, pours those that are done, and has
    /// the renderer paint with those that are whole. Never waits.
    fn turn(&mut self, source: &Source, gfx: &mut Gfx) -> Result<(), RemoteError> {
        self.sharpen(gfx, false);
        while self.arriving.loads.len() < LOADS {
            let Some((at, to)) = self.arriving.ledger.next() else { break };
            let bytes = self.arriving.ledger.entries[at].bytes(to);
            if !self.arriving.loads.is_empty() && self.arriving.staged + bytes > self.arriving.room() {
                break;
            }
            // One the browser has read goes onto the card within this frame: one a frame.
            if self.begin(source, gfx, at, to) {
                break;
            }
        }
        let mut swapped = 0;
        let mut at = 0;
        while at < self.arriving.loads.len() && swapped < SWAPS {
            // Where there are no threads (a browser) a job runs when it is waited for:
            // one a frame, in the frame's own turn.
            if cfg!(target_arch = "wasm32") && at == 0 {
                let jobs = &mut self.arriving.loads[0].jobs;
                jobs.iter_mut()
                    .find(|(handed, _)| handed.is_some())
                    .into_iter()
                    .for_each(|(job, _)| wait(job));
            }
            let jobs = &self.arriving.loads[at].jobs;
            let done = jobs.iter().all(|(handed, _)| handed.as_ref().is_none_or(workers::Handed::done));
            #[cfg(test)]
            let done = done && self.arriving.arrival.lands(at, self.arriving.loads.len());
            if !done || !self.land(gfx, at, false)? {
                at += 1;
                continue;
            }
            swapped += 1;
        }
        self.renderer.repaint(gfx, REPAINTS).map_err(RemoteError::Gfx)?;
        Ok(())
    }

    /// Has each picture that is not seen as fine as it is seen one level finer, once it was
    /// seen as it is for [`SHARPEN`] turns; or with `all` each as fine as it is, now.
    fn sharpen(&mut self, gfx: &Gfx, all: bool) {
        let levels = &mut self.arriving;
        let mut next = 0;
        while let Some(seen) = levels.sharpening.get_mut(next) {
            seen.turns += 1;
            if !all && seen.turns < SHARPEN {
                next += 1;
                continue;
            }
            (seen.at, seen.turns) = (seen.at - 1, 0);
            let name = &levels.ledger.entries[seen.entry].name;
            if all || seen.at == seen.to {
                let seen = levels.sharpening.swap_remove(next);
                self.renderer.swap_picture(name, seen.image);
            } else {
                self.renderer.swap_picture(name, gfx.from_level(&seen.image, u32::from(seen.at - seen.to)));
                next += 1;
            }
        }
    }

    /// Waits for the floor of every picture that has nothing on the device.
    fn settle_floors(&mut self, source: &Source, gfx: &mut Gfx) -> Result<(), RemoteError> {
        let bare = |levels: &Levels| {
            let entries = levels.ledger.entries.iter().enumerate();
            entries
                .filter(|(_, entry)| entry.have == NONE && entry.going == NONE)
                .map(|(at, entry)| (at, entry.want))
                .next()
        };
        while let Some((at, to)) = bare(&self.arriving) {
            let mut bytes = self.arriving.ledger.entries[at].bytes(to);
            self.begin(source, gfx, at, to);
            while let Some((at, to)) = bare(&self.arriving) {
                bytes += self.arriving.ledger.entries[at].bytes(to);
                if bytes > self.arriving.room() {
                    break;
                }
                self.begin(source, gfx, at, to);
            }
            self.land_all(gfx)?;
        }
        Ok(())
    }

    /// Does everything the ledger decided, and waits for it: what is on its way lands, then
    /// loads go a wave at a time until none is left, each waited for and poured whole.
    fn settle(&mut self, source: &Source, gfx: &mut Gfx) -> Result<(), RemoteError> {
        self.land_all(gfx)?;
        while let Some((at, to)) = self.arriving.ledger.next() {
            if let Some(until) = self.arriving.until.filter(|until| *until <= std::time::Instant::now()) {
                let (pending, first) =
                    (self.arriving.ledger.pending(), self.arriving.waiting().unwrap_or(""));
                let ms = until.elapsed().as_millis() as u64;
                return Err(RemoteError::Awaited { pending, first: first.to_owned(), ms });
            }
            let mut bytes = self.arriving.ledger.entries[at].bytes(to);
            self.begin(source, gfx, at, to);
            // As many more as fit in the staging, each of which the device has room for.
            while let Some((at, to)) = self.arriving.ledger.next() {
                bytes += self.arriving.ledger.entries[at].bytes(to);
                if bytes > self.arriving.room() {
                    break;
                }
                self.begin(source, gfx, at, to);
            }
            self.land_all(gfx)?;
        }
        self.sharpen(gfx, true);
        self.renderer.repaint(gfx, usize::MAX).map_err(RemoteError::Gfx)?;
        Ok(())
    }

    /// Waits for every load on its way and puts it on the device, in the order they began.
    fn land_all(&mut self, gfx: &mut Gfx) -> Result<(), RemoteError> {
        let mut whole = false;
        while !self.arriving.loads.is_empty() {
            for (handed, _) in &mut self.arriving.loads[0].jobs {
                wait(handed);
            }
            whole |= self.arriving.ledger.entries[self.arriving.loads[0].entry].whole;
            if let Err(error) = self.land(gfx, 0, true) {
                // Those after it are let go, and asked for again at the next draw.
                self.arriving.lost_loads();
                return Err(error);
            }
        }
        // Whole pictures go up together, their pixels let go before the next wave is decoded.
        if whole {
            self.renderer.upload(gfx).map_err(RemoteError::Gfx)?;
        }
        Ok(())
    }

    /// Hands the reading and the decoding of what the picture `at` needs for its levels
    /// from `to` down to the workers; or has it on the device at once, and says so, when a
    /// page's browser has read it already.
    fn begin(&mut self, source: &Source, gfx: &Gfx, at: usize, to: u8) -> bool {
        let levels = &mut self.arriving;
        let entry = &levels.ledger.entries[at];
        let from = &levels.from[at];
        if let (Due::Beside(file, size, _), 0, false) = (&from.due, to, entry.whole) {
            let (name, count) = (frost_platform::slashed(file), u32::from(entry.count));
            if let Some(image) = gfx.read_by_page(&name, *size, count, from.colour) {
                levels.ledger.begun(at, to);
                self.show(gfx, at, image, false);
                self.arriving.ledger.ended(at, true);
                return true;
            }
        }
        let best = levels.best.unwrap_or(Texels::Rgba8);
        // Something may read its pixels by now (a sprite of the same file): whole, as RGBA.
        let read = self.renderer.reads_pixels(&entry.name);
        let held = match &from.due {
            Due::Inside(cooked) | Due::Small { cooked, .. } => {
                Held::Inside(cooked.clone(), Default::default())
            }
            Due::Beside(file, ..) => {
                let behind = source.read_behind(file);
                Held::Beside(file.clone(), behind, Default::default(), from.kept.clone())
            }
        };
        let mut ranges: Vec<_> = std::iter::once(to..entry.count).collect();
        let mut blocks = entry.blocks;
        let what = match entry.whole {
            true => {
                // The alpha whose coverage its levels keep (0: none), made as it is decoded.
                let cutoff = if let Due::Beside(_, _, cutoff) = &from.due { *cutoff } else { 0 };
                // Where a job is a frame's, one decodes it and the next makes its levels.
                if entry.packed && entry.count > 1 && cfg!(any(target_arch = "wasm32", test)) {
                    ranges.insert(0, 0..0);
                }
                What::Whole(held, if read { Texels::Rgba8 } else { best }, cutoff)
            }
            false => {
                // In blocks where every level that may be its largest is whole blocks.
                let whole_blocks = (0..=entry.floor).all(|level| {
                    let (w, h) = frost_assets::level_size(entry.size.0, entry.size.1, u32::from(level));
                    w.is_multiple_of(4) && h.is_multiple_of(4)
                });
                blocks = from.ktx2 && best != Texels::Rgba8 && whole_blocks;
                // Levels told apart: one a job above the floor, the floor's in one.
                if matches!(from.due, Due::Inside(_)) || from.ktx2 || from.kept.is_some() {
                    ranges = (to..entry.floor).map(|level| level..level + 1).collect();
                    ranges.push(to.max(entry.floor)..entry.count);
                }
                let first = if let Due::Small { level, .. } = from.due { level } else { 0 };
                // Decoded in one job, halved in the next.
                if from.packed && to + 1 < entry.count {
                    ranges = vec![to..to + 1, to + 1..entry.count];
                }
                What::Run(held, if blocks { best } else { Texels::Rgba8 }, from.colour, first)
            }
        };
        let what = Arc::new(what);
        let threads = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
        workers::grow(threads.saturating_sub(1).clamp(1, DECODERS));
        let jobs = ranges
            .into_iter()
            .map(|range| {
                let slot: Slot = Arc::default();
                let (what, to) = (what.clone(), slot.clone());
                let work = move || {
                    let made = make(&what, range);
                    *to.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(made);
                };
                (Some(workers::behind(Box::new(work))), slot)
            })
            .collect();
        let (size, count) = (entry.size, entry.count);
        levels.ledger.learn(at, size, count, blocks);
        let bytes = levels.ledger.entries[at].bytes(to);
        levels.staged += bytes;
        levels.ledger.begun(at, to);
        levels.loads.push(Load { entry: at, jobs, made: Vec::new(), pouring: None, bytes });
        false
    }

    /// Has the picture `at` seen as `image`, which has its levels from the one on its way down:
    /// at once when that is one level finer than before, or with `all`, else a level at a time.
    fn show(&mut self, gfx: &Gfx, at: usize, image: frost_gfx::Image, all: bool) {
        let levels = &mut self.arriving;
        let entry = &levels.ledger.entries[at];
        let (have, to) = (entry.have, entry.going);
        levels.sharpening.retain(|seen| seen.entry != at);
        if all || have == NONE || have <= to + 1 {
            return self.renderer.swap_picture(&entry.name, image);
        }
        let level = have - 1;
        self.renderer.swap_picture(&entry.name, gfx.from_level(&image, u32::from(level - to)));
        levels.sharpening.push(Sharpening { entry: at, image, to, at: level, turns: 0 });
    }

    /// Puts the load at `at`, whose jobs are done, on the device: a whole picture handed to
    /// the renderer, one by level poured (with `all` every level now, else as much as the
    /// frame's allowance takes) and, once whole, drawn with. Says whether it has landed; a
    /// load that fails is let go, and its error names the picture.
    fn land(&mut self, gfx: &mut Gfx, at: usize, all: bool) -> Result<bool, RemoteError> {
        let levels = &mut self.arriving;
        let load = &mut levels.loads[at];
        let entry = &levels.ledger.entries[load.entry];
        let from = &mut levels.from[load.entry];
        let failed = |levels: &mut Levels, error: RemoteError| {
            let load = levels.loads.remove(at);
            levels.staged = levels.staged.saturating_sub(load.bytes);
            levels.ledger.ended(load.entry, false);
            Err(error)
        };
        if load.made.is_empty() {
            let jobs = std::mem::take(&mut load.jobs);
            for (_, slot) in jobs {
                let made = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
                match made.unwrap_or_else(|| Err("it could not be decoded".to_owned())) {
                    Ok(made) => load.made.push(made),
                    Err(reason) => {
                        let error = bad(&entry.name, &from.due, reason);
                        return failed(levels, error);
                    }
                }
            }
            // What its file says of it, now that it was read.
            let last = load.made.last().expect("a load has a job");
            let (size, blocks) = (entry.size, entry.blocks);
            if from.kept.is_none() {
                from.kept = last.kept.clone();
            }
            levels.ledger.learn(load.entry, size, last.count, blocks);
        }
        let entry = &levels.ledger.entries[load.entry];
        if entry.whole {
            super::meshes::DECODED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let made = load.made.pop().expect("a load has a job");
            let (size, texels) = (made.size, made.texels);
            let name = entry.name.clone();
            levels.ledger.learn(load.entry, size, made.levels.len() as u8, texels != Texels::Rgba8);
            #[cfg(feature = "basis")]
            let handed = self.renderer.set_packed_model_picture(&name, size, made.levels, texels);
            #[cfg(not(feature = "basis"))]
            let handed = self.renderer.set_model_picture(&name, size.0, size.1, made.levels);
            if let Err(error) = handed {
                let error = bad(&name, &from.due, error.to_string());
                return failed(&mut self.arriving, error);
            }
        } else {
            let first = &load.made[0];
            let (size, texels) = (first.size, first.texels);
            if load.pouring.is_none() {
                let count = load.made.iter().map(|made| made.levels.len()).sum::<usize>() as u32;
                if entry.have == NONE {
                    super::meshes::DECODED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                match gfx.pouring(size, count, texels, frost_gfx::Filter::Linear) {
                    Ok(pouring) => load.pouring = Some((pouring, 0)),
                    Err(error) => {
                        let error = bad(&entry.name, &from.due, error.to_string());
                        return failed(levels, error);
                    }
                }
            }
            let (pouring, next) = load.pouring.as_mut().expect("made just above");
            let each = load.made.iter().flat_map(|made| &made.levels).enumerate().skip(*next);
            for (level, bytes) in each {
                match gfx.pour(pouring, level as u32, bytes, all) {
                    Ok(true) => *next = level + 1,
                    // The frame's allowance is spent: more of it in the next.
                    Ok(false) => return Ok(false),
                    Err(error) => {
                        let error = bad(&entry.name, &from.due, error.to_string());
                        return failed(levels, error);
                    }
                }
            }
            let (pouring, _) = load.pouring.take().expect("poured just above");
            match gfx.poured(pouring) {
                Ok(image) => {
                    let entry = load.entry;
                    self.show(gfx, entry, image, all);
                }
                Err(error) => {
                    let error = bad(&entry.name, &from.due, error.to_string());
                    return failed(levels, error);
                }
            }
        }
        let load = self.arriving.loads.remove(at);
        self.arriving.staged = self.arriving.staged.saturating_sub(load.bytes);
        self.arriving.ledger.ended(load.entry, true);
        Ok(true)
    }
}

impl Levels {
    /// Lets go of every load on its way: each is asked for again.
    fn lost_loads(&mut self) {
        for load in self.loads.drain(..) {
            for (mut handed, _) in load.jobs {
                wait(&mut handed);
            }
            self.ledger.ended(load.entry, false);
        }
        self.staged = 0;
    }
}

/// Waits for a job, if it was not waited for yet: where there are no threads, runs it.
fn wait(handed: &mut Option<workers::Handed>) {
    if let Some(handed) = handed.take() {
        handed.finish();
    }
}

/// The error of a picture that could not be read or decoded: its model's, naming it.
fn bad(named: &str, due: &Due, reason: String) -> RemoteError {
    let path = match due {
        Due::Inside(_) | Due::Small { .. } => Path::new(named.split('#').next().unwrap_or(named)).to_owned(),
        Due::Beside(file, ..) => file.clone(),
    };
    RemoteError::Model { path, reason: format!("its picture {named}: {reason}") }
}

mod again;
mod jobs;
#[cfg(test)]
mod tests;
