//! The read commands that answer a question in one call: which entities match
//! (`world.query`), what a range of frames took (`profile.frames`) and what each step
//! took (`profile.steps`).

use frost_core::{ComponentId, Entity, Value as FieldValue, World};
use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::commands::{component, field_value, id, milliseconds};
use crate::error::RemoteError;
use crate::session::Session;

fn bad_for(command: &str, problem: String) -> RemoteError {
    RemoteError::BadParams { command: command.to_owned(), problem }
}

fn names<'a>(args: &Args<'a>, name: &str) -> impl Iterator<Item = &'a str> {
    args.get(name).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
}

/// `"Component.field"` as the component and the field, both checked; `"Component"` alone
/// has no field.
fn place<'a>(world: &World, text: &'a str) -> Result<(ComponentId, Option<&'a str>), RemoteError> {
    place_for(world, text, "world.query")
}

pub(crate) fn place_for<'a>(
    world: &World,
    text: &'a str,
    command: &str,
) -> Result<(ComponentId, Option<&'a str>), RemoteError> {
    let (name, field) = match text.split_once('.') {
        Some((name, field)) => (name, Some(field)),
        None => (text, None),
    };
    let found = component(world, name)?;
    if let Some(field) = field {
        // Asking the schema's default for its type also reports a field that is not there.
        if !world.schema(found).fields().iter().any(|known| known.name == field) {
            let known: Vec<&str> =
                world.schema(found).fields().iter().map(|field| field.name.as_str()).collect();
            let meant = frost_core::meant::did_you_mean(field, known.iter().copied());
            let problem =
                format!("`{name}` has no field \"{field}\".{meant} Its fields: {}.", known.join(", "));
            return Err(bad_for(command, problem));
        }
    }
    Ok((found, field))
}

/// Whether a comparison that came out as `ordering` is what `op` asks for. Two values
/// that cannot be compared (`None`) are only ever "not equal".
pub(crate) fn holds(op: &str, ordering: Option<std::cmp::Ordering>) -> bool {
    let Some(ordering) = ordering else { return op == "!=" };
    match op {
        "=" => ordering.is_eq(),
        "!=" => ordering.is_ne(),
        "<" => ordering.is_lt(),
        "<=" => ordering.is_le(),
        ">" => ordering.is_gt(),
        _ => ordering.is_ge(),
    }
}

/// The comparisons a condition may ask for.
pub(crate) const OPS: [&str; 6] = ["=", "!=", "<", "<=", ">", ">="];

/// One condition on a field: which, how to compare, and what with. `world.query` takes
/// a list of them as `where`, and a goal is one (see `goal.rs`).
pub(crate) struct Test<'a> {
    component: ComponentId,
    field: &'a str,
    op: &'a str,
    value: &'a Value,
}

impl Test<'_> {
    /// Reads the condition `command` was given. `what` names it in a refusal: "`where`".
    pub(crate) fn read<'a>(
        world: &World,
        item: &'a Value,
        command: &str,
        what: &str,
    ) -> Result<Test<'a>, RemoteError> {
        let bad = |problem: String| bad_for(command, problem);
        let shape = format!("Each {what} is {{field: \"Component.field\", op, value}}; op is one of = != < <= > >= and may be left out for =.");
        let shape = shape.as_str();
        let text = item
            .get("field")
            .and_then(Value::as_str)
            .ok_or_else(|| bad(format!("a {what} has no \"field\". {shape}")))?;
        let value = item
            .get("value")
            .ok_or_else(|| bad(format!("the {what} on \"{text}\" has no \"value\". {shape}")))?;
        let op = item.get("op").map_or(Some("="), Value::as_str);
        let op = op.filter(|op| OPS.contains(op));
        let op = op
            .ok_or_else(|| bad(format!("the {what} on \"{text}\" has an \"op\" that is not one. {shape}")))?;
        let (component, Some(field)) = place_for(world, text, command)? else {
            return Err(bad(format!("the {what} on \"{text}\" names no field. {shape}")));
        };
        let default = &world
            .schema(component)
            .fields()
            .iter()
            .find(|known| known.name == field)
            .expect("checked")
            .default;
        let fits = match default {
            FieldValue::F32(_) | FieldValue::F64(_) | FieldValue::U32(_) | FieldValue::I32(_) => {
                value.is_number()
            }
            FieldValue::Bool(_) => value.is_boolean() && ["=", "!="].contains(&op),
            FieldValue::Str(_) => value.is_string() && ["=", "!="].contains(&op),
        };
        match fits {
            true => Ok(Test { component, field, op, value }),
            false => Err(bad(format!(
                "\"{text}\" cannot be compared with `{op} {value}`. A number takes any op and a number; true, false and text take = or != and a value of their kind."
            ))),
        }
    }

    /// Whether an entity passes. One without the component does not.
    pub(crate) fn passes(&self, world: &World, entity: Entity) -> bool {
        let Ok(held) = world.get(entity, self.component, self.field) else { return false };
        let ordering = match (&held, self.value) {
            (FieldValue::F32(held), value) if value.is_number() => {
                f64::from(*held).partial_cmp(&value.as_f64().unwrap_or(f64::NAN))
            }
            (FieldValue::I32(held), value) if value.is_number() => {
                f64::from(*held).partial_cmp(&value.as_f64().unwrap_or(f64::NAN))
            }
            (FieldValue::F64(held), value) if value.is_number() => {
                held.partial_cmp(&value.as_f64().unwrap_or(f64::NAN))
            }
            (FieldValue::U32(held), value) if value.is_number() => {
                f64::from(*held).partial_cmp(&value.as_f64().unwrap_or(f64::NAN))
            }
            (FieldValue::Bool(held), Value::Bool(value)) => Some(held.cmp(value)),
            (FieldValue::Str(held), Value::String(value)) => Some(held.as_str().cmp(value.as_str())),
            _ => None,
        };
        holds(self.op, ordering)
    }

    /// The entity's value, when it passes.
    pub(crate) fn met(&self, world: &World, entity: Entity) -> Option<Value> {
        self.passes(world, entity).then(|| self.now(world, Some(entity)))
    }

    /// The first value of any entity that passes.
    pub(crate) fn any(&self, world: &World) -> Option<Value> {
        world.query(&[self.component]).find_map(|entity| self.met(world, entity))
    }

    /// The field's value on `entity`, or on each entity that has the component (at most
    /// three), as JSON: what a goal that was not met stood at.
    pub(crate) fn now(&self, world: &World, entity: Option<Entity>) -> Value {
        let value =
            |entity| world.get(entity, self.component, self.field).ok().map(|value| field_value(&value));
        match entity {
            Some(entity) => value(entity).unwrap_or(Value::Null),
            None => Value::Array(world.query(&[self.component]).take(3).filter_map(value).collect()),
        }
    }
}

use crate::parts::load::TAGS;

/// Whether `list` (a `Tags.list`) holds `tag` as a whole word: its words are apart by
/// commas or spaces.
pub(crate) fn tagged(list: &str, tag: &str) -> bool {
    list.split(|c: char| c == ',' || c.is_whitespace()).any(|word| !word.is_empty() && word == tag)
}

pub(crate) fn world_query(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let world = session.world();
    // `tag`: the entities whose Tags hold it, as a `with` and a test of its list.
    let tag = match args.get("tag") {
        None => None,
        Some(Value::String(tag)) if !tag.trim().is_empty() && !tag.contains([',', ' ']) => Some(tag.as_str()),
        Some(other) => {
            return Err(bad_for(
                "world.query",
                format!("\"tag\" is {other}, and it is one word, as a Tags list holds it."),
            ))
        }
    };
    let tags = tag.map(|_| component(world, TAGS)).transpose()?;
    let with: Vec<ComponentId> =
        names(args, "with").map(|name| component(world, name)).collect::<Result<_, _>>()?;
    let without: Vec<ComponentId> =
        names(args, "without").map(|name| component(world, name)).collect::<Result<_, _>>()?;
    let tests = args.get("where").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let tests: Vec<Test> = tests
        .iter()
        .map(|item| Test::read(world, item, "world.query", "`where`"))
        .collect::<Result<_, _>>()?;
    // What to return of each entity: the fields asked for, or every field of `with`.
    let mut shown: Vec<(ComponentId, Option<&str>)> =
        names(args, "fields").map(|text| place(world, text)).collect::<Result<_, _>>()?;
    if args.get("fields").is_none() {
        shown = with.iter().map(|component| (*component, None)).collect();
    }
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;

    let mut needed = with.clone();
    needed.extend(tags);
    // Nothing to test: every living thing matches, and the count is the world's own.
    let plain = needed.is_empty() && without.is_empty() && tests.is_empty();
    let candidates: Box<dyn Iterator<Item = Entity>> = match needed.is_empty() {
        true => Box::new(world.living()),
        false => Box::new(world.query(&needed)),
    };
    let holds_tag = |entity: Entity| match (tag, tags) {
        (Some(tag), Some(tags)) => {
            matches!(world.get(entity, tags, "list"), Ok(FieldValue::Str(list)) if tagged(&list, tag))
        }
        _ => true,
    };
    let mut matched = candidates.filter(|entity| {
        !without.iter().any(|component| world.has(*entity, *component))
            && tests.iter().all(|test| test.passes(world, *entity))
            && holds_tag(*entity)
    });
    let (mut total, mut entities) = (0, Vec::new());
    for entity in matched.by_ref().take(limit) {
        total += 1;
        let mut components = Map::new();
        for (component, field) in &shown {
            if !world.has(entity, *component) {
                continue;
            }
            let schema = world.schema(*component);
            let entry = components.entry(schema.name()).or_insert_with(|| Value::Object(Map::new()));
            let fields = entry.as_object_mut().expect("made as an object");
            for known in schema.fields().iter().filter(|known| field.is_none_or(|field| field == known.name))
            {
                let value = world.get(entity, *component, &known.name).map_err(RemoteError::World)?;
                fields.insert(known.name.clone(), field_value(&value));
            }
        }
        entities.push(json!({"id": id(entity), "name": session.name_of(entity), "components": components}));
    }
    // The rest are counted, not read.
    total += if plain { world.entity_count() - total } else { matched.count() };
    Ok(json!({"step": session.steps(), "total": total, "entities": entities}))
}

pub(crate) fn profile_frames(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let from = args.get("from").and_then(Value::as_u64).unwrap_or(0);
    let to = args.get("to").and_then(Value::as_u64).unwrap_or(u64::MAX);
    let frames = frost_profile::frames(from, to);
    let row = |spread: &frost_profile::Spread| {
        json!({
            "name": spread.name,
            "frames": spread.frames,
            "median_ms": milliseconds(spread.median_ns),
            "max_ms": milliseconds(spread.max_ns),
        })
    };
    Ok(json!({
        "from": frames.from,
        "to": frames.to,
        "kept": frost_profile::kept(),
        "median_ms": milliseconds(frames.total.median_ns),
        "max_ms": milliseconds(frames.total.max_ns),
        "spans": frames.spans.iter().map(row).collect::<Vec<_>>(),
        "gpu": frames.gpu.as_ref().map(row),
        "present": frames.present.as_ref().map(row),
        "missed": frames.missed,
        "passes": frames.passes.iter().map(row).collect::<Vec<_>>(),
    }))
}

/// The counter of a step a debugger stopped a script in.
pub(crate) const STOPS: &str = "debug.stops";

/// The most steps `profile.steps` lists in one answer: a minute's.
const LISTED: usize = frost_profile::RECORDS;
/// The most steps it gives the spans of in one answer.
const DETAILED: usize = 120;
/// The most steps it names as the worst.
const WORST: u64 = 60;
/// The most stretches it cuts a range into.
const BUCKETS: u64 = 2_000;

/// A step as a client reads it: what its record holds while one is kept, and its row
/// alone once it is not. A record of a replay is the replay's, time and all, though the
/// row keeps the time the step was played. Past the minute, one of the run's slowest
/// steps still has its record as played.
fn step_detail(row: &frost_profile::StepRow) -> Value {
    let times = frost_profile::step_times(row.step).or_else(|| frost_profile::recorded_step(row.step));
    match times {
        Some(times) => detail_of(&times),
        // Its record was written over: its time is told, and where it went is not.
        None => json!({
            "step": row.step,
            "ms": milliseconds(row.ns),
            "stopped": null,
            "replayed": row.replayed,
            "spans": null,
            "counters": null,
        }),
    }
}

/// A step's record as a client reads it.
fn detail_of(times: &frost_profile::StepTimes) -> Value {
    let spans: Vec<Value> = times.spans.iter().map(spanned).collect();
    // What the engine counts to say how the step was run is said as that, not as a counter.
    let mut counters = Map::new();
    for counter in times.counters.iter().filter(|counter| counter.name != STOPS) {
        counters.insert(counter.name.clone(), json!(counter.value));
    }
    json!({
        "step": times.step,
        "ms": milliseconds(times.of(frost_profile::STEP_SPAN)),
        "stopped": times.counted(STOPS) > 0,
        "replayed": times.replayed,
        "spans": spans,
        "counters": counters,
    })
}

/// `profile.frame {step}`: where the step's time went as it was played, `recorded` true;
/// else as the engine last played it again, or its time alone, `recorded` false.
/// What `profile.frame {step}` answers of `step`, the game being at step `at`: its record,
/// with `why` none is kept and `note` when its time is of a replay, not of its play.
pub(crate) fn recorded(step: u64, at: u64) -> Value {
    let (mut detail, recorded) = match frost_profile::recorded_step(step) {
        Some(times) => (detail_of(&times), true),
        None => match (frost_profile::step_times(step), frost_profile::step_rows(step, step).first()) {
            (Some(times), _) => (detail_of(&times), false),
            (None, Some(row)) => (step_detail(row), false),
            (None, None) => {
                let none = json!({"step": step, "ms": null, "stopped": null, "replayed": null, "spans": null, "counters": null});
                (none, false)
            }
        },
    };
    detail["recorded"] = json!(recorded);
    detail["why"] = match (detail["ms"].is_null(), step > at) {
        (true, true) => json!(format!("step {step} has not been played: the game is at step {at}.")),
        (true, false) => json!(format!(
            "step {step} is not kept: a step's time is kept for the last {} step numbers and its parts for the last {} and the {} slowest, and a step tried aside (game.try) is never kept.",
            frost_profile::ROWS, frost_profile::RECORDS, frost_profile::WORST
        )),
        (false, _) if detail["spans"].is_null() => json!(format!(
            "only step {step}'s time is kept: its parts are kept for the last {} step numbers and the {} slowest.",
            frost_profile::RECORDS, frost_profile::WORST
        )),
        _ => Value::Null,
    };
    detail["note"] = match detail["replayed"] == true {
        true => json!(REPLAYED),
        false => Value::Null,
    };
    detail
}

/// What a step reached by replay says of its time.
const REPLAYED: &str = "replayed: the engine played this step again on the way to another (game.seek, blame.on), so its time is of that replay, not wall time as the game was played.";

/// A span of a step, or of totals, as a client reads it.
fn spanned(span: &frost_profile::StepSpan) -> Value {
    json!({
        "name": span.name,
        "ms": milliseconds(span.total_ns),
        "count": span.count,
        "parent": span.parent,
        "at": span.at,
    })
}

/// `profile.steps` with `totals`: every span of the steps kept from `from` to `to`,
/// added together, and which steps those are.
fn totals(from: u64, to: u64) -> Value {
    let totals = frost_profile::step_totals(from, to);
    let spans: Vec<Value> = totals.spans.iter().map(spanned).collect();
    json!({"from": totals.from, "to": totals.to, "steps": totals.steps, "spans": spans})
}

/// What `profile.steps` keeps, as its answer says it.
fn kept() -> Value {
    json!({
        "spans": frost_profile::RECORDS,
        "steps": frost_profile::ROWS,
        "bytes": frost_profile::steps_bytes(),
        "bytes_per_span": frost_profile::SPAN_BYTES,
        "bytes_per_hour": frost_profile::HOUR_BYTES,
    })
}

pub(crate) fn profile_steps(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let whole = |name: &str| args.get(name).and_then(Value::as_u64);
    let yes = |name: &str| match args.get(name) {
        None => Ok(false),
        Some(Value::Bool(yes)) => Ok(*yes),
        Some(other) => {
            Err(bad_for("profile.steps", format!("\"{name}\" is {other}, but must be true or false.")))
        }
    };
    let (flag, summed) = (yes("spans")?, yes("totals")?);
    let worst = whole("worst").unwrap_or(5);
    if worst > WORST {
        return Err(bad_for(
            "profile.steps",
            format!("\"worst\" is {worst}, but must be from 0 to {WORST}."),
        ));
    }
    let buckets = whole("buckets");
    if let Some(count) = buckets.filter(|count| !(1..=BUCKETS).contains(count)) {
        return Err(bad_for(
            "profile.steps",
            format!("\"buckets\" is {count}, but must be from 1 to {BUCKETS}."),
        ));
    }
    // A step past where the game is now is of a run it came back from: told when asked for.
    let to = whole("to").unwrap_or(session.steps());
    if let Some(count) = buckets {
        let from = whole("from").unwrap_or(0);
        let mut answer = stretches(session, from, to, count, worst);
        answer["totals"] = if summed { totals(from, to) } else { Value::Null };
        return Ok(answer);
    }
    // Left out, the last two seconds: an answer an agent reads whole (a minute's list was
    // 60 KB). A longer range is asked for, or `buckets`.
    let from = whole("from").unwrap_or(to.saturating_sub(DETAILED as u64 - 1));
    let rows = frost_profile::step_rows(from, to);
    if rows.len() > LISTED {
        let problem = format!(
            "\"from\" {from} to \"to\" {to} holds {} steps, but at most {LISTED} are listed at once. Ask for fewer, or for \"buckets\": the slowest step of each of that many stretches of the range.",
            rows.len()
        );
        return Err(bad_for("profile.steps", problem));
    }
    if flag && rows.len() > DETAILED {
        let problem = format!(
            "\"spans\" is true for {} steps, but the spans of at most {DETAILED} are given at once. Ask for fewer with \"from\" and \"to\", or leave \"spans\" out: \"worst\" names the slowest steps of any range with theirs.",
            rows.len()
        );
        return Err(bad_for("profile.steps", problem));
    }
    let steps: Vec<Value> = rows
        .iter()
        .map(|row| match flag {
            true => step_detail(row),
            false => json!({"step": row.step, "ms": milliseconds(row.ns), "replayed": row.replayed}),
        })
        .collect();
    let worst: Vec<Value> =
        frost_profile::slowest_steps(from, to, worst as usize).iter().map(step_detail).collect();
    // What a reader must know before trusting "the slowest": steps whose time is a
    // replay's, and a machine too busy for one slow step to be the game's.
    let replays = rows.iter().filter(|row| row.replayed).count();
    let load = crate::profiling::load();
    let mut notes = Vec::new();
    if replays > 0 {
        notes.push(format!("{replays} of the steps were replayed (game.seek, blame.on): their ms is of the replay, not wall time as played."));
    }
    if let Some(busy) = crate::profiling::busy(&load) {
        notes.push(busy);
    }
    Ok(json!({
        "load": load,
        "note": if notes.is_empty() { Value::Null } else { json!(notes.join(" ")) },
        "step": session.steps(),
        "from": rows.first().map_or(0, |row| row.step),
        "to": rows.last().map_or(0, |row| row.step),
        "steps": steps,
        "buckets": null,
        "worst": worst,
        "totals": if summed { totals(from, to) } else { Value::Null },
        "kept": kept(),
    }))
}

/// `profile.steps` with `buckets`: the steps kept from `from` to `to` cut into `count`
/// stretches, each with its slowest step, in place of the list.
fn stretches(session: &Session, from: u64, to: u64, count: u64, worst: u64) -> Value {
    let (first, last) = frost_profile::step_range(from, to).unwrap_or((0, 0));
    let buckets: Vec<Value> = match first {
        0 => Vec::new(),
        _ => frost_profile::step_buckets(first, last, count as usize)
            .iter()
            .map(|bucket| {
                let ms = bucket.worst.map(|row| milliseconds(row.ns));
                json!({"from": bucket.from, "to": bucket.to, "ms": ms, "step": bucket.worst.map(|row| row.step)})
            })
            .collect(),
    };
    let worst: Vec<Value> =
        frost_profile::slowest_steps(from, to, worst as usize).iter().map(step_detail).collect();
    let load = crate::profiling::load();
    json!({
        "step": session.steps(),
        "from": first,
        "to": last,
        "steps": null,
        "buckets": buckets,
        "worst": worst,
        "kept": kept(),
        "load": load,
        "note": crate::profiling::busy(&load),
    })
}
