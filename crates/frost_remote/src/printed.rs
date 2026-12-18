//! What the game said so far, for `log.since`: the lines its scripts printed, each with
//! the script file and line that printed it, and the warnings the game gives though it
//! runs.
//!
//! Scripts print to standard error, which a client of the protocol does not read. The
//! log keeps each line with the step it was printed in, and a client asks for those
//! since the step it last heard of, as it asks `events.since` for events.
//!
//! The log is of one line of time: loading the game again starts it empty. It holds at
//! most [`MOST`] lines and forgets the oldest steps first; `from` in the answer says
//! where it starts, so a client that asked for more than is kept can tell.

use std::collections::VecDeque;

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The most lines the log keeps.
pub(crate) const MOST: usize = 4096;

/// One line: a `print` of a script, or a warning.
struct Line {
    /// Its number among all the lines since the game was loaded, from 1.
    number: u64,
    /// How many steps had run when the step that made it ended.
    step: u64,
    warning: bool,
    file: Option<String>,
    line: Option<u32>,
    text: String,
}

/// Every line of the steps after `start`.
#[derive(Default)]
pub(crate) struct Log {
    start: u64,
    made: u64,
    lines: VecDeque<Line>,
    /// The warnings the game gave when last asked: one that is still given is not
    /// logged again.
    warned: Vec<String>,
}

impl Log {
    fn push(&mut self, step: u64, warning: bool, file: Option<String>, line: Option<u32>, text: String) {
        self.made += 1;
        self.lines.push_back(Line { number: self.made, step, warning, file, line, text });
        while self.lines.len() > MOST {
            // A step goes whole, so what the log has of a step is all of it so far.
            let Some(Line { step: oldest, .. }) = self.lines.pop_front() else { break };
            while self.lines.front().is_some_and(|line| line.step == oldest) {
                self.lines.pop_front();
            }
            self.start = oldest;
        }
    }

    /// Takes what scripts printed since the last call. `step` is how many steps have
    /// run, the one that is running counted.
    pub(crate) fn take(&mut self, printed: Vec<frost_script::Printed>, step: u64) {
        for printed in printed {
            self.push(step, false, printed.file, printed.line, printed.text);
        }
    }

    /// Forgets the lines of the steps after `step`: the game was put back there, and the
    /// steps played from there print theirs again.
    pub(crate) fn cut(&mut self, step: u64) {
        while self.lines.back().is_some_and(|line| line.step > step) {
            self.lines.pop_back();
        }
        self.made = self.lines.back().map_or(self.made.min(self.lines.len() as u64), |line| line.number);
    }

    /// Takes the warnings the game gives now: each that it did not give when last asked
    /// becomes a line.
    fn warn(&mut self, warnings: Vec<String>, step: u64) {
        for warning in &warnings {
            if !self.warned.contains(warning) {
                self.push(step, true, None, None, warning.clone());
            }
        }
        self.warned = warnings;
    }
}

pub(crate) fn log_since(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let (step, warnings) = (session.steps(), session.warnings());
    // A save that could not be read or written is a warning a client sees once, here.
    let unsaved = session.save_problems_to_log();
    let game = &mut session.game;
    game.note_prints();
    game.printed.warn(warnings, step);
    for problem in unsaved {
        game.printed.push(step, true, None, None, problem);
    }
    let log = &game.printed;
    // Step 0 has lines too, what the scripts print as they load: with no step asked
    // for, the answer is everything the log keeps.
    let asked = args.get("step").and_then(Value::as_u64);
    let after = args.get("after").and_then(Value::as_u64).unwrap_or_default();
    let from = asked.unwrap_or_default().max(log.start);
    let first = match asked {
        Some(_) => log.lines.partition_point(|line| line.step <= from),
        None => 0,
    };
    let lines: Vec<Value> = log
        .lines
        .range(first..)
        .filter(|line| line.number > after)
        .map(|line| {
            json!({
                "n": line.number,
                "step": line.step,
                "kind": if line.warning { "warning" } else { "print" },
                "file": line.file,
                "line": line.line,
                "text": line.text,
            })
        })
        .collect();
    Ok(json!({"step": step, "from": from, "made": log.made, "lines": lines}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_forgets_whole_steps_oldest_first_and_says_where_it_starts() {
        let mut log = Log::default();
        // Three lines a step: the cap falls inside a step.
        for step in 1..=(MOST as u64 / 3 + 10) {
            (0..3).for_each(|_| log.push(step, false, None, None, String::new()));
        }
        assert!(log.lines.len() <= MOST && log.lines.len() > MOST - 3);
        let first = log.lines.front().unwrap().step;
        assert_eq!(first, log.start + 1, "the step after the last one forgotten");
        assert_eq!(log.lines.iter().filter(|line| line.step == first).count(), 3, "and it is whole");
        assert_eq!(log.lines.back().unwrap().number, log.made);
        // A warning is a line once, however often it is given.
        let before = log.made;
        log.warn(vec!["W1".into()], 9);
        log.warn(vec!["W1".into(), "W2".into()], 9);
        assert_eq!(log.made, before + 2);
    }
}
