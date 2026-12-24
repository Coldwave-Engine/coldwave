//! What a session does for the script debugger: it keeps what the debugger was asked
//! for across a reset, refuses what cannot be done while a script is stopped part way
//! through a step, holds a reload that arrives then until the step is over, and
//! finishes that step when the script goes on.
//!
//! The debugger itself is in `frost_script` and is there only with the `debug` feature,
//! which tools have and a shipped game does not. Without it nothing here stops anything.

use std::path::Path;
use std::time::SystemTime;

use super::Session;
use crate::error::RemoteError;
use crate::game::{Carried, Game};

/// A reload that arrived while a script was stopped: the script, and the new source a
/// command gave or the file that was saved, which is read when the reload is made.
#[cfg(feature = "debug")]
struct Waiting {
    script: String,
    source: Option<String>,
    file: Option<(std::path::PathBuf, SystemTime)>,
}

/// What the debugger was asked for. The session keeps it because a reset builds the
/// scripts' machine anew, with no debugger and no breakpoints.
#[derive(Default)]
pub(super) struct Armed {
    #[cfg(feature = "debug")]
    attached: bool,
    /// The lines asked for, by file.
    #[cfg(feature = "debug")]
    breakpoints: Vec<(String, Vec<u32>)>,
    /// Whether an error a script raises goes by without a stop.
    #[cfg(feature = "debug")]
    passes: bool,
    /// How many times a script has stopped.
    #[cfg(feature = "debug")]
    stops: u64,
    /// The engine is replaying the game to a step: nothing stops in a replay.
    #[cfg(feature = "debug")]
    replaying: bool,
    /// The reloads that wait for the stopped step to end, in the order they came.
    #[cfg(feature = "debug")]
    waiting: Vec<Waiting>,
}

#[cfg(feature = "debug")]
impl Armed {
    /// Gives a game's scripts the breakpoints and the error switch the session holds,
    /// or none of either while the game is replayed.
    fn arm(&self, host: &mut frost_script::ScriptHost) {
        host.stop_on_errors(!self.passes && !self.replaying);
        for (file, lines) in &self.breakpoints {
            host.set_breakpoints(file, if self.replaying { &[] } else { lines });
        }
    }
}

impl Session {
    /// Whether the debugger holds a script stopped part way through a step. The game
    /// does not step until the script goes on; it can be read and drawn as it stands.
    /// Always false in a program built without the debugger.
    pub fn stopped(&self) -> bool {
        #[cfg(feature = "debug")]
        return self.game.held();
        #[cfg(not(feature = "debug"))]
        false
    }

    /// Refuses `what`, named as a command names it, while a script is stopped.
    pub(crate) fn running(&self, what: &'static str) -> Result<(), RemoteError> {
        #[cfg(feature = "debug")]
        if let Some(stop) = self.stop().filter(|_| self.game.held()) {
            return Err(RemoteError::Stopped { what, file: stop.file, line: stop.line });
        }
        let _ = what;
        Ok(())
    }

    /// Holds a reload of `script` until the stopped step is over, when a script is
    /// stopped, and says whether it did. A later reload of the same script takes the
    /// place of one that waits.
    pub(crate) fn defer(
        &mut self,
        script: &str,
        source: Option<&str>,
        file: Option<(&Path, SystemTime)>,
    ) -> bool {
        #[cfg(feature = "debug")]
        if self.stopped() {
            self.debug.waiting.retain(|waiting| waiting.script != script);
            self.debug.waiting.push(Waiting {
                script: script.to_owned(),
                source: source.map(str::to_owned),
                file: file.map(|(file, saved)| (file.to_owned(), saved)),
            });
            return true;
        }
        let _ = (script, source, file);
        false
    }

    /// The scripts whose reload waits for the stopped step to end, in the order asked.
    pub fn waiting_reloads(&self) -> Vec<&str> {
        #[cfg(feature = "debug")]
        return self.debug.waiting.iter().map(|waiting| waiting.script.as_str()).collect();
        #[cfg(not(feature = "debug"))]
        Vec::new()
    }

    /// Whether a script debugger is attached to the game.
    #[cfg(feature = "protocol")]
    pub(crate) fn debugger_attached(&self) -> bool {
        #[cfg(feature = "debug")]
        return self.debug.attached;
        #[cfg(not(feature = "debug"))]
        false
    }

    /// Says that the steps from now on are the engine's replay of the game (`true`),
    /// in which a debugger stops at no breakpoint and no error, or that the replay is
    /// over and it stops again where it was asked to.
    pub(super) fn replaying(&mut self, replaying: bool) {
        #[cfg(feature = "debug")]
        if self.debug.attached {
            self.debug.replaying = replaying;
            self.debug.arm(self.game.scripts.host_mut());
        }
        let _ = replaying;
    }

    /// Loads the game from its files, as a reset does: with the debugger attached from
    /// before the first script and its breakpoints set, when the session has one. A
    /// reload that waited on the old game is forgotten: the new one is the files.
    /// It starts from the saves in `start` when they are given.
    pub(crate) fn load_game(
        &mut self,
        seed: Option<u64>,
        start: Option<std::rc::Rc<crate::saves::Store>>,
    ) -> Result<Game, RemoteError> {
        self.load_game_at(seed, start, None)
    }

    /// [`Session::load_game`], starting in the scene `scene` in place of the project's.
    pub(crate) fn load_game_at(
        &mut self,
        seed: Option<u64>,
        start: Option<std::rc::Rc<crate::saves::Store>>,
        scene: Option<&str>,
    ) -> Result<Game, RemoteError> {
        // The files are read anew; if they do not load, the game that stays is no longer
        // known to be what they say.
        self.source.forget_reads();
        #[cfg(feature = "protocol")]
        self.frames.drop_all();
        // What a tool set of the project's tuning stays set in the game loaded again.
        let tuned = self.game.tuning.set_values();
        let carried = Carried {
            start,
            scene,
            shown: self.shown,
            tuned: &tuned,
            safe: self.safe_override,
            before: self.source.unchanging().then_some(&self.game),
            ..Carried::default()
        };
        #[cfg(feature = "debug")]
        if self.debug.attached {
            let mut game =
                Game::load_from(&self.path, &self.source, seed, self.size, self.blame, carried, true)?;
            game.scripts.host_mut().stop_on_errors(!self.debug.passes);
            for (file, lines) in &self.debug.breakpoints {
                game.scripts.host_mut().set_breakpoints(file, lines);
            }
            self.debug.waiting.clear();
            self.debug.arm(game.scripts.host_mut());
            #[cfg(feature = "timings")]
            let game = self.timings_kept(game);
            return Ok(game);
        }
        let game = Game::load_from(&self.path, &self.source, seed, self.size, self.blame, carried, false)?;
        #[cfg(feature = "timings")]
        let game = self.timings_kept(game);
        #[cfg(feature = "debug")]
        self.debug.waiting.clear();
        #[cfg(not(feature = "debug"))]
        let _ = &self.debug;
        Ok(game)
    }
}

#[cfg(feature = "debug")]
impl Session {
    /// Attaches the debugger. It stays attached across a reset, with its breakpoints.
    ///
    /// Attaching never changes how the game goes on. A game that nothing has moved yet
    /// is loaded again with the debugger there from the start, so every script is
    /// compiled with the names of its locals. In a game that has run, the code that is
    /// loaded runs on as it is and shows no local names until it is loaded again (a
    /// reload, a reset); `recompile` asks for that now, as a reload of every script.
    ///
    /// `errors` says whether a script stops where it raises an error; `None` leaves it
    /// as it was, which is to stop when the debugger is first attached.
    pub(crate) fn debug_attach(&mut self, recompile: bool, errors: Option<bool>) -> Result<(), RemoteError> {
        if !self.debug.attached {
            self.debug.passes = false;
        }
        if let Some(stop) = errors {
            self.debug.passes = !stop;
        }
        self.attach()?;
        self.game.scripts.host_mut().stop_on_errors(!self.debug.passes);
        if recompile {
            self.recompile();
        }
        Ok(())
    }

    /// Whether a script stops where it raises an error.
    pub(crate) fn stops_on_errors(&self) -> bool {
        !self.debug.passes
    }

    /// How many times a script has stopped.
    pub(crate) fn stops(&self) -> u64 {
        self.debug.stops
    }

    /// Counts a stop, after whatever may have run the scripts.
    pub(super) fn count_stop(&mut self) {
        self.debug.stops += u64::from(self.game.held());
    }

    fn attach(&mut self) -> Result<(), RemoteError> {
        if !self.debug.attached {
            self.debug.attached = true;
            if self.steps() == 0 && !self.game.strayed {
                // What is held is the client's, not the files': it stays held.
                let input = self.game.input.clone();
                if self.reset().is_ok() {
                    self.game.input = input;
                    return Ok(());
                }
            }
            self.game.scripts.debug_csharp()?;
            if let Err(error) = self.game.scripts.host_mut().attach() {
                self.debug.attached = false;
                return Err(RemoteError::Script(error));
            }
        }
        Ok(())
    }

    /// Compiles again the scripts that are not compiled as scripts are now: a reload
    /// of each, which another run of the recording would not make.
    fn recompile(&mut self) {
        let host = self.game.scripts.host_mut();
        if host.named() != host.attached() {
            host.recompile();
            self.game.strayed = true;
            #[cfg(feature = "protocol")]
            self.frames.drop_all();
        }
    }

    /// Whether the debugger is attached.
    pub(crate) fn debugged(&self) -> bool {
        self.debug.attached
    }

    /// Detaches the debugger and forgets its breakpoints. A script that is stopped runs
    /// to the end of its step first, and what that step fails with is returned; the
    /// debugger is detached either way. The scripts run on as they are compiled, and
    /// are compiled as a shipped game's when they are next loaded; `recompile` asks
    /// for that now, as a reload of every script.
    pub(crate) fn debug_detach(&mut self, recompile: bool) -> Result<(), RemoteError> {
        self.debug.attached = false;
        self.debug.breakpoints.clear();
        self.game.scripts.host_mut().detach();
        let mut finished = Ok(());
        // A script stopped where it raised an error is held once more, to fail.
        while self.game.held() {
            finished = self.game.resume(None);
        }
        self.hear();
        self.reload_waiting();
        if recompile {
            self.recompile();
        }
        finished
    }

    /// Makes `lines` the breakpoints of `file`. Each line asked for comes back with the
    /// line its breakpoint is on, or `None` when it could not be set.
    pub(crate) fn set_breakpoints(&mut self, file: &str, lines: &[u32]) -> Vec<(u32, Option<u32>)> {
        self.debug.breakpoints.retain(|(known, _)| known != file);
        if !lines.is_empty() {
            self.debug.breakpoints.push((file.to_owned(), lines.to_vec()));
        }
        self.game.scripts.host_mut().set_breakpoints(file, lines)
    }

    /// Asks the scripts to stop at the first line that runs next.
    pub(crate) fn debug_pause(&mut self) {
        self.game.scripts.host_mut().pause();
    }

    /// Where a script stands, while one is stopped.
    pub(crate) fn stop(&self) -> Option<frost_script::Stop> {
        self.game.scripts.host().paused()
    }

    /// Lets the stopped script go on, to the next breakpoint or as far as `kind` says,
    /// and when the scripts are done runs the rest of the step, and then the reloads
    /// that waited for it. Returns what the step fails with; `Ok` too when a script
    /// stopped again.
    pub(crate) fn debug_resume(&mut self, kind: Option<frost_script::StepKind>) -> Result<(), RemoteError> {
        let result = self.game.resume(kind);
        self.count_stop();
        self.hear();
        self.reload_waiting();
        result
    }

    /// Makes the reloads that waited, once no script is stopped. How each went is in
    /// [`Session::reloads`], as for any reload; breakpoints are set in the new code.
    fn reload_waiting(&mut self) {
        if self.stopped() {
            return;
        }
        let before = self.reloads_made();
        for waiting in std::mem::take(&mut self.debug.waiting) {
            let _ = match (waiting.source, waiting.file) {
                (Some(source), _) => self.reload(&waiting.script, &source),
                (None, Some((file, saved))) => self.reload_file(&file, saved),
                (None, None) => Ok(()),
            };
        }
        self.waited_since(before);
    }

    /// The scripts' host, to read the stopped script's stack and values from.
    pub(crate) fn debug_host(&self) -> &frost_script::ScriptHost {
        self.game.scripts.host()
    }

    /// Runs `text` as Luau where the stopped script stands, in the function `frame`.
    pub(crate) fn debug_evaluate(
        &mut self,
        frame: usize,
        text: &str,
    ) -> Result<frost_script::DebugVariable, RemoteError> {
        let result = self.game.evaluate(frame, text);
        // What it changed is the client's doing, not the recording's.
        self.game.edited();
        result
    }
}
