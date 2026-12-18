//! What a test of a change says where no value a command shows differs outside the parts
//! said: the parts that differ as a whole, each thing made or taken away with the line that
//! made it, the random source with how many more draws and the line that drew first, and
//! what to say.

use frost_remote::Session;
use serde_json::{json, Value};

use super::{same, Said};
use crate::differs::{ask, every_difference, thing_read, Differs};

/// At `step`, where no value a command shows differs outside the parts said (`active`):
/// the parts that do differ, as a whole, named with what made them so, and what to say.
/// A thing made or taken away is named with its parts (`entities` covers which things are
/// alive, not what they hold) and the line that made it; the random source with how many
/// more times the change drew it and the line that drew first. `None` when no part
/// differs: then nothing more is known.
pub(super) fn unseen(
    step: u64,
    old: &mut Session,
    new: &mut Session,
    active: &[&Said],
    again: &dyn Fn() -> Option<Session>,
) -> Option<(String, Value)> {
    let without: Vec<&str> = active.iter().map(|one| one.part.as_str()).collect();
    let mut parts: Vec<String> = frost_remote::parts_of(new);
    for part in frost_remote::parts_of(old) {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    let differing: Vec<String> = parts
        .into_iter()
        .filter(|part| !without.contains(&part.as_str()))
        .filter(|part| !same(old, new, Some(part), &without))
        .collect();
    if differing.is_empty() {
        return None;
    }
    let mut said = Vec::new();
    let mut say = Vec::new();
    let mut json = json!({"step": step, "entity": null, "component": null, "field": null, "value": null, "was": null, "writer": null, "parts": differing});
    // A thing made or taken away, its parts that differ among them.
    let all = every_difference(old, new).unwrap_or_default();
    let mut covered: Vec<&str> = Vec::new();
    let mut maker: Option<Session> = None;
    let mut unnamed_more = 0;
    for differs in &all {
        let Differs::Only { what, now, part } = differs else { continue };
        let Some((name, id)) = thing_read(what).filter(|_| part == "entities") else { continue };
        // A thing said whole is the change's to make: what differs is elsewhere.
        if active.iter().any(|one| one.part == name) {
            continue;
        }
        let session: &mut Session = if *now { new } else { old };
        let held = ask(session, "world.get", json!({"entity": id})).ok();
        let held = held.as_ref().and_then(|held| held["components"].as_object());
        let theirs: Vec<&String> =
            differing.iter().filter(|part| held.is_some_and(|held| held.contains_key(*part))).collect();
        let named = name != id;
        let mut also: Vec<String> = theirs.iter().map(|part| format!("{part}@{step}")).collect();
        if named && differing.iter().any(|part| part == "names") {
            also.push(format!("names@{step}"));
        }
        if theirs.is_empty() && !named {
            continue;
        }
        covered.extend(theirs.iter().map(|part| part.as_str()));
        if named {
            covered.push("names");
        }
        // The answer is bounded: the first few things named in full, the rest counted.
        if said.len() >= THINGS_NAMED {
            unnamed_more += 1;
            continue;
        }
        let by = match now {
            true => {
                if maker.is_none() {
                    maker = again().and_then(|mut session| {
                        ask(&mut session, "blame.on", json!({})).ok()?;
                        session.seek(step).ok()?;
                        Some(session)
                    });
                }
                let made = maker.as_ref().and_then(|session| session.maker_of(id));
                made.map(|writer| format!(", made by {}", crate::blame::who(&writer, &|id| id.to_owned())))
                    .unwrap_or_default()
            }
            false => String::new(),
        };
        let parts = match theirs.len() {
            0 => String::new(),
            1 => format!("; its part {} is in no part said", theirs[0]),
            _ => format!(
                "; its parts {} are in no part said",
                theirs.iter().map(|part| part.as_str()).collect::<Vec<_>>().join(", ")
            ),
        };
        let there = if *now { "is there and was not" } else { "is not there and was" };
        let label = if named { format!("{name} ({id})") } else { id.to_owned() };
        said.push(format!("the entity {label} {there}{by}{parts}"));
        say.push(match named {
            true => format!("say the thing itself (`{name}@{step}`) or its parts ({})", also.join(", ")),
            false => format!("say its parts ({}), or give it a name and say that", also.join(", ")),
        });
        if json["entity"].is_null() {
            json["entity"] = json!(label);
            json["part"] = json!(if named { name.to_owned() } else { "entities".to_owned() });
        }
    }
    if unnamed_more > 0 {
        let things = if unnamed_more == 1 { "thing" } else { "things" };
        said.push(format!("{unnamed_more} more {things} made or taken away"));
        json["more_things"] = json!(unnamed_more);
    }
    if !said.is_empty() && active.iter().any(|one| one.part == "entities") {
        say.push("`entities` says which things are alive, not what they hold".to_owned());
        if json["part"] == json!("entities") {
            say.push("saying `entities` pairs the things with no name by their slot, and a thing added before them moves each to another: leave `entities` out and say the thing added by its name".to_owned());
        }
    }
    // The random source: how many more times the change drew it, and who drew first.
    if differing.iter().any(|part| part == "random") {
        covered.push("random");
        let apart = frost_core::Rng::apart(old.random_stands(), new.random_stands());
        let times =
            |count: i64| if count == 1 { "1 more time".to_owned() } else { format!("{count} more times") };
        let drew = match apart {
            count if count > 0 && count < 1 << 32 => format!(": the change drew it {} by then", times(count)),
            count if count < 0 && count > -(1 << 32) => {
                format!(
                    ": the change drew it {} fewer time{} by then",
                    -count,
                    if count == -1 { "" } else { "s" }
                )
            }
            _ => ": it was seeded anew".to_owned(),
        };
        let first = first_draw(step, old, new);
        let by = first.as_ref().map(|(writer, theirs)| match theirs {
            false => format!(", first by {}", crate::blame::who(writer, &|id| id.to_owned())),
            true => format!(
                ", first where the game drew at {} and the change did not",
                crate::blame::who(writer, &|id| id.to_owned())
            ),
        });
        said.push(format!("the random source stands elsewhere{drew}{}", by.unwrap_or_default()));
        say.push(format!(
            "say `random@{step}` if the change means to draw so (every number drawn after it is another too)"
        ));
        json["part"] = json!("random");
        json["drawn"] = json!(apart);
        json["writer"] = first.map_or(Value::Null, |(writer, _)| writer);
    }
    // Any other part that differs as a whole.
    let rest: Vec<&String> = differing.iter().filter(|part| !covered.contains(&part.as_str())).collect();
    if !rest.is_empty() {
        let listed: Vec<String> = rest.iter().map(|part| format!("{part}@{step}")).collect();
        let named: Vec<&str> = rest.iter().map(|part| part.as_str()).collect();
        said.push(format!(
            "no value a command shows differs, and the part{} {} do{}",
            if named.len() == 1 { "" } else { "s" },
            named.join(", "),
            if named.len() == 1 { "es" } else { "" }
        ));
        say.push(format!("say {}", listed.join(", ")));
        if json.get("part").is_none() {
            json["part"] = json!(rest[0]);
        }
    }
    let said_parts: Vec<String> = active.iter().map(|one| one.told()).collect();
    let mut line = format!(
        "at step {step} {}. It differs where the change did not say (it said: {}).",
        said.join("; and "),
        said_parts.join(", ")
    );
    say.dedup();
    for one in &say {
        let mut one = one.clone();
        if let Some(first) = one.get(..1) {
            let upper = first.to_uppercase();
            one.replace_range(..1, &upper);
        }
        line.push_str(&format!(" {one}."));
    }
    json["said"] = json!(line);
    Some((line, json))
}

/// How many things made or taken away a test's finding names in full: the rest are
/// counted (`more_things`), so the answer stays a few hundred bytes however many a change
/// makes.
const THINGS_NAMED: usize = 4;

/// The first draw from the random source in the step that came to `step` where the game
/// and the change drew by another line: the change's writer (`false`), or where the change
/// drew no more the game's (`true`). Blame is turned on in each, which plays it again to
/// this step with its writers kept. `None` when that cannot be known.
fn first_draw(step: u64, old: &mut Session, new: &mut Session) -> Option<(Value, bool)> {
    for session in [&mut *old, &mut *new] {
        let on = ask(session, "blame.on", json!({})).ok()?;
        if on["whole"] == json!(false) {
            return None;
        }
    }
    let (was, now) = (old.drawn_at(step), new.drawn_at(step));
    let place = |writer: &Value| (writer["file"].clone(), writer["line"].clone(), writer["kind"].clone());
    let at = was
        .iter()
        .zip(&now)
        .position(|(one, other)| place(one) != place(other))
        .unwrap_or(was.len().min(now.len()));
    match (now.get(at), was.get(at)) {
        (Some(writer), _) => Some((writer.clone(), false)),
        (None, Some(writer)) => Some((writer.clone(), true)),
        (None, None) => None,
    }
}
