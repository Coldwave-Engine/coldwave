//! The game itself: a world built from a project's text, its scripts and its input, and
//! the fixed step that moves it. Everything here is rebuilt from the files on a reset.
//!
//! The text comes from a [`Source`], which is the disk or a set of texts held in memory,
//! so the same code loads a game from a folder, from a web page, or from a test.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use frost_core::{ActionId, FixedTime, InputFrame, InputMap, PlayerId, World, Writer, WriterKind};

use crate::error::RemoteError;
use crate::parts::{Animation, Interface, Painter, Physics, Scripts, Sounds};
use crate::project::{self, KeyBinding, Shot, Web};
use crate::saves::{Slots, Store};
use crate::schedule::{self, Stage};
use crate::tuning::Tuning;

pub(crate) use crate::source::Source;

/// Fixed steps a second.
pub(crate) const STEP_HZ: u32 = 60;

/// One recorded stretch of one player: the step it ends before, the actions held, and
/// whether a pad was the last-used device, the pointer was captured and a person played.
type RecordedStretch = (u64, Vec<(ActionId, f32)>, (bool, bool, bool));

/// A scene as it is loaded: the scenes it includes, in the order listed, then its own
/// text, each with the file it came from.
pub(crate) type Parts = Vec<(PathBuf, String)>;

/// Loads a scene's parts into `world`, one after another, and answers what each placed
/// where.
pub(crate) fn load_parts(
    world: &mut World,
    parts: &Parts,
    known: &mut Vec<PathBuf>,
) -> Result<Vec<frost_scene::Loaded>, RemoteError> {
    let loaded = parts.iter().map(|(file, text)| {
        // For a world that keeps its writers: the scene loader adds the line to this.
        let at = known.iter().position(|known| known == file).unwrap_or_else(|| {
            known.push(file.clone());
            known.len() - 1
        });
        world.writing(Writer { kind: WriterKind::Scene, a: at as u32, b: 0 });
        frost_scene::load(world, text).map_err(|error| {
            crate::parts::flat_vehicle(world, file, &error)
                .unwrap_or_else(|| RemoteError::Scene { path: file.clone(), error: Box::new(error) })
        })
    });
    let loaded = loaded.collect();
    world.writing(Writer::default());
    loaded
}

/// Everything that is rebuilt from the files when a session resets.
pub(crate) struct Game {
    pub(crate) stream: Option<frost_core::Stream>,
    pub(crate) world: World,
    /// Last completed world checksum, outside hashed state and fixed during a step: none
    /// while no script names it, for whom alone it is worked out (a pass over the whole
    /// world, a fifth of a large 3D game's step).
    pub(crate) completed_checksum: Option<u64>,
    pub(crate) painter: Painter,
    /// Whether nobody sees what the steps from now on leave ([`Game::passing`]).
    pub(crate) passing: bool,
    /// Which things hang from joints, for the check of them each step.
    pub(crate) bones: crate::bones::Watch,
    pub(crate) animation: Animation,
    pub(crate) physics: Physics,
    pub(crate) interface: Interface,
    pub(crate) scripts: Scripts,
    /// The scripts' paths as the project wrote them: the names the script host knows.
    pub(crate) script_names: Vec<String>,
    /// The libraries' paths as the project wrote them: the names scripts take them in by.
    pub(crate) libraries: Vec<String>,
    pub(crate) map: InputMap,
    /// How many players have input.
    pub(crate) players: u8,
    /// The seed the random source started from.
    pub(crate) seed: u64,
    /// The frame's width and height in pixels.
    pub(crate) size: (u32, u32),
    /// Presentation timing only: never simulation state or snapshot data.
    pub(crate) pace: crate::pace::Pace,
    /// What the game asks of the display now: the project's, or what a script asked
    /// since (`frame.fps`, `frame.scale`). The presenter's and the painter's, never the
    /// world's: no checksum has it, and a snapshot keeps it only so that a script reads
    /// in a moment put back what it read there.
    pub(crate) display: frost_core::Display,
    /// The tier a live player adapts the drawing to (`adapt.rs`): 0 for none, `u8::MAX`
    /// once the game asked for a tier itself, after which nothing adapts. The presenter's
    /// and the painter's alone, as `display` is: no checksum, snapshot or script reads it.
    #[cfg(feature = "adapt")]
    pub(crate) adapted: u8,
    /// `[window] vsync`: whether a picture waits its turn for the display. A page's always
    /// does, so a build for the browser's own WebGPU keeps none.
    #[cfg(feature = "wgpu")]
    pub(crate) vsync: bool,
    /// The frame `[window] size` writes, which a recording says nothing of.
    pub(crate) written_size: (u32, u32),
    /// `[window] fit = "fill"`: a player gives the frame its screen's shape.
    pub(crate) fill: bool,
    /// The colour behind everything, as 0xRRGGBB (the project's `background`).
    #[cfg(feature = "protocol")]
    pub(crate) background: u32,
    /// Whether pictures are sampled smoothly (the project's `filter = "linear"`).
    #[cfg(feature = "protocol")]
    pub(crate) smooth: bool,
    /// Whether the world is drawn pixel-perfect (`[window] pixel`): an export's player
    /// then has the `pixel` feature.
    #[cfg(feature = "protocol")]
    pub(crate) pixel: bool,
    /// The step count at each change a client made to the game that is not input (a
    /// write to the world, a scene loaded, a save set), oldest first: see `edited`.
    pub(crate) edits: Vec<crate::edits::Edit>,
    /// How many times a script's code was swapped since the game was loaded, for each
    /// that was.
    pub(crate) code: Vec<(String, u64)>,
    /// Whether anything but the project's recording has moved the game since it was
    /// loaded: a step on live input, a client's change, a reload, another recording.
    pub(crate) strayed: bool,
    /// The step that failed, when the last step did: the world is then as that step left
    /// it part way, its count that step's; the step before it was the last good one.
    pub(crate) failed: Option<u64>,
    /// What a web export's page shows.
    pub(crate) web: Web,
    /// Whether an export copies the source notes and terms too: `[export] credits`.
    pub(crate) credits_full: bool,
    /// How an export compiles the game's C#: the project's `[csharp]` table.
    #[cfg_attr(not(feature = "dotnet"), allow(dead_code))]
    pub(crate) csharp: crate::project::Csharp,
    /// How the game is played over a network: the project's `[net]` table.
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) net: crate::project::Netted,
    /// The app's icon and which way up a phone holds it: `[export] icon`, `[window]
    /// orientation`.
    pub(crate) icon: Option<String>,
    pub(crate) landscape: Option<bool>,
    /// What the stores are told of the app.
    pub(crate) stores: crate::project::Stores,
    /// `[window] orientation = "any"`.
    pub(crate) any_way: bool,
    /// `[window] splash`, and the splash drawn over every picture now, its seconds and how
    /// much of it shows ([`crate::Session::show_splash`]).
    pub(crate) splash: (bool, Option<(f32, f32)>),
    /// `fatal`: the scene a shipped player shows when a script's step fails.
    pub(crate) fatal: Option<String>,
    /// How far in from the frame's left, right, top and bottom its safe part begins, in its
    /// units, as the game started: input, as the frame is, written at the head of a
    /// recording. A phone turned since gives others ([`Game::safe_now`]).
    pub(crate) safe: [f32; 4],
    /// The frame is the whole screen, under a phone's notch and home bar (`[window] safe`).
    pub(crate) under: bool,
    /// Where the game is played: `profile`, which filled in what the project left out.
    pub(crate) profile: crate::project::Profile,
    /// Whether the project has a `[net]` table.
    pub(crate) netted: bool,
    /// The scene a game played with peers starts in, at step 0 (`[net] start`).
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) net_start: Option<String>,
    /// Where the game's menu hosts and joins when it names no address (`[net] address`).
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) net_address: Option<String>,
    /// The relay its players meet at, its address and its public key: `[net] relay` and
    /// `relay_key`.
    #[cfg_attr(not(feature = "relayed"), allow(dead_code))]
    pub(crate) net_relay: Option<(String, String)>,
    /// The hash of the files an exported game was made from (`net/peer.rs`): `[net] files`.
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) made_from: Option<u64>,
    /// `[net] begin_with`.
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) net_begin_with: Option<u8>,
    /// What the scripts asked of the network and the program has not taken: the last
    /// few, since a test or a replay takes none (they are output, never the world).
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    pub(crate) net_asked: Vec<frost_core::NetRequest>,
    /// What the scripts said to the page, until the program takes it (`page.rs`).
    #[cfg(feature = "page")]
    pub(crate) page_said: Vec<frost_core::PageSaid>,
    /// What the game is called, when its project says.
    pub(crate) title: Option<String>,
    /// The live input, held until changed.
    pub(crate) input: InputFrame,
    /// The recorded input, per player: each stretch's held actions with the step it ends
    /// before.
    pub(crate) recording: Vec<Vec<RecordedStretch>>,
    /// The file the project names as its recording, until it is read: when the game is
    /// first stepped on its recording.
    pub(crate) recording_file: Option<PathBuf>,
    /// The file the recording the game plays was read from, once it was: what a game kept
    /// to be played again needs beside [`Game::files`].
    pub(crate) recorded_from: Option<PathBuf>,
    /// The input the step that is running, or ran last, was given.
    pub(crate) played: InputFrame,
    /// The input the step before the one that is running was given: what a script's
    /// `input.just_pressed` holds `played` against. Made from `played` as each step takes
    /// its input, so a snapshot that holds `played` puts it back too.
    pub(crate) before: InputFrame,
    /// Every step's input so far, as runs of equal steps: how many, and each player's actions, in order.
    pub(crate) history: crate::runs::Runs,
    /// Focus and visibility transitions, as live and recorded input.
    pub(crate) activity: crate::activity::Activity,
    /// The keys the project binds to actions.
    pub(crate) keys: Vec<KeyBinding>,
    /// The actions the project gives the pointer's place to, and (next) its finger slots.
    pub(crate) pointer: Option<crate::project::PointerBinding>,
    pub(crate) fingers: Vec<crate::project::FingerSlot>,
    /// How the shown finger slots look.
    pub(crate) controls: crate::project::ControlsLook,
    /// The named frames the game is judged by, in step order.
    pub(crate) shots: Vec<Shot>,
    /// What the project says its recorded game comes to: a step and a checksum.
    pub(crate) replay: Option<crate::project::Replay>,
    /// The project file as it was read, before a frame or a scene asked for changed it:
    /// what a save of it is compared with, to take in place what changes only what is
    /// drawn or what a test says (`Session::swap_project`). `None` for a bare scene.
    pub(crate) read_as: Option<Box<crate::project::Project>>,
    /// The script reloads the recording plays and those this run made (`reloaded.rs`).
    pub(crate) reloaded: crate::reloaded::Reloaded,
    /// The latest files the session took in by itself, saved while it served
    /// (`Session::take_in`), oldest first: at most 32; kept when a save loads the game again.
    pub(crate) taken: Vec<crate::reloads::TakenIn>,
    /// Scripts whose saved code `Session::take_in` swapped in, until a command hands the same
    /// code over too (`held.rs`).
    #[cfg(feature = "protocol")]
    pub(crate) saved_code: Vec<String>,
    /// How many times a scene has been started since the game was loaded.
    pub(crate) scenes_started: u64,
    /// How the texts of the scene last started were read: by the scene reader, or runs of
    /// them by the general parser (`frost_scene::Reading`).
    #[cfg(feature = "protocol")]
    pub(crate) scene_read: frost_scene::Reading,
    /// The scene the game is in, as the project names it; empty for a bare scene.
    #[cfg(feature = "net")]
    pub(crate) scene_now: String,
    /// The project's tuning values, as they stand.
    pub(crate) tuning: Tuning,
    /// The events of the steps so far, for `events.since`.
    #[cfg(feature = "protocol")]
    pub(crate) log: crate::events::Log,
    /// The scene files a [`Writer`] of the scene kind names, by its first number.
    pub(crate) scene_files: Vec<PathBuf>,
    /// The step at which the world began to keep its writers, when that was after it
    /// was loaded; `None` when it has kept them from its first write, or keeps none.
    #[cfg(feature = "protocol")]
    pub(crate) tracked_since: Option<u64>,
    /// The sounds, and what gameplay asked to be heard.
    pub(crate) sounds: Sounds,
    /// Every file the game was loaded from: the project, the scene, the other scenes, the
    /// scripts, the libraries, the sounds, then the pictures.
    pub(crate) files: Vec<PathBuf>,
    /// The scenes a script may load, each under the name the project gives it with its
    /// text: the project's `scene`, then its `scenes`. Read with the game, so starting
    /// one reads no file.
    pub(crate) scenes: Vec<(String, Parts)>,
    /// Where the scripts' files start in `files`: one for each of `script_names`, in order.
    pub(crate) scripts_at: usize,
    /// The pictures' paths as sprites name them, in the order of the end of `files`.
    pub(crate) images: Vec<String>,
    /// The project's components by name, each with the line of the project file it is
    /// declared on.
    #[cfg(feature = "protocol")]
    pub(crate) declared: Vec<(String, usize)>,
    /// Whether the game has clips, a scene that animates something, or scripts.
    pub(crate) animated: bool,
    /// Whether the game has the physics: see `parts::physical`.
    pub(crate) physical: bool,
    /// Whether the game is drawn in 3D: see `parts::three`.
    #[cfg(feature = "protocol")]
    pub(crate) three: bool,
    /// Whether the project has text styles.
    pub(crate) styled: bool,
    /// Whether the project has terrain sets (`[terrains]`).
    #[cfg(all(feature = "protocol", feature = "terrain"))]
    pub(crate) terrained: bool,
    /// Whether the game has an interface: a `[ui]` table, or a scene with a `Node`.
    pub(crate) interfaced: bool,
    /// Whether a scene gives a thing a `Mask`, and an `Order`: an export's player then
    /// cuts masks, and ranks things within their layers.
    #[cfg(feature = "protocol")]
    pub(crate) masked: (bool, bool),
    /// The most scene text the game loads at once, in bytes: a scene with what it includes,
    /// or every streamed cell (`Session::large_scenes`).
    #[cfg(feature = "protocol")]
    pub(crate) largest: usize,
    /// What a check found in the scenes and the sounds that is probably a mistake:
    /// the file and the warning. Empty for a game that is played.
    #[cfg(feature = "protocol")]
    pub(crate) strays: Vec<(PathBuf, String)>,
    pub(crate) time: FixedTime,
    /// The step a debugger stopped a script in, and the place in the order of the
    /// stage that comes after the scripts: where the step goes on from.
    #[cfg(feature = "debug")]
    pub(crate) held: Option<(u64, usize)>,
    /// What the scripts printed, for `log.since`.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) printed: crate::printed::Log,
    /// The game's saves: what the run started from and what the scripts made of it.
    pub(crate) saves: Rc<Store>,
    /// The game's id, when the project gives one.
    pub(crate) id: Option<String>,
    /// Where the things of the scene the game is in are written, read once for its texts
    /// (`written.rs`).
    #[cfg(feature = "protocol")]
    pub(crate) written: Option<std::sync::Arc<crate::written::Written>>,
}

/// What a game is loaded with that its files do not say: what it carries over from the
/// game it replaces, or from the place a session keeps saves in.
#[derive(Default)]
pub(crate) struct Carried<'a> {
    /// The saves it starts from. `None`: those the project declares.
    pub(crate) start: Option<Rc<Store>>,
    /// The scene it starts in, in place of the project's `scene`: a game played with
    /// peers starts at `[net] start`.
    pub(crate) scene: Option<&'a str>,
    /// The player it is shown to ([`crate::Session::show_player`]).
    pub(crate) shown: frost_core::PlayerId,
    /// Tuning values set by a tool, in place of the project's from before the first
    /// script runs.
    pub(crate) tuned: &'a [(String, f64)],
    /// The frame's safe insets in place of those its recording says (`Session::set_safe`).
    pub(crate) safe: Option<[f32; 4]>,
    /// The game it is loaded again in place of, where the files cannot have
    /// changed since ([`crate::source::Source::unchanging`]): what it made of them is taken.
    pub(crate) before: Option<&'a Game>,
    /// The screen a player shows it on, where that is known already: a game that fills
    /// takes its shape in place of the project's (`Session::filled`).
    pub(crate) screen: Option<frost_platform::Screen>,
    /// The C# scripts held as text, nothing of .NET started: an export's first look at a
    /// game whose load may be kept (`session/recall.rs`). Read only by a program with C#.
    #[cfg_attr(not(feature = "dotnet"), allow(dead_code))]
    pub(crate) deferred: bool,
}

impl Game {
    /// Has `draw` make a picture of the world: with the clips begun that a script changed
    /// after they were posed ([`World::drawn_begun`]), and then as it was.
    pub(crate) fn pictured<R>(&mut self, draw: impl FnOnce(&mut World, &mut Painter) -> R) -> R {
        self.interface.in_place(&mut self.world);
        self.world.drawn_begun(&self.animation.begun, |world| draw(world, &mut self.painter))
    }

    /// Makes `stretches` the recording the game is stepped on, each player's one after
    /// another from step 0.
    pub(crate) fn record(&mut self, stretches: &[project::Stretch]) {
        let actions: Vec<_> = self.map.names().iter().filter_map(|name| self.map.action(name)).collect();
        self.recording = vec![Vec::new(); usize::from(self.players)];
        for stretch in stretches {
            let alone = self.input.person(PlayerId(stretch.player));
            let track: &mut Vec<RecordedStretch> = &mut self.recording[usize::from(stretch.player)];
            let end = track.last().map_or(0, |(end, ..)| *end) + u64::from(stretch.steps);
            track.push((
                end,
                stretch.held.iter().map(|&(action, value)| (actions[action], value)).collect(),
                (stretch.pad, stretch.captured, stretch.person.unwrap_or(alone)),
            ));
        }
    }

    /// The frame's safe insets now: those a turn gave (`activity`), else the game's own.
    pub(crate) fn safe_now(&self) -> [f32; 4] {
        self.activity.live.safe().unwrap_or(self.safe)
    }

    /// Tells the scripts (`frame.safe()`) and the interface's anchors the insets now.
    pub(crate) fn tell_safe(&mut self) {
        let safe = self.safe_now();
        self.scripts.set_safe(safe);
        self.interface.set_safe(safe);
    }

    /// Whether there is recorded input to play, in the project file or in one it names.
    pub(crate) fn has_recording(&self) -> bool {
        !self.activity.recorded.is_empty()
            || self.recording_file.is_some()
            || self.recording.iter().any(|stretches| !stretches.is_empty())
    }

    /// The step the recorded input ends at: where its longest player's track ends.
    pub(crate) fn recorded_end(&self) -> u64 {
        let actions =
            self.recording.iter().filter_map(|track| track.last().map(|(end, ..)| *end)).max().unwrap_or(0);
        actions.max(self.activity.recorded.last().map_or(0, |(step, _)| *step))
    }

    /// Replaces the recording with the one written in `text`, which came from `file`:
    /// the `recording` key as a project file writes it, with the `saves` it starts from
    /// and the `frame` it was made in when it says, which are returned.
    pub(crate) fn take_recording(&mut self, file: &Path, text: &str) -> Result<Declared, RemoteError> {
        let free = project::unbounded(self.map.names(), &self.keys);
        let (stretches, start, frame, safe, activity, reloads) =
            project::parse_recording(text, self.map.names(), self.players, &free)
                .map_err(|error| RemoteError::Project { path: file.to_owned(), error })?;
        self.recording_file = None;
        self.recorded_from = Some(file.to_owned());
        self.strayed = true;
        self.record(&stretches);
        self.activity.recorded = activity;
        self.reloaded.recorded = reloads;
        Ok((start, frame, safe))
    }

    /// Forgets what the scripts printed in the steps after `step`.
    #[cfg(feature = "protocol")]
    pub(crate) fn cut_log(&mut self, step: u64) {
        #[cfg(feature = "script")]
        self.printed.cut(step);
        let _ = step;
    }

    /// A client changed the game in a way that is not input, so that the input of the
    /// steps so far, played again, does not make it. The game is no longer where its
    /// recording alone would have brought it.
    pub(crate) fn edited(&mut self) {
        self.strayed = true;
        self.edits.push(crate::edits::Edit::at(self.time.steps()));
    }

    /// Replaces every entity with those of the scene a script named. What scripts keep
    /// in `state`, the random source and the step count go on.
    fn start_scene(&mut self, name: &str) -> Result<(), RemoteError> {
        let Some((_, parts)) = self.scenes.iter().find(|(known, _)| known == name) else {
            let loaded = self.scenes.iter().map(|(known, _)| known.clone()).collect();
            return Err(RemoteError::NoScene { scene: name.to_owned(), loaded });
        };
        // What goes now goes with the scene that leaves, for `blame.gone`.
        #[cfg(feature = "protocol")]
        self.world.leaving(Some((&self.scene_now, name)));
        for entity in self.world.living().collect::<Vec<_>>() {
            self.world.despawn(entity);
        }
        #[cfg(feature = "protocol")]
        self.world.leaving(None);
        if let Some(stream) = &self.stream {
            stream.reset(&mut self.world);
        }
        if self.scripts.sound_cursors().iter().any(|id| *id != 0) {
            self.sounds.asked.push((self.time.steps(), frost_core::SoundRequest::StopLoops));
        }
        self.scenes_started += 1;
        #[cfg(feature = "net")]
        name.clone_into(&mut self.scene_now);
        // The texts loaded once already, into a world with these components.
        let placed = load_parts(&mut self.world, parts, &mut self.scene_files)?;
        #[cfg(feature = "protocol")]
        {
            self.scene_read = frost_scene::Reading::default();
            for loaded in &placed {
                self.scene_read += loaded.read;
            }
            let folder = self.files.first().and_then(|path| path.parent()).unwrap_or(Path::new(""));
            let written = crate::written::Written::placed(name, parts, &placed, &self.world, folder);
            self.written = Some(std::sync::Arc::new(written));
        }
        #[cfg(not(feature = "protocol"))]
        drop(placed);
        Ok(())
    }

    /// Shows the scene the project names `fatal` in place of the game's, with no script
    /// told (they stopped with the error), and `error` on each `Text` whose `source` is
    /// `"error"`. False when the project names none.
    pub(crate) fn show_fatal(&mut self, error: &str) -> Result<bool, RemoteError> {
        let Some(scene) = self.fatal.clone() else { return Ok(false) };
        self.start_scene(&scene)?;
        self.physics.settle(&self.world)?;
        self.interface.settle(&mut self.world, &mut self.painter)?;
        self.painter.check_images(&self.world, &self.images)?;
        self.painter.set_error(error);
        Ok(true)
    }

    /// Runs one fixed step with the recorded input, or with the live input when
    /// `recorded` is false. `run` says what a profile keeps of it.
    ///
    /// Events sent during a step stay readable until the next step starts, so whatever
    /// runs after the simulation can see them.
    pub(crate) fn step(&mut self, recorded: bool, run: frost_profile::Run) -> Result<(), RemoteError> {
        // What is measured from here to the next step is this step's (`profile.steps`).
        // A game as it ships marks none, and keeps none.
        #[cfg(feature = "protocol")]
        frost_profile::begin_step(self.time.steps() + 1, run);
        #[cfg(not(feature = "protocol"))]
        let _ = run;
        let _span = frost_profile::span(frost_profile::STEP_SPAN);
        // What was printed between steps (a script loading) is of the steps so far.
        #[cfg(all(feature = "protocol", feature = "script"))]
        self.note_prints();
        // Exactly one step's worth of time, so each call runs one step.
        for _ in 0..self.time.advance(1.0 / f64::from(STEP_HZ)) {
            let step = self.time.steps() - 1;
            let reloaded = if recorded { self.reload_recorded(step) } else { Ok(()) };
            let done = self.stages(step, recorded, 0, reloaded);
            self.failed = done.is_err().then_some(step + 1);
            done?;
        }
        self.painter.set_clock(&self.time);
        let asked = self.scripts.displayed();
        if asked != self.display {
            self.show(asked);
        }
        Ok(())
    }

    /// Takes `display` as what the game asks of the display from now on: the cap paces
    /// the pictures, the scale sizes a 3D scene, the tier says what it is drawn with, and
    /// the scripts read it back.
    pub(crate) fn show(&mut self, display: frost_core::Display) {
        // Drawn in a tier a player adapted to: what is asked is drawn over it (`adapt.rs`).
        #[cfg(feature = "adapt")]
        if self.adapted != 0 {
            return self.show_adapted(display);
        }
        if display.fps != self.display.fps {
            self.pace.cap(display.fps);
        }
        if display.tier != self.display.tier {
            if let Some(project) = &self.read_as {
                self.painter.draw_as(&project.tiered(display.tier));
            }
        }
        self.display = display;
        self.scripts.set_display(display);
        self.painter.set_scale(display.scale);
        self.painter.set_rate(display.fps);
    }

    /// Shows the world to `player` from now on ([`crate::Session::show_player`]).
    pub(crate) fn show_player(&mut self, player: frost_core::PlayerId) {
        #[cfg(feature = "render")]
        self.painter.renderer.show(player);
        self.scripts.set_ear(player);
    }

    /// Swaps in the code the recording reloads after `step` steps, before the next runs,
    /// as the run that made the recording did: written down again as this run's.
    fn reload_recorded(&mut self, step: u64) -> Result<(), RemoteError> {
        let due: Vec<crate::reloaded::Reload> = self.reloaded.due(step).cloned().collect();
        for (at, script, source) in due {
            self.reloading(&script, &source);
            self.scripts.reload(&script, &source)?;
            self.reloaded.history.push((at, script, source));
        }
        Ok(())
    }

    /// Moves what the scripts printed since the last call into the log, as of the step
    /// that is running or was last run.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn note_prints(&mut self) {
        let printed = self.scripts.take_prints();
        self.printed.take(printed, self.time.steps());
    }

    /// Runs the stages of step `step` from the one at `from` in the order to the last.
    /// `done` is what the stages before it came to: a stage that fails ends the step,
    /// after what was asked for before it is heard.
    ///
    /// With a debugger, the scripts' stage may return with a script stopped part way.
    /// The step then stops here too, with the stages after it not run, and
    /// [`Game::resume`] goes on from that place: no stage runs twice and none is left out.
    fn stages(
        &mut self,
        step: u64,
        recorded: bool,
        from: usize,
        mut done: Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        let mut stream_ready = true;
        for stage in schedule::ORDER.into_iter().skip(from) {
            self.world.writing(crate::blame::of_stage(stage));
            // One span a stage, so a profile says which stage a step's time went to.
            let _span = frost_profile::span(stage.name());
            match stage {
                Stage::Input => {
                    self.world.writing_step(step as u32 + 1);
                    self.take_input(step, recorded);
                }
                Stage::Stream => {
                    if let Some(stream) = &self.stream {
                        match stream.step(&mut self.world) {
                            Ok(work) => {
                                stream_ready = work.ready;
                                // Install this boundary's bodies within the same entry budget,
                                // even while simulation waits for the remaining ground.
                                done = self.physics.settle(&self.world);
                                frost_profile::count("stream.cells", work.cells as u64);
                                frost_profile::count("stream.entered", work.entered as u64);
                            }
                            Err(e) => done = Err(crate::stream::error(&self.files[0], e)),
                        }
                    }
                }
                Stage::Ui if done.is_err() => {}
                Stage::Ui => done = self.interface.step(&mut self.world, &mut self.played, &mut self.painter),
                // Physics does not run on a world the interface could not lay out.
                Stage::Physics if done.is_err() || !stream_ready => {}
                Stage::Physics => done = self.physics.step(&mut self.world, self.time.step_seconds()),
                // Scripts do not run on a world physics could not make sense of.
                Stage::Scripts if done.is_err() => {}
                Stage::Scripts => {
                    self.world.writing(crate::blame::of_stage(Stage::Animation));
                    self.animation.before_scripts(&mut self.world, self.time.step_seconds());
                    self.world.writing(crate::blame::of_stage(Stage::Scripts));
                    done = self.scripts.step(
                        &mut self.world,
                        [&self.before, &self.played],
                        &self.map,
                        self.time.step_seconds(),
                    );
                    #[cfg(feature = "debug")]
                    if self.scripts.host().paused().is_some() {
                        let scripts = schedule::ORDER.iter().position(|stage| *stage == Stage::Scripts);
                        self.held = Some((step, scripts.map_or(schedule::ORDER.len(), |at| at + 1)));
                        // A profile says of this step that it was stopped in.
                        frost_profile::count(crate::query::STOPS, 1);
                        return Ok(());
                    }
                }
                Stage::Animation => {
                    if done.is_ok() {
                        done = self.animation.step(&mut self.world, self.time.step_seconds());
                        // A mover rides what scripts and clips moved under it, before what
                        // follows it moves.
                        self.physics.carry(&mut self.world);
                        // Feet are put on the ground once the bodies they stand under moved.
                        let walls = self.physics.queries();
                        frost_core::feet(
                            &mut self.world,
                            self.time.step_seconds(),
                            walls.as_deref(),
                            Some(&self.painter.grounds),
                        );
                        frost_core::hands(&mut self.world, self.time.step_seconds());
                        // What follows a thing moves once that thing has moved this step.
                        let frame = [f64::from(self.size.0), f64::from(self.size.1)];
                        frost_core::follow(
                            &mut self.world,
                            self.time.step_seconds(),
                            walls.as_deref(),
                            frame,
                        );
                        // Drawing alone: what hangs from it all swings after it.
                        #[cfg(feature = "render")]
                        self.world.drawn_begun(&self.animation.begun, |world| {
                            let now = (step + 1, self.time.step_seconds());
                            self.painter.swing(world, now, walls.as_deref());
                        });
                    }
                }
                Stage::Layout => {
                    if done.is_ok() {
                        done = self.interface.settle(&mut self.world, &mut self.painter);
                    }
                }
                Stage::Events => {
                    self.take_net();
                    let asked = self.sounds.ask(self.scripts.take_sounds(), step + 1);
                    std::mem::replace(&mut done, Ok(())).and(asked)?;
                    if let Some(name) = self.scripts.take_scene() {
                        // What leaves with the old scene was let go by the line that asked.
                        if let Some(by) = self.scripts.take_scene_writer() {
                            self.world.writing(by);
                        }
                        self.load_scene(&name)?;
                    }
                    // Only the newest step is seen, and checked for them all.
                    if !self.passing {
                        self.bones.checked(&self.world, std::path::Path::new("the running game"))?;
                        crate::looked::checked(
                            &self.world,
                            &self.map,
                            &self.sounds.names,
                            std::path::Path::new("the running game"),
                        )?;
                        self.painter.check_images(&self.world, &self.images)?;
                    }
                }
            }
        }
        // What the step sent, once: taken after every stage, the events of the early ones
        // were logged again at each stage after them.
        #[cfg(feature = "protocol")]
        {
            self.log.take(&self.world, self.time.steps());
            for took in self.interface.took() {
                self.log.went.took(self.time.steps(), took);
            }
        }
        #[cfg(all(feature = "protocol", feature = "script"))]
        self.note_prints();
        self.complete_checksum();
        Ok(())
    }

    /// Whether a debugger holds a script stopped part way through a step.
    #[cfg(feature = "debug")]
    pub(crate) fn held(&self) -> bool {
        self.held.is_some()
    }

    /// Lets the script a debugger stopped go on, as far as `kind` says or to the next
    /// breakpoint. When the scripts' stage ends, the rest of the step runs: the stages
    /// after it, once. Returns what the step returns; `Ok` too when a script stopped
    /// again ([`Game::held`] says which).
    #[cfg(feature = "debug")]
    pub(crate) fn resume(&mut self, kind: Option<frost_script::StepKind>) -> Result<(), RemoteError> {
        let Some((step, after)) = self.held.take() else { return Ok(()) };
        let _span = frost_profile::span("step");
        // The rest of the scripts' stage: counted with it in a profile.
        let scripts = frost_profile::span(Stage::Scripts.name());
        let done = self.scripts.host_mut().resume(&mut self.world, kind).map_err(RemoteError::Script);
        drop(scripts);
        if self.scripts.host().paused().is_some() {
            self.held = Some((step, after));
            return Ok(());
        }
        let done = self.stages(step, false, after, done);
        self.failed = done.is_err().then_some(step + 1);
        done
    }

    /// Runs `text` where the stopped script stands: see `frost_script`'s `evaluate`.
    #[cfg(feature = "debug")]
    pub(crate) fn evaluate(
        &mut self,
        frame: usize,
        text: &str,
    ) -> Result<frost_script::DebugVariable, RemoteError> {
        self.scripts.host_mut().evaluate(&mut self.world, frame, text).map_err(RemoteError::Script)
    }

    /// The input stage: this step's input, live or recorded, becomes what is played and
    /// is added to the history; the last step's events go.
    fn take_input(&mut self, step: u64, recorded: bool) {
        self.before.clone_from(&self.played);
        match recorded {
            false => self.played.clone_from(&self.input),
            true => {
                recorded_into(&self.recording, step, &mut self.played);
            }
        }
        match self.history.last_mut() {
            Some((steps, values, marks))
                if *marks == self.played.marks()
                    && values
                        .iter()
                        .zip(self.played.values())
                        .all(|(one, other)| one.to_bits() == other.to_bits()) =>
            {
                *steps += 1;
            }
            _ => self.history.push((1, self.played.values().to_vec(), self.played.marks())),
        }
        self.world.clear_events();
        if self.activity.step(step + 1, recorded, &mut self.world) {
            self.tell_safe();
        }
        self.world.advance_change_tick();
    }

    /// Whether the steps from now on are played over before anything reads the world or draws
    /// it, as a rollback's are: the scripts keep their `state` to themselves
    /// (`Scripts::passing`). What the scene names is not looked for in those, nor in any
    /// `before` the newest.
    #[cfg(feature = "net")]
    pub(crate) fn passing(&mut self, passing: bool, before: bool) {
        self.passing = passing || before;
        self.scripts.passing(passing);
    }

    /// Takes in what the scripts asked of the network, keeping the last few, and what they
    /// said to the page.
    fn take_net(&mut self) {
        const KEPT: usize = 16;
        self.net_asked.extend(self.scripts.take_net());
        let over = self.net_asked.len().saturating_sub(KEPT);
        self.net_asked.drain(..over);
        #[cfg(feature = "page")]
        crate::page::hold(&mut self.page_said, self.scripts.take_page());
    }

    /// Starts the scene `name` now and has the scripts fill it (`on_scene`), as the end
    /// of a step does for a script's `scene.load`: no frame shows the scene bare.
    pub(crate) fn load_scene(&mut self, name: &str) -> Result<(), RemoteError> {
        // A scene's name may be written without its `.toml`: `scene.load("level2")`.
        let bare = format!("{name}.toml");
        let named = |known: &String| *known == name;
        let name = match self.scenes.iter().any(|(known, _)| named(known)) {
            false if self.scenes.iter().any(|(known, _)| *known == bare) => bare.as_str(),
            _ => name,
        };
        self.start_scene(name)?;
        let filled = self.scripts.scene_started(&mut self.world, &self.played, &self.map, name);
        self.take_net();
        let asked = self.sounds.ask(self.scripts.take_sounds(), self.time.steps());
        filled.and(asked)?;
        self.bones.checked(&self.world, Path::new("the running game"))?;
        crate::looked::checked(&self.world, &self.map, &self.sounds.names, Path::new("the running game"))?;
        self.physics.settle(&self.world)?;
        // What follows a thing is put behind it at once, against the walls just made, so
        // the scene's first picture is from there.
        let frame = [f64::from(self.size.0), f64::from(self.size.1)];
        frost_core::hands(&mut self.world, 0.0);
        frost_core::follow(&mut self.world, 0.0, self.physics.queries().as_deref(), frame);
        self.interface.settle(&mut self.world, &mut self.painter)?;
        // The scene's own baked light, as the one the game starts in has (`[render.baked]`).
        #[cfg(all(feature = "render", feature = "baked"))]
        {
            let folder = self.files.first().and_then(|path| path.parent()).unwrap_or(Path::new(""));
            self.painter.bake_light(&self.world, &folder.join(name))?;
        }
        self.painter.check_images(&self.world, &self.images)
    }

    /// Holds the world to what a scene must pass as it starts, after a client made an
    /// entity: a clip, a picture and a text style the game has, bodies that can be
    /// made, an interface that can be laid out. The physics and the interface take the
    /// change in now, so what is read or drawn next has it without a step.
    #[cfg(feature = "protocol")]
    pub(crate) fn settle(&mut self) -> Result<(), RemoteError> {
        self.bones.checked(&self.world, Path::new("the running game"))?;
        crate::looked::checked(&self.world, &self.map, &self.sounds.names, Path::new("the running game"))?;
        self.animation.check(&self.world)?;
        self.painter.check_images(&self.world, &self.images)?;
        self.physics.settle(&self.world)?;
        self.interface.settle(&mut self.world, &mut self.painter)
    }

    /// Publishes a checksum only after every stage (including scene callbacks) finished,
    /// and only when a script names it: what no script reads is not worked out.
    pub(crate) fn complete_checksum(&mut self) {
        self.completed_checksum = self.scripts.reads_checksum.then(|| self.checksum());
        self.scripts.checksum(self.completed_checksum);
    }

    /// Before a script's code is swapped for `source`: when it is the first code to name
    /// the checksum, the checksum of the world as it stands is published now, between two
    /// steps, so the next step reads what the last one left.
    pub(crate) fn reloading(&mut self, name: &str, source: &str) {
        if self.scripts.first_to_read_checksum(name, source) {
            self.complete_checksum();
        }
    }

    /// The checksum of the game: the world's ([`frost_core::World::checksum`]), and the
    /// scene a script asked for that the end of the next step starts, when there is one:
    /// two games of equal checksums go on the same way. With none asked for it is the
    /// world's own, so a game that asks for none has the checksum it always had.
    pub(crate) fn checksum(&self) -> u64 {
        self.with_scene_asked(self.world.checksum())
    }

    /// [`Game::checksum`] as it is once the script `from` is named `to`
    /// ([`frost_core::World::checksum_renamed`]): what `project.rename` sums a run by.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn checksum_renamed(&self, from: &str, to: &str) -> u64 {
        self.with_scene_asked(self.world.checksum_renamed(from, to))
    }

    /// [`Game::checksum`] as it is once each text that is one of `texts`' first is its
    /// second ([`frost_core::World::checksum_retexted`]): a renamed picture's run.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn checksum_retexted(&self, texts: &[(&str, &str)]) -> u64 {
        self.with_scene_asked(self.world.checksum_retexted(texts))
    }

    /// The world's checksum `sum` with the scene a script asked for folded in.
    fn with_scene_asked(&self, sum: u64) -> u64 {
        Self::sum_with_scene(sum, self.scripts.scene_asked().as_deref())
    }

    pub(crate) fn sum_with_scene(sum: u64, asked: Option<&str>) -> u64 {
        let Some(asked) = asked else { return sum };
        // FNV-1a, as the world's, on from where it ended.
        b"scene.load\0"
            .iter()
            .chain(asked.as_bytes())
            .fold(sum, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3))
    }

    /// The scenes a script or a client may load, by the names the project gives them.
    pub(crate) fn scene_names(&self) -> impl Iterator<Item = &str> {
        self.scenes.iter().map(|(name, _)| name.as_str())
    }
}

/// The recorded input of the step that follows `step` steps, written into `into`.
pub(crate) fn recorded_into(recording: &[Vec<RecordedStretch>], step: u64, into: &mut InputFrame) {
    // Past the end of a player's recording that player's actions are at rest.
    into.rest();
    for (player, track) in recording.iter().enumerate() {
        let Some((pad, captured, person)) =
            track.iter().find(|(end, ..)| step < *end).or_else(|| track.last()).map(|(.., device)| *device)
        else {
            into.set_pad(PlayerId(player as u8), false);
            into.set_captured(PlayerId(player as u8), false);
            continue;
        };
        into.set_person(PlayerId(player as u8), person);
        into.set_pad(PlayerId(player as u8), pad);
        into.set_captured(PlayerId(player as u8), captured);
        let held = track.iter().find(|(end, ..)| step < *end).map(|(_, held, _)| held);
        for &(action, value) in held.into_iter().flatten() {
            into.set(PlayerId(player as u8), action, value);
        }
    }
}

/// What a recording says of how its run started: the saves, and the frame it was made in.
pub(crate) type Declared = (Option<Slots>, Option<(u32, u32)>, Option<[f32; 4]>);
