//! Since when a nil a script indexed, called or gave to an operator has been nil, and
//! which line last wrote it, where the engine can know it: a field of the failing
//! script's `state` (`state.boss`, `state.a.b`), which the world keeps at the end of
//! every step. The game's own input so far (what `input.history` answers: its recording,
//! live input, or both) is played again aside, from step 0 to the step before the one
//! that failed, and the field read at each step's end: it has been nil since the step
//! after the last one it was there (0 when it never was).
//!
//! The line that wrote it is found in that step, `since`, with the script debugger (so
//! only in a program that has one): the input is played aside once more to the step
//! before, and that one step is run a line at a time, the field read from the stopped
//! script before each line. The last line after which a field that was there is there
//! no longer is the line that wrote it (`last_written`: its file, its line and the
//! step). It is left null when no line is seen to: the field never was there (`since`
//! 0), a script's `on_scene` or top level let it go (they do not stop), a game with a
//! script that is not Luau, or a step of more than [`MOST_LINES`] lines.
//!
//! What it cannot know, and leaves null: a local, a global, a field of a table that is
//! not `state`, an element of `state` named by a variable (`state.foes[i]`), and any
//! nil in a game that input alone does not make again (a client's write, a script
//! reloaded, a tuning value set, another seed). A thing a `find(name)` no longer finds
//! is `blame.gone`'s to say.

use frost_core::{Data, DataKey};
use frost_script::ScriptError;

use crate::error::RemoteError;
use crate::keyframes::quietly;
use crate::session::Session;

/// The keys of a field of `state` written as plain names: `state.a.b` is `["a", "b"]`.
fn keys(name: &str) -> Option<Vec<&str>> {
    let keys: Vec<&str> = name.strip_prefix("state.")?.split('.').map(str::trim).collect();
    let plain = |key: &&str| {
        key.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && key.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
    };
    keys.iter().all(plain).then_some(keys)
}

/// Whether the field is there (not nil) in a script's kept `state`.
fn there(state: Option<&Data>, keys: &[&str]) -> bool {
    let mut at = state;
    for key in keys {
        let Some(Data::Table(entries)) = at else { return false };
        at = entries
            .iter()
            .find(|(known, _)| matches!(known, DataKey::Text(text) if text == *key))
            .map(|(_, value)| value);
    }
    at.is_some()
}

/// Says in `error` since which step the nil it names has been nil, where that can be
/// known (see the top of this file); the error is returned either way.
pub(crate) fn since(session: &Session, mut error: RemoteError) -> RemoteError {
    let RemoteError::Script(ScriptError::Runtime { script, fault: Some(fault), .. }) = &mut error else {
        return error;
    };
    let Some(nil) = fault.nil.as_mut() else { return error };
    let Some(keys) = keys(&nil.name) else { return error };
    let failed = session.steps();
    let game = &session.game;
    if failed == 0 || !game.edits.is_empty() || !game.code.is_empty() || !session.tuned().is_empty() {
        return error;
    }
    let Ok(mut aside) = session.aside(false) else { return error };
    let input = std::path::Path::new("input.history");
    if aside.seed() != session.seed() || aside.play_recording(input, &session.recording()).is_err() {
        return error;
    }
    let mut last = None;
    let played = quietly(|| -> Result<(), RemoteError> {
        while aside.steps() < failed - 1 {
            aside.step_recorded()?;
            if there(aside.world().state(script), &keys) {
                last = Some(aside.steps());
            }
        }
        Ok(())
    });
    if played.is_ok() {
        let since = last.map_or(0, |last| last + 1);
        nil.since = Some(since);
        #[cfg(feature = "debug")]
        if since > 0 {
            let script = script.clone();
            nil.last_written = quietly(|| writer(session, &script, &keys, since));
        }
    }
    error
}

/// The most lines of one step the search for a writer runs: a step of more is left
/// unanswered.
#[cfg(feature = "debug")]
const MOST_LINES: usize = 100_000;

/// The line of step `step` that left the field `keys` of `script`'s state nil: see the
/// top of this file. `None` when no line is seen to.
#[cfg(feature = "debug")]
fn writer(session: &Session, script: &str, keys: &[&str], step: u64) -> Option<frost_script::Wrote> {
    use frost_script::StepKind;
    if session.scripts().iter().any(|name| !name.ends_with(".luau")) {
        return None;
    }
    let mut aside = session.aside(false).ok()?;
    aside.play_recording(std::path::Path::new("input.history"), &session.recording()).ok()?;
    while aside.steps() < step - 1 {
        aside.step_recorded().ok()?;
    }
    // Whether the field is there, asked of the script where it stands: its `state` is
    // kept in the world only when its step ends.
    let quoted: Vec<String> = keys.iter().map(|key| format!("\"{key}\"")).collect();
    let there = format!(
        "(function() local at = state for _, key in {{ {} }} do if type(at) ~= \"table\" then return false end at = at[key] end return at ~= nil end)()",
        quoted.join(", ")
    );
    let host = aside.game.scripts.host_mut();
    host.attach().ok()?;
    host.stop_on_errors(false);
    host.pause();
    // The step may fail (it is the failing step when the field went in it): what was
    // seen before it failed stands.
    let _ = aside.step_recorded();
    let (mut was, mut at, mut wrote) = (None, None, None);
    let mut lines = 0;
    while aside.game.held() {
        lines += 1;
        if lines > MOST_LINES {
            return None;
        }
        let host = aside.game.scripts.host();
        let stop = host.paused()?;
        if host.paused_script().as_deref() == Some(script) {
            let outermost = host.stack().len().checked_sub(1)?;
            let now = aside.game.evaluate(outermost, &there).ok()?.text == "true";
            if was == Some(true) && !now {
                wrote = at.clone();
            }
            (was, at) = (Some(now), Some((stop.file, stop.line)));
        }
        let _ = aside.game.resume(Some(StepKind::Into));
    }
    if was == Some(true) && !self::there(aside.world().state(script), keys) {
        wrote = at;
    }
    wrote.map(|(file, line)| frost_script::Wrote { file, line, step })
}
