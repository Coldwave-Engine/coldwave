//! Who wrote a value two peers' worlds differ in: the game played again, aside, from
//! the last moment the peers agreed on, with the world keeping its writers, on the
//! confirmed inputs of the steps between; then blame.value says who wrote it last.

use serde_json::{json, Value};

use super::rollback::{tamper, Rollback};
use crate::session::Session;

/// blame.value's `writer` of `part` (`Component.field`) of `thing` after `step`, as this
/// peer played it: a script's file, line and function, a system, or a client (what
/// `net.desync` wrote). `None` when it cannot be said: no moment kept before the step,
/// a part that is no field, or the game not loading again.
pub(crate) fn written(
    session: &Session,
    rollback: &Rollback,
    step: u64,
    part: &str,
    thing: &str,
) -> Option<Value> {
    let (component, field) = part.split_once('.')?;
    let (from, kept, inputs) = rollback.before(step)?;
    let mut aside = Session::load(&session.path).ok()?;
    aside.game.put_back(kept);
    aside.game.world.track(true);
    aside.game.tracked_since = Some(from);
    aside.game.world.writing_step(from as u32);
    aside.blame = true;
    for (k, (frame, words)) in inputs.into_iter().enumerate() {
        aside.game.activity.network(words);
        aside.game.input = frame.clone();
        aside.step().ok()?;
        if let Some((_, what)) = rollback.tampered().filter(|(at, _)| *at == from + k as u64 + 1) {
            tamper(&mut aside.game.world, what);
        }
    }
    let Value::Object(params) = json!({"entity": thing, "component": component, "field": field}) else {
        return None;
    };
    let answer = crate::catalogue::find("blame.value")?.within(&mut aside, &params).ok()?;
    Some(answer["writer"].clone())
}
