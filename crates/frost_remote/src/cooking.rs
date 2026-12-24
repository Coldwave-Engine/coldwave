//! Pictures and models read through the cook's cache: a program that plays games from their files
//! (`frost run`, `frost dev`, `frost test`, `frost serve`) names a cache once, when it starts, and
//! from then on every picture a game loads is the cooked texture kept under its key, made
//! and kept the first time. The pixels are the same either way: the `image` importer is
//! the same PNG reader the renderer uses, kept. What changes is that a second load of an
//! unchanged picture reads its texture instead of decoding it again.
//!
//! One cache a process, set once: it is where the program keeps its work, like its
//! working folder, and nothing a game does can see it. A cache that cannot be written, or
//! a blob in it that does not read, is never a game's problem: the picture is decoded as
//! if there were no cache, and a bad blob is cooked again over itself.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use frost_assets::{Cache, Importer, Since, Texture};

static COOKING: OnceLock<(Cache, String)> = OnceLock::new();
/// How many models, pictures and atlases this process has cooked now rather than found in
/// a cache, in that order ([`KINDS`]).
static FRESH: [AtomicUsize; 3] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];
static CACHED: AtomicUsize = AtomicUsize::new(0);
/// What the cache's `importers` file said when the program named the cache.
static SINCE: Mutex<Option<Since>> = Mutex::new(None);
/// Whether this program's importers were written into the cache's `importers` file.
static KEPT: AtomicBool = AtomicBool::new(false);
/// Whether something of each kind ([`KINDS`]) was cooked now since the program started:
/// only the first such cook of a kind can be for the reason the `importers` file gives.
static TOLD: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];
/// Whether this program looked at how much the cache holds.
static LOOKED: AtomicBool = AtomicBool::new(false);
/// Whether a load that cooked for over half a second says so on stderr.
static TELL: AtomicBool = AtomicBool::new(false);

/// The kinds [`FRESH`] counts, by their importers' names, and what one and several are called.
const KINDS: [(&str, &str, &str); 3] =
    [("model", "model", "models"), ("image", "picture", "pictures"), ("atlas", "atlas", "atlases")];
const MODEL: usize = 0;
const PICTURE: usize = 1;
const ATLAS: usize = 2;

/// From now on, pictures are read through `cache`, cooked for `profile`. Only the first
/// call counts; `false` when a cache was named already. The cache's `importers` file is
/// read now, so the first cooks of each kind can say whether the engine's importers changed
/// since a program last cooked there; the first load writes this program's into it.
pub fn cook_pictures(cache: Cache, profile: &str) -> bool {
    let since = cache.importers_since(&Importer::all());
    let named = COOKING.set((cache, profile.to_owned())).is_ok();
    if named {
        *SINCE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(since);
    }
    named
}

/// From now on a load that cooked something now rather than taking it from the cache, and
/// took over half a second, says on stderr what it cooked and why (`frost` sets this).
pub fn tell_when_cooking_is_slow() {
    TELL.store(true, Ordering::Relaxed);
}

/// Whether a load that cooked for over half a second says so on stderr.
pub(crate) fn telling() -> bool {
    TELL.load(Ordering::Relaxed)
}

/// What loading a game, and drawing it, cooked: `game.info`'s `cooked`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cooked {
    /// Models, pictures and atlases cooked now ([`KINDS`]).
    fresh: [usize; 3],
    /// How many were taken from the cache.
    pub(crate) cached: usize,
    /// How long the load took, and the draws that cooked, in milliseconds.
    pub(crate) ms: u64,
    /// Why anything was cooked now: "importers", "files", "first" or "off"; None when
    /// nothing was.
    pub(crate) why: Option<&'static str>,
    /// The importers that changed, by name, when `why` is "importers".
    changed: Vec<String>,
    /// What the line says after the time: empty for a load, " for the first frame" for a draw.
    when: &'static str,
}

/// The counts as a load starts, to tell what it cooked when it is done.
pub(crate) struct Counting {
    fresh: [usize; 3],
    cached: usize,
    at: Instant,
}

/// Starts counting what a load cooks.
pub(crate) fn counting() -> Counting {
    Counting {
        fresh: FRESH.each_ref().map(|count| count.load(Ordering::Relaxed)),
        cached: CACHED.load(Ordering::Relaxed),
        at: Instant::now(),
    }
}

impl Counting {
    /// What the load cooked, and why; says so on stderr when the program asked
    /// ([`tell_when_cooking_is_slow`]) and it was slow. The first load after the cache was
    /// named writes the program's importers into the cache's `importers` file.
    pub(crate) fn done(self) -> Cooked {
        if let Some((cache, _)) = COOKING.get() {
            let changed =
                !matches!(*SINCE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()), Some(Since::Same));
            if changed && !KEPT.swap(true, Ordering::Relaxed) {
                let _ = cache.keep_importers(&Importer::all());
            }
        }
        self.told("")
    }

    /// What a draw cooked (a model's pictures are cooked at the first draw), said as
    /// [`Counting::done`] says a load's; nothing when it cooked nothing.
    pub(crate) fn drawn(self) -> Cooked {
        hold_to_its_limit();
        self.told(" for the first frame")
    }

    fn told(self, when: &'static str) -> Cooked {
        let now = FRESH.each_ref().map(|count| count.load(Ordering::Relaxed));
        let fresh: [usize; 3] = std::array::from_fn(|kind| now[kind] - self.fresh[kind]);
        let since = SINCE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        let mut cooked = Cooked {
            fresh,
            cached: CACHED.load(Ordering::Relaxed) - self.cached,
            ms: self.at.elapsed().as_millis() as u64,
            why: None,
            changed: Vec::new(),
            when,
        };
        // Each kind cooked now: the importers file speaks for its first cooks only.
        let mut reasons = Vec::new();
        for (kind, (name, ..)) in KINDS.iter().enumerate().filter(|(kind, _)| fresh[*kind] > 0) {
            // Counted only through a cache: what was cooked with none says nothing of it.
            let first = COOKING.get().is_some() && !TOLD[kind].swap(true, Ordering::Relaxed);
            reasons.push(match (COOKING.get(), &since) {
                (None, _) => "off",
                (Some(_), Some(Since::First)) if first => "first",
                (Some(_), Some(Since::Changed(names)))
                    if first && names.iter().any(|known| known == name) =>
                {
                    cooked.changed.push(name.to_string());
                    "importers"
                }
                _ => "files",
            });
        }
        cooked.why = ["off", "importers", "first", "files"].into_iter().find(|why| reasons.contains(why));
        if TELL.load(Ordering::Relaxed) && cooked.ms > 500 {
            if let Some(sentence) = cooked.sentence() {
                eprintln!("{sentence}");
            }
        }
        cooked
    }
}

impl Cooked {
    /// How many things were cooked now, of every kind.
    pub(crate) fn fresh(&self) -> usize {
        self.fresh.iter().sum()
    }

    /// Adds what a draw cooked to what the load did: the first reason given stands, but
    /// for the engine's importers, which are said whenever they were the reason.
    pub(crate) fn add(&mut self, drawn: Cooked) {
        if drawn.fresh() == 0 && drawn.cached == 0 {
            return;
        }
        for (mine, theirs) in self.fresh.iter_mut().zip(drawn.fresh) {
            *mine += theirs;
        }
        self.cached += drawn.cached;
        self.ms += drawn.ms;
        if self.why.is_none() || drawn.why == Some("importers") && self.why != Some("importers") {
            self.why = drawn.why;
        }
        self.changed.extend(drawn.changed);
    }

    /// The line a slow load says: what was cooked now, how long the load took and why,
    /// and whether the next run will be quicker. None when nothing was cooked now.
    pub(crate) fn sentence(&self) -> Option<String> {
        let what = and(KINDS
            .iter()
            .zip(self.fresh)
            .filter(|(_, count)| *count > 0)
            .map(|((_, one, many), count)| format!("{count} {}", if count == 1 { one } else { many }))
            .collect());
        let seconds = format!("{:.1} s{}", self.ms as f64 / 1000.0, self.when);
        Some(match self.why? {
            "importers" => {
                let these = and(self.changed.clone());
                let plural = if self.changed.len() == 1 { "importer" } else { "importers" };
                format!(
                    "cooked {what} again in {seconds}: the engine's {these} {plural} changed; the next run takes them from the cache"
                )
            }
            "first" => format!(
                "cooked {what} in {seconds} into a new cache; the next run takes them from the cache"
            ),
            "off" => format!(
                "cooked {what} in {seconds} with the cache off (FROST_CACHE=off), as every run does"
            ),
            _ => format!(
                "cooked {what} in {seconds}: their files are new or changed since the cache last saw them; the next run takes them from the cache"
            ),
        })
    }
}

/// `a`, `a and b`, `a, b and c`.
fn and(mut parts: Vec<String>) -> String {
    let last = parts.pop().unwrap_or_default();
    if parts.is_empty() {
        last
    } else {
        format!("{} and {last}", parts.join(", "))
    }
}

/// Holds the cache to its limit (`Cache::make_room`) when this program has added to it, once:
/// after a load or a frame, when what the game reads is known to be of use, and on a thread
/// nobody waits for, which the program's end may cut off.
pub(crate) fn hold_to_its_limit() {
    let Some((cache, _)) = COOKING.get() else { return };
    let cooked = FRESH.iter().any(|count| count.load(Ordering::Relaxed) > 0);
    if cooked && !LOOKED.swap(true, Ordering::Relaxed) {
        let _ = std::thread::Builder::new().spawn(|| cache.make_room());
    }
}

/// The cache this program cooks through and the profile, when it named one.
pub(crate) fn cache() -> Option<(&'static Cache, &'static str)> {
    COOKING.get().map(|(cache, profile)| (cache, profile.as_str()))
}

/// How many pictures, models and atlases this process has cooked, and how many it found
/// in the cache.
pub fn pictures_cooked() -> (usize, usize) {
    (FRESH.iter().map(|count| count.load(Ordering::Relaxed)).sum(), CACHED.load(Ordering::Relaxed))
}

/// A 2D picture as the cook made it: its pixels, or the KTX2 file of its blocks.
pub(crate) enum Cooked2d {
    Pixels(Texture),
    Blocks(Vec<u8>),
}

impl Cooked2d {
    /// What a cooked picture's bytes hold.
    fn of(blob: &[u8]) -> Result<Self, String> {
        match Texture::ktx2_in(blob) {
            Some((file, 0)) => Ok(Self::Blocks(file.to_vec())),
            _ => Texture::from_bytes(blob).map(Self::Pixels),
        }
    }
}

/// The picture `png` (a PNG or a JPEG file), read from `file`, through the cache, made into
/// blocks held by `blocks` where it asks for them and they are faithful (`frost_assets::blocks`):
/// `None` when there is no cache, or it could not be used, and no blocks are asked for, and
/// the caller decodes the file itself; with blocks asked and no cache, cooked now. The error
/// says what is wrong with the file, as the reader would.
pub(crate) fn picture(
    file: &Path,
    png: &[u8],
    blocks: Option<frost_assets::Faithful>,
) -> Option<Result<Cooked2d, String>> {
    let name = file.to_string_lossy();
    let Some((cache, profile)) = COOKING.get() else {
        blocks?;
        let profile = frost_assets::profile_in_blocks("desktop", blocks);
        let nothing = |_: &str| Err("a picture names no other file".to_owned());
        let blob = frost_assets::cook_uncached(&name, png, &profile, &nothing)?;
        FRESH[PICTURE].fetch_add(1, Ordering::Relaxed);
        return Some(blob.and_then(|blob| Cooked2d::of(&blob)));
    };
    let profile = frost_assets::profile_in_blocks(profile, blocks);
    let cooked = match frost_assets::cook(cache, &name, png, &profile)? {
        Ok(cooked) => cooked,
        // A cache that cannot keep a blob is no reason to read the file another way.
        Err(reason) if reason.starts_with("the cache") && blocks.is_none() => return None,
        Err(reason) => return Some(Err(reason)),
    };
    match Cooked2d::of(&cooked.blob) {
        Ok(made) => {
            let counter = if cooked.fresh { &FRESH[PICTURE] } else { &CACHED };
            counter.fetch_add(1, Ordering::Relaxed);
            Some(Ok(made))
        }
        Err(_) => {
            // A blob damaged in the cache: cook again, and keep the right one over it.
            let nothing = |_: &str| Err("a picture names no other file".to_owned());
            let blob = frost_assets::cook_uncached(&name, png, &profile, &nothing)?.ok()?;
            let _ = cache.put(&cooked.key, &blob);
            FRESH[PICTURE].fetch_add(1, Ordering::Relaxed);
            Some(Cooked2d::of(&blob))
        }
    }
}

/// What [`picture`] answers: None where the cook has nothing to say and the caller decodes.
pub(crate) type Picked = Option<Result<Cooked2d, String>>;

/// A picture to cook: where it was read from, its file's bytes, and the blocks asked of it.
pub(crate) type Job<'a> = (&'a Path, &'a [u8], Option<frost_assets::Faithful>);

/// [`picture`] of each of `jobs`, in their order, cooked on as many threads as the machine
/// has cores (8 at most): each picture is cooked on one thread by itself, so it makes the
/// bytes it makes alone.
pub(crate) fn pictures(jobs: &[Job<'_>]) -> Vec<Picked> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8).min(jobs.len());
    let cook = |&(file, png, blocks): &Job<'_>| picture(file, png, blocks);
    if threads < 2 {
        return jobs.iter().map(cook).collect();
    }
    let next = AtomicUsize::new(0);
    let made: Vec<Mutex<Option<Picked>>> = jobs.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((job, slot)) =
                    Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|at| Some((jobs.get(at)?, &made[at])))
                {
                    *slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(cook(job));
                }
            });
        }
    });
    made.into_iter()
        .map(|slot| slot.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner()).flatten())
        .collect()
}

/// What an export ships for the picture `png` read from `file` when `profile` asks for it
/// in blocks (`frost_assets::profile_in_blocks`): the KTX2 file of its blocks, cooked
/// through the cache when the program named one, or None where the cook keeps its pixels
/// or no blocks are asked for. A KTX2 file the game gives is shipped as it is (None).
pub fn picture_in_blocks(file: &Path, png: &[u8], profile: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(faithful) = frost_assets::in_blocks(profile).1 else { return Ok(None) };
    if frost_assets::ktx2::is(png) {
        return Ok(None);
    }
    match picture(file, png, Some(faithful)) {
        Some(Ok(Cooked2d::Blocks(made))) => Ok(Some(made)),
        Some(Ok(Cooked2d::Pixels(_))) | None => Ok(None),
        Some(Err(reason)) => Err(reason),
    }
}

/// What an export ships for the atlas file `bytes` read from `file` when `profile` asks for
/// it in blocks: the cooked atlas with its page in them where they are faithful, through
/// the cache when the program named one. None where `profile` asks for no blocks.
pub fn atlas_in_blocks(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    listed: &[String],
    profile: &str,
) -> Option<Result<Vec<u8>, String>> {
    let blocks = frost_assets::in_blocks(profile).1?;
    Some(cooked_atlas_in(file, bytes, (beside, listed), Some(blocks)).map(|atlas| atlas.to_bytes()))
}

/// Where the cache keeps the picture `png`, read from `file`, cooked with every level (a
/// `colour`'s averaged in linear light, else as data): what a view ring reads a level of at
/// a time. Cooked now when the cache had none. `None` when there is no cache or it could not
/// be used, and the caller decodes the file and makes the levels itself.
pub(crate) fn picture_levels(
    file: &Path,
    png: &[u8],
    colour: bool,
) -> Option<Result<std::path::PathBuf, String>> {
    let (cache, profile) = COOKING.get()?;
    let profile = frost_assets::profile_with_levels(profile, colour);
    match frost_assets::cook_kept(cache, &file.to_string_lossy(), png, &profile)? {
        Ok((kept, fresh)) => {
            let counter = if fresh { &FRESH[PICTURE] } else { &CACHED };
            counter.fetch_add(1, Ordering::Relaxed);
            Some(Ok(kept))
        }
        Err(reason) if reason.starts_with("the cache") => None,
        Err(reason) => Some(Err(reason)),
    }
}

/// [`picture`] with no blocks asked for, as its pixels (a KTX2 file's made into them).
pub(crate) fn picture_pixels(file: &Path, png: &[u8]) -> Option<Result<Texture, String>> {
    Some(picture(file, png, None)?.and_then(|made| match made {
        Cooked2d::Pixels(texture) => Ok(texture),
        Cooked2d::Blocks(file) => {
            let (width, height, rgba) = frost_assets::ktx2::decode(&file)?;
            Ok(Texture { width, height, rgba, colour: true, mips: Vec::new() })
        }
    }))
}

/// The atlas a `.atlas.toml` file the game names makes (`frost_assets::Atlas`), through the
/// cache when the program named one, else cooked now and kept nowhere. `beside` reads a
/// picture it names, by its path from the atlas file's folder; `listed` is every file in
/// that folder and below, which its patterns match against.
pub fn cooked_atlas(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    listed: &[String],
) -> Result<frost_assets::Atlas, String> {
    cooked_atlas_in(file, bytes, (beside, listed), None)
}

/// What reads a file an atlas names beside it, by its name.
type Beside<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, String>;

/// [`cooked_atlas`], with its page made into blocks held by `blocks` where the game asks for
/// them (`frost_assets::blocks`).
pub(crate) fn cooked_atlas_in(
    file: &Path,
    bytes: &[u8],
    (beside, listed): (Beside<'_>, &[String]),
    blocks: Option<frost_assets::Faithful>,
) -> Result<frost_assets::Atlas, String> {
    let name = file.to_string_lossy();
    // An atlas is the same on every profile (its page is a 2D picture): cooked now for the
    // one the program named, or for the desktop.
    let profile = COOKING.get().map_or("desktop", |(_, profile)| profile.as_str());
    let profile = &frost_assets::profile_in_blocks(profile, blocks);
    let uncached = || {
        FRESH[ATLAS].fetch_add(1, Ordering::Relaxed);
        frost_assets::cook_uncached_listed(&name, bytes, profile, beside, listed)
            .unwrap_or_else(|| Err("it is not an atlas: its name does not end in .atlas.toml".to_owned()))
    };
    let blob = match COOKING.get() {
        Some((cache, _)) => match frost_assets::cook_listed(cache, &name, bytes, profile, beside, listed) {
            Some(Ok(cooked)) => {
                let counter = if cooked.fresh { &FRESH[ATLAS] } else { &CACHED };
                counter.fetch_add(1, Ordering::Relaxed);
                Ok(cooked.blob)
            }
            Some(Err(reason)) if reason.starts_with("the cache") => uncached(),
            Some(Err(reason)) => Err(reason),
            None => uncached(),
        },
        None => uncached(),
    }?;
    frost_assets::Atlas::from_bytes(&blob)
}

/// What an Aseprite file the game names cooks to (`frost_assets::aseprite::Cooked`: an
/// atlas, its tags as clips, its slices' borders), through the cache when the program named
/// one, else cooked now and kept nowhere; its pages in blocks held by `blocks` where the
/// game asks for them.
pub fn cooked_aseprite(
    file: &Path,
    bytes: &[u8],
    blocks: Option<frost_assets::Faithful>,
) -> Result<frost_assets::aseprite::Cooked, String> {
    let name = file.to_string_lossy();
    let profile = COOKING.get().map_or("desktop", |(_, profile)| profile.as_str());
    let profile = &frost_assets::profile_in_blocks(profile, blocks);
    let none = |other: &str| Err(format!("it names {other} beside it, which an Aseprite file does not"));
    let uncached = || {
        FRESH[ATLAS].fetch_add(1, Ordering::Relaxed);
        frost_assets::cook_uncached(&name, bytes, profile, &none).unwrap_or_else(|| {
            Err("it is not an Aseprite file: its name does not end in .aseprite or .ase".to_owned())
        })
    };
    let blob = match COOKING.get() {
        Some((cache, _)) => match frost_assets::cook(cache, &name, bytes, profile) {
            Some(Ok(cooked)) => {
                let counter = if cooked.fresh { &FRESH[ATLAS] } else { &CACHED };
                counter.fetch_add(1, Ordering::Relaxed);
                Ok(cooked.blob)
            }
            Some(Err(reason)) if reason.starts_with("the cache") => uncached(),
            Some(Err(reason)) => Err(reason),
            None => uncached(),
        },
        None => uncached(),
    }?;
    frost_assets::aseprite::Cooked::from_bytes(&blob)
}

/// The ground a `.ground.toml` file the game names makes (`frost_assets::Ground`), through
/// the cache when the program named one, else cooked now and kept nowhere. `beside` reads
/// its heights picture, by its path from the file's folder. For the scenes' `Ground.file`.
pub fn cooked_ground(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<frost_assets::Ground, String> {
    let name = file.to_string_lossy();
    let not = || Err("it is not a ground: its name does not end in .ground.toml".to_owned());
    let uncached =
        |profile: &str| frost_assets::cook_uncached(&name, bytes, profile, beside).unwrap_or_else(not);
    let blob = match COOKING.get() {
        Some((cache, profile)) => match frost_assets::cook_beside(cache, &name, bytes, profile, beside) {
            Some(Ok(cooked)) => Ok(cooked.blob),
            Some(Err(reason)) if reason.starts_with("the cache") => uncached(profile),
            Some(Err(reason)) => Err(reason),
            None => not(),
        },
        None => uncached("desktop"),
    }?;
    frost_assets::Ground::from_bytes(&blob)
}

/// The scatter a `.scatter.toml` the game names makes (`frost_assets::Scatter`), through
/// the cache as [`cooked_ground`] cooks a ground; `beside` reads its ground's files.
pub fn cooked_scatter(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<frost_assets::Scatter, String> {
    let name = file.to_string_lossy();
    let not = || Err("it is not a scatter: its name does not end in .scatter.toml".to_owned());
    let uncached =
        |profile: &str| frost_assets::cook_uncached(&name, bytes, profile, beside).unwrap_or_else(not);
    let blob = match COOKING.get() {
        Some((cache, profile)) => match frost_assets::cook_beside(cache, &name, bytes, profile, beside) {
            Some(Ok(cooked)) => Ok(cooked.blob),
            Some(Err(reason)) if reason.starts_with("the cache") => uncached(profile),
            Some(Err(reason)) => Err(reason),
            None => not(),
        },
        None => uncached("desktop"),
    }?;
    frost_assets::Scatter::from_bytes(&blob)
}

/// The model a glTF file the game names makes (`frost_assets::Model`), through the cache
/// when the program named one, else cooked now and kept nowhere. `beside` reads a file the
/// glTF names beside it (a buffer), by that name. For the scenes' `Mesh.file`.
pub fn cooked_model(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<frost_assets::Model, String> {
    cooked_model_as(file, bytes, beside, (false, None))
}

/// [`cooked_model`]; with `plain`, cooked with its plain pictures where a texture of it
/// names a KTX2 picture too, and its pictures in `blocks` where asked (the project's
/// `[pictures]`: [`model_profile`]).
pub fn cooked_model_as(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    (plain, blocks): (bool, Option<frost_assets::Faithful>),
) -> Result<frost_assets::Model, String> {
    let name = file.to_string_lossy();
    let profile_of = |profile: &str| model_profile(profile, (plain, blocks));
    let uncached = |profile: &str| {
        let profile = &profile_of(profile);
        FRESH[MODEL].fetch_add(1, Ordering::Relaxed);
        frost_assets::cook_uncached(&name, bytes, profile, beside).unwrap_or_else(|| {
            Err("it is not a model: its name is not .glb, .gltf or .shape.toml".to_owned())
        })
    };
    let blob = match COOKING.get() {
        Some((cache, profile)) => {
            match frost_assets::cook_beside(cache, &name, bytes, &profile_of(profile), beside) {
                Some(Ok(cooked)) => {
                    let counter = if cooked.fresh { &FRESH[MODEL] } else { &CACHED };
                    counter.fetch_add(1, Ordering::Relaxed);
                    Ok(cooked.blob)
                }
                // A cache that cannot keep it: cooked now, as with no cache.
                Some(Err(reason)) if reason.starts_with("the cache") => uncached(profile),
                Some(Err(reason)) => Err(reason),
                None => Err("it is not a model: its name is not .glb, .gltf or .shape.toml".to_owned()),
            }
        }
        None => uncached("desktop"),
    }?;
    frost_assets::Model::from_blob(blob)
}

/// The profile a model is cooked for on `profile` (`desktop`, `web`, `phone`): with its
/// plain pictures where the project shows it with them (`plain`), and with each PNG or
/// JPEG picture inside it made into blocks with every level where `blocks` asks and they
/// hold it so (`frost_assets::blocks::make_levels`; `Pictures::model_blocks_for`).
pub fn model_profile(profile: &str, (plain, blocks): (bool, Option<frost_assets::Faithful>)) -> String {
    frost_assets::profile_in_blocks(&frost_assets::profile_with(profile, plain), blocks)
}

/// What an export ships for the model `bytes` read from `file`, cooked for `profile`
/// ([`model_profile`]): through the cache when the program named one, so a model exported
/// again is not cooked again, else cooked now.
pub fn model_shipped(
    file: &Path,
    bytes: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    profile: &str,
) -> Result<Vec<u8>, String> {
    let name = file.to_string_lossy();
    let not = || Err("it is not a model: its name is not .glb, .gltf or .shape.toml".to_owned());
    let uncached = || frost_assets::cook_uncached(&name, bytes, profile, beside).unwrap_or_else(not);
    match COOKING.get() {
        Some((cache, _)) => match frost_assets::cook_beside(cache, &name, bytes, profile, beside) {
            Some(Ok(cooked)) => Ok(cooked.blob),
            Some(Err(reason)) if reason.starts_with("the cache") => uncached(),
            Some(Err(reason)) => Err(reason),
            None => not(),
        },
        None => uncached(),
    }
}

/// The most samples a side a ground has before `frost check` and `frost export web` say what it
/// costs (W0459): drawn in tiles, a ground of 1024 holds about 12 MB of buffers with every
/// level, which a phone or a browser may need for the rest of the game.
pub const GROUND_CAP: u32 = 512;

/// What `frost check` and `frost export web` say of each ground the game loads that is over
/// `GROUND_CAP` samples a side: its file and one line, with the memory its tiles take.
pub fn grounds_over_the_cap(
    folder: &Path,
    files: &[std::path::PathBuf],
) -> Vec<(std::path::PathBuf, String)> {
    let mut found = Vec::new();
    for file in
        files.iter().filter(|file| file.to_string_lossy().to_ascii_lowercase().ends_with(".ground.toml"))
    {
        let Ok(bytes) = std::fs::read(file) else { continue };
        let Some(heights) = frost_assets::ground::pictures_of(&bytes).into_iter().next() else { continue };
        let near = file.parent().unwrap_or(folder);
        let Ok(head) = std::fs::read(near.join(&heights)) else { continue };
        let Ok((width, height)) = frost_assets::image::size(&head) else { continue };
        if width.max(height) <= GROUND_CAP {
            continue;
        }
        // Tiles of 64 cells, each at three levels (65, 33 and 17 corners a side, the coarser
        // two with a skirt of four edges' corners), 8 bytes a corner; each level's triangles
        // shared by every tile, 16 bits a corner named. One mesh: 52 bytes a corner and two
        // triangles of 4-byte indices a cell.
        let (w, h) = (u64::from(width), u64::from(height));
        let tiles = (w.max(h) - 1).div_ceil(64).pow(2);
        let corners: u64 =
            [(65, 0), (33, 4 * 33), (17, 4 * 17)].iter().map(|(side, skirt)| side * side + skirt).sum();
        let shared: u64 = [(64, 0), (32, 4 * 32), (16, 4 * 16)]
            .iter()
            .map(|(cells, skirt)| (cells * cells + skirt) * 6 * 2)
            .sum();
        let bytes = tiles * corners * 8 + shared;
        let one_mesh = w * h * 52 + (w - 1) * (h - 1) * 24;
        let named = file.strip_prefix(folder).unwrap_or(file);
        found.push((
            file.clone(),
            format!(
                "W0459 {}: its heights are {width} by {height} samples, drawn in {tiles} tiles holding about {} MB of buffers with every level (one mesh of it would hold {} MB), which a phone or a browser may need for the rest of the game. A ground of {GROUND_CAP} a side or under holds a quarter of that or less.",
                frost_platform::slashed(named),
                (bytes + 500_000) / 1_000_000,
                (one_mesh + 500_000) / 1_000_000
            ),
        ));
    }
    found
}

/// What `frost check` and `frost export web` say of each picture inside a model the game
/// loads that the web profile cooks smaller (longer than 2048 on a side, W0455): its file
/// and one line. The game's checksums are the same on the web; its pictures are not. A
/// model the project shows with plain pictures (`[pictures]`) is read with those.
pub fn over_the_web_cap(folder: &Path, files: &[std::path::PathBuf]) -> Vec<(std::path::PathBuf, String)> {
    let most = frost_assets::most_for("web");
    let chosen = crate::project::pictures_in(files, |file| std::fs::read_to_string(file).ok());
    let mut found = Vec::new();
    for file in files.iter().filter(|file| {
        let name = file.to_string_lossy().to_ascii_lowercase();
        name.ends_with(".glb") || name.ends_with(".gltf") || name.ends_with(".vmsh")
    }) {
        let Ok(bytes) = std::fs::read(file) else { continue };
        let near = file.parent().unwrap_or(folder).to_owned();
        let beside = |name: &str| std::fs::read(near.join(name)).map_err(|error| error.to_string());
        let model = match file.extension().is_some_and(|end| end == "vmsh") {
            true => frost_assets::Model::from_bytes(&bytes),
            false => {
                let name = frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file));
                cooked_model_as(
                    file,
                    &bytes,
                    &beside,
                    (chosen.plain_for(&name), chosen.model_blocks_for(&name)),
                )
            }
        };
        let Ok(model) = model else { continue };
        let named = file.strip_prefix(folder).unwrap_or(file);
        for (at, image) in model.images.iter().enumerate() {
            let Some((width, height)) = Texture::size_of(&image.cooked) else { continue };
            if width.max(height) > most {
                // Halved until it fits, as the cook does for the web.
                let (mut wide, mut high) = (width, height);
                while wide.max(high) > most {
                    (wide, high) = ((wide / 2).max(1), (high / 2).max(1));
                }
                found.push((
                    file.clone(),
                    format!(
                        "W0455 {}: its picture {at} is {width} by {height} pixels: drawn at {wide} by {high} on the web, where `frost export web` cooks it halved until no side is over {most}. The game's checksums are the same there; its pictures are not, so a shot of it differs between the browser and here.",
                        frost_platform::slashed(named)
                    ),
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_load_says_what_it_cooked_and_why_in_one_line() {
        let cooked = |fresh, why, changed: &[&str]| Cooked {
            fresh,
            cached: 0,
            ms: 2049,
            why,
            changed: changed.iter().map(|name| name.to_string()).collect(),
            when: "",
        };
        let said = |cooked: Cooked| cooked.sentence().unwrap_or_default();
        assert_eq!(
            said(cooked([100, 26, 0], Some("importers"), &["model", "image"])),
            "cooked 100 models and 26 pictures again in 2.0 s: the engine's model and image importers changed; the next run takes them from the cache"
        );
        assert_eq!(
            said(cooked([1, 0, 0], Some("importers"), &["model"])),
            "cooked 1 model again in 2.0 s: the engine's model importer changed; the next run takes them from the cache"
        );
        assert_eq!(
            said(cooked([0, 3, 1], Some("files"), &[])),
            "cooked 3 pictures and 1 atlas in 2.0 s: their files are new or changed since the cache last saw them; the next run takes them from the cache"
        );
        assert_eq!(
            said(cooked([2, 1, 2], Some("first"), &[])),
            "cooked 2 models, 1 picture and 2 atlases in 2.0 s into a new cache; the next run takes them from the cache"
        );
        assert_eq!(
            said(cooked([5, 0, 0], Some("off"), &[])),
            "cooked 5 models in 2.0 s with the cache off (FROST_CACHE=off), as every run does"
        );
        assert_eq!(cooked([0, 0, 0], None, &[]).sentence(), None, "nothing cooked, nothing to say");
        let drawn =
            Cooked { when: " for the first frame", ..cooked([0, 13, 0], Some("importers"), &["image"]) };
        assert_eq!(
            said(drawn),
            "cooked 13 pictures again in 2.0 s for the first frame: the engine's image importer changed; the next run takes them from the cache"
        );
    }

    #[test]
    fn pictures_cooked_at_once_are_the_bytes_each_cooks_to_alone_in_their_order() {
        // Six painted pictures of 36 by 22, no two alike.
        let files: Vec<Vec<u8>> = (0..6u32)
            .map(|tone| {
                let rgba: Vec<u8> = (0..36 * 22u32)
                    .flat_map(|at| [(at % 36 * 7) as u8, (at / 36 * 11) as u8, (tone * 40) as u8, 255])
                    .collect();
                let mut file = Vec::new();
                let mut encoder = png::Encoder::new(&mut file, 36, 22);
                encoder.set_color(png::ColorType::Rgba);
                encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
                file
            })
            .collect();
        let jobs: Vec<Job<'_>> = files
            .iter()
            .map(|file| (Path::new("art/painted.png"), &file[..], Some(frost_assets::Faithful::Any)))
            .collect();
        let blocks = |made| match made {
            Some(Ok(Cooked2d::Blocks(file))) => file,
            _ => panic!("in blocks"),
        };
        let alone: Vec<Vec<u8>> =
            jobs.iter().map(|&(file, png, asked)| blocks(picture(file, png, asked))).collect();
        let at_once: Vec<Vec<u8>> = pictures(&jobs).into_iter().map(blocks).collect();
        assert_eq!(at_once, alone);
        assert!(alone.windows(2).all(|pair| pair[0] != pair[1]), "each its own picture");
        assert!(pictures(&[]).is_empty());
    }

    #[test]
    fn a_model_is_cooked_now_when_there_is_no_cache() {
        // One triangle, its buffer beside it.
        let bin: Vec<u8> =
            [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0].iter().flat_map(|x| x.to_le_bytes()).collect();
        let gltf = br#"{"asset": {"version": "2.0"}, "buffers": [{"byteLength": 36, "uri": "sail.bin"}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}],
            "meshes": [{"name": "sail", "primitives": [{"attributes": {"POSITION": 0}}]}]}"#;
        let beside =
            |name: &str| if name == "sail.bin" { Ok(bin.clone()) } else { Err(format!("no {name}")) };
        let model = cooked_model(Path::new("boats/sail.gltf"), gltf, &beside).unwrap();
        assert_eq!(
            (model.meshes[0].name.as_str(), model.meshes[0].primitives[0].vertex_count()),
            ("sail", 3)
        );
        let refused = cooked_model(Path::new("boats/sail.png"), gltf, &beside).unwrap_err();
        assert!(refused.contains("not a model") || refused.contains("PNG"), "{refused}");
    }
}
