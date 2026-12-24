//! Snapshots: a moment of the running game kept in memory, to go back to.
//!
//! A search over a game's futures tries many inputs from one moment. Without a snapshot
//! every try starts at step 0 and plays the whole way there again; with one it starts
//! where the snapshot was taken, so a try costs its own steps and nothing else.
//!
//! # What one holds
//!
//! Everything the next step reads: the world (entities, components, each script's
//! `state`, the random source, the events of the last step), the physics' own memory
//! (what touches, what is warmed up, what sleeps), the clock, the input that is held and
//! the input of every step so far, which scene the game is in and which one a script
//! asked for that the end of the next step will start (`scene.load` in `on_scene`), the tuning values,
//! and the game's saves (a place the session keeps them in follows at the next step). A game put back goes
//! on bit for bit as it went on the first time, given the same input: the same world
//! checksum after every step. Tests hold four fixtures to that.
//!
//! # What one does not hold
//!
//! - **A script's `local`s.** The Luau machine is not copied. A `local` is a cache (see
//!   the Pitfalls in `AGENTS.md`): a game that keeps what it is in the world and in
//!   `state` is put back whole, and one that keeps part of itself in a `local` is not.
//!   After a restore such a `local` has the value it had in the future the game came
//!   back from: nothing is run again. `frost test --restore` finds a game that does this.
//! - **What the scripts printed** (`log.since`): the lines of the future stay in the log.
//! - **The scripts' code.** A script reloaded since the snapshot stays reloaded.
//! - **Sound being heard.** A sound that was playing goes on from where it is; the music
//!   playing then starts again from its beginning, and the three volumes are what the
//!   requests had last set them to (a fade under way is at its end). What was asked to
//!   be heard (`audio.requests`) and the music playing are put back as they were.
//!   Effect loops instead recover their exact fixed-step sample position, gain and
//!   settings; loops started after the snapshot stop. Loop identities are restored too.
//!
//! # How long one lasts
//!
//! Until it is forgotten, or the game is loaded again from its files (a reset, a seek
//! that goes back, a changed project or scene file): the files may say another game by
//! then, so every snapshot goes. The session keeps at most [`MOST`] of them and
//! [`MOST_BYTES`] bytes, and refuses one more with `E0434`.

use frost_core::{FixedTime, InputFrame, World};

#[cfg(feature = "protocol")]
use crate::error::RemoteError;
use crate::game::Game;
use crate::parts::KeptPhysics;
#[cfg(feature = "protocol")]
use crate::session::Session;

/// The most snapshots a session keeps.
#[cfg(feature = "protocol")]
pub(crate) const MOST: usize = 4096;

/// The most bytes a session's snapshots take together.
#[cfg(feature = "protocol")]
pub(crate) const MOST_BYTES: usize = 512 << 20;

/// One moment of a game: see the top of this file.
#[derive(Clone)]
pub(crate) struct Kept {
    world: World,
    completed_checksum: Option<u64>,
    sound_cursors: [u64; 2],
    physics: KeptPhysics,
    time: FixedTime,
    input: InputFrame,
    played: InputFrame,
    history: crate::runs::Runs,
    activity: crate::activity::Live,
    scenes_started: u64,
    scene: String,
    /// The scene a script asked for that the next step will start: one asked for in
    /// `on_scene`, which waits for the end of a step.
    asked: Option<String>,
    tuning: crate::tuning::Tuning,
    #[cfg(feature = "protocol")]
    tracked_since: Option<u64>,
    saves: crate::saves::Slots,
    /// What the game asked of the display, which a script reads back. None in a moment
    /// read from bytes, which says nothing of it: the game it is put into keeps its own.
    display: Option<frost_core::Display>,
    /// Whether the game had turned its haptics off, by the rule of `display`.
    haptics_off: Option<bool>,
    /// `Animation::begun`, for the picture alone.
    begun: Vec<frost_core::Entity>,
    /// How what swings hung, for the picture alone. None in a moment read from bytes, and in
    /// one the net plays again from, which moves nothing of it.
    #[cfg(feature = "render")]
    swinging: Option<crate::parts::posing::Swinging>,
    /// The step that had failed when it was kept: see `Game::failed`.
    failed: Option<u64>,
    /// How many edits a client had made, and how often each script had been swapped.
    edits: usize,
    code: Vec<(String, u64)>,
    /// What had been asked to be heard: the session's, kept by `Session::snapshot`.
    #[cfg(feature = "protocol")]
    heard: Option<crate::sound::KeptHeard>,
    #[cfg_attr(not(feature = "protocol"), allow(dead_code))]
    pub(crate) bytes: usize,
}

/// What a game has had since a snapshot that input does not make again: see
/// [`Session::since_snapshot`].
#[cfg(feature = "protocol")]
pub(crate) struct SinceKept {
    pub(crate) step: u64,
    pub(crate) edits: Vec<(u64, &'static str)>,
    pub(crate) swapped: Vec<(String, u64)>,
}

/// What putting a game back does not undo or make again, for the client to know.
#[derive(Debug, Default, PartialEq)]
pub struct PutBack {
    /// The steps at which a client changed the game after the moment put back (a write
    /// to the world, a scene loaded, a save set, a debugger's evaluation): playing on
    /// with the same input does not make those changes again.
    pub edits_after: Vec<u64>,
    /// The scripts whose code was swapped since: they run as they are now.
    pub code_changed: Vec<String>,
    /// The changes of `edits_after`, with the commands that made them.
    pub(crate) undone: Vec<crate::edits::Edit>,
}

impl Kept {
    /// The world kept.
    pub(crate) fn world(&self) -> &World {
        &self.world
    }

    /// The game's checksum at this moment ([`Game::checksum`]).
    #[cfg(feature = "net")]
    pub(crate) fn checksum(&self) -> u64 {
        Game::sum_with_scene(self.world.checksum(), self.asked.as_deref())
    }
}

impl Game {
    /// The game as it stands between two steps.
    pub(crate) fn keep(&self) -> Kept {
        Kept {
            #[cfg(feature = "render")]
            swinging: Some(self.painter.swinging_kept()),
            ..self.keep_to_replay()
        }
    }

    /// The same for the net, which puts back many a second to where the picture already is:
    /// what swings is not kept, and goes on from how it hangs.
    pub(crate) fn keep_to_replay(&self) -> Kept {
        let physics = self.physics.keep();
        let actions = self.history.last().map_or(0, |(_, values, ..)| values.len());
        let history = self.history.len() * (size_of::<crate::runs::InputRun>() + actions * 4);
        // What the game has saved is part of the moment: a script reads it back.
        let saves = self.saves.all();
        let saved: usize = saves.iter().map(|(slot, data)| slot.len() + data.bytes()).sum();
        let bytes = self.world.bytes()
            + size_of::<u64>()
            + physics.bytes()
            + history
            + 2 * self.input.values().len() * 4
            + saved
            + self.activity.live.bytes();
        Kept {
            world: self.world.clone(),
            completed_checksum: self.completed_checksum,
            sound_cursors: self.scripts.sound_cursors(),
            physics,
            time: self.time.clone(),
            input: self.input.clone(),
            played: self.played.clone(),
            history: self.history.clone(),
            activity: self.activity.live.clone(),
            scenes_started: self.scenes_started,
            scene: self.scene_now.clone(),
            asked: self.scripts.scene_asked(),
            tuning: self.tuning.clone(),
            #[cfg(feature = "protocol")]
            tracked_since: self.tracked_since,
            saves,
            display: Some(self.display),
            haptics_off: Some(self.scripts.haptics_off().get()),
            begun: self.animation.begun.clone(),
            #[cfg(feature = "render")]
            swinging: None,
            failed: self.failed,
            edits: self.edits.len(),
            code: self.code.clone(),
            #[cfg(feature = "protocol")]
            heard: None,
            bytes,
        }
    }

    /// Makes the game what it was when `kept` was taken from it, and says what that did
    /// not undo: the edits made since, which leave the line of time the game is on, and
    /// the scripts swapped since, which stay as they are now.
    pub(crate) fn put_back(&mut self, kept: &Kept) -> PutBack {
        let undone = self.edits.split_off(kept.edits.min(self.edits.len()));
        let edits_after = undone.iter().map(|edit| edit.step).collect();
        let swapped = |(script, times): &&(String, u64)| {
            kept.code.iter().find(|(known, _)| known == script).map_or(0, |(_, then)| *then) != *times
        };
        let code_changed = self.code.iter().filter(swapped).map(|(script, _)| script.clone()).collect();
        self.world.clone_from(&kept.world);
        self.physics.put_back(&kept.physics);
        self.put_back_rest(kept, edits_after, code_changed, undone)
    }

    /// [`Game::put_back`] of a moment read from bytes ([`moment`]): the physics first,
    /// whose refusal is an error and leaves the game not whole (the caller drops it).
    #[cfg(feature = "net")]
    pub(crate) fn try_put_back(&mut self, kept: &Kept) -> Result<PutBack, String> {
        self.physics.try_put_back(&kept.physics)?;
        self.world.clone_from(&kept.world);
        Ok(self.put_back_rest(kept, Vec::new(), Vec::new(), Vec::new()))
    }

    /// What [`Game::put_back`] does after the world and the physics.
    fn put_back_rest(
        &mut self,
        kept: &Kept,
        edits_after: Vec<u64>,
        code_changed: Vec<String>,
        undone: Vec<crate::edits::Edit>,
    ) -> PutBack {
        self.scripts.put_sound_cursors(kept.sound_cursors);
        self.time.clone_from(&kept.time);
        self.painter.set_clock(&self.time);
        self.input.clone_from(&kept.input);
        self.played.clone_from(&kept.played);
        self.history.clone_from(&kept.history);
        self.activity.live.clone_from(&kept.activity);
        // The insets are the moment's: a phone turned since, or not yet then.
        self.tell_safe();
        self.scenes_started = kept.scenes_started;
        self.scene_now.clone_from(&kept.scene);
        #[cfg(feature = "protocol")]
        {
            self.tracked_since = kept.tracked_since;
        }
        // A save written since is not there in the game put back; where the session
        // keeps saves in a place, the place follows at the next step.
        self.saves.restore(kept.saves.clone());
        if let Some(display) = kept.display {
            self.show(display);
        }
        if let Some(off) = kept.haptics_off {
            self.scripts.haptics_off().set(off);
        }
        self.animation.begun.clone_from(&kept.begun);
        #[cfg(feature = "render")]
        if let Some(kept) = &kept.swinging {
            self.painter.swinging_put_back(kept);
        }
        self.failed = kept.failed;
        self.scripts.put_back(&self.world, &kept.scene);
        self.scripts.ask_scene(kept.asked.clone());
        self.tuning.clone_from(&kept.tuning);
        self.scripts.tune(&self.tuning);
        // What was sent on the way here was sent in some other future.
        #[cfg(feature = "protocol")]
        self.log.restart(self.time.steps());
        // Not where the project's recording alone would have brought it.
        self.strayed = true;
        // One kept before any script named the checksum has none: the world put back is
        // the one that step left, so it is worked out from it.
        match kept.completed_checksum {
            Some(sum) => {
                self.completed_checksum = Some(sum);
                self.scripts.checksum(Some(sum));
            }
            None => self.complete_checksum(),
        }
        PutBack { edits_after, code_changed, undone }
    }
}

/// The snapshots of one session, by their ids.
#[cfg(feature = "protocol")]
#[derive(Default)]
pub(crate) struct Shelf {
    kept: Vec<(u64, Kept)>,
    /// How many have ever been taken: the last id given.
    taken: u64,
    bytes: usize,
}

#[cfg(feature = "protocol")]
impl Shelf {
    /// Forgets every snapshot. The ids are not given again.
    pub(crate) fn clear(&mut self) {
        self.kept.clear();
        self.bytes = 0;
    }
}

#[cfg(feature = "protocol")]
impl Session {
    /// Keeps the game as it stands, and returns the id to put it back by and about how
    /// many bytes it takes. Refused (`E0434`) when the session already keeps as many
    /// snapshots, or as many bytes of them, as it may.
    pub fn snapshot(&mut self) -> Result<(u64, usize), RemoteError> {
        // A game stopped inside a step is not between two steps: neither kept nor put
        // back (`E0441`).
        self.running("game.snapshot")?;
        let mut kept = self.game.keep();
        let heard = self.heard_kept();
        kept.bytes += heard.bytes();
        kept.heard = Some(heard);
        let shelf = &mut self.shelf;
        if shelf.kept.len() >= MOST || shelf.bytes + kept.bytes > MOST_BYTES {
            return Err(RemoteError::SnapshotsFull {
                kept: (shelf.kept.len(), MOST),
                bytes: (shelf.bytes + kept.bytes, MOST_BYTES),
            });
        }
        shelf.taken += 1;
        shelf.bytes += kept.bytes;
        let bytes = kept.bytes;
        shelf.kept.push((shelf.taken, kept));
        Ok((shelf.taken, bytes))
    }

    /// Puts the game back to the snapshot with this id, which stays kept. `E0433` when
    /// there is none.
    pub fn restore(&mut self, id: u64) -> Result<(), RemoteError> {
        self.restore_told(id).map(|_| ())
    }

    /// [`Session::restore`], saying what the restore did not undo or make again.
    pub fn restore_told(&mut self, id: u64) -> Result<PutBack, RemoteError> {
        self.running("game.restore")?;
        // Ids only grow, so the list is in their order.
        let Ok(at) = self.shelf.kept.binary_search_by_key(&id, |(id, _)| *id) else {
            return Err(RemoteError::NoSnapshot { id, kept: self.shelf.kept.len() });
        };
        let told = self.game.put_back(&self.shelf.kept[at].1);
        if let Some(heard) = self.shelf.kept[at].1.heard.clone() {
            self.heard_put_back(&heard);
        }
        // The world put back keeps its writers or not as it did then (a clone carries
        // them); `blame.on` is the session's and stays as it is now.
        let game = &mut self.game;
        if game.world.tracking() != self.blame {
            game.world.track(self.blame);
            game.tracked_since = self.blame.then(|| game.time.steps());
            game.world.writing_step(game.time.steps() as u32);
        }
        Ok(told)
    }

    /// The step count at each change a client made to the game that is not input, on
    /// the line of time the game is on: see [`PutBack::edits_after`].
    pub fn edits(&self) -> Vec<u64> {
        self.game.edits.iter().map(|edit| edit.step).collect()
    }

    /// The snapshot `id`'s step, and what the game on its line of time has had since it
    /// that input does not make again: each change a client made (its step, and the command
    /// that made it), and each script whose code was swapped (its name, and the step of
    /// its last swap). `E0433` for no such snapshot.
    #[cfg(feature = "protocol")]
    pub(crate) fn since_snapshot(&self, id: u64) -> Result<SinceKept, RemoteError> {
        let Ok(at) = self.shelf.kept.binary_search_by_key(&id, |(id, _)| *id) else {
            return Err(RemoteError::NoSnapshot { id, kept: self.shelf.kept.len() });
        };
        let kept = &self.shelf.kept[at].1;
        let edits = self.game.edits.get(kept.edits..).unwrap_or_default();
        let made = |edit: &crate::edits::Edit| edit.made.as_ref().map_or("a change", |made| made.command);
        let swapped = self.game.code.iter().filter(|(script, times)| {
            kept.code.iter().find(|(known, _)| known == script).map_or(0, |(_, then)| *then) != *times
        });
        let last_swap = |script: &str| {
            let swaps =
                self.reloads.iter().filter(|reload| reload.script == script && reload.error.is_none());
            swaps.map(|reload| reload.step).max().unwrap_or(kept.time.steps())
        };
        Ok(SinceKept {
            step: kept.time.steps(),
            edits: edits.iter().map(|edit| (edit.step, made(edit))).collect(),
            swapped: swapped.map(|(script, _)| (script.clone(), last_swap(script))).collect(),
        })
    }

    /// Plays `play` on the game put back to the snapshot `id`, aside: then puts the game
    /// back as it stood, as [`Session::aside_from_keyframe`] does (the world, the physics,
    /// the clock, the input, the saves, the edits, the logs, what was heard and printed),
    /// and the snapshot stays kept. What `play` prints is held back.
    #[cfg(feature = "protocol")]
    pub(crate) fn aside_from_snapshot<T>(
        &mut self,
        id: u64,
        play: impl FnOnce(&mut Session) -> T,
    ) -> Result<T, RemoteError> {
        let Ok(at) = self.shelf.kept.binary_search_by_key(&id, |(id, _)| *id) else {
            return Err(RemoteError::NoSnapshot { id, kept: self.shelf.kept.len() });
        };
        Ok(self.aside_from_here(|session| {
            session.game.put_back(&session.shelf.kept[at].1);
            play(session)
        }))
    }

    /// Plays `play` on the game as it stands, aside: see [`Session::aside_from_snapshot`].
    #[cfg(feature = "protocol")]
    pub(crate) fn aside_from_here<T>(&mut self, play: impl FnOnce(&mut Session) -> T) -> T {
        let (now, strayed, heard) = (self.game.keep(), self.game.strayed, self.heard_kept());
        let edits = std::mem::take(&mut self.game.edits);
        let events = std::mem::take(&mut self.game.log);
        #[cfg(feature = "script")]
        let printed = std::mem::take(&mut self.game.printed);
        let done = crate::keyframes::quietly(|| play(self));
        self.game.put_back(&now);
        (self.game.strayed, self.game.edits, self.game.log) = (strayed, edits, events);
        #[cfg(feature = "script")]
        {
            self.game.printed = printed;
        }
        self.heard_put_back(&heard);
        done
    }

    /// Lets go of the snapshot with this id, or of all of them. `E0433` when there is
    /// none with the id.
    pub fn forget(&mut self, id: Option<u64>) -> Result<(), RemoteError> {
        let Some(id) = id else {
            self.shelf.clear();
            return Ok(());
        };
        let Ok(at) = self.shelf.kept.binary_search_by_key(&id, |(id, _)| *id) else {
            return Err(RemoteError::NoSnapshot { id, kept: self.shelf.kept.len() });
        };
        self.shelf.bytes -= self.shelf.kept.remove(at).1.bytes;
        Ok(())
    }

    /// How many snapshots are kept, and about how many bytes they take together.
    pub fn snapshots(&self) -> (usize, usize) {
        (self.shelf.kept.len(), self.shelf.bytes)
    }
}

#[cfg(all(test, feature = "protocol"))]
mod cost;
#[cfg(feature = "net")]
pub(crate) mod moment;

#[cfg(all(test, feature = "protocol"))]
mod tests {
    use std::path::Path;

    use super::*;
    use frost_core::PlayerId;

    fn fixture(name: &str) -> Session {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
        Session::load(&file).unwrap()
    }

    /// The checksum after each of `steps` steps on the recording.
    fn run(game: &mut Session, steps: u64) -> Vec<u64> {
        (0..steps)
            .map(|_| {
                game.step_recorded().unwrap();
                game.checksum()
            })
            .collect()
    }

    /// A game put back to a snapshot goes on exactly as it went on the first time, and
    /// as a game that was never interrupted does.
    fn goes_on_the_same(name: &str, at: u64, on: u64) {
        let mut game = fixture(name);
        run(&mut game, at);
        let (id, bytes) = game.snapshot().unwrap();
        assert!(bytes > 0);
        let (step, sum, recording) = (game.steps(), game.checksum(), game.recording());
        let first = run(&mut game, on);
        assert_ne!(first.last(), Some(&sum), "{name}: the game moved after the snapshot");

        for round in 0..2 {
            game.restore(id).unwrap();
            assert_eq!((game.steps(), game.checksum()), (step, sum), "{name}: put back, round {round}");
            assert_eq!(game.recording(), recording, "{name}: the input so far is the snapshot's");
            let again = run(&mut game, on);
            let parted = first.iter().zip(&again).position(|(a, b)| a != b);
            assert_eq!(parted, None, "{name}: round {round} first differs this many steps after step {at}");
        }

        let mut whole = fixture(name);
        run(&mut whole, at);
        assert_eq!(run(&mut whole, on), first, "{name}: taking a snapshot changes nothing");
    }

    /// A game put back and played on is, step for step, the game a fresh session comes
    /// to by playing the recording from its first step (`game.seek`): nothing of the
    /// physics is made again from the components on either way, so the two can only
    /// differ where a snapshot leaves something out.
    fn goes_on_as_a_seek_does(name: &str, at: u64, on: u64) {
        let mut game = fixture(name);
        game.seek(at).unwrap();
        let (id, _) = game.snapshot().unwrap();
        run(&mut game, on);
        game.restore(id).unwrap();
        let again = run(&mut game, on);

        let mut fresh = fixture(name);
        for (k, sum) in again.iter().enumerate() {
            fresh.seek(at + k as u64 + 1).unwrap();
            assert_eq!(fresh.checksum(), *sum, "{name}: step {} put back, and sought", at + k as u64 + 1);
        }
        assert_eq!(fresh.snapshots().0, 0);
        // The game put back has strayed from its recording, so a seek loads it again
        // and plays from the first step: the same world once more.
        game.seek(at + on).unwrap();
        assert_eq!(Some(&game.checksum()), again.last(), "{name}: sought after being put back");
    }

    /// A moment of one game put into another loaded from the same files: the other goes
    /// on step for step as the first did from there, and the first, which has moved on
    /// (letting go of bodies, making others), is not touched by it. Before, the handles
    /// the physics keeps beside Box2D's image named the first game's world: the other
    /// moved the first's bodies and both drifted by float bits, and Ballast's dart, let
    /// go of by step 1500, was read past Box2D's arrays (SIGSEGV).
    fn goes_on_in_another_game(name: &str, at: u64, later: u64, on: u64) {
        let mut first = fixture(name);
        first.seek(at).unwrap();
        let kept = first.game.keep();
        first.seek(later).unwrap();
        let mut other = fixture(name);
        other.step_recorded().unwrap();
        other.game.put_back(&kept);
        let mut twin = fixture(name);
        twin.seek(at).unwrap();
        assert_eq!(run(&mut other, on), run(&mut twin, on), "{name}: put into another game at step {at}");
        let mut alone = fixture(name);
        alone.seek(later).unwrap();
        assert_eq!(run(&mut first, on), run(&mut alone, on), "{name}: the game it was taken from");
    }

    #[test]
    fn a_moment_put_into_another_game_of_the_same_files_goes_on_there_bit_for_bit() {
        goes_on_in_another_game("ballast", 700, 1500, 300);
        goes_on_in_another_game("physics", 300, 600, 300);
        goes_on_in_another_game("machines", 150, 400, 300);
        goes_on_in_another_game("platformer", 900, 1300, 200);
    }

    /// The same for every fixture and stress game, from a third of its recording: long
    /// in a debug build, so it is run on purpose after a change to what a snapshot holds:
    /// `cargo test --release -p frost_remote --lib -- --ignored` (AGENTS.md says so).
    #[test]
    #[ignore = "long: cargo test --release -p frost_remote --lib -- --ignored"]
    fn a_moment_put_into_another_game_goes_on_there_bit_for_bit_in_every_game() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for folder in ["fixtures", "stress"] {
            let mut games: Vec<_> = std::fs::read_dir(root.join(folder)).unwrap().flatten().collect();
            games.sort_by_key(std::fs::DirEntry::file_name);
            for game in games.iter().filter(|game| game.path().join("game.toml").is_file()) {
                let name = format!("../{folder}/{}", game.file_name().to_string_lossy());
                let steps = fixture(&name).replay().map_or(0, |replay| replay.steps);
                let (at, later) = (steps / 3, steps * 2 / 3);
                goes_on_in_another_game(&name, at, later, (steps - later).clamp(1, 200));
            }
        }
    }

    #[test]
    fn a_game_with_physics_put_back_is_where_a_seek_from_the_first_step_comes_to() {
        goes_on_as_a_seek_does("ballast", 700, 900);
        goes_on_as_a_seek_does("physics", 300, 500);
        goes_on_as_a_seek_does("machines", 150, 400);
        goes_on_as_a_seek_does("platformer", 900, 600);
        // Five thousand boxes in piles and 500 hinges, from the stress cases.
        goes_on_as_a_seek_does("../stress/bodies", 60, 60);
    }

    #[test]
    fn a_save_written_after_the_snapshot_is_not_there_in_the_game_put_back() {
        use frost_core::{Data, DataKey};
        let table = |steps: f64| Data::table(vec![(DataKey::Text("steps".into()), Data::Number(steps))]);
        let mut game = fixture("platformer");
        run(&mut game, 20);
        game.set_save("best", Some(table(900.0))).unwrap();
        let (id, bytes) = game.snapshot().unwrap();
        let then = game.saves();
        assert_eq!(then, [("best".to_owned(), table(900.0))]);

        game.set_save("best", Some(table(700.0))).unwrap();
        game.set_save("ghost", Some(table(1.0))).unwrap();
        let (_, with_more) = game.snapshot().unwrap();
        assert!(with_more > bytes, "a snapshot's bytes count its saves");
        game.restore(id).unwrap();
        assert_eq!(game.saves(), then, "the slots are the snapshot's: one changed back, one gone");
    }

    #[test]
    fn a_platformer_put_back_goes_on_bit_for_bit() {
        // From the title, across the `scene.load` that starts the level; then mid-level.
        goes_on_the_same("platformer", 30, 300);
        goes_on_the_same("platformer", 1200, 400);
    }

    #[test]
    fn a_game_with_physics_put_back_goes_on_bit_for_bit() {
        // Ballast: a mover, joints, a chain let go, sensors, crates that sleep, and the
        // doors between its rooms.
        goes_on_the_same("ballast", 200, 900);
        goes_on_the_same("ballast", 1100, 800);
        goes_on_the_same("physics", 60, 400);
        goes_on_the_same("machines", 100, 400);
    }

    #[test]
    fn menus_animation_and_waves_put_back_go_on_bit_for_bit() {
        goes_on_the_same("menu", 40, 110);
        goes_on_the_same("anim", 50, 100);
        goes_on_the_same("arena", 1000, 500);
        goes_on_the_same("breaker", 2000, 400);
    }

    #[test]
    fn a_snapshot_holds_the_held_input_and_another_future_can_be_played_from_it() {
        let mut game = fixture("2d");
        let move_x = game.action("move_x").unwrap();
        game.set_input(PlayerId(0), move_x, 1.0);
        for _ in 0..20 {
            game.step().unwrap();
        }
        let (id, _) = game.snapshot().unwrap();
        let right = (0..30).map(|_| game.step().map(|()| game.checksum()).unwrap()).collect::<Vec<_>>();

        game.restore(id).unwrap();
        game.set_input(PlayerId(0), move_x, -1.0);
        let left = (0..30).map(|_| game.step().map(|()| game.checksum()).unwrap()).collect::<Vec<_>>();
        assert_ne!(left, right, "another input from the same moment is another future");

        game.restore(id).unwrap();
        let again = (0..30).map(|_| game.step().map(|()| game.checksum()).unwrap()).collect::<Vec<_>>();
        assert_eq!(again, right, "the input held at the snapshot is held again");
    }

    #[test]
    fn snapshots_are_forgotten_by_id_by_a_reset_and_refused_past_the_cap() {
        let mut game = fixture("2d");
        let (first, bytes) = game.snapshot().unwrap();
        let (second, _) = game.snapshot().unwrap();
        assert_eq!((first, second, game.snapshots()), (1, 2, (2, 2 * bytes)));
        game.forget(Some(first)).unwrap();
        assert_eq!(game.snapshots(), (1, bytes));
        assert_eq!(game.restore(first).unwrap_err().code(), "E0433");
        assert_eq!(game.forget(Some(first)).unwrap_err().code(), "E0433");

        game.reset().unwrap();
        assert_eq!(game.snapshots(), (0, 0), "the files may be another game by now");
        let gone = game.restore(second).unwrap_err().to_string();
        assert!(gone.starts_with("E0433: no snapshot has the id 2; 0 are kept."), "{gone}");
        assert_eq!(game.snapshot().unwrap().0, 3, "an id is never given twice");

        game.forget(None).unwrap();
        for _ in 0..MOST {
            game.snapshot().unwrap();
        }
        let full = game.snapshot().unwrap_err();
        assert_eq!(full.code(), "E0434");
        assert!(full.to_string().contains("keeps at most 4096 and 536870912 bytes"), "{full}");
        assert_eq!(game.snapshots().0, MOST, "and nothing was taken");
    }
}
