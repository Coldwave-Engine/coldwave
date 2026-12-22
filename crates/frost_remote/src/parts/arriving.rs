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
//! Where a level comes from: a picture inside a model, in place in its blob (RGBA levels by
//! their place, a KTX2 file's by the transcoder, a level a call); a picture beside it
//! through the cook's cache, cooked there once with every level and read a level at a time
//! by a seek (a program with no cache decodes the file and halves it each time).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use frost_assets::{Head, Texture};
use frost_gfx::{Gfx, Pouring, Texels};
use frost_platform::workers;

use super::meshes::Due;
use super::Painter;
use crate::error::RemoteError;
use crate::ring::{Ask, Ledger, View, NONE};
use crate::source::{Behind, Source};

/// How many bytes of decoded pictures wait for the device at most, where the game gives no
/// `memory`: one picture over it goes alone. In a browser there is one thread and a heap
/// that never shrinks, so there each goes alone.
const STAGING: u64 = if cfg!(target_arch = "wasm32") { 0 } else { 128 << 20 };

/// How many loads run at once while a game plays, and how many pictures a frame swaps in
/// and parts it paints again.
const LOADS: usize = 4;
const SWAPS: usize = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
const REPAINTS: usize = 16;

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
    /// A picture beside a model, once cooked: where the cache keeps it with its levels.
    kept: Option<PathBuf>,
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

/// What a job made: a run of a picture's levels from `first`, whose size is `size`.
#[derive(Debug, PartialEq)]
pub(super) struct Made {
    pub(super) size: (u32, u32),
    pub(super) texels: Texels,
    pub(super) levels: Vec<Vec<u8>>,
    /// How many levels the picture has in all, and where the cache keeps it.
    count: u8,
    kept: Option<PathBuf>,
}

/// What a job reads.
enum What {
    /// Every level, as a game with no view ring has them: a KTX2 file's in `Texels` where
    /// its size is whole blocks.
    Whole(Held, Texels, u8),
    /// A run of levels, a KTX2 file's in `Texels`.
    Run(Held, Texels, bool),
    /// A run of levels of a picture the cache keeps.
    Kept(PathBuf),
}

/// Where a job has a picture's bytes: in its model's, held; or in the file beside it, read
/// by the first of its jobs, never on the frame's thread.
enum Held {
    Inside(frost_assets::Shared),
    Beside(PathBuf, Behind),
}

impl Levels {
    pub(crate) fn new(view: Option<View>) -> Self {
        let device = view.map_or(u64::MAX, |view| view.device);
        Self {
            ledger: Ledger::new(device, view.is_none()),
            view,
            from: Vec::new(),
            place: Vec::new(),
            loads: Vec::new(),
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

    /// Whether every picture is as the ledger decided.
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
        let (size, count, whole, packed) = match &due {
            Due::Inside(cooked) => match Texture::head(cooked) {
                Some(head) => ((head.width, head.height), head.levels, false, head.format == 2),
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
        let from = From { due, by, colour, ktx2: ktx2.is_some(), kept: None };
        match levels.from.get_mut(at) {
            Some(slot) => *slot = from,
            None => levels.from.push(from),
        }
        // A load of the picture as it was is let go, and its bytes wait no longer.
        let staged = &mut levels.staged;
        levels.loads.retain(|load| {
            if load.entry == at {
                *staged = staged.saturating_sub(load.bytes);
            }
            load.entry != at
        });
        if levels.ledger.entries[at].whole {
            return;
        }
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
            // No ring: everything whole, once.
            if self.arriving.settled() && self.arriving.ledger.entries.iter().all(|entry| entry.have == 0) {
                return Ok(());
            }
            self.arriving.ledger.decide(&[], false);
            return self.settle(source, gfx);
        };
        let still = std::mem::take(&mut self.arriving.still);
        if exact || still {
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
        while self.arriving.loads.len() < LOADS {
            let Some((at, to)) = self.arriving.ledger.next() else { break };
            let bytes = self.arriving.ledger.entries[at].bytes(to);
            if !self.arriving.loads.is_empty() && self.arriving.staged + bytes > self.arriving.room() {
                break;
            }
            self.begin(source, at, to);
        }
        let mut swapped = 0;
        let mut at = 0;
        while at < self.arriving.loads.len() && swapped < SWAPS {
            // Where there are no threads (a browser) a job runs when it is waited for:
            // one picture's a frame, in the frame's own turn.
            if cfg!(target_arch = "wasm32") && at == 0 {
                for (handed, _) in &mut self.arriving.loads[0].jobs {
                    wait(handed);
                }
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
            self.begin(source, at, to);
            while let Some((at, to)) = bare(&self.arriving) {
                bytes += self.arriving.ledger.entries[at].bytes(to);
                if bytes > self.arriving.room() {
                    break;
                }
                self.begin(source, at, to);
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
            self.begin(source, at, to);
            // As many more as fit in the staging, each of which the device has room for.
            while let Some((at, to)) = self.arriving.ledger.next() {
                bytes += self.arriving.ledger.entries[at].bytes(to);
                if bytes > self.arriving.room() {
                    break;
                }
                self.begin(source, at, to);
            }
            self.land_all(gfx)?;
        }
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
    /// from `to` down to the workers.
    fn begin(&mut self, source: &Source, at: usize, to: u8) {
        let levels = &mut self.arriving;
        let entry = &levels.ledger.entries[at];
        let from = &levels.from[at];
        let best = levels.best.unwrap_or(Texels::Rgba8);
        // Something may read its pixels by now (a sprite of the same file): whole, as RGBA.
        let read = self.renderer.reads_pixels(&entry.name);
        let held = match &from.due {
            Due::Inside(cooked) => Some(Held::Inside(cooked.clone())),
            Due::Beside(file, ..) if from.kept.is_none() || entry.whole => {
                Some(Held::Beside(file.clone(), source.read_behind(file)))
            }
            Due::Beside(..) => None,
        };
        let mut ranges: Vec<_> = std::iter::once(to..entry.count).collect();
        let mut blocks = entry.blocks;
        let what = match (held, &from.kept) {
            (Some(held), _) if entry.whole => {
                // The alpha whose coverage its levels keep (0: none), made as it is decoded.
                let cutoff = if let Due::Beside(_, _, cutoff) = &from.due { *cutoff } else { 0 };
                What::Whole(held, if read { Texels::Rgba8 } else { best }, cutoff)
            }
            (Some(held), _) => {
                // In blocks where every level that may be its largest is whole blocks.
                let whole_blocks = (0..=entry.floor).all(|level| {
                    let (w, h) = frost_assets::level_size(entry.size.0, entry.size.1, u32::from(level));
                    w.is_multiple_of(4) && h.is_multiple_of(4)
                });
                blocks = from.ktx2 && best != Texels::Rgba8 && whole_blocks;
                // Levels told apart: one a job above the floor, the floor's in one.
                if matches!(held, Held::Inside(_)) || from.ktx2 {
                    ranges = (to..entry.floor).map(|level| level..level + 1).collect();
                    ranges.push(to.max(entry.floor)..entry.count);
                }
                What::Run(held, if blocks { best } else { Texels::Rgba8 }, from.colour)
            }
            (None, Some(kept)) => {
                ranges = (to..entry.floor).map(|level| level..level + 1).collect();
                ranges.push(to.max(entry.floor)..entry.count);
                What::Kept(kept.clone())
            }
            (None, None) => unreachable!("a picture beside a model is read until the cache keeps it"),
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
            let made = load.made.swap_remove(0);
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
                Ok(image) => self.renderer.swap_picture(&entry.name, image),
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
        Due::Inside(_) => Path::new(named.split('#').next().unwrap_or(named)).to_owned(),
        Due::Beside(file, ..) => file.clone(),
    };
    RemoteError::Model { path, reason: format!("its picture {named}: {reason}") }
}

/// What a job does, on a worker's thread: the levels `range` of `what`.
fn make(what: &What, range: std::ops::Range<u8>) -> Result<Made, String> {
    #[cfg(test)]
    let _running = tests::Running::now();
    match what {
        What::Whole(held, wanted, cutoff) => whole(held, *wanted, *cutoff),
        What::Kept(file) => kept(file, range, None),
        What::Run(Held::Inside(cooked), texels, _) => {
            let head = Texture::head(cooked).ok_or("it is not a cooked texture")?;
            #[cfg(feature = "basis")]
            if let Some((file, skip)) = Texture::ktx2_in(cooked) {
                return ktx2_run(file, skip, range, *texels, head.levels);
            }
            let _ = texels;
            let level = |level| {
                let at = head.level(u32::from(level)).ok_or("it has fewer levels than its header says")?;
                cooked.get(at).map(<[u8]>::to_vec).ok_or_else(|| format!("it ends inside level {level}"))
            };
            run(&head, range, level, None)
        }
        What::Run(Held::Beside(file, bytes), texels, colour) => {
            let bytes = bytes.as_ref().map_err(String::clone)?;
            #[cfg(feature = "basis")]
            if frost_assets::ktx2::is(bytes) {
                let levels = frost_assets::ktx2::head(bytes)?.levels;
                return ktx2_run(bytes, 0, range, *texels, levels);
            }
            let _ = texels;
            // Through the cache, which keeps it with its levels; else decoded and halved now.
            #[cfg(feature = "protocol")]
            if let Some(cooked) = crate::cooking::picture_levels(file, bytes, *colour) {
                let cooked = cooked?;
                return kept(&cooked, range, Some(cooked.clone()));
            }
            let _ = file;
            let (width, height, rgba) = super::atlases::decoded(bytes)?;
            let texture = Texture::made(width, height, rgba, *colour, 0);
            let head =
                Head { width, height, levels: 1 + texture.mips.len() as u32, format: 1, colour: *colour };
            let mut all: Vec<Option<Vec<u8>>> =
                std::iter::once(texture.rgba).chain(texture.mips).map(Some).collect();
            let level = |level: u8| {
                let taken = all.get_mut(usize::from(level)).and_then(Option::take);
                taken.ok_or_else(|| format!("it has no level {level}"))
            };
            run(&head, range, level, None)
        }
    }
}

/// The levels `range` of a picture whose header is `head`, each read by `level`.
fn run(
    head: &Head,
    range: std::ops::Range<u8>,
    level: impl FnMut(u8) -> Result<Vec<u8>, String>,
    kept: Option<PathBuf>,
) -> Result<Made, String> {
    let size = frost_assets::level_size(head.width, head.height, u32::from(range.start));
    let count = head.levels.min(250) as u8;
    let levels = (range.start..range.end.min(count)).map(level).collect::<Result<Vec<_>, _>>()?;
    Ok(Made { size, texels: Texels::Rgba8, levels, count, kept })
}

/// The levels `range` of the picture the cache keeps in `file` (VTEX 1, RGBA levels in
/// sequence): its header, then one seek and one read for the run.
fn kept(file: &Path, range: std::ops::Range<u8>, kept: Option<PathBuf>) -> Result<Made, String> {
    use std::io::{Read, Seek, SeekFrom};
    let said = |error: std::io::Error| format!("the cache's copy of it could not be read: {error}");
    let mut open = std::fs::File::open(file).map_err(said)?;
    let mut header = [0u8; Head::BYTES];
    open.read_exact(&mut header).map_err(said)?;
    let head = Texture::head(&header).ok_or("the cache's copy of it is not a cooked texture")?;
    let first = head.level(u32::from(range.start)).ok_or("the cache's copy of it has fewer levels")?;
    open.seek(SeekFrom::Start(first.start as u64)).map_err(said)?;
    let level = |level: u8| {
        let at = head.level(u32::from(level)).ok_or("the cache's copy of it has fewer levels")?;
        let mut bytes = vec![0u8; at.len()];
        open.read_exact(&mut bytes).map_err(said)?;
        Ok(bytes)
    };
    run(&head, range, level, kept)
}

/// The levels `range` of a KTX2 file, past the `skip` largest, each made into `texels`.
#[cfg(feature = "basis")]
fn ktx2_run(
    file: &[u8],
    skip: u32,
    range: std::ops::Range<u8>,
    texels: Texels,
    count: u32,
) -> Result<Made, String> {
    let head = frost_assets::ktx2::head(file)?;
    let size = frost_assets::level_size(head.width, head.height, skip + u32::from(range.start));
    let count = count.min(head.levels.saturating_sub(skip)).min(250) as u8;
    let into = super::basis::into(texels);
    let levels = (range.start..range.end.min(count))
        .map(|level| frost_assets::ktx2::level(file, skip + u32::from(level), into))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Made { size, texels, levels, count, kept: None })
}

/// Every level of a picture, as a game with no view ring draws it: a KTX2 file's in
/// `wanted` where its size is whole blocks, a cooked one's as cooked, a file beside a model
/// through the cache as its pixels (one level).
fn whole(held: &Held, wanted: Texels, cutoff: u8) -> Result<Made, String> {
    let bytes = match held {
        Held::Inside(cooked) => super::meshes::Bytes::Inside(cooked),
        Held::Beside(file, bytes) => {
            let bytes = bytes.as_ref().map_err(String::clone)?;
            super::meshes::Bytes::Beside(file, Ok(std::borrow::Cow::Borrowed(&bytes[..])))
        }
    };
    #[cfg(feature = "basis")]
    if let Some(packed) = super::basis::packed(&bytes, wanted) {
        let packed = packed?;
        let count = packed.levels.len() as u8;
        return Ok(Made {
            size: packed.size,
            texels: packed.texels,
            levels: packed.levels,
            count,
            kept: None,
        });
    }
    let _ = wanted;
    let mut texture = super::meshes::texture(&bytes)?;
    // One beside its model whose material asks has the levels that keep its coverage.
    if cutoff > 0 {
        texture.keep_coverage(cutoff);
    }
    // Every level it has, so a big picture drawn small does not shimmer.
    let levels: Vec<Vec<u8>> = std::iter::once(texture.rgba).chain(texture.mips).collect();
    let count = levels.len() as u8;
    Ok(Made { size: (texture.width, texture.height), texels: Texels::Rgba8, levels, count, kept: None })
}

#[cfg(test)]
mod tests;
