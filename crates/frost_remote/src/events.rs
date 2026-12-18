//! The events of the steps so far, for `events.since`.
//!
//! `events.read` answers for the last step only, so a client that runs sixty steps in
//! one request, or a whole try, would have to stop after each to hear what was sent. The
//! log keeps every step's events with the step that sent them, and a client asks for
//! those since the step it last heard of.
//!
//! The log is of one line of time. Loading the game again starts it empty at step 0, and
//! putting a snapshot back starts it empty at the snapshot's step: what was sent on the
//! way to that moment was sent in some other future. It holds at most [`MOST`] events and
//! forgets the oldest steps first; `from` in the answer says where it starts, so a client
//! that asked for more than is kept can tell. Each event has a number, `n`, counted from 1
//! on its line of time; `made` is the newest's, and `after` asks for those past a number,
//! as `log.since` does for lines.

use frost_core::{Event, World};
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::commands::event_value;
use crate::error::RemoteError;
use crate::session::Session;

/// The most events the log keeps.
pub(crate) const MOST: usize = 65_536;

/// Every event of the steps after `start`, each with the step count once its step had run.
#[derive(Default)]
pub(crate) struct Log {
    start: u64,
    events: std::collections::VecDeque<(u64, Event)>,
    /// How many events this line of time has sent: the `n` of the newest.
    made: u64,
    /// Where the steps' input went that the game keeps nowhere else, for `blame.input`:
    /// of the same line of time, so it is started again, kept aside and put back with it.
    pub(crate) went: crate::went::Went,
}

impl Log {
    /// Takes the events the step that just ran sent. `step` is how many steps have run.
    pub(crate) fn take(&mut self, world: &World, step: u64) {
        self.events.extend(world.new_events().iter().map(|event| (step, event.clone())));
        self.made += world.new_events().len() as u64;
        while self.events.len() > MOST {
            // A step goes whole, so what the log has of a step is all of it.
            let Some((oldest, _)) = self.events.pop_front() else { break };
            while self.events.front().is_some_and(|(step, _)| *step == oldest) {
                self.events.pop_front();
            }
            self.start = oldest;
        }
    }

    /// The events the step that came to `step` sent, while the log keeps them.
    pub(crate) fn of_step(&self, step: u64) -> impl Iterator<Item = &Event> {
        let first = self.events.partition_point(|(at, _)| *at < step);
        self.events.range(first..).take_while(move |(at, _)| *at == step).map(|(_, event)| event)
    }

    /// Starts the log again, empty, in a game that stands at `step`.
    pub(crate) fn restart(&mut self, step: u64) {
        self.events.clear();
        self.start = step;
        self.made = 0;
        self.went.restart(step);
    }
}

pub(crate) fn events_since(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let to = args.get("to").and_then(Value::as_u64);
    // Another of the game's runs, or the game as `frost test --write` kept it, played aside
    // on its own recording to the step asked: the game being served is not touched.
    let Some(witness) = crate::accepted::witness(session, "events.since", args)? else {
        return Ok(listed(session, args, to));
    };
    let mut aside = witness.session;
    let until = to.unwrap_or(session.steps()).min(crate::commands::MAX_STEPS);
    crate::keyframes::quietly(|| -> Result<(), RemoteError> {
        while aside.steps() < until {
            aside.step_recorded()?;
        }
        Ok(())
    })?;
    let mut answer = listed(&aside, args, Some(until));
    answer["step"] = json!(session.steps());
    answer["against"] = json!(witness.accepted.then_some("accepted"));
    answer["run"] = json!(witness.run);
    Ok(answer)
}

/// The events of `session`'s log after the step and the number asked, to step `to`.
fn listed(session: &Session, args: &Args, to: Option<u64>) -> Value {
    let (world, log) = (session.world(), &session.game.log);
    let asked = args.get("step").and_then(Value::as_u64).unwrap_or_default();
    let after = args.get("after").and_then(Value::as_u64).unwrap_or_default();
    let only = args.get("name").and_then(Value::as_str);
    let from = asked.max(log.start);
    // The newest is number `made`, and those kept are the last of them.
    let before = log.made - log.events.len() as u64;
    let first = log.events.partition_point(|(step, _)| *step <= from);
    let first = first.max(after.saturating_sub(before) as usize);
    let events: Vec<Value> = (first..log.events.len())
        .map(|at| (at, &log.events[at]))
        .filter(|(_, (step, _))| to.is_none_or(|to| *step <= to))
        .filter(|(_, (_, event))| only.is_none_or(|only| only == world.event_name(event.id)))
        .map(|(at, (step, event))| {
            let mut value = event_value(world, event);
            value["step"] = json!(step);
            value["n"] = json!(before + at as u64 + 1);
            value
        })
        .collect();
    json!({"step": session.steps(), "from": from, "made": log.made, "events": events, "against": null, "run": null})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_forgets_whole_steps_oldest_first_and_says_where_it_starts() {
        let mut world = World::new();
        let ping = world.declare_event("ping");
        let mut log = Log::default();
        // Three events a step: the cap falls inside a step.
        for step in 1..=(MOST as u64 / 3 + 10) {
            world.clear_events();
            (0..3).for_each(|_| world.send(ping, None, None));
            log.take(&world, step);
        }
        assert!(log.events.len() <= MOST && log.events.len() > MOST - 3);
        let (first, _) = log.events.front().unwrap();
        assert_eq!(*first, log.start + 1, "the step after the last one forgotten");
        assert_eq!(log.events.iter().filter(|(step, _)| step == first).count(), 3, "and it is whole");
        assert_eq!(log.made, 3 * (MOST as u64 / 3 + 10), "counted whether kept or not");
        log.restart(7);
        assert_eq!((log.start, log.events.len(), log.made), (7, 0, 0));
    }
}
