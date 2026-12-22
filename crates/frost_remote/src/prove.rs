//! `change.prove`: a change and its proof in one ask. The change is a list of edits to
//! the game's files (played from a folder of its own, the game's files untouched), a
//! folder, a copy, or the game's files beside `before` or a commit. It is held to what it
//! says as `change.test` holds it, and then both games are played to the end of the
//! recording beside each other, for what a test that stops at the first difference does
//! not say:
//!
//! - `differs_all`: every part where the two differ that the change did not say, each with
//!   the step it first differs at, in the words `says` takes (`hero.Transform`,
//!   `state:main.luau`, `entities`), paged in first-difference order;
//! - `outcome`: how the run ends on each side, where they differ: the fields of the game's
//!   own components (`Game.mode`, `Game.deaths`), the plain values at the top of each
//!   script's `state`, the scene, and the step the change failed at, if it did;
//! - `expect`: what the change must still come to, each held at the run's end.
//!
//! The answer leads with the run's ending, which is what a person asks about a change
//! (an agent made a hero jump higher; the recorded run then lost a life and no longer
//! won, and nothing said so). Its `next` is the ask to make after it. Nothing of the game
//! is written: the edits are played from `.frost/prove/edits` beside the project file.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use frost_core::{Data, DataKey};
use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The most rows `outcome` gives.
const MOST: usize = 12;

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "change.prove".into(), problem }
}

/// `change.prove`.
pub(crate) fn change_prove(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    let texts = |name: &str| -> Vec<String> {
        args.get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let says = texts("says");
    let expect: Vec<Value> = args.get("expect").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut asked: Map<String, Value> = args.map().clone();
    asked.remove("expect");
    let edits = asked.remove("edits");
    let mut overlay = None;
    if let Some(edits) = edits.as_ref().and_then(Value::as_array) {
        if ["folder", "copy", "before", "against"]
            .iter()
            .any(|key| asked.get(*key).is_some_and(|given| !given.is_null()))
        {
            return Err(bad("\"edits\" is the change, and so is \"folder\", \"copy\", \"before\" or \"against\": give one of them.".into()));
        }
        let folder = written(session, edits)?;
        asked.insert("folder".into(), json!(frost_platform::slashed(&folder)));
        overlay = Some(folder);
    }
    let test = crate::change::change_test(session, &Args::of(&asked))?;
    // Both games, to play to the end: what the test played, for each way it is asked.
    let sides = sides(session, &asked, overlay.as_deref());
    let said: Vec<String> = says.iter().map(|part| bare(part).to_owned()).collect();
    // A change that passes saying it changes nothing ends as the game does: nothing more
    // to play.
    let sides = match test["passes"] == json!(true) && says.is_empty() && expect.is_empty() {
        true => Err(String::new()),
        false => sides,
    };
    let (survey, why_not) = match sides {
        Err(why) if why.is_empty() => (None, None),
        Ok((mut old, mut new)) => (Some(survey(&mut old, &mut new, &said, &expect)), None),
        Err(why) => (None, Some(why)),
    };
    let held =
        survey.as_ref().is_none_or(|survey| survey.expected.iter().all(|one| one["holds"] == json!(true)));
    let passes = test["passes"] == json!(true) && held;
    let mut line = Vec::new();
    if let Some(survey) = &survey {
        if let Some((step, error)) = &survey.failed {
            line.push(format!("The change fails at step {step} of the recording: {error}."));
        }
        if !survey.outcome.is_empty() {
            let shown: Vec<String> = survey.outcome.iter().take(4).map(told).collect();
            line.push(format!(
                "The recorded run ends otherwise at step {}: {}{}.",
                survey.steps,
                shown.join(", "),
                if survey.outcome.len() > 4 {
                    format!(" and {} more", survey.outcome.len() - 4)
                } else {
                    String::new()
                }
            ));
        } else if survey.failed.is_none() {
            line.push(format!("The recorded run ends as it did, at step {}.", survey.steps));
        }
        for one in survey.expected.iter().filter(|one| one["holds"] != json!(true)) {
            line.push(format!(
                "Expected {} and it is {}.",
                one["expect"].as_str().unwrap_or_default(),
                one["now"]
            ));
        }
    }
    line.push(match test["passes"] == json!(true) {
        true => format!("The test: {}", test["line"].as_str().unwrap_or_default()),
        false => format!("The test: {}", first_sentences(test["line"].as_str().unwrap_or_default())),
    });
    let next = next(&test, survey.as_ref(), &says, overlay.is_some(), asked.get("copy"), passes);
    let stage = test["stages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|stage| stage["passes"] == json!(false))
        .cloned();
    Ok(json!({
        "passes": passes,
        "line": line.join(" "),
        "test": {
            "passes": test["passes"], "line": test["line"], "differs": test["differs"], "said": test["said"],
            "failed": if survey.as_ref().is_some_and(|survey| survey.failed.is_some()) { json!("plays") } else { stage.map(|stage| stage["name"].clone()).unwrap_or(Value::Null) },
            "shots": survey.as_ref().map(|survey| survey.shots.as_slice()).unwrap_or_else(|| test["shots"].as_array().map(Vec::as_slice).unwrap_or(&[])).iter().filter(|shot| shot["changed"] == json!(true)).cloned().collect::<Vec<_>>(),
            "shots_unavailable": survey.as_ref().and_then(|survey| survey.shots_unavailable.as_ref()),
            "behind": test.get("behind").cloned().unwrap_or(Value::Null),
        },
        "differs_all": survey.as_ref().map(|survey| json!(survey.differs)),
        "outcome": survey.as_ref().map(|survey| json!(survey.outcome)),
        "expect": survey.as_ref().map(|survey| json!(survey.expected)),
        "steps": survey.as_ref().map(|survey| survey.steps),
        "why_no_outcome": why_not,
        "next": next,
        "ms": (started.elapsed().as_secs_f64() * 1000.0).round(),
    }))
}

/// The first two sentences of a test's line, which say where it first differs and what was
/// said; the rest stays in `test.line`.
fn first_sentences(line: &str) -> String {
    let mut ends = line.match_indices(". ").map(|(at, _)| at + 1);
    match (line.len() > 400, ends.nth(1)) {
        (true, Some(end)) => format!("{} (test.line says more)", &line[..end]),
        _ => line.to_owned(),
    }
}

/// A part as said, without the step it is said from and the mark that it writes over.
fn bare(part: &str) -> &str {
    let part = part.trim_end_matches('!');
    part.rsplit_once('@').map_or(part, |(part, _)| part)
}

/// Writes `edits` over the game's files into a folder of their own, each file whole:
/// `{path, text}` is a file's new text, `{path, find, replace}` replaces the one place
/// `find` is in the game's file. Refused in words when a path is not the game's or `find`
/// is not there exactly once.
fn written(session: &Session, edits: &[Value]) -> Result<PathBuf, RemoteError> {
    let home = match session.folder().as_os_str().is_empty() {
        true => Path::new("."),
        false => session.folder(),
    };
    let folder = home.join(".frost/prove/edits");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)
        .map_err(|error| bad(format!("{} could not be made ({error})", frost_platform::slashed(&folder))))?;
    if edits.is_empty() {
        return Err(bad(
            "\"edits\" is empty: give at least one {path, find, replace} or {path, text}.".into()
        ));
    }
    let mut texts: Vec<(String, String)> = Vec::new();
    for (at, edit) in edits.iter().enumerate() {
        let path = edit["path"].as_str().unwrap_or_default();
        let plain = !path.is_empty()
            && !path.starts_with('/')
            && !path.contains('\\')
            && path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != ".." && !part.starts_with('.'));
        if !plain {
            return Err(bad(format!("edits[{at}].path is \"{path}\": a file of the game, by its path from the project file's folder (main.luau, levels/one.toml).")));
        }
        let current = match texts.iter().position(|(known, _)| known == path) {
            Some(known) => Some(texts[known].1.clone()),
            None => fs::read_to_string(home.join(path)).ok(),
        };
        let text = match (edit.get("text").and_then(Value::as_str), edit.get("find").and_then(Value::as_str))
        {
            (Some(text), None) => text.to_owned(),
            (None, Some(find)) => {
                let replace = edit.get("replace").and_then(Value::as_str).ok_or_else(|| {
                    bad(format!(
                        "edits[{at}] has \"find\" and no \"replace\": give the text to put in its place."
                    ))
                })?;
                let current = current.ok_or_else(|| {
                    bad(format!("edits[{at}]: {path} is not a text file of the game, so nothing can be found in it: give {{path, text}} to write it whole."))
                })?;
                match current.matches(find).count() {
                    1 => current.replacen(find, replace, 1),
                    0 => return Err(bad(format!("edits[{at}]: \"find\" is not in {path}{}. Copy the text as the file has it, spaces and all.", nearest(&current, find)))),
                    count => return Err(bad(format!("edits[{at}]: \"find\" is in {path} {count} times: give more of the text around it, so it is there once."))),
                }
            }
            _ => {
                return Err(bad(format!(
                    "edits[{at}] is {edit}: give {{path, find, replace}} or {{path, text}}."
                )))
            }
        };
        match texts.iter_mut().find(|(known, _)| known == path) {
            Some((_, kept)) => *kept = text,
            None => texts.push((path.to_owned(), text)),
        }
    }
    for (path, text) in texts {
        let to = folder.join(&path);
        if let Some(parent) = to.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&to, text).map_err(|error| {
            bad(format!("{} could not be written ({error})", frost_platform::slashed(&to)))
        })?;
    }
    Ok(folder)
}

/// The line of `text` most like the first line of `find`, said as where it may be.
fn nearest(text: &str, find: &str) -> String {
    let first = find.lines().next().unwrap_or_default().trim();
    let words: Vec<&str> =
        first.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| word.len() > 2).collect();
    let best = text
        .lines()
        .enumerate()
        .map(|(at, line)| (words.iter().filter(|word| line.contains(**word)).count(), at, line))
        .filter(|(count, ..)| *count > 0)
        .max_by_key(|(count, at, _)| (*count, usize::MAX - at));
    match best {
        Some((_, at, line)) => format!(" (the line most like it is {}: `{}`)", at + 1, line.trim()),
        None => String::new(),
    }
}

/// The unchanged and the changed game, loaded beside the served one as the test played
/// them; why not, in words, when they cannot be (a test against a commit).
fn sides(
    session: &mut Session,
    asked: &Map<String, Value>,
    overlay: Option<&Path>,
) -> Result<(Session, Session), String> {
    let path = session.path().to_owned();
    let home = match session.folder().as_os_str().is_empty() {
        true => PathBuf::from("."),
        false => session.folder().to_owned(),
    };
    let folder = |key: &str| -> Option<PathBuf> {
        match asked.get(key)? {
            Value::String(name) => Some(PathBuf::from(name)),
            Value::Object(given) => given.get("folder").and_then(Value::as_str).map(PathBuf::from),
            _ => None,
        }
    };
    let loaded = |result: Result<Session, RemoteError>, what: &str| {
        result.map_err(|error| format!("{what} does not load: {error}"))
    };
    if let Some(copy) = asked.get("copy").and_then(Value::as_str) {
        let copied = crate::copies::proved::folder_of(session, copy)
            .ok_or_else(|| format!("there is no copy \"{copy}\""))?;
        let project = copied.join(path.file_name().unwrap_or_default());
        return Ok((loaded(Session::load(&path), "the game")?, loaded(Session::load(&project), "the copy")?));
    }
    let with: Vec<PathBuf> = asked
        .get("with")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|with| with.get("folder").and_then(Value::as_str).map(PathBuf::from))
        .rev()
        .collect();
    if asked.get("with").and_then(Value::as_array).is_some_and(|with| {
        with.len() != with.len().min(with.iter().filter(|one| one.get("folder").is_some()).count())
    }) {
        return Err("the run's ending is told for folders of \"with\", not copies".into());
    }
    let changed: Vec<PathBuf> = overlay
        .map(Path::to_owned)
        .or_else(|| folder("folder"))
        .into_iter()
        .chain(with.iter().cloned())
        .collect();
    match folder("before") {
        Some(before) => {
            let old = loaded(Session::load_over(&path, &with, &[], &before), "the game before")?;
            Ok((old, loaded(Session::load_over(&path, &changed, &[], &home), "the change")?))
        }
        None if changed.len() > with.len() => {
            let old = loaded(Session::load_over(&path, &with, &[], &home), "the game")?;
            Ok((old, loaded(Session::load_over(&path, &changed, &[], &home), "the change")?))
        }
        None => Err("a test against a commit is not played to its end: give the change as edits, a folder, a copy or before for the run's ending".into()),
    }
}

/// What playing both games to the end found.
struct Survey {
    differs: Vec<Value>,
    outcome: Vec<Value>,
    expected: Vec<Value>,
    failed: Option<(u64, String)>,
    steps: u64,
    shots: Vec<Value>,
    shots_unavailable: Option<String>,
}

/// Plays `old` and `new` on their recordings to the end of the change's `replay` (or the
/// step the change fails at), naming each part they differ in that `said` does not cover,
/// then compares how each ends and holds `new` to `expect`.
fn survey(old: &mut Session, new: &mut Session, said: &[String], expect: &[Value]) -> Survey {
    let end = new.replay().map_or(0, |replay| replay.steps);
    // Capture writers during this existing survey, without another replay per part.
    let _ = crate::blame::blame_on(new, &Args::of(&Map::new()));
    let mut writers = Vec::new();
    let mut shots = Vec::new();
    let mut shots_unavailable = None;
    let mut found: Vec<(String, u64)> = Vec::new();
    let mut unnamed = false;
    let mut failed = None;
    loop {
        let step = new.steps();
        if !unnamed {
            let owned: Vec<String> =
                said.iter().cloned().chain(found.iter().map(|(part, _)| part.clone())).collect();
            let without: Vec<&str> = owned.iter().map(String::as_str).collect();
            if !crate::sum::same_paired(old, new, None, &without).unwrap_or(true) {
                let before = found.len();
                named(old, new, &without, step, &mut found);
                for (part, _) in &found[before..] {
                    writers.push(first_writer(old, new, part, &without));
                }
                // A difference no part names alone: told by the test's own line.
                unnamed = found.len() == before;
            }
        }
        crate::prove_shots::at(old, new, &mut shots, &mut shots_unavailable);
        if step >= end {
            break;
        }
        if let Err(error) = new.step_recorded() {
            failed = Some((step + 1, error.to_string()));
            break;
        }
        if old.step_recorded().is_err() {
            break;
        }
    }
    let differs = found
        .into_iter()
        .zip(writers)
        .map(|((part, first), writer)| json!({"part": part, "first": first, "writer": writer}))
        .collect();
    Survey {
        differs,
        outcome: ending(old, new),
        expected: expected(new, expect),
        failed,
        steps: new.steps(),
        shots,
        shots_unavailable,
    }
}

/// The first differing field's writer, when a part names a thing's component.
fn first_writer(old: &Session, new: &Session, part: &str, without: &[&str]) -> Value {
    let Some((thing, component)) = part.rsplit_once('.') else { return Value::Null };
    let (Some(_was), Some(now)) = (old.world().named(thing), new.world().named(thing)) else {
        return Value::Null;
    };
    let (Ok(_a), Ok(b)) = (
        crate::commands::component(old.world(), component),
        crate::commands::component(new.world(), component),
    ) else {
        return Value::Null;
    };
    for field in new.world().schema(b).fields() {
        let only = format!("{part}.{}", field.name);
        if !crate::sum::same_paired(old, new, Some(&only), without).unwrap_or(true) {
            let writer = crate::blame::field_writer(new, now, b, &field.name);
            // Keep the useful location, not the eight-write history or source text.
            return json!({"kind": writer["kind"], "file": writer["file"], "line": writer["line"], "function": writer["function"]});
        }
    }
    Value::Null
}

/// The parts `old` and `new` differ in at `step` that `without` does not cover, added to
/// `found`: each component, as one thing's (`hero.Transform`) where named things differ
/// in it, `state:SCRIPT`, `entities`.
fn named(old: &Session, new: &Session, without: &[&str], step: u64, found: &mut Vec<(String, u64)>) {
    let world = new.world();
    let mut parts = crate::sum::parts_of(new);
    for part in crate::sum::parts_of(old) {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    for part in parts.iter().filter(|part| part.as_str() != "names") {
        // Overlap is not coverage: saying Transform.x does not say Transform.y.
        if crate::sum::same_paired(old, new, Some(part), without).unwrap_or(true) {
            continue;
        }
        let mut things = Vec::new();
        if let Ok(id) = crate::commands::component(world, part) {
            for entity in world.living().filter(|entity| world.has(*entity, id)) {
                let Some(name) = world.name_of(entity) else { continue };
                let thing = format!("{name}.{part}");
                if !crate::sum::same_paired(old, new, Some(&thing), without).unwrap_or(true) {
                    things.push(thing);
                }
            }
        }
        // Named things that differ are named; what differs beyond them is the component's.
        let only_named = !things.is_empty() && {
            let without: Vec<&str> =
                without.iter().copied().chain(things.iter().map(String::as_str)).collect();
            crate::sum::same_paired(old, new, Some(part), &without).unwrap_or(true)
        };
        for thing in things {
            found.push((thing, step));
        }
        if !only_named {
            found.push((part.clone(), step));
        }
    }
}

/// How the two runs end, where they differ: each field of the game's own components on
/// things paired by name (or the one thing that has it), each plain value at the top of
/// each script's `state`, and the scene.
fn ending(old: &Session, new: &Session) -> Vec<Value> {
    let mut rows = Vec::new();
    if old.game.scene_now != new.game.scene_now {
        rows.push(json!({"what": "scene", "was": old.game.scene_now, "now": new.game.scene_now}));
    }
    let own = own_components(new);
    let (was_world, now_world) = (old.world(), new.world());
    for component in &own {
        let (Ok(was_id), Ok(now_id)) = (
            crate::commands::component(was_world, component),
            crate::commands::component(now_world, component),
        ) else {
            continue;
        };
        let has = |world: &frost_core::World, id| {
            world.living().filter(|entity| world.has(*entity, id)).collect::<Vec<_>>()
        };
        let (was_things, now_things) = (has(was_world, was_id), has(now_world, now_id));
        let mut pairs = Vec::new();
        if let ([was], [now]) = (was_things.as_slice(), now_things.as_slice()) {
            pairs.push((*was, *now, now_world.name_of(*now).map(str::to_owned)));
        } else {
            for now in &now_things {
                let Some(name) = now_world.name_of(*now) else { continue };
                if let Some(was) = was_world.named(name).filter(|was| was_world.has(*was, was_id)) {
                    pairs.push((was, *now, Some(name.to_owned())));
                }
            }
        }
        let fields: Vec<String> =
            now_world.schema(now_id).fields().iter().map(|field| field.name.to_string()).collect();
        for (was, now, name) in pairs {
            for field in &fields {
                let (Ok(before), Ok(after)) =
                    (was_world.get(was, was_id, field), now_world.get(now, now_id, field))
                else {
                    continue;
                };
                if before != after {
                    rows.push(json!({
                        "what": format!("{component}.{field}"), "thing": name,
                        "was": crate::commands::field_value(&before),
                        "now": crate::commands::field_value(&after),
                    }));
                }
            }
        }
    }
    for script in new.scripts() {
        let (Some(Data::Table(was)), Some(Data::Table(now))) =
            (old.world().state(script), new.world().state(script))
        else {
            continue;
        };
        for (key, value) in now {
            let DataKey::Text(name) = key else { continue };
            let Some(shown) = plain(value) else { continue };
            let before = was
                .iter()
                .find(|(other, _)| matches!(other, DataKey::Text(other) if other == name))
                .and_then(|(_, value)| plain(value));
            if before.as_ref() != Some(&shown) {
                rows.push(
                    json!({"what": format!("state.{name}"), "script": script, "was": before, "now": shown}),
                );
            }
        }
    }
    // The game's own fields first, as they come; then state; at most MOST.
    rows.truncate(MOST);
    rows
}

/// A plain value of a script's state as JSON: a number, a string or true or false.
fn plain(value: &Data) -> Option<Value> {
    match value {
        Data::Bool(value) => Some(json!(value)),
        Data::Number(value) => Some(json!(value)),
        Data::Text(value) => Some(json!(value)),
        Data::Numbers(_) => Some(json!(value.text())),
        Data::Table(_) => None,
    }
}

/// The names of the components the project declares (`[components]`), not the engine's.
fn own_components(session: &Session) -> Vec<String> {
    let text = fs::read_to_string(session.path()).unwrap_or_default();
    match crate::project::parse(&text) {
        Ok(Some(project)) => project.components.iter().map(|schema| schema.name().to_owned()).collect(),
        _ => Vec::new(),
    }
}

/// One row of `outcome` in words: `Game.mode play (was win)`.
fn told(row: &Value) -> String {
    let show = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Null => "none".into(),
        other => other.to_string(),
    };
    // The one thing of a component named for it (`game` with its Game) needs no name.
    let what = row["what"].as_str().unwrap_or_default();
    let component = what.split('.').next().unwrap_or_default();
    let thing = row["thing"]
        .as_str()
        .filter(|thing| !thing.eq_ignore_ascii_case(component))
        .map(|thing| format!("{thing}'s "))
        .unwrap_or_default();
    format!(
        "{thing}{} {} (was {})",
        row["what"].as_str().unwrap_or_default(),
        show(&row["now"]),
        show(&row["was"])
    )
}

/// Each of `expect` held on `new` where its run ended: `{field: "Game.mode", entity?, op?,
/// value}` or `{state: "deaths", script?, op?, value}`, op one of = != < <= > >= (= when
/// left out).
fn expected(new: &Session, expect: &[Value]) -> Vec<Value> {
    let world = new.world();
    expect
        .iter()
        .map(|one| {
            let op = one["op"].as_str().unwrap_or("=");
            let wanted = &one["value"];
            let (said, now) = if let Some(field) = one["field"].as_str() {
                let now = field.split_once('.').and_then(|(component, name)| {
                    let id = crate::commands::component(world, component).ok()?;
                    let entity = match one["entity"].as_str() {
                        Some(entity) => world.named(entity)?,
                        None => world.living().find(|entity| world.has(*entity, id))?,
                    };
                    world.get(entity, id, name).ok().map(|value| crate::commands::field_value(&value))
                });
                (field.to_owned(), now)
            } else if let Some(key) = one["state"].as_str() {
                let scripts: Vec<&String> = match one["script"].as_str() {
                    Some(script) => new.scripts().iter().filter(|known| *known == script).collect(),
                    None => new.scripts().iter().collect(),
                };
                let now = scripts.iter().find_map(|script| {
                    let mut at = world.state(script)?;
                    for part in key.split('.') {
                        let Data::Table(entries) = at else { return None };
                        at = &entries.iter().find(|(name, _)| matches!(name, DataKey::Text(name) if name == part))?.1;
                    }
                    plain(at)
                });
                (format!("state.{key}"), now)
            } else {
                return json!({"expect": one.to_string(), "holds": false, "now": null, "why": "an expect is {field, value} or {state, value}"});
            };
            let holds = now.as_ref().is_some_and(|now| compare(now, op, wanted));
            json!({"expect": format!("{said} {op} {wanted}"), "holds": holds, "now": now})
        })
        .collect()
}

fn compare(now: &Value, op: &str, wanted: &Value) -> bool {
    match (now.as_f64(), wanted.as_f64()) {
        (Some(now), Some(wanted)) => match op {
            "=" | "==" => now == wanted,
            "!=" => now != wanted,
            "<" => now < wanted,
            "<=" => now <= wanted,
            ">" => now > wanted,
            ">=" => now >= wanted,
            _ => false,
        },
        _ => match op {
            "=" | "==" => now == wanted,
            "!=" => now != wanted,
            _ => false,
        },
    }
}

/// Which ending an `expect` of the next ask holds an outcome's row to: the change's own
/// (`now`) for a part the change said it moves, since that is the value it sets; the
/// unchanged run's (`was`) for any other, which the change was not meant to move.
fn side(row: &Value, says: &[String]) -> &'static str {
    let (thing, what) = (row["thing"].as_str().unwrap_or_default(), row["what"].as_str().unwrap_or_default());
    let part = format!("{thing}.{}", what.split('.').next().unwrap_or_default());
    match says.iter().any(|said| said.split('@').next() == Some(part.as_str())) {
        true => "now",
        false => "was",
    }
}

/// The asks to make after this answer, the likeliest first, at most three: each `{tool,
/// args, why}`, the tool as MCP names it.
fn next(
    test: &Value,
    survey: Option<&Survey>,
    says: &[String],
    edits: bool,
    copy: Option<&Value>,
    passes: bool,
) -> Vec<Value> {
    let mut next = Vec::new();
    if passes {
        match (edits, copy) {
            (true, _) => next.push(json!({"tool": null, "args": null, "why": "it holds: write the same edits into the game's files, then `frost test --write` keeps the run it now comes to"})),
            (false, Some(copy)) => next.push(json!({"tool": "copy_land", "args": {"copy": copy, "says": says}, "why": "it holds: land it (it reuses this test)"})),
            (false, None) => next.push(json!({"tool": null, "args": null, "why": "it holds: `frost test --write` keeps the run it now comes to"})),
        }
        return next;
    }
    let Some(survey) = survey else {
        return next;
    };
    if !survey.differs.is_empty() && test["passes"] != json!(true) {
        let mut all: Vec<String> = says.to_vec();
        all.extend(survey.differs.iter().filter_map(|one| one["part"].as_str().map(str::to_owned)));
        let mut args = json!({"says": all});
        if !survey.outcome.is_empty() {
            args["expect"] = json!(survey
                .outcome
                .iter()
                .filter(|row| row["what"]
                    .as_str()
                    .is_some_and(|what| what.contains('.') && !what.starts_with("state.")))
                .take(3)
                .map(|row| json!({"field": row["what"], "value": row[side(row, says)]}))
                .collect::<Vec<_>>());
        }
        let why = match survey.outcome.is_empty() {
            true => format!("say every part the change moves ({} found), if each is meant", survey.differs.len()),
            false => "say what the change moves, and hold the run to the ending it had: it fails until the change keeps that ending (or its recording is played again for the new one)".to_owned(),
        };
        next.push(json!({"tool": "change_prove", "args": args, "why": why}));
    }
    if survey.expected.iter().any(|one| one["holds"] != json!(true)) {
        next.push(json!({"tool": null, "args": null, "why": "the recorded input no longer comes to what is expected: the change goes too far for this recording (try a smaller one), or the recording must be played again for it: write the edits, and the game's pilot does (game_playtest); with none, game_try with until, then input_history"}));
    }
    if test["differs"]["writer"].is_string() {
        next.push(json!({"tool": "blame_value", "args": {"entity": test["differs"]["entity"], "component": test["differs"]["component"], "field": test["differs"]["field"], "step": test["differs"]["step"]}, "why": "who wrote the first value that differs"}));
    }
    next.truncate(3);
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change that says it moves a part is asked to end at the value it sets, never at
    /// the old one, which it can never hold; any other part, at the ending it had.
    #[test]
    fn the_next_ask_expects_a_said_part_s_new_ending_and_any_other_s_old_one() {
        let row = json!({"what": "Game.mode", "thing": "game", "was": "win", "now": "play"});
        assert_eq!(side(&row, &["game.Game@500".to_owned()]), "now");
        assert_eq!(side(&row, &["game.Game".to_owned(), "ball.Transform".to_owned()]), "now");
        assert_eq!(side(&row, &["ball.Transform".to_owned()]), "was");
    }
}
