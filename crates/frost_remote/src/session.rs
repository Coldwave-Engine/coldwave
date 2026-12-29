//! A session: one game loaded from files, stepping. This is the one path from a project
//! file (or a bare scene) to a running world; `frost run`, the servers and the tests share it.
//! Taking in a file that changed while the game runs is in `reloads.rs`.

use std::path::{Path, PathBuf};

use frost_core::{ActionId, PlayerId, SoundRequest};
use frost_gfx::{Gfx, Presented, Surface, Target, WindowSource};

use crate::error::RemoteError;
use crate::game::{Carried, Game, Source, STEP_HZ};
use crate::project::{self, KeyBinding, Shot};
use crate::reloads::Reload;
use crate::sound::Heard;

#[cfg(feature = "protocol")]
mod astray;
mod compiled;
mod debug;
mod eyes;
#[cfg(all(test, feature = "dotnet", feature = "protocol"))]
mod fusion;
#[cfg(all(feature = "dotnet", feature = "protocol"))]
pub(crate) mod recall;
mod screen;
#[cfg(feature = "dotnet")]
pub(crate) mod ship;
#[cfg(feature = "protocol")]
pub use screen::shadow_maps_copied;
#[cfg(feature = "protocol")]
pub(crate) use screen::Overlay;

/// One frame of the game as a picture.
#[cfg(feature = "protocol")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The picture as a PNG file: 8-bit RGBA.
    pub png: Vec<u8>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// What a step's requests to be heard are handed to before they are heard: see
/// [`Session::step_heard`].
pub(crate) type Hearing<'a> = dyn FnMut(&mut Vec<(u64, SoundRequest)>) + 'a;

/// A loaded game that can be stepped, inspected, changed and drawn.
///
/// Input is data here too: the session holds one live input record, changed only by
/// the protocol's `input.set`, and a step reads it. A project's
/// recorded input is played by [`Session::step_recorded`] instead.
pub struct Session {
    pub(crate) path: PathBuf,
    pub(crate) source: Source,
    /// What looks at the game's assets for [`Session::take_in`]: begun by its first
    /// (`watching.rs`).
    #[cfg(feature = "protocol")]
    pub(crate) watching: Option<crate::watching::Watching>,
    pub(crate) game: Game,
    /// The graphics device: opened with the window, or the first time a picture is asked for.
    screen: Option<Screen>,
    /// This machine has no graphics adapter, found out by opening a device: nothing is drawn.
    pub(crate) blind: bool,
    /// The program is away ([`Session::away`]): nothing is drawn into the window.
    away: bool,
    /// The window's safe area ([`Session::set_safe_area`]).
    safe: [u32; 4],
    /// The player the world is shown to (`eyes.rs`).
    shown: PlayerId,
    /// The touch controls drawn over the game ([`Session::show_controls`]), and whether
    /// off-screen pictures have them too ([`Session::show_controls_in_pictures`]).
    controls: (Vec<crate::Control>, f32, bool),
    /// A capture's side of the session (`screen/shot.rs`): what the last picture took,
    /// and the picture of the capture before, for `frame.capture {behind: true}`.
    #[cfg(feature = "protocol")]
    pub(crate) shot: screen::Shooting,
    /// The latest script reloads, oldest first.
    pub(crate) reloads: Vec<Reload>,
    /// How many reloads there have been; the next one's number, less one.
    pub(crate) reloads_made: u64,
    /// What was asked to be heard, and what plays it.
    pub(crate) heard: Heard,
    /// How fast a clock runs the game: see [`Session::rate`].
    rate: f32,
    /// The moments of the game kept to go back to: see `snapshot.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) shelf: crate::snapshot::Shelf,
    /// The game played with other peers, while a session is open: see `net.rs`.
    #[cfg(feature = "net")]
    pub(crate) net: Option<Box<crate::net::Net>>,
    /// What the game's own menu was refused, and how the next session's link is made
    /// worse for a test: see `net/menu.rs`.
    #[cfg(feature = "net")]
    pub(crate) net_menu: crate::net::Menu,
    /// The moments of the recording a seek goes back to: see `keyframes.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) frames: crate::keyframes::Frames,
    /// Who is connected, and whose request is being carried out: see `hands.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) hands: crate::hands::Hands,
    /// The copies of the game, each on a thread of its own: see `copies.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) copies: crate::copies::Copies,
    /// Many worlds of the game at once, each on a thread of the program's: see `sim.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) sim: Option<crate::sim::Batch>,
    /// Whether the world keeps who writes each field: `blame.on`. A game loaded again
    /// (a reset, a seek back) is watched from its first write.
    pub(crate) blame: bool,
    /// What the script debugger was asked for, kept across a reset.
    debug: debug::Armed,
    /// Where the game's saves are kept, when anywhere.
    pub(crate) kept: crate::saves::Kept,
    /// The frame's size in place of the project's, once [`Session::resize`] gave one.
    pub(crate) size: Option<(u32, u32)>,
    /// The frame's safe insets in place of the recording's ([`Session::set_safe`]).
    pub(crate) safe_override: Option<[f32; 4]>,
    /// How the steps run now are run, which says what a profile keeps of them, and whether
    /// their haptics are felt: played, but for the engine's replay of a seek and a search's
    /// try from a kept moment.
    pub(crate) run: frost_profile::Run,
    /// What loading the game cooked, and why: `game.info`'s `cooked`.
    #[cfg(all(feature = "protocol", feature = "render"))]
    pub(crate) cooked: crate::cooking::Cooked,
    /// The changes made to the project's files, to undo: see `rename.rs`.
    #[cfg(feature = "protocol")]
    pub(crate) renames: crate::rename::Journal,
    /// What `assets.picture` draws one model with, apart from the game: made on its first ask.
    #[cfg(all(feature = "protocol", feature = "render"))]
    pub(crate) studio: Option<Box<crate::studio::Studio>>,
}

/// How a seek got to the step it played on from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// From where the game stood: only its recording had moved it, and not past the step.
    Here,
    /// From a keyframe the session kept on an earlier seek.
    Keyframe,
    /// From step 0, the game loaded again from its files.
    Load,
}

/// The one graphics device a session draws with, and what it draws into.
struct Screen {
    gfx: Gfx,
    /// The off-screen picture `draw` and `capture` draw into, made on first use.
    target: Option<Target>,
    /// The window, when the session was given one, and its pixels to a point.
    surface: Option<Surface>,
    scale: f32,
    /// The most pixels the window's scene is drawn with (`Session::set_scene_pixels`): 0
    /// for all of them.
    pixels: u64,
    /// What the next picture in the window is drawn between (`screen/between.rs`).
    between: screen::Between,
    /// The sun's shadow map as last copied out, and what it was drawn of (see
    /// `Session::shadow_texels`): a held frame is copied once, however many pixels are asked.
    #[cfg(feature = "protocol")]
    shadow: Option<(screen::HeldKey, Vec<f32>)>,
    /// The grid live light traced for the frame held (see `Session::live_light`), copied out
    /// once as the shadow map is.
    #[cfg(feature = "protocol")]
    light: Option<(screen::HeldKey, std::sync::Arc<frost_gfx::Baked>)>,
    /// The pictures `frame.show` hands an editor, made at its first call and at each new size.
    #[cfg(feature = "show")]
    shown: Option<screen::Showing>,
}

impl Session {
    /// Fixed steps in one second of game time.
    pub const STEPS_PER_SECOND: u32 = STEP_HZ;

    /// Loads a project file, or a bare scene, from disk with everything it names.
    pub fn load(path: &Path) -> Result<Self, RemoteError> {
        Self::from_source(path, Source::disk(), None, &[], None)
    }

    /// Loads a game from files held in memory instead of on disk: an archive or a test. `path` names the project file, or bare scene,
    /// among `files`; every other file is named by its path relative to the project
    /// file's folder, the way the project file writes it. A file's contents are its
    /// bytes; a text may be given as a `String`. They remain the backing store for resets
    /// and device recovery. Hosts that can reread files use [`Self::from_reader_keeping`]
    /// to release each input buffer once consumed.
    pub fn from_files<B: Into<Vec<u8>>>(
        path: &Path,
        files: impl IntoIterator<Item = (String, B)>,
    ) -> Result<Self, RemoteError> {
        Self::from_source(path, Source::memory(path, files), None, &[], None)
    }

    /// Loads the game at `path` with each of its files read from the first folder of
    /// `over` that has it, by its path from the project file's folder, and from `under`
    /// when none does (`under` is that folder for the game itself): a folder of changed
    /// files tested with no repository (`change.test {folder}`). Each path of `gone` is a
    /// file a folder of `over` takes away (that folder joined to the file's path): it is
    /// read from no folder below. Nothing is written.
    #[cfg(feature = "protocol")]
    pub fn load_over(
        path: &Path,
        over: &[PathBuf],
        gone: &[PathBuf],
        under: &Path,
    ) -> Result<Self, RemoteError> {
        let folder = path.parent().unwrap_or(Path::new("")).to_owned();
        let source =
            Source::Over { folder, over: over.to_vec(), gone: gone.to_vec(), under: under.to_owned() };
        Self::from_source(path, source, None, &[], None)
    }

    /// The folder of the project file: what the project's own file names are relative to.
    /// Empty when the project file was named with no folder.
    pub fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new(""))
    }

    /// Where the game's files are read from.
    #[cfg(feature = "protocol")]
    pub(crate) fn source(&self) -> &Source {
        &self.source
    }

    /// Loads the game at `path` in `source`, keeping its saves in `place`, with the
    /// tuning values `tuned` in place before any script runs and the random source
    /// started from `seed` in place of the project's when one is given.
    pub(crate) fn from_source(
        path: &Path,
        source: Source,
        place: Option<frost_platform::SavePlace>,
        tuned: &[(String, f64)],
        seed: Option<u64>,
    ) -> Result<Self, RemoteError> {
        Self::from_source_with(path, source, place, seed, Carried { tuned, ..Carried::default() })
    }

    /// [`Session::from_source`], with all of `carried` but the saves it starts from, which
    /// are those in `place`.
    pub(crate) fn from_source_with(
        path: &Path,
        source: Source,
        place: Option<frost_platform::SavePlace>,
        seed: Option<u64>,
        mut carried: Carried,
    ) -> Result<Self, RemoteError> {
        let mut kept = crate::saves::Kept::at(place);
        #[cfg(all(feature = "protocol", feature = "render"))]
        let counting = crate::cooking::counting();
        carried.start = kept.held();
        let screen = carried.screen.is_some();
        let game = Game::load_from(path, &source, seed, None, false, carried, false)?;
        // The frame it took of the screen is the one every later load of it is in.
        let size = (screen && game.fill).then_some(game.size);
        let mut session = Self {
            path: path.to_owned(),
            source,
            #[cfg(feature = "protocol")]
            watching: None,
            game,
            screen: None,
            blind: false,
            away: false,
            safe: [0; 4],
            shown: PlayerId(0),
            controls: (Vec::new(), 1.0, false),
            #[cfg(feature = "protocol")]
            shot: Default::default(),
            #[cfg(feature = "protocol")]
            renames: Default::default(),
            #[cfg(all(feature = "protocol", feature = "render"))]
            studio: None,
            reloads: Vec::new(),
            reloads_made: 0,
            heard: Heard::new(),
            rate: 1.0,
            #[cfg(feature = "protocol")]
            shelf: Default::default(),
            #[cfg(feature = "net")]
            net: None,
            #[cfg(feature = "net")]
            net_menu: Default::default(),
            #[cfg(feature = "protocol")]
            frames: Default::default(),
            #[cfg(feature = "protocol")]
            hands: Default::default(),
            #[cfg(feature = "protocol")]
            copies: Default::default(),
            #[cfg(feature = "protocol")]
            sim: None,
            blame: false,
            debug: debug::Armed::default(),
            kept,
            size,
            safe_override: None,
            run: frost_profile::Run::Played,
            #[cfg(all(feature = "protocol", feature = "render"))]
            cooked: counting.done(),
        };
        session.hear();
        // What the scripts saved as they loaded: a launch that is counted is kept.
        session.keep();
        Ok(session)
    }

    /// Loads the game again from its files: step 0, the scene as written, the scripts as
    /// they are now, and every input at rest. If the files no longer load, the session
    /// keeps running as it was and the error is returned.
    /// The random source starts from the project's seed again.
    pub fn reset(&mut self) -> Result<(), RemoteError> {
        let game = self.fresh(None)?;
        self.replace(game);
        // What the game saved as it started is written now, not a step later.
        self.keep();
        self.loaded_again();
        self.hear();
        Ok(())
    }

    /// Loads the game again, as [`Session::reset`] does, with a frame of `width` by
    /// `height` in place of the project's: the same game at another shape, to see what
    /// its interface does there. Each side is from 1 to 4096, as in a project file. The
    /// size holds for every later reset. If the game does not load, the session keeps
    /// running as it was, at the size it had.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), RemoteError> {
        let before = self.size.replace((width, height));
        if let Err(error) = self.reset() {
            self.size = before;
            return Err(error);
        }
        self.retarget();
        Ok(())
    }

    /// Puts the game at step `step` of the project's recording: what `frost run --steps`
    /// reaches. A game that only its recording has moved so far, and that is not past
    /// `step`, runs on from where it is; any other is loaded again first, as by
    /// [`Session::reset`], so a script saved since then is the one that runs. This is how
    /// an editor scrubs a recorded game and shows a change before and after on one input.
    ///
    /// The steps on the way are the engine's own replay and not a run of the user's: a
    /// debugger stops at no breakpoint and at no error in them. Its breakpoints are
    /// set again when the game is there.
    pub fn seek(&mut self, step: u64) -> Result<(), RemoteError> {
        self.seek_from(step).map(|_| ())
    }

    /// [`Session::seek`], saying where the play to `step` started: the step, and how the
    /// game got there (see [`Start`]).
    pub(crate) fn seek_from(&mut self, step: u64) -> Result<(u64, Start), RemoteError> {
        self.seek_as(step, frost_profile::Run::Replayed)
    }

    /// [`Session::seek_from`], with the steps on the way kept by a profile as `run` says.
    pub(crate) fn seek_as(
        &mut self,
        step: u64,
        run: frost_profile::Run,
    ) -> Result<(u64, Start), RemoteError> {
        self.running("game.seek")?;
        self.replaying(true);
        let sought = self.run_as(run, |session| session.replay_to(step));
        self.replaying(false);
        sought
    }

    /// A session of its own that plays this one's recording aside, for a question that
    /// must play it again (`world.series`): the game as a seek back loads it (the
    /// project's recording, the saves it starts from, the tuning set), with nothing of
    /// this one's: no window, sound, save place, debugger, snapshots or keyframes, and
    /// blame only when `blame` asks for it (every write kept from the first).
    /// Its steps are kept nowhere in a profile, and it reads its files on a copy of this
    /// one's source, so what this one knows of its own files stays as it was.
    #[cfg(feature = "protocol")]
    pub(crate) fn aside(&self, blame: bool) -> Result<Session, RemoteError> {
        let (source, tuned) = (self.source.clone(), self.game.tuning.set_values());
        let carried =
            Carried { shown: self.shown, tuned: &tuned, safe: self.safe_override, ..Carried::default() };
        let game = Game::load_from(&self.path, &source, None, self.size, blame, carried, false)?;
        Ok(Self {
            path: self.path.clone(),
            source,
            #[cfg(feature = "protocol")]
            watching: None,
            game,
            screen: None,
            blind: false,
            away: false,
            safe: [0; 4],
            shown: self.shown,
            controls: (Vec::new(), 1.0, false),
            #[cfg(feature = "protocol")]
            shot: Default::default(),
            #[cfg(feature = "protocol")]
            renames: Default::default(),
            #[cfg(all(feature = "protocol", feature = "render"))]
            studio: None,
            reloads: Vec::new(),
            reloads_made: 0,
            heard: Heard::new(),
            rate: 1.0,
            shelf: Default::default(),
            #[cfg(feature = "net")]
            net: None,
            #[cfg(feature = "net")]
            net_menu: Default::default(),
            frames: Default::default(),
            hands: Default::default(),
            copies: Default::default(),
            sim: None,
            blame,
            debug: debug::Armed::default(),
            kept: crate::saves::Kept::at(None),
            size: self.size,
            safe_override: self.safe_override,
            run: frost_profile::Run::Aside,
            #[cfg(feature = "render")]
            cooked: self.cooked.clone(),
        })
    }

    /// Does `work`, with the steps it runs kept by a profile as `run` says.
    pub(crate) fn run_as<T>(&mut self, run: frost_profile::Run, work: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.run, run);
        let done = work(self);
        self.run = before;
        done
    }

    fn replay_to(&mut self, step: u64) -> Result<(u64, Start), RemoteError> {
        let mut start = Start::Here;
        if self.game.strayed || self.steps() > step || self.game.saves.live() {
            // A moment the session kept of this recording, or else the files again.
            #[cfg(feature = "protocol")]
            let there = self.back_by_keyframe(step)?;
            #[cfg(not(feature = "protocol"))]
            let there = false;
            start = Start::Keyframe;
            if !there {
                self.rewind()?;
                start = Start::Load;
            }
        }
        let from = self.steps();
        while self.steps() < step && !self.stopped() {
            #[cfg(feature = "protocol")]
            self.keyframe();
            self.step_recorded()?;
            #[cfg(feature = "protocol")]
            if !self.keyframe_holds() {
                // Put back wrong: the game is loaded, as it was before keyframes.
                self.rewind()?;
                return self.replay_to(step).map(|(_, _)| (0, Start::Load));
            }
        }
        #[cfg(feature = "protocol")]
        self.keyframes_reached();
        Ok((from, start))
    }

    /// The same as [`Session::reset`], with the random source started from `seed` instead
    /// of the project's own: the same game dealt another hand.
    pub fn reset_seeded(&mut self, seed: u64) -> Result<(), RemoteError> {
        let game = self.fresh(Some(seed))?;
        self.replace(game);
        // Another seed is another game than the recording's.
        self.game.strayed = true;
        self.keep();
        self.loaded_again();
        self.hear();
        Ok(())
    }

    /// What goes with the game that was just replaced: the sounds asked for, and every
    /// snapshot, which is of a game the files may no longer describe.
    pub(crate) fn loaded_again(&mut self) {
        self.sound_restarted();
        #[cfg(feature = "protocol")]
        {
            self.shelf.clear();
            self.frames.loaded();
        }
    }

    /// The seed the random source started from: the project's, or the one the last reset
    /// was given.
    pub fn seed(&self) -> u64 {
        self.game.seed
    }

    /// The frame's width and height in pixels, from the project's `[window]`. One world
    /// unit is one pixel, with the origin at the bottom-left.
    pub fn frame_size(&self) -> (u32, u32) {
        self.game.size
    }

    /// What the page of a web export shows around the game, from the project's `[web]`.
    pub fn web(&self) -> &crate::project::Web {
        &self.game.web
    }

    /// Whether an export carries each file's source note and terms beside it, from the
    /// project's `[export] credits = "full"`.
    pub fn credits_full(&self) -> bool {
        self.game.credits_full
    }

    /// How many players have input, from the project's `[input]`. They count from 0.
    pub fn players(&self) -> u8 {
        self.game.players
    }

    /// What is probably a mistake in the game though it loaded: one line each, starting
    /// with a stable code. Today: a script with no `step` function (`W0308`), a joint the
    /// physics removed because what it joined was despawned (`W1112`), and what is left out
    /// because the thing or the joint it names is not there (`W0474`).
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = self.game.scripts.warnings();
        warnings.extend(self.game.physics.warnings());
        warnings.extend(self.game.bones.warnings());
        #[cfg(feature = "protocol")]
        warnings.extend(self.keyframes_warning());
        warnings
    }

    /// The input every step so far was given, live or recorded, written the way a
    /// project file records input: the `recording` key under `[input]`, whole, from
    /// `recording = [` to the closing `]`.
    /// Put there, `frost run` plays the session again and reaches the same checksum, as
    /// long as nothing but input and script reloads (`reloads`) changed the game on the
    /// way (`world.set` is not input).
    pub fn recording(&self) -> String {
        let input = project::recording_text(
            &self.game.history,
            self.game.map.names(),
            self.game.players,
            self.game.input.marks().persons,
        );
        let kept = self.game.activity.text() + &self.game.reloaded.text();
        self.recorded_shape() + &self.game.saves.declared() + &kept + &input
    }

    /// The file the session was loaded from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every file the game was loaded from: the project file, the scene, then the
    /// scripts in step order. A bare scene is the only file of its game.
    pub fn files(&self) -> &[PathBuf] {
        &self.game.files
    }

    /// Those of [`Session::files`] only the cook reads, for a model's rig: its rig file,
    /// and the library its clips are from unless the game draws that model too. An export
    /// ships the cooked model, which has the clips, and none of these.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub fn cook_only(&self) -> Vec<PathBuf> {
        let folder = self.path.parent().unwrap_or(Path::new(""));
        let painter = &self.game.painter;
        let drawn = |file: &PathBuf| painter.model_names().any(|name| folder.join(name) == *file);
        let only = painter.rig_files.iter().filter(|(_, library)| !library.as_ref().is_some_and(drawn));
        only.map(|(file, _)| file.clone()).collect()
    }

    /// The far pictures the game's models are drawn with (`parts/far.rs`), each by its
    /// model's file and the name an export ships it under.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub fn far_files(&self) -> Vec<(PathBuf, String)> {
        self.game.painter.far_files(self.path.parent().unwrap_or(Path::new("")))
    }

    /// Whether the game may animate anything: it declares clips, a scene has a `Clip` or
    /// a `Tween`, or it has scripts, any of which may call `tween`. A player for a game
    /// that does not is built without animation.
    pub fn animated(&self) -> bool {
        self.game.animated
    }

    /// Whether the game has specks, or in 3D ribbons or decals: a text of it names `Emitter`,
    /// `Burst`, `Ribbon` or `Decal`, so the engine declares them (`parts/animation.rs`'s
    /// `effects`). A player for a game with none is built without them.
    pub fn speckled(&self) -> bool {
        let has = self.game.animation.effects;
        has.specks || has.ribbons || has.decals
    }

    /// Whether the game has fur: a 3D game a text of which names `Fur`. A player for a game
    /// with none is built without it.
    pub fn furred(&self) -> bool {
        self.game.animation.effects.fur
    }

    /// Every component the game has, the engine's and then the project's, in the order
    /// declared: what tools make their own descriptions of the game from.
    pub fn components(&self) -> impl Iterator<Item = &frost_core::Schema> {
        let world = &self.game.world;
        world.components().map(|component| world.schema(component))
    }

    /// Whether the game has text styles: a player for a game with none is built without
    /// the reader of font files.
    pub fn styled(&self) -> bool {
        self.game.styled
    }

    /// The keys the project binds to input actions, as written.
    pub fn keys(&self) -> &[KeyBinding] {
        &self.game.keys
    }

    /// The actions the project gives the pointer's place to, when it names any.
    pub fn pointer(&self) -> Option<&crate::project::PointerBinding> {
        self.game.pointer.as_ref()
    }

    /// The finger slots the project declares, in the order a finger looks for a free one.
    pub fn fingers(&self) -> &[crate::project::FingerSlot] {
        &self.game.fingers
    }

    /// How fast a real-time clock ([`Play`](crate::Play)) runs the game: 1 is sixty steps
    /// a second, 0 is paused, 0.5 is half speed. A session with no clock, which moves
    /// only when it is stepped, keeps the number and does nothing with it. Loading the
    /// game again does not change it. Sound is never slowed: a sound that was asked for
    /// plays at its own speed to its end, paused or not, and no new one is asked for
    /// while no step runs.
    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// Sets [`Session::rate`]: 0, or from [`Session::RATES`]' low end to its high end.
    /// A number outside that is brought to the nearest that is allowed.
    pub fn set_rate(&mut self, rate: f32) {
        let (slowest, fastest) = Self::RATES;
        self.rate = if rate > 0.0 { rate.clamp(slowest, fastest) } else { 0.0 };
    }

    /// The slowest and the fastest a clock runs a game that is not paused.
    pub const RATES: (f32, f32) = (0.1, 4.0);

    /// The named frames the project lists under `shots`, in step order.
    pub fn shots(&self) -> &[Shot] {
        &self.game.shots
    }

    /// What the project says its recorded game comes to (`replay` and `checkpoints`).
    /// `frost test` holds the game to it.
    pub fn replay(&self) -> Option<&crate::Replay> {
        self.game.replay.as_ref()
    }

    /// How many fixed steps have run.
    pub fn steps(&self) -> u64 {
        self.game.time.steps()
    }

    /// What the game holds now that its work grows with, each by name: living
    /// `entities`, the physics' `bodies` and `joints`, and `script_bytes`. What the
    /// engine can count itself; a tool that measures prints them beside its times.
    #[cfg(feature = "protocol")]
    pub fn sizes(&self) -> Vec<(&'static str, u64)> {
        let (bodies, joints) = self.game.physics.sizes();
        vec![
            ("entities", self.game.world.living().count() as u64),
            ("bodies", bodies as u64),
            ("joints", joints as u64),
            ("script_bytes", self.script_memory() as u64),
        ]
    }

    /// How many bytes the scripts' machine holds now: every script's code and values
    /// together, as Luau counts them. 0 for a game built without scripts.
    pub fn script_memory(&self) -> usize {
        self.game.scripts.memory()
    }

    /// The scripts' work since they loaded (loop turns and calls, the same on every
    /// machine): across a step, that step's work, which `frost test` holds a run to.
    pub fn script_work(&self) -> u64 {
        self.game.scripts.work()
    }

    /// The game's checksum now: the world's, and a scene a script asked for that the next
    /// step starts, when there is one. The same game stepped the same way with the same
    /// inputs gives the same number on every machine.
    pub fn checksum(&self) -> u64 {
        self.game.checksum()
    }

    /// How the texts of the scene the game last started were read: the runs of things the
    /// scene reader read, and those it left to the general parser, which is slower.
    #[cfg(feature = "protocol")]
    pub fn scene_reading(&self) -> frost_scene::Reading {
        self.game.scene_read
    }

    /// Runs one fixed step with the live input.
    pub fn step(&mut self) -> Result<(), RemoteError> {
        self.stepped(false, None)
    }

    /// Runs one fixed step with the project's recorded input for that step, ignoring the
    /// live input. Past the end of the recording, every action is at rest.
    pub fn step_recorded(&mut self) -> Result<(), RemoteError> {
        self.stepped(true, None)
    }

    /// Whether the game has recorded input to play: a recording in the project file, or in
    /// a file it names.
    pub fn has_recording(&self) -> bool {
        self.game.has_recording()
    }

    /// The file the project names as its recording (`recording = "run.toml"`), while it
    /// has not been read: it is read when the game is first stepped on its recording,
    /// and it is not one of [`Session::files`].
    pub fn recording_file(&self) -> Option<&Path> {
        self.game.recording_file.as_deref()
    }

    /// The file the recording the game plays was read from, once it was read (the
    /// project's `recording = "run.toml"`, or a recording given in its place): with
    /// [`Session::files`], every file the game read.
    pub fn recorded_from(&self) -> Option<&Path> {
        self.game.recorded_from.as_deref()
    }

    /// Makes the recording written in `text` the one [`Session::step_recorded`] plays,
    /// in place of the project's: the `recording` key as a project file writes it and
    /// nothing else, which is what `input.history` returns. `file` is where the text
    /// came from, for an error to name. A reset goes back to the project's own.
    pub fn play_recording(&mut self, file: &Path, text: &str) -> Result<(), RemoteError> {
        self.take_recording(file, text, false)
    }

    /// One step on the live input, as [`Session::step`] runs it, with what the step asks
    /// to be heard handed to `heard` first, which may take requests out: a rollback's
    /// step played again asks again for sounds that were played the first time.
    #[cfg(feature = "net")]
    pub(crate) fn step_heard(&mut self, heard: &mut Hearing) -> Result<(), RemoteError> {
        self.stepped(false, Some(heard))
    }

    fn stepped(&mut self, recorded: bool, heard: Option<&mut Hearing>) -> Result<(), RemoteError> {
        self.running("game.step")?;
        if recorded {
            self.own_recording()?;
        }
        self.game.strayed |= !recorded;
        // What this step asks to be heard is the recording's next, or it is not.
        #[cfg(feature = "protocol")]
        let next = !self.game.strayed && self.frames.sounds_next(self.steps());
        #[cfg(feature = "protocol")]
        {
            self.frames.listening = next;
        }
        let result = self.game.step(recorded, self.run);
        // A recording that plays says nothing to a page.
        #[cfg(feature = "page")]
        if recorded {
            self.game.page_said.clear();
        }
        #[cfg(feature = "debug")]
        self.count_stop();
        if let Some(heard) = heard {
            heard(&mut self.game.sounds.asked);
        }
        self.hear();
        #[cfg(feature = "protocol")]
        self.frames.sounds_taken(next, self.steps());
        {
            let _span = frost_profile::span("sound");
            self.tape_step();
        }
        self.keep();
        self.reloads_stepped();
        result
    }

    /// Whether the game is played over a network: its project has a `[net]` table. `frost
    /// export` gives a desktop player of such a game the `net` feature.
    pub fn netted(&self) -> bool {
        self.game.netted
    }

    /// Whether the game is played through a relay its project names (`[net] relay`): its
    /// player gets the `relayed` feature, in a browser too.
    pub fn relayed(&self) -> bool {
        self.game.net_relay.is_some()
    }

    /// For a game played over a network, the hash of the files and the engine it is made
    /// from, which an export writes into the project it ships: peers compare it, and what
    /// a page, a phone and a desktop are shipped are not the same bytes.
    #[cfg(feature = "net")]
    pub fn made_from(&self) -> Option<u64> {
        self.netted().then(|| crate::net::files_hash(self))
    }

    /// Whether the game has the physics: a `[physics]` table, or a scene that gives an
    /// entity one of its components. `frost export` leaves physics out of the player
    /// of a game this is false for.
    pub fn uses_physics(&self) -> bool {
        self.game.physical
    }

    /// Whether that physics is 3D, on Jolt: the game is 3D, its project file says
    /// `space = "3d"`. `frost export` gives such a game's player 3D physics in place of 2D.
    pub fn uses_3d_physics(&self) -> bool {
        // A 3D game's Transform has a turn: `z` and the quaternion.
        let world = &self.game.world;
        self.game.physical && world.component("Transform").and_then(|t| world.field(t, "qw")).is_some()
    }

    /// What the game's shaders ask for that WebGL2 has not, a warning each (`W0470`): `frost
    /// export web` says them.
    #[cfg(all(feature = "protocol", feature = "render"))]
    pub fn not_in_webgl2(&self) -> Vec<String> {
        self.game.painter.drawing.not_in_webgl2().into_iter().map(|(_, _, warning)| warning).collect()
    }

    /// Compiles the loaded C# scripts to one Fusion web module and their descriptions.
    #[cfg(feature = "dotnet")]
    pub fn fusion(&self) -> Result<frost_script::fusion::Game, RemoteError> {
        self.game.scripts.fusion()
    }

    /// The scripts' paths, as the project wrote them. These are the scripts' names.
    pub fn scripts(&self) -> &[String] {
        &self.game.script_names
    }

    /// The project script that a file replaces: the one with the same file name.
    pub fn script_named_like(&self, file: &Path) -> Option<&str> {
        let name = file.file_name()?;
        self.scripts().iter().map(String::as_str).find(|script| Path::new(script).file_name() == Some(name))
    }

    /// The scenes a script's `scene.load` or [`Session::load_scene`] may start: the
    /// project's `scene`, then its `scenes`, as the project wrote them.
    pub fn scenes(&self) -> Vec<&str> {
        self.game.scene_names().collect()
    }

    /// Starts one of the game's scenes now, between steps, as a script's `scene.load`
    /// does at the end of a step: the entities are replaced, the scripts keep their
    /// `state` and have `on_scene` called. For a tool that jumps to a level.
    pub fn load_scene(&mut self, name: &str) -> Result<(), RemoteError> {
        self.running("scene.load")?;
        let result = self.game.load_scene(name);
        self.game.edited();
        self.hear();
        result
    }

    /// Holds one player's value for an action until it is set again. A player or an
    /// action the session does not have is ignored. The value is what scripts read; the
    /// documented range is -1 to 1, which the protocol and the project file enforce.
    pub fn set_input(&mut self, player: PlayerId, action: ActionId, value: f32) {
        self.game.input.set(player, action, value);
    }

    /// What one player's action holds now, as scripts read it: 0 for one never set.
    pub fn input(&self, player: PlayerId, action: ActionId) -> f32 {
        self.game.input.get(player, action)
    }

    /// Looks an input action up by name.
    pub fn action(&self, name: &str) -> Option<ActionId> {
        self.game.map.action(name)
    }
}

/// What the protocol's commands reach the game through.
#[cfg(any(feature = "protocol", test))]
impl Session {
    pub(crate) fn world(&self) -> &frost_core::World {
        &self.game.world
    }

    pub(crate) fn world_mut(&mut self) -> &mut frost_core::World {
        self.game.edited();
        &mut self.game.world
    }

    /// The input action names, in the order the project declared them.
    pub(crate) fn actions(&self) -> &[String] {
        self.game.map.names()
    }

    /// An entity's name, when the scene file or a script gave it one.
    pub(crate) fn name_of(&self, entity: frost_core::Entity) -> Option<&str> {
        self.game.world.name_of(entity)
    }
}

#[cfg(test)]
mod tests;
