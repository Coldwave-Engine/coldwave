//! `world.series`: one field's value at every step of a stretch of the recording, for a
//! timeline's lane that draws a value over time.
//!
//! What blame keeps cannot say it: for each field a few runs of writes, each with only
//! the value before its first write and after its last, and a script that writes a field
//! every step makes one run. So the stretch is played again, aside. From a keyframe the
//! session has proven at or before the stretch, in the session's own game, which is put
//! back as it stood after (`keyframes.rs`); else from step 0, in a session of its own
//! loaded as a seek back would load the game (the project's recording, the saves it
//! starts from, the tuning set). In place needs no second game, and a keyframe used so
//! has been proven in the game it is put into. Either way the game asked of is as it was: its world, keyframes, snapshots, logs,
//! sound, saves, blame and step records. What the scripts print on the way is held back.
//!
//! It costs what playing that far costs: about 10,000 steps a second for Plumb in a
//! release build, so its whole third act (23,872 steps) is 2.5 s, and a stretch of `W`
//! steps once keyframes stand is `W` steps and at most 299 more, and a snapshot of the
//! game taken and put back. A game loaded for it from step 0 is about the size of the
//! first while it plays (Plumb: 15 MB), and is let go of after.

use frost_core::{ComponentId, Entity, Value as FieldValue, World, WorldError};
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::commands::{component, field_value, MAX_STEPS};
use crate::error::RemoteError;
use crate::keyframes::quietly;
use crate::session::Session;

/// The most values one answer lists; more are asked for by `buckets`.
const LISTED: u64 = 3_600;
/// The most stretches it cuts a range into.
const BUCKETS: u64 = 2_000;

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "world.series".to_owned(), problem }
}

/// The entity asked for, as each step finds it: by its name, followed to whatever
/// entity has it, or by its id, which is one entity.
enum Followed {
    Named(String),
    Id(u32, u32),
}

impl Followed {
    /// A name living now, or an id written as world.entities gives one, is that; any
    /// other text is a name, which an entity may have at other steps than this one.
    fn read(world: &World, text: &str) -> Self {
        let parts = text.strip_prefix('e').and_then(|rest| rest.split_once('.'));
        let id = parts.and_then(|(slot, generation)| Some((slot.parse().ok()?, generation.parse().ok()?)));
        match id.filter(|_| world.named(text).is_none()) {
            Some((slot, generation)) => Followed::Id(slot, generation),
            None => Followed::Named(text.to_owned()),
        }
    }

    /// The field's value in `world` now: none where the entity is not, or lacks it.
    fn value(&self, world: &World, component: ComponentId, field: &str) -> Option<FieldValue> {
        let entity: Option<Entity> = match self {
            Followed::Named(name) => world.named(name),
            Followed::Id(slot, generation) => {
                world.entity_at(*slot).filter(|entity| entity.generation() == *generation)
            }
        };
        world.get(entity?, component, field).ok()
    }
}

/// A stretch of steps and what the field was in it: the least and the most of its
/// values that are numbers, each with the first step it was at, and the last value
/// with its step.
struct Stretch {
    from: u64,
    to: u64,
    least: Option<(f64, FieldValue, u64)>,
    most: Option<(f64, FieldValue, u64)>,
    last: Option<(FieldValue, u64)>,
}

fn number(value: &FieldValue) -> Option<f64> {
    match value {
        FieldValue::F32(number) => Some(f64::from(*number)),
        FieldValue::I32(number) => Some(f64::from(*number)),
        FieldValue::U32(number) => Some(f64::from(*number)),
        FieldValue::F64(number) => Some(*number),
        _ => None,
    }
}

pub(crate) fn world_series(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let whole = |name: &str| args.get(name).and_then(Value::as_u64);
    session.running("world.series")?;
    let followed = Followed::read(session.world(), args.text("entity"));
    let (component_name, field) = (args.text("component"), args.text("field"));
    let component = component(session.world(), component_name)?;
    if session.world().schema(component).field_index(field).is_none() {
        let unknown = WorldError::unknown_field(session.world().schema(component), field);
        return Err(RemoteError::World(unknown));
    }
    let (from, to) = (whole("from").unwrap_or(0), whole("to").unwrap_or(session.steps()));
    if from > to || to > MAX_STEPS {
        return Err(bad(format!(
            "\"from\" {from} to \"to\" {to} is no stretch of the recording: steps 0 to {MAX_STEPS}, the first not after the last."
        )));
    }
    let buckets = whole("buckets");
    if let Some(count) = buckets.filter(|count| !(1..=BUCKETS).contains(count)) {
        return Err(bad(format!("\"buckets\" is {count}, but must be from 1 to {BUCKETS}.")));
    }
    if buckets.is_none() && to - from >= LISTED {
        return Err(bad(format!(
            "\"from\" {from} to \"to\" {to} is {} steps, but at most {LISTED} values are listed at once. Ask for fewer, or for \"buckets\": the least, the most and the last value of each of that many stretches.",
            to - from + 1
        )));
    }

    // The stretches, as equal as whole steps allow: one a step without buckets.
    let span = u128::from(to - from) + 1;
    let count = buckets.map_or(span, |count| u128::from(count).min(span));
    let first = |at: u128| from + (at * span).div_ceil(count) as u64;
    let mut stretches: Vec<Stretch> = (0..count)
        .map(|at| Stretch { from: first(at), to: first(at + 1) - 1, least: None, most: None, last: None })
        .collect();
    let mut take = |world: &World, step: u64| {
        if step < from {
            return;
        }
        let now = followed.value(world, component, field);
        let stretch = &mut stretches[(u128::from(step - from) * count / span) as usize];
        if let Some((number, value)) = now.as_ref().and_then(|value| Some((number(value)?, value))) {
            if stretch.least.as_ref().is_none_or(|(least, _, _)| number < *least) {
                stretch.least = Some((number, value.clone(), step));
            }
            if stretch.most.as_ref().is_none_or(|(most, _, _)| number > *most) {
                stretch.most = Some((number, value.clone(), step));
            }
        }
        stretch.last = now.map(|value| (value, step));
    };

    // Another of the game's runs, or what was accepted (`frost test --write`), played from
    // its own files beside the game.
    let witness = crate::accepted::witness(session, "world.series", args)?;
    let (run, against) =
        witness.as_ref().map_or((None, false), |witness| (witness.run.clone(), witness.accepted));
    let accepted = witness.map(|witness| witness.session);
    let in_place = match accepted {
        Some(_) => None,
        None => {
            session.aside_from_keyframe(from, false, |session: &mut Session| -> Result<(), RemoteError> {
                let game = &mut session.game;
                take(&game.world, game.time.steps());
                while game.time.steps() < to {
                    // Nothing of it is heard: no one's run.
                    game.step(true, frost_profile::Run::Aside)?;
                    game.sounds.asked.clear();
                    take(&game.world, game.time.steps());
                }
                Ok(())
            })
        }
    };
    let played_from = match in_place {
        Some((step, played)) => played.map(|()| step)?,
        None => {
            let mut aside = match accepted {
                Some(accepted) => accepted,
                None => session.aside(false)?,
            };
            quietly(|| -> Result<(), RemoteError> {
                take(aside.world(), 0);
                while aside.steps() < to {
                    aside.step_recorded()?;
                    take(aside.world(), aside.steps());
                }
                Ok(())
            })?;
            0
        }
    };

    let (values, buckets) = match buckets {
        None => {
            let values = stretches
                .iter()
                .map(|one| json!({"step": one.from, "value": one.last.as_ref().map(|(value, _)| field_value(value))}));
            (Some(values.collect::<Vec<_>>()), None)
        }
        Some(_) => {
            let buckets = stretches.iter().map(|stretch| {
                json!({
                    "from": stretch.from,
                    "to": stretch.to,
                    "min": stretch.least.as_ref().map(|(_, value, _)| field_value(value)),
                    "min_step": stretch.least.as_ref().map(|(_, _, step)| step),
                    "max": stretch.most.as_ref().map(|(_, value, _)| field_value(value)),
                    "max_step": stretch.most.as_ref().map(|(_, _, step)| step),
                    "last": stretch.last.as_ref().map(|(value, _)| field_value(value)),
                    "last_step": stretch.last.as_ref().map(|(_, step)| step),
                })
            });
            (None, Some(buckets.collect::<Vec<_>>()))
        }
    };
    Ok(json!({
        "step": session.steps(),
        "from": from,
        "to": to,
        "played_from": played_from,
        "against": against.then_some("accepted"),
        "run": run,
        "values": values,
        "buckets": buckets,
    }))
}
