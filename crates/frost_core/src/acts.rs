//! `Acts`: a thing's states, declared in the project and stepped by the engine.
//! `Acts = { name = "knight" }` beside a `Pose` plays the states of `[acts.knight]`: each
//! state a clip or a blend of `[poses]`, left for another when a transition's conditions
//! hold, faded over the transition's seconds. Beside a sprite's `Clip` (2D) the same acts
//! play the game's `[clips]`: a state's clip is the sprite's, from its start, at the state's
//! speed, with no fade (a sprite shows one frame). It is `Gait`'s shape with the rules written
//! in the project: what decides the pose is the world (the fields of the thing, the events
//! about it this step), and what the acts write is the world (`Pose`, and where they are),
//! so the checksum, a snapshot and a recording hold every state it was in.

use crate::{Blend, Entity, PoseEvents, Schema, Value, World};

/// The component's name.
pub const ACTS: &str = "Acts";

/// The `Acts` component, declared in every 3D game and in a 2D game with `[acts]`.
pub fn acts_schema() -> Schema {
    Schema::new(ACTS)
        .field("name", Value::Str(String::new()))
        // Written by the engine: the state it is in, the one it was in last step (which a
        // script's change is seen against), and the seconds it has been in it.
        .field("state", Value::Str(String::new()))
        .field("was", Value::Str(String::new()))
        .field("since", Value::F32(0.0))
}

/// One set of acts, as the project's `[acts.NAME]` declares it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Acts {
    /// Its name: what `Acts.name` names.
    pub name: String,
    /// The state it starts in.
    pub start: String,
    /// Its states, in the order written.
    pub states: Vec<State>,
    /// Transitions taken from any state (to another), tried before the state's own.
    pub any: Vec<Go>,
}

/// A state: the pose it plays and the transitions out of it.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// Its name.
    pub name: String,
    /// A clip of the model or a blend of `[poses]`, played from its start.
    pub clip: String,
    /// How fast it plays.
    pub speed: f32,
    /// An event sent about the thing as the state is entered; empty sends none.
    pub send: String,
    /// Its transitions, tried in order.
    pub go: Vec<Go>,
}

/// A transition: the state it goes to, what must hold, and the seconds it fades over.
#[derive(Clone, Debug, PartialEq)]
pub struct Go {
    /// The state it goes to.
    pub to: String,
    /// What must all hold for it to be taken.
    pub when: Vec<When>,
    /// Seconds the pose it leaves is faded into the new one over.
    pub fade: f32,
}

/// A condition of a transition.
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    /// A field of the thing passes a test.
    Field {
        /// The component.
        component: String,
        /// Its field.
        field: String,
        /// The test.
        test: Test,
    },
    /// An event of this name was sent about the thing this step.
    On(String),
    /// The state's clip has played to its end once (a blend: one round).
    Done,
}

/// What a field is tested for.
#[derive(Clone, Debug, PartialEq)]
pub enum Test {
    /// True, or a number not 0.
    True,
    /// False, or 0.
    False,
    /// A number compared with this one.
    Number(Order, f32),
    /// Text that is this (true) or is not (false).
    Text(bool, String),
}

/// How a number is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Order {
    Less,
    AtMost,
    More,
    AtLeast,
    Equal,
    Unequal,
}

impl When {
    /// Reads a condition as a project writes it: `Comp.field`, `not Comp.field`,
    /// `Comp.field > 2` (one of `< <= > >= == !=` and a number), `Comp.field == "word"`,
    /// `on event` or `done`.
    pub fn parse(text: &str) -> Result<When, String> {
        let text = text.trim();
        if text == "done" {
            return Ok(When::Done);
        }
        if let Some(event) = text.strip_prefix("on ") {
            let event = event.trim();
            return match !event.is_empty() && !event.contains(char::is_whitespace) {
                true => Ok(When::On(event.to_owned())),
                false => Err(format!("`{text}`: `on` takes one event's name, as `on jump`")),
            };
        }
        let (negated, rest) = match text.strip_prefix("not ") {
            Some(rest) => (true, rest.trim()),
            None => (false, text),
        };
        let at = rest.find(['<', '>', '=', '!']).unwrap_or(rest.len());
        let (named, tested) = (rest[..at].trim(), rest[at..].trim());
        let Some((component, field)) = named.split_once('.').filter(|(c, f)| {
            let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '_');
            word(c) && word(f)
        }) else {
            return Err(format!(
                "`{text}` is not a condition: write `Comp.field`, `not Comp.field`, `Comp.field > 2`, `Comp.field == \"word\"`, `on event` or `done`"
            ));
        };
        let field_of = |test| When::Field { component: component.to_owned(), field: field.to_owned(), test };
        if tested.is_empty() {
            return Ok(field_of(if negated { Test::False } else { Test::True }));
        }
        if negated {
            return Err(format!("`{text}`: `not` goes before a field alone, as `not Hero.grounded`"));
        }
        let (order, value) = [
            ("<=", Order::AtMost),
            (">=", Order::AtLeast),
            ("==", Order::Equal),
            ("!=", Order::Unequal),
            ("<", Order::Less),
            (">", Order::More),
        ]
        .into_iter()
        .find_map(|(mark, order)| tested.strip_prefix(mark).map(|value| (order, value.trim())))
        .ok_or_else(|| format!("`{text}`: compare with one of < <= > >= == !="))?;
        if let Some(word) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            return match order {
                Order::Equal | Order::Unequal => {
                    Ok(field_of(Test::Text(order == Order::Equal, word.to_owned())))
                }
                _ => Err(format!("`{text}`: text is compared with == or != only")),
            };
        }
        match value.parse::<f32>() {
            Ok(number) if number.is_finite() => Ok(field_of(Test::Number(order, number))),
            _ => Err(format!("`{text}`: `{value}` is not a number, nor text in quotes")),
        }
    }
}

impl When {
    /// The condition as a project writes it, which [`When::parse`] reads back.
    pub fn text(&self) -> String {
        let mark = |order: &Order| match order {
            Order::Less => "<",
            Order::AtMost => "<=",
            Order::More => ">",
            Order::AtLeast => ">=",
            Order::Equal => "==",
            Order::Unequal => "!=",
        };
        match self {
            When::Done => "done".to_owned(),
            When::On(event) => format!("on {event}"),
            When::Field { component, field, test } => match test {
                Test::True => format!("{component}.{field}"),
                Test::False => format!("not {component}.{field}"),
                Test::Number(order, number) => format!("{component}.{field} {} {number}", mark(order)),
                Test::Text(same, word) => {
                    format!("{component}.{field} {} {word:?}", if *same { "==" } else { "!=" })
                }
            },
        }
    }
}

impl Acts {
    /// The state of this name.
    pub fn state(&self, name: &str) -> Option<&State> {
        self.states.iter().find(|state| state.name == name)
    }
}

/// The component a 2D sprite plays a clip with (`frost_anim`'s), which acts beside it drive.
const CLIP: &str = "Clip";

/// Steps every thing with `Acts` and a `Pose` or a sprite's `Clip`, in the order of their
/// slots: one whose `state` a script changed goes there at once; one in a state takes the
/// first transition whose conditions hold (those from any state first), if one does.
/// Entering a state sets the pose's clip, from its start, at the state's speed, with the
/// fade begun at once; or the sprite's clip, from its start, at that speed. `said` is how
/// long each clip of a model lasts, `clips` each sprite clip's (for `done`). An `Acts` that
/// names no declared acts, or a state they do not have, is an error (E0606), as is a
/// condition on a field that is not.
pub fn act(
    world: &mut World,
    seconds: f32,
    declared: &[Acts],
    (said, clips): (&[PoseEvents], &[PoseEvents]),
    blends: &[Blend],
) -> Result<(), String> {
    let Some(acts) = world.component(ACTS) else { return Ok(()) };
    if world.len(acts) == 0 {
        return Ok(());
    }
    let (pose, clip) = (world.component(crate::POSE), world.component(CLIP));
    let plays = |world: &World, entity, part: Option<crate::ComponentId>| {
        part.is_some_and(|part| world.has(entity, part))
    };
    let mut actors: Vec<Entity> =
        world.entities(acts).filter(|e| plays(world, *e, pose) || plays(world, *e, clip)).collect();
    actors.sort_unstable_by_key(|entity| entity.index());
    let text = |world: &World, entity, field: &str| match world.get(entity, acts, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    };
    for entity in actors {
        let name = text(world, entity, "name");
        let Some(set) = declared.iter().find(|set| set.name == name) else {
            return Err(format!("E0606: Acts.name `{name}` names no `[acts.{name}]` in the project; declare it or name one it has"));
        };
        let (state, was) = (text(world, entity, "state"), text(world, entity, "was"));
        // Not yet in a state: the start, at once. Changed by a script: there, at once.
        let entered = match (state.is_empty(), state != was) {
            (true, _) => Some((set.start.clone(), 0.0)),
            (false, true) => Some((state.clone(), 0.0)),
            (false, false) => None,
        };
        let entered = match entered {
            Some(entered) => Some(entered),
            None => {
                let since = match world.get(entity, acts, "since") {
                    Ok(Value::F32(since)) => since + seconds,
                    _ => seconds,
                };
                let _ = world.set(entity, acts, "since", Value::F32(since));
                let now = set.state(&state).ok_or_else(|| unknown(&name, &state))?;
                let from_any = set.any.iter().filter(|go| go.to != state);
                let mut taken = None;
                let lengths = match plays(world, entity, pose) {
                    true => (said, blends),
                    false => (clips, &[][..]),
                };
                for go in from_any.chain(&now.go) {
                    if holds(world, entity, go, now, lengths)? {
                        taken = Some((go.to.clone(), go.fade));
                        break;
                    }
                }
                taken
            }
        };
        let Some((to, fade)) = entered else { continue };
        let next = set.state(&to).ok_or_else(|| unknown(&name, &to))?;
        match pose.filter(|pose| world.has(entity, *pose)) {
            Some(pose) => {
                crate::pose::begin(world, entity, pose, next.clip.clone(), fade);
                for (field, value) in [
                    ("clip", Value::Str(next.clip.clone())),
                    ("fade", Value::F32(fade)),
                    ("time", Value::F32(0.0)),
                    ("speed", Value::F32(next.speed)),
                ] {
                    let _ = world.set(entity, pose, field, value);
                }
            }
            // A sprite's clip: shown from its first frame as the clips play this step.
            None => {
                for (field, value) in [
                    ("name", Value::Str(next.clip.clone())),
                    ("time", Value::F32(0.0)),
                    ("speed", Value::F32(next.speed)),
                ] {
                    let _ = clip.map(|clip| world.set(entity, clip, field, value));
                }
            }
        }
        for (field, value) in
            [("state", Value::Str(to.clone())), ("was", Value::Str(to)), ("since", Value::F32(0.0))]
        {
            let _ = world.set(entity, acts, field, value);
        }
        if !next.send.is_empty() {
            let id = world.declare_event(&next.send);
            world.send(id, Some(entity), None);
        }
    }
    Ok(())
}

fn unknown(name: &str, state: &str) -> String {
    format!("E0606: `{state}` is no state of `[acts.{name}]`; write one it has")
}

/// Whether every condition of `go` holds for `entity` in the state `now`, whose clips last
/// as `said` and `blends` say (a model's, or a sprite's with no blends).
fn holds(
    world: &World,
    entity: Entity,
    go: &Go,
    now: &State,
    (said, blends): (&[PoseEvents], &[Blend]),
) -> Result<bool, String> {
    for when in &go.when {
        let held = match when {
            When::Done => {
                // The time of the pose, or of the sprite's clip, which a looping clip keeps
                // past its length once it has gone round.
                let part = [crate::POSE, CLIP].into_iter().filter_map(|name| world.component(name));
                let time = part.filter(|part| world.has(entity, *part)).find_map(|part| {
                    match world.get(entity, part, "time") {
                        Ok(Value::F32(time)) => Some(time),
                        _ => None,
                    }
                });
                let time = time.unwrap_or(0.0);
                let length = match blends.iter().any(|blend| blend.name == now.clip) {
                    true => 1.0,
                    false => said.iter().find(|s| s.clip == now.clip).map_or(f32::INFINITY, |s| s.seconds),
                };
                time >= length
            }
            When::On(event) => {
                let over = crate::blend::over(world, entity);
                world.events().iter().any(|sent| {
                    sent.entity.is_some_and(|about| about == entity || Some(about) == over)
                        && world.event_name(sent.id) == event
                })
            }
            When::Field { component, field, test } => {
                let id = world.component(component).ok_or_else(|| no_field(component, field))?;
                let reader = crate::blend::reader(world, entity, id);
                let value = world.get(reader, id, field).map_err(|_| no_field(component, field))?;
                let number = match &value {
                    Value::F32(n) => Some(*n),
                    Value::F64(n) => Some(*n as f32),
                    Value::I32(n) => Some(*n as f32),
                    Value::U32(n) => Some(*n as f32),
                    Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
                    Value::Str(_) => None,
                };
                match (test, number, &value) {
                    (Test::True, Some(n), _) => n != 0.0,
                    (Test::False, Some(n), _) => n == 0.0,
                    (Test::True, None, Value::Str(s)) => !s.is_empty(),
                    (Test::False, None, Value::Str(s)) => s.is_empty(),
                    (Test::Number(order, against), Some(n), _) => match order {
                        Order::Less => n < *against,
                        Order::AtMost => n <= *against,
                        Order::More => n > *against,
                        Order::AtLeast => n >= *against,
                        Order::Equal => n == *against,
                        Order::Unequal => n != *against,
                    },
                    (Test::Text(same, word), None, Value::Str(s)) => (s == word) == *same,
                    _ => {
                        return Err(format!(
                            "E0606: `{component}.{field}` cannot be tested that way: compare a number with a number, text with text in quotes"
                        ))
                    }
                }
            }
        };
        if !held {
            return Ok(false);
        }
    }
    Ok(true)
}

fn no_field(component: &str, field: &str) -> String {
    format!("E0606: a condition reads `{component}.{field}`, which the thing (or the thing its Layer is over) does not have")
}

#[cfg(test)]
#[path = "acts_tests.rs"]
mod tests;
