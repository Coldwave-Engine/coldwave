//! Keyframes: moments of the project's recording the session keeps for itself, so that
//! a seek that goes back does not load the game and play the whole way again.
//!
//! `game.seek` to a step behind the game used to cost the whole way from step 0: 2.4
//! seconds a tick of a scrub bar near the end of Plumb's third act (23,872 steps).
//! While a seek plays the recording, the session now keeps the game every [`EVERY`]
//! steps, from step 0. A later seek that would have loaded the game puts back the
//! keyframe at or before the step asked and plays on from there: at most 299 steps.
//!
//! # What they cost
//!
//! A keyframe is a snapshot of the game (`snapshot.rs`): about 40 KB for Ballast and
//! 140 KB for Plumb, so Plumb's act holds 80 of them in 11 MB. Once they would take more
//! than [`MOST_BYTES`] (64 MiB) every other one goes and the steps between them double.
//! Taking them is a copy of the world each 300 steps of a seek: the 2.4 s seek to the end
//! of Plumb's act did not move beyond the noise of a busy machine. `game.seek` answers
//! `keyframes`, `{every, kept, bytes, most_bytes}`: what is kept now and what it holds.
//!
//! Measured, release, Apple M4 Max, load 10 to 24, 30 seeks a drag of the whole run from
//! its end to step 0, each waited for (`frost` r62 before, this after): Ballast's first 600
//! steps 404 ms in all to 130 (a seek 13.5 ms to 4.4, the median), its 2,009 steps 1,030
//! ms to 130 (35 ms to 4.5), Plumb's act 3 36.4 s to 0.6 to 1.0 s (1,244 ms to 20). One
//! step back from the end of Plumb's act: 2,474 ms to 7 to 15 ms. A drag to the right
//! plays on and is as it was.
//!
//! # When they are used
//!
//! A game put back is not a game loaded: a load reads the files, runs every script's
//! top level and starts the logs and the sound again. So a keyframe is only used when
//! that would have made the same game, and where it would not the game is loaded as
//! before.
//!
//! - Every file the load read is what it was (a text by what it says, a picture, sound
//!   or font by its size and time). An editor's before and after on one input goes on
//!   working: a saved script is a changed file, and the seek loads it.
//! - Nothing changed what the recording comes to: a script or scene reloaded, a tuning
//!   value set, another recording given, blame switched, a file put into a session held
//!   in memory. Each of these drops every keyframe.
//! - No debugger is attached, the game did not start from a live save place, and its
//!   sound is not being written down.
//!
//! # The proof
//!
//! A snapshot does not hold what a script keeps in a `local` (see `snapshot.rs`), and a
//! game that does that would be put back wrong with no error. So the first use of a
//! keyframe since the game was loaded is proven on the spot: the keyframe is put back,
//! the recording played to the next moment whose world is known (the next keyframe, or
//! the furthest step the recording reached), and the checksums compared. If they
//! differ the keyframes are dropped, switched off for the session with one warning
//! (`W0445`), and the game is loaded as before. After that every keyframe a seek plays
//! across is compared as it passes, for nothing. What is not proven is what `frost test`
//! does not prove either: a `local` that changes only in a stretch never played twice.
//!
//! # What differs from a load
//!
//! - `events.since` starts at the keyframe (`from` says so), not at step 0, and
//!   `log.since` keeps the lines printed up to the keyframe and loses those after it,
//!   which the steps played from there print again.
//! - The sound is hushed and what the recording asked for up to the keyframe is asked
//!   again, in order, as the steps of a load would have.
//! - The session's snapshots are kept: nothing was loaded.

use frost_core::SoundRequest;

use crate::error::RemoteError;
use crate::session::Session;
use crate::snapshot::Kept;

/// How many recorded steps lie between two keyframes, until they are thinned: five
/// seconds of game, so a seek back plays at most that far.
pub(crate) const EVERY: u64 = 300;

/// The most bytes a session's keyframes take together. Past it every other one goes.
pub(crate) const MOST_BYTES: usize = 64 << 20;

/// The most sound requests of the recording the session remembers to ask again.
const MOST_SOUNDS: usize = 65_536;

/// Runs `work` with what scripts print held back and dropped: steps that are no one's run.
pub(crate) fn quietly<T>(work: impl FnOnce() -> T) -> T {
    #[cfg(feature = "script")]
    return frost_script::quietly(work);
    #[cfg(not(feature = "script"))]
    work()
}

/// The keyframes of one session: see the top of this file.
pub(crate) struct Frames {
    /// Each with its step and the world's checksum there, in step order.
    kept: Vec<(u64, u64, Kept)>,
    bytes: usize,
    every: u64,
    /// The furthest step the recording alone has brought the game to, and its checksum.
    far: Option<(u64, u64)>,
    /// What the recording asked to be heard, with the step of each, complete for the
    /// steps to `sounds_to`.
    sounds: Vec<(u64, SoundRequest)>,
    sounds_to: u64,
    /// The requests being taken now are the recording's next: see [`Session::hear`].
    pub(crate) listening: bool,
    /// A keyframe of this load was put back and the game went on as the first time.
    proven: bool,
    /// One was not: none is kept for the rest of the session.
    off: bool,
    warned: Option<String>,
}

impl Default for Frames {
    fn default() -> Self {
        Frames {
            kept: Vec::new(),
            bytes: 0,
            every: EVERY,
            far: None,
            sounds: Vec::new(),
            sounds_to: 0,
            listening: true,
            proven: false,
            off: false,
            warned: None,
        }
    }
}

impl Frames {
    /// The game was loaded from its files: the keyframes of the last one go, and what
    /// this one asks to be heard as it loads is the first of its recording's sound.
    pub(crate) fn loaded(&mut self) {
        let (off, warned) = (self.off, self.warned.take());
        *self = Frames { off, warned, ..Frames::default() };
    }

    /// Something changed what the recording comes to: no keyframe is kept, and none is
    /// taken until the game is loaded again.
    pub(crate) fn drop_all(&mut self) {
        self.loaded();
        (self.sounds_to, self.listening) = (u64::MAX, false);
    }

    /// A request the game made while `listening`.
    pub(crate) fn heard(&mut self, step: u64, request: &SoundRequest) {
        if self.sounds.len() == MOST_SOUNDS {
            return self.drop_all();
        }
        self.sounds.push((step, request.clone()));
    }

    /// Whether the step after `step` is the next whose sound is not yet known.
    pub(crate) fn sounds_next(&self, step: u64) -> bool {
        self.sounds_to == step
    }

    /// The step that was `listening`, if one was, is over: the game stands at `step`.
    pub(crate) fn sounds_taken(&mut self, listened: bool, step: u64) {
        if listened && self.listening {
            self.sounds_to = step;
        }
        self.listening = false;
    }

    /// How many keyframes are kept, and about how many bytes they take.
    pub(crate) fn count(&self) -> (usize, usize) {
        (self.kept.len(), self.bytes)
    }

    /// What is kept, as `game.seek` answers it.
    pub(crate) fn told(&self) -> serde_json::Value {
        let steps: Vec<u64> = self.kept.iter().map(|(step, _, _)| *step).collect();
        serde_json::json!({"every": self.every, "kept": self.kept.len(), "steps": steps, "bytes": self.bytes, "most_bytes": MOST_BYTES})
    }

    fn at(&self, step: u64) -> Option<&(u64, u64, Kept)> {
        self.kept.binary_search_by_key(&step, |(at, _, _)| *at).ok().map(|found| &self.kept[found])
    }

    /// The checksum the recording's world has at `step`, when that is known.
    fn known(&self, step: u64) -> Option<u64> {
        let far = self.far.filter(|(at, _)| *at == step).map(|(_, checksum)| checksum);
        self.at(step).map(|(_, checksum, _)| *checksum).or(far)
    }
}

impl Session {
    /// Whether keyframes may be taken and used as the session stands.
    fn keyframes_fit(&self) -> bool {
        !self.frames.off && !self.debugger_attached() && !self.game.saves.live() && !self.sound_taped()
    }

    /// The warning for keyframes that were switched off, once it was given.
    pub(crate) fn keyframes_warning(&self) -> Option<String> {
        self.frames.warned.clone()
    }

    /// How many keyframes the session keeps, and about how many bytes they take.
    pub fn keyframes(&self) -> (usize, usize) {
        self.frames.count()
    }

    /// Called by a seek before each step of the recording it plays: keeps the game if
    /// it stands on a step that wants a keyframe.
    pub(crate) fn keyframe(&mut self) {
        let step = self.steps();
        let frames = &self.frames;
        let due = step.is_multiple_of(frames.every) && frames.at(step).is_none() && frames.sounds_to == step;
        if !due || self.game.strayed || !self.keyframes_fit() {
            return;
        }
        let kept = self.game.keep();
        let frames = &mut self.frames;
        frames.bytes += kept.bytes;
        let at = frames.kept.partition_point(|(known, _, _)| *known < step);
        frames.kept.insert(at, (step, self.game.checksum(), kept));
        while frames.bytes > MOST_BYTES && frames.kept.len() > 2 {
            // Every other one goes, the first stays: half the memory, twice the way.
            frames.every *= 2;
            let every = frames.every;
            frames.kept.retain(|(step, _, _)| step.is_multiple_of(every));
            frames.bytes = frames.kept.iter().map(|(_, _, kept)| kept.bytes).sum();
        }
    }

    /// Called by a seek after each step of the recording it plays. `false` when the
    /// world is not what the recording is known to come to here: a keyframe was put
    /// back into a game it does not hold all of. The keyframes are then off.
    pub(crate) fn keyframe_holds(&mut self) -> bool {
        if self.game.strayed {
            return true;
        }
        let step = self.steps();
        match self.frames.known(step) {
            Some(known) if known != self.game.checksum() => {
                self.keyframes_failed(step);
                false
            }
            _ => true,
        }
    }

    /// A seek has played the recording to where the game stands.
    pub(crate) fn keyframes_reached(&mut self) {
        let step = self.steps();
        if !self.game.strayed && self.frames.far.is_none_or(|(far, _)| far < step) {
            self.frames.far = Some((step, self.game.checksum()));
        }
    }

    fn keyframes_failed(&mut self, step: u64) {
        self.frames.drop_all();
        self.frames.off = true;
        self.frames.warned = Some(format!(
            "W0445 game.seek put the game back to a moment it kept and the game then went another way than it did the first time, by step {step}: a script keeps part of what the game is in a variable of its own (a `local` outside its functions), which no snapshot holds. Seeks load the game and play from step 0 for the rest of this session, as they did before, and are right. `game.restore` and `game.try` are wrong for this game until that value is kept in `state`; `frost test --restore` says the step."
        ));
    }

    /// Plays the recording aside in this session's own game by `play`, from the
    /// keyframe at or before `from`, and puts the game back as it stood: the world, the
    /// physics, the clock, the input, the saves and the scripts' state from a snapshot of
    /// now, and the logs of events and prints as they were. What `play` prints is held
    /// back. Only from a keyframe this session has proven while nothing could make it
    /// another game, or, with `prove`, one proven on the way as a seek back proves it
    /// (put back, played to the next moment whose world is known, the checksums
    /// compared): `None`, and nothing done, otherwise.
    pub(crate) fn aside_from_keyframe<T>(
        &mut self,
        from: u64,
        prove: bool,
        play: impl FnOnce(&mut Session) -> T,
    ) -> Option<(u64, T)> {
        if !(self.frames.proven || prove) || !self.keyframes_fit() || !self.source.unchanged() {
            return None;
        }
        let at = self.frames.kept.partition_point(|(known, _, _)| *known <= from).checked_sub(1)?;
        // The next moment after it whose world is known, to prove it by.
        let next = self.frames.kept.get(at + 1).map(|(step, checksum, _)| (*step, *checksum));
        let next = next.or(self.frames.far.filter(|(far, _)| *far > self.frames.kept[at].0));
        if !self.frames.proven && next.is_none() {
            return None;
        }
        let started = self.frames.kept[at].0;
        let (now, strayed) = (self.game.keep(), self.game.strayed);
        // Put back twice, the edits of the line of time the game is on are its own again.
        let edits = std::mem::take(&mut self.game.edits);
        let events = std::mem::take(&mut self.game.log);
        #[cfg(feature = "script")]
        let printed = std::mem::take(&mut self.game.printed);
        let mut failed = None;
        if let (false, Some((to, known))) = (self.frames.proven, next) {
            self.game.put_back(&self.frames.kept[at].2);
            let mut holds = true;
            quietly(|| {
                while holds && self.game.time.steps() < to {
                    holds = self.game.step(true, frost_profile::Run::Aside).is_ok();
                    self.game.sounds.asked.clear();
                }
            });
            match holds && self.game.checksum() == known {
                true => self.frames.proven = true,
                false => failed = Some(to),
            }
        }
        let done = failed.is_none().then(|| {
            self.game.put_back(&self.frames.kept[at].2);
            self.game.strayed = false;
            quietly(|| play(self))
        });
        self.game.put_back(&now);
        (self.game.strayed, self.game.edits, self.game.log) = (strayed, edits, events);
        #[cfg(feature = "script")]
        {
            self.game.printed = printed;
        }
        if let Some(to) = failed {
            self.keyframes_failed(to);
        }
        Some((started, done?))
    }

    /// Puts the game at the keyframe at or before `step`, in place of loading it.
    /// `Ok(false)` when there is none to use, or the first one used did not hold: the
    /// game is then to be loaded as it was before there were keyframes.
    pub(crate) fn back_by_keyframe(&mut self, step: u64) -> Result<bool, RemoteError> {
        if self.frames.kept.is_empty() || !self.keyframes_fit() {
            return Ok(false);
        }
        if !self.source.unchanged() {
            self.frames.drop_all();
            return Ok(false);
        }
        let at = self.frames.kept.partition_point(|(known, _, _)| *known <= step);
        let Some(at) = at.checked_sub(1) else { return Ok(false) };
        let from = self.frames.kept[at].0;
        if !self.frames.proven {
            // The next moment after it whose world is known.
            let next = self.frames.kept.get(at + 1).map(|(step, checksum, _)| (*step, *checksum));
            let Some((to, known)) = next.or(self.frames.far.filter(|(far, _)| *far > from)) else {
                return Ok(false);
            };
            self.game.put_back(&self.frames.kept[at].2);
            let mut holds = true;
            quietly(|| {
                while holds && self.game.time.steps() < to {
                    // Not a step of the session's: nothing of it is heard, shown or kept.
                    holds = self.game.step(true, frost_profile::Run::Aside).is_ok();
                    self.game.sounds.asked.clear();
                }
            });
            if !holds || self.game.checksum() != known {
                self.keyframes_failed(to);
                return Ok(false);
            }
            self.frames.proven = true;
        }
        self.game.put_back(&self.frames.kept[at].2);
        // It is where the recording alone brought it, and nothing else.
        self.game.strayed = false;
        self.game.cut_log(from);
        let asked = self.frames.sounds.iter().take_while(|(step, _)| *step <= from).cloned().collect();
        self.sound_again(asked);
        Ok(true)
    }
}
