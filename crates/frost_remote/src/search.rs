//! The commands a search over a game's futures is made of: keep a moment, go back to
//! it, let go of it, and try a stretch of input from it in one call. What a snapshot holds is said at the top of `snapshot.rs`; the
//! declarations are in `catalogue.rs`.

use frost_core::{ActionId, PlayerId};
use serde_json::{json, Map, Value};

use crate::catalogue::{find, Args, Command};
use crate::commands::{clock, MAX_STEPS};
use crate::error::RemoteError;
use crate::goal::Goal;
use crate::session::Session;

pub(crate) fn game_snapshot(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let (id, bytes) = session.snapshot()?;
    let mut taken = clock(session);
    taken["id"] = json!(id);
    taken["bytes"] = json!(bytes);
    Ok(taken)
}

pub(crate) fn game_restore(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let id = args.get("id").and_then(Value::as_u64).unwrap_or_default();
    // With `again`, the game as it is now, to come back to when a change is refused.
    let now = args.get("again").and_then(Value::as_bool).unwrap_or_default().then(|| {
        let game = &mut session.game;
        (game.keep(), game.strayed, game.edits.clone(), std::mem::take(&mut game.log))
    });
    // And what was heard as it is now, which the restore puts back with the game.
    let heard = now.is_some().then(|| session.heard_kept());
    let told = match session.restore_told(id) {
        Ok(told) => told,
        Err(error) => {
            if let Some((_, _, _, log)) = now {
                session.game.log = log;
            }
            return Err(error);
        }
    };
    let mut again = 0;
    if let Some((kept, strayed, edits, log)) = now {
        match crate::edits::again(session, &told.undone) {
            Ok(made) => again = made,
            Err(refused) => {
                session.game.put_back(&kept);
                if let Some(heard) = &heard {
                    session.heard_put_back(heard);
                }
                (session.game.strayed, session.game.edits, session.game.log) = (strayed, edits, log);
                return Err(refused);
            }
        }
    }
    let mut answer = clock(session);
    answer["edits_after"] = json!(told.edits_after);
    answer["code_changed"] = json!(told.code_changed);
    answer["changes"] = crate::edits::told(session, &told.undone);
    answer["again"] = json!(again);
    Ok(answer)
}

pub(crate) fn game_forget(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    session.forget(args.get("id").and_then(Value::as_u64))?;
    let (kept, bytes) = session.snapshots();
    Ok(json!({"kept": kept, "bytes": bytes}))
}

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "game.try".to_owned(), problem }
}

/// One stretch of one player's input: how many steps, and what is held for them.
type Stretch = (u64, Vec<(ActionId, f32)>);

/// The `inputs` of a try, as each player's stretches in order, and how many steps the
/// longest player's come to.
fn stretches(session: &Session, inputs: &[Value]) -> Result<(Vec<Vec<Stretch>>, u64), RemoteError> {
    let mut players: Vec<Vec<Stretch>> = vec![Vec::new(); usize::from(session.players())];
    for (at, stretch) in inputs.iter().enumerate() {
        let (mut steps, mut player, mut held) = (None, 0, Vec::new());
        for (key, value) in stretch.as_object().into_iter().flatten() {
            match key.as_str() {
                "steps" => steps = value.as_u64(),
                "player" => {
                    player =
                        value.as_u64().filter(|player| *player < players.len() as u64).ok_or_else(|| {
                            bad(format!(
                                "inputs[{at}].player is {value}, but the game's players are 0 to {}.",
                                players.len() - 1
                            ))
                        })?;
                }
                name => {
                    let action = session.action(name).ok_or_else(|| RemoteError::UnknownName {
                        what: "input action",
                        name: name.to_owned(),
                        known: session.actions().to_vec(),
                    })?;
                    let number = value.as_f64().filter(|value| (-1.0..=1.0).contains(value)).ok_or_else(|| {
                        bad(format!("inputs[{at}].{name} is {value}, but an input value is a number from -1 to 1: an axis, or 1 for a held button."))
                    })?;
                    held.push((action, number as f32));
                }
            }
        }
        let steps = steps.ok_or_else(|| {
            bad(format!("inputs[{at}] has no \"steps\": a whole number of steps, 0 or more, as in {{\"steps\": 30, \"jump\": 1}}."))
        })?;
        players[player as usize].push((steps, held));
    }
    let longest = players.iter().map(|player| player.iter().map(|(steps, _)| steps).sum::<u64>()).max();
    let longest = longest.unwrap_or_default();
    match longest > MAX_STEPS {
        true => {
            Err(bad(format!("\"inputs\" come to {longest} steps, but one try plays at most {MAX_STEPS}.")))
        }
        false => Ok((players, longest)),
    }
}

/// One read of a try: the command, and its parameters.
type Read = (&'static Command, Map<String, Value>);

/// The `read` of a try: each command with its parameters, checked as if sent alone.
fn reads(asked: &[Value]) -> Result<Vec<Read>, RemoteError> {
    let shape = "Each read is {command, params}: a read-only command and its parameters, as in {\"command\": \"world.get\", \"params\": {\"entity\": \"hero\"}}.";
    let mut found = Vec::new();
    for (at, read) in asked.iter().enumerate() {
        let name = read.get("command").and_then(Value::as_str);
        let params = read.get("params").map_or(Some(Map::new()), |params| params.as_object().cloned());
        let rest =
            read.as_object().is_some_and(|read| read.keys().all(|key| key == "command" || key == "params"));
        let (Some(name), Some(params), true) = (name, params, rest) else {
            return Err(bad(format!("read[{at}] is {read}. {shape}")));
        };
        let command = find(name).ok_or_else(|| RemoteError::UnknownCommand { name: name.to_owned() })?;
        if !command.read_only {
            return Err(bad(format!("read[{at}] is {name}, which changes the game. {shape}")));
        }
        command.check(&params)?;
        found.push((command, params));
    }
    Ok(found)
}

pub(crate) fn game_try(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let list = |name: &str| args.get(name).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    // Everything that can be refused without the game is, before the game is touched.
    let (players, steps) = stretches(session, list("inputs"))?;
    let reads = reads(list("read"))?;
    let keep = match args.get("keep") {
        None => false,
        Some(Value::Bool(keep)) => *keep,
        Some(other) => return Err(bad(format!("\"keep\" is {other}, but must be true or false."))),
    };
    session.running("game.try")?;
    let from = args.get("from").and_then(Value::as_u64);
    if let Some(from) = from {
        session.restore(from)?;
    }
    // A goal names what the game at `from` has: its entities, its scenes.
    let until = args.get("until").map(|given| Goal::read(&session.game, ("game.try", "until"), given));
    let goal = until.transpose()?;
    // A try from a kept moment is a search's: a profile keeps none of its steps.
    let run = if from.is_some() { frost_profile::Run::Aside } else { frost_profile::Run::Played };
    let reached = session.run_as(run, |session| play(session, &players, steps, goal.as_ref()))?;

    let mut answers = Vec::with_capacity(reads.len());
    for (command, params) in &reads {
        answers.push(json!({"command": command.name, "result": command.read(session, params)?}));
    }
    let mut tried = clock(session);
    tried["reached"] = json!(reached);
    // A goal not reached says where it stood: a field that never moved is told apart from
    // one that came close.
    if let Some(goal) = goal.as_ref().filter(|_| !reached) {
        tried["at_end"] = goal.now(&session.game).unwrap_or(Value::Null);
    }
    tried["reads"] = json!(answers);
    // Only a kept end has an id: a try's answer names no snapshot it did not keep.
    if keep {
        tried["id"] = json!(session.snapshot()?.0);
    }
    Ok(tried)
}

/// `frame.capture {from, inputs, steps}`: `draw` on the game a `game.try` of `inputs`
/// from the snapshot `from` would leave, for `steps` steps (the inputs' length when not
/// given; each player at rest past their own), played aside: the game is put back as it
/// stood after, and the snapshot stays kept. Refused when the game has had a change since
/// the snapshot that playing the inputs again does not make, inside the stretch: a
/// client's change of it, or a script's code swapped.
pub(crate) fn capture_from<T>(
    session: &mut Session,
    args: &Args,
    draw: impl FnOnce(&mut Session) -> Result<T, RemoteError>,
) -> Result<T, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "frame.capture".into(), problem };
    let id = args.get("from").and_then(Value::as_u64).ok_or_else(|| {
        bad(format!(
            "\"from\" is {}, and it is a snapshot's id, as game.snapshot answers it.",
            args.get("from").unwrap_or(&Value::Null)
        ))
    })?;
    let list = args.get("inputs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let (players, longest) = stretches(session, list).map_err(|error| match error {
        RemoteError::BadParams { problem, .. } => bad(problem),
        other => other,
    })?;
    let steps = match args.get("steps") {
        None => longest,
        Some(asked) => asked.as_u64().filter(|steps| *steps <= MAX_STEPS).ok_or_else(|| {
            bad(format!("\"steps\" is {asked}, but must be a whole number of steps from 0 to {MAX_STEPS}."))
        })?,
    };
    session.running("frame.capture")?;
    let since = session.since_snapshot(id)?;
    let (from, to) = (since.step, since.step + steps);
    let stretch = format!("the stretch from step {from} to {to}");
    let not_made = "playing its inputs again does not make it, so the picture would not be the run's: draw a stretch that ends before it, or from a snapshot taken after it";
    if let Some((step, made)) = since.edits.iter().find(|(step, _)| (from..to).contains(step)) {
        return Err(bad(format!(
            "a change of the game at step {step} ({made}) lies in {stretch}, and {not_made}."
        )));
    }
    if let Some((script, step)) = since.swapped.first() {
        return Err(bad(format!("the code of {script} was swapped at step {step}, after the snapshot at step {from}, so {stretch} would run its new code: the picture would not be the run's. Draw from a snapshot taken after the swap.")));
    }
    session.aside_from_snapshot(id, |session| {
        session.run_as(frost_profile::Run::Aside, |session| {
            step_through(session, &players, steps, None, true)
        })?;
        draw(session)
    })?
}

/// Plays each player's stretches for `steps` steps, or until the goal is met: whether it was.
fn play(
    session: &mut Session,
    players: &[Vec<Stretch>],
    steps: u64,
    goal: Option<&Goal>,
) -> Result<bool, RemoteError> {
    step_through(session, players, steps, goal, false)
}

/// [`play`], and `aside` steps only the game: no save is written to the session's place, no
/// sound is heard and nothing of the session counts the steps, as in a replay aside.
fn step_through(
    session: &mut Session,
    players: &[Vec<Stretch>],
    steps: u64,
    goal: Option<&Goal>,
    aside: bool,
) -> Result<bool, RemoteError> {
    // Where each player is in their stretches: which one, and how many steps into it.
    let mut at = vec![(0, 0); players.len()];
    let mut reached = false;
    for _ in 0..steps {
        session.game.input.rest();
        for (player, stretches) in players.iter().enumerate() {
            let (stretch, done) = &mut at[player];
            while stretches.get(*stretch).is_some_and(|(steps, _)| *done >= *steps) {
                (*stretch, *done) = (*stretch + 1, 0);
            }
            let Some((_, held)) = stretches.get(*stretch) else { continue };
            *done += 1;
            for (action, value) in held {
                session.set_input(PlayerId(player as u8), *action, *value);
            }
        }
        if aside {
            session.game.strayed = true;
            session.game.step(false, frost_profile::Run::Aside)?;
            session.game.sounds.asked.clear();
            continue;
        }
        session.step()?;
        // A breakpoint on the way holds its step open: the try ends there, refused, and
        // the game stays where the debugger has it.
        session.running("game.try")?;
        reached = goal.is_some_and(|goal| goal.met(&session.game).is_some());
        if reached {
            break;
        }
    }
    Ok(reached)
}
