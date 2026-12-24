//! What each command does. The declarations, with names, parameters and descriptions, are
//! in the files of `catalogue/`; a function here receives parameters that were already checked
//! against its declaration and returns the result object.

use std::path::Path;
use std::time::Duration;

use frost_core::{ComponentId, Data, DataKey, Entity, Role, SoundRequest, Value as FieldValue, World};
use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::check::Problem;
use crate::error::RemoteError;
use crate::game::Game;
use crate::goal::Goal;
use crate::session::Session;

mod values;
use values::number;
pub(crate) use values::{field_from, field_value};

mod capture;
mod entities;
mod frame;
mod ground;
mod input;
mod light;
mod picture;
mod render;
pub(crate) mod solid;
pub(crate) use capture::{input_capture, input_page, relative};
pub(crate) use entities::{world_entities, world_revision};
pub(crate) use frame::{asked_view, drawn_at, frame_at, frame_in, frame_view, hit};
pub(crate) use ground::ground_at;
pub(crate) use input::input_set;
pub(crate) use picture::frame_capture;
#[cfg(feature = "show")]
pub(crate) use picture::frame_show;
pub(crate) use render::{render_passes, render_reflections, through};

#[cfg(feature = "debug")]
mod debug;
#[cfg(feature = "debug")]
pub(crate) use debug::*;

/// The most steps one `game.step` runs, ten minutes of game time, so one request cannot
/// hold the connection for long.
pub(crate) const MAX_STEPS: u64 = 36_000;

/// Where a debugger holds a script stopped, for a client that is not the debugger's.
fn stopped(session: &Session) -> Value {
    #[cfg(feature = "debug")]
    if let Some((file, line, reason)) = session.stopped_at() {
        return json!({"file": file, "line": line, "reason": reason});
    }
    let _ = session;
    Value::Null
}

pub(crate) fn game_info(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let tuning: Vec<Value> = session
        .game
        .tuning
        .values()
        .map(|(entry, value)| {
            json!({"name": entry.name, "value": value, "default": entry.value, "min": entry.min, "max": entry.max, "step": entry.step, "about": entry.about})
        })
        .collect();
    let mut poses: Vec<&frost_core::PoseEvents> = session.game.animation.poses().iter().collect();
    poses.sort_by(|a, b| a.clip.cmp(&b.clip));
    let poses: Vec<Value> = poses
        .into_iter()
        .map(|pose| {
            let events: Vec<Value> =
                pose.events.iter().map(|(at, name)| json!({"at": at, "name": name})).collect();
            json!({"clip": pose.clip, "seconds": pose.seconds, "loops": pose.looped, "events": events})
        })
        .collect();
    Ok(json!({
        "project": frost_platform::slashed(session.path()),
        "title": session.title(),
        "step": session.steps(),
        "checksum": checksum(session),
        "scripts": session.scripts(),
        "scenes": session.scenes(),
        "scene": session.game.scene_now,
        "tuning": tuning,
        "poses": poses,
        "layers": crate::project::layers::listed(session.world()),
        "actions": session.actions(),
        "players": session.players(),
        "seed": session.seed(),
        "width": session.frame_size().0,
        "height": session.frame_size().1,
        "window": window(session),
        "display": display(session),
        "background": session.game.background,
        "filter": if session.game.smooth { "linear" } else { "nearest" },
        "warnings": session.warnings(),
        "stopped": stopped(session),
        "failed_step": session.game.failed,
        "whole": session.game.failed.is_none(),
        "csharp": csharp_info(session),
        "cooked": cooked(session),
        "taken_in": taken_in(session),
        "saves": saves_kept(session),
        "terrains": terrains(session),
        "acts": acts(session),
    }))
}

/// The project's acts, each a graph of states, for an editor to draw: `game.info`'s `acts`.
fn acts(session: &Session) -> Value {
    let go = |go: &frost_core::Go| {
        let when: Vec<String> = go.when.iter().map(frost_core::When::text).collect();
        json!({"to": go.to, "when": when, "fade": go.fade})
    };
    let acts = session.game.read_as.iter().flat_map(|project| &project.acting.acts);
    let acts: Vec<Value> = acts
        .map(|acts| {
            let states: Vec<Value> = (acts.states.iter())
                .map(|state| {
                    json!({"name": state.name, "clip": state.clip, "speed": state.speed, "send": state.send,
                           "go": state.go.iter().map(go).collect::<Vec<_>>()})
                })
                .collect();
            json!({"name": acts.name, "start": acts.start, "any": acts.any.iter().map(go).collect::<Vec<_>>(), "states": states})
        })
        .collect();
    Value::Array(acts)
}

/// The project's terrain sets, for a brush that paints them: `game.info`'s `terrains`.
fn terrains(session: &Session) -> Value {
    #[cfg(feature = "terrain")]
    let sets: Vec<Value> = (session.game.read_as.iter().flat_map(|project| &project.terrains))
        .map(|spec| {
            json!({"name": spec.name, "image": spec.image, "match": spec.set.matching().word(),
                   "terrains": spec.set.terrains().collect::<String>()})
        })
        .collect();
    #[cfg(not(feature = "terrain"))]
    let sets: Vec<Value> = {
        let _ = session; // a program without terrains reads none
        Vec::new()
    };
    Value::Array(sets)
}

/// Where an exported game keeps its saves on a phone and whether a phone backs them up:
/// `game.info`'s `saves`, null for a game whose scripts never name `save.`.
fn saves_kept(session: &Session) -> Value {
    if !session.uses_saves() {
        return Value::Null;
    }
    let id = session.id().unwrap_or("ID");
    json!({"id": session.id(), "ios": format!("Library/Application Support/{id}/saves"),
           "android": format!("files/.local/share/{id}/saves"), "backup": session.backup()})
}

/// The window the game is drawn into: `game.info`'s `window`, null with none.
pub(crate) fn window(session: &Session) -> Value {
    let Some(((width, height), scale, vsync)) = session.window() else { return Value::Null };
    let points = |pixels: u32| (f64::from(pixels) / f64::from(scale.max(0.01))).round();
    json!({"pixels": [width, height], "points": [points(width), points(height)], "scale": scale, "vsync": vsync})
}

/// What the game asks of the display: `game.info`'s and `profile.summary`'s `display`.
pub(crate) fn display(session: &Session) -> Value {
    let display = session.displayed();
    json!({"fps": display.fps, "scale": display.scale, "tier": session.tier()})
}

/// The files the session took in by itself: `game.info`'s `taken_in`.
fn taken_in(session: &Session) -> Value {
    let taken: Vec<Value> = session
        .taken_in()
        .iter()
        .map(|taken| {
            json!({"file": taken.file, "what": taken.what, "step": taken.step,
                   "ms": (taken.ms * 100.0).round() / 100.0, "error": taken.error})
        })
        .collect();
    Value::Array(taken)
}

/// What loading the game cooked: `game.info`'s `cooked`.
fn cooked(session: &Session) -> Value {
    #[cfg(feature = "render")]
    let cooked = &session.cooked;
    #[cfg(feature = "render")]
    return json!({"fresh": cooked.fresh(), "cached": cooked.cached, "ms": cooked.ms, "why": cooked.why});
    #[cfg(not(feature = "render"))]
    {
        let _ = session;
        json!({"fresh": 0, "cached": 0, "ms": 0, "why": null})
    }
}

pub(crate) fn game_check(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    Ok(checked(&session.problems(), session.folder()))
}

pub(crate) fn game_warm(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    session.warm()?;
    let (ready, of) = session.pipelines_ready().expect("warm opened the device");
    Ok(json!({"ready": ready, "of": of}))
}

pub(crate) fn assets_from(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let path = args.text("path").trim_start_matches("./");
    session.take_in_named(&session.folder().join(path));
    let sources = session.sources_hashing(&|sourced| sourced.path == path);
    match sources.iter().find(|sourced| sourced.path == path) {
        Some(sourced) => Ok(sourced.answer()),
        None => {
            let files: Vec<&str> = sources.iter().map(|sourced| sourced.path.as_str()).collect();
            Err(RemoteError::BadParams {
                command: "assets.from".to_owned(),
                problem: format!("the game loads no file \"{path}\". It loads: {}.", files.join(", ")),
            })
        }
    }
}

pub(crate) fn assets_sources(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    // A file is held to its hash only where its note says how it came (`changed`).
    let sources = session.sources_hashing(&|sourced| sourced.came().is_some());
    let unlicensed: Vec<&str> = sources.iter().filter(|s| s.unlicensed()).map(|s| s.path.as_str()).collect();
    Ok(
        json!({"files": sources.iter().map(|sourced| sourced.listed()).collect::<Vec<_>>(), "unlicensed": unlicensed}),
    )
}

/// What a check found, as one line of JSON: the object `game.check` returns,
/// `{errors, warnings, problems, csharp}`. `folder` is the project file's folder, which the
/// problems' files are named from. `frost check --json` prints this, and `frost serve` and
/// `frost mcp` end their standard error with it when a game does not load.
pub fn check_report(problems: &[Problem], folder: &Path) -> String {
    checked(problems, folder).to_string()
}

fn checked(problems: &[Problem], folder: &Path) -> Value {
    let errors = problems.iter().filter(|problem| problem.error).count();
    let listed: Vec<Value> = problems
        .iter()
        .map(|problem| {
            json!({
                "severity": if problem.error { "error" } else { "warning" },
                "code": problem.code,
                "file": problem.file_in(folder),
                "line": problem.line,
                "message": problem.message,
            })
        })
        .collect();
    json!({"errors": errors, "warnings": problems.len() - errors, "problems": listed, "csharp": csharp(folder)})
}

/// `game.info`'s `csharp`: what [`csharp`] says, and of each C# script whether it runs
/// compiled ahead of time (`"ahead"`), by the .NET runtime (`"runtime"`), or as Fusion's
/// machine code from the exported game's own library (`"fusion"`).
fn csharp_info(session: &Session) -> Value {
    let mut said = csharp(session.folder());
    if let Value::Object(fields) = &mut said {
        let scripts = session.game.scripts.compiled_ahead().into_iter();
        let scripts =
            scripts.map(|(name, ahead)| (name.to_owned(), json!(if ahead { "ahead" } else { "runtime" })));
        let fused = session.fused().into_iter().map(|name| (name.to_owned(), json!("fusion")));
        fields.insert("scripts".to_owned(), Value::Object(scripts.chain(fused).collect()));
    }
    said
}

/// Where a C# language server is started for the game in `folder`, and what the engine
/// compiles with: null for a game with no C# script.
fn csharp(folder: &Path) -> Value {
    #[cfg(feature = "dotnet")]
    if let Some(project) = frost_script::CsharpHost::project(folder) {
        return json!({
            "solution": frost_platform::slashed(&project.solution),
            "dotnet": project.dotnet.to_string(),
            "compiler": project.compiler,
        });
    }
    let _ = folder;
    Value::Null
}

pub(crate) fn game_step(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let steps = args.get("steps").and_then(Value::as_u64).unwrap_or(1);
    if !(1..=MAX_STEPS).contains(&steps) {
        return Err(RemoteError::BadParams {
            command: "game.step".into(),
            problem: format!("\"steps\" is {steps}, but must be from 1 to {MAX_STEPS}."),
        });
    }
    let until = args.get("until").map(|given| Goal::read(&session.game, ("game.step", "until"), given));
    let goal = until.transpose()?;
    let mut reached = false;
    for _ in 0..steps {
        #[cfg(feature = "script")]
        session.step().map_err(|error| crate::nil::since(session, error))?;
        #[cfg(not(feature = "script"))]
        session.step()?;
        // A script the debugger stopped holds its step open: the steps left are not run.
        if session.stopped() {
            break;
        }
        reached = goal.as_ref().is_some_and(|goal| goal.met(&session.game).is_some());
        if reached {
            break;
        }
    }
    // The checksum reads the whole world: a client that only shows the game leaves it out.
    let mut answer = match args.get("checksum") {
        None | Some(Value::Bool(true)) => clock(session),
        Some(Value::Bool(false)) => json!({"step": session.steps(), "checksum": null}),
        Some(other) => {
            let problem = format!("\"checksum\" is {other}, and it is true or false.");
            return Err(RemoteError::BadParams { command: "game.step".into(), problem });
        }
    };
    answer["reached"] = json!(reached);
    answer["stopped"] = stopped(session);
    Ok(answer)
}

pub(crate) fn game_seek(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let step = args.get("step").and_then(Value::as_u64).unwrap_or_default();
    if step > MAX_STEPS {
        return Err(RemoteError::BadParams {
            command: "game.seek".into(),
            problem: format!("\"step\" is {step}, but must be from 0 to {MAX_STEPS}."),
        });
    }
    let started = std::time::Instant::now();
    let (from, how) = session.seek_from(step)?;
    let mut sought = clock(session);
    sought["keyframes"] = session.frames.told();
    sought["from"] = json!(from);
    sought["started"] = json!(match how {
        crate::session::Start::Here => "here",
        crate::session::Start::Keyframe => "keyframe",
        crate::session::Start::Load => "load",
    });
    sought["replayed"] = json!(session.steps().saturating_sub(from));
    sought["ms"] = json!(started.elapsed().as_secs_f64() * 1000.0);
    Ok(sought)
}

pub(crate) fn game_time(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if let Some(rate) = args.get("rate").and_then(Value::as_f64) {
        let (slowest, fastest) = Session::RATES;
        if rate != 0.0 && !(f64::from(slowest)..=f64::from(fastest)).contains(&rate) {
            return Err(RemoteError::BadParams {
                command: "game.time".into(),
                problem: format!(
                    "\"rate\" is {rate}, but must be 0 (paused) or from {slowest} to {fastest}."
                ),
            });
        }
        session.set_rate(rate as f32);
    }
    Ok(json!({"step": session.steps(), "rate": session.rate()}))
}

pub(crate) fn game_reset(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    match args.get("seed").and_then(Value::as_u64) {
        Some(seed) if seed > u64::from(u32::MAX) => {
            return Err(RemoteError::BadParams {
                command: "game.reset".into(),
                problem: format!("\"seed\" is {seed}, but must be from 0 to {}.", u32::MAX),
            })
        }
        _ => {}
    }
    // Another frame first, so that one load answers for both.
    let side = |name| args.get(name).and_then(Value::as_u64);
    match (side("width"), side("height")) {
        (None, None) => {}
        (Some(width @ 1..=4096), Some(height @ 1..=4096)) => {
            session.resize(width as u32, height as u32)?;
        }
        _ => {
            return Err(RemoteError::BadParams {
                command: "game.reset".into(),
                problem: "\"width\" and \"height\" are given together, each from 1 to 4096.".into(),
            })
        }
    }
    match args.get("seed").and_then(Value::as_u64) {
        Some(seed) => session.reset_seeded(seed)?,
        None if side("width").is_some() => {}
        None => session.reset()?,
    }
    Ok(json!({"step": session.steps(), "checksum": checksum(session), "seed": session.seed()}))
}

pub(crate) fn world_get(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let entity = entity(session, args.text("entity"))?;
    let world = session.world();
    let wanted: Vec<ComponentId> = match args.get("component").and_then(Value::as_str) {
        Some(name) => {
            let component = component(world, name)?;
            // Reading a field reports a component the entity does not have.
            if !world.has(entity, component) {
                return Err(RemoteError::World(frost_core::WorldError::MissingComponent(name.to_owned())));
            }
            vec![component]
        }
        None => world.components().filter(|component| world.has(entity, *component)).collect(),
    };
    let mut components = Map::new();
    for component in wanted {
        let mut fields = Map::new();
        for field in world.schema(component).fields() {
            let value = world.get(entity, component, &field.name).map_err(RemoteError::World)?;
            fields.insert(field.name.clone(), field_value(&value));
        }
        components.insert(world.schema(component).name().to_owned(), Value::Object(fields));
    }
    Ok(json!({"entity": id(entity), "components": components}))
}

pub(crate) fn world_set(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let entity = entity(session, args.text("entity"))?;
    let (component_name, field) = (args.text("component"), args.text("field"));
    let component = component(session.world(), component_name)?;
    // Reading first reports a dead entity, a missing component or an unknown field, and
    // tells which type the field holds.
    let current = session.world().get(entity, component, field).map_err(RemoteError::World)?;
    let given = args.get("value").unwrap_or(&Value::Null);
    let value = field_from(&current, given, &format!("{component_name}.{field}"))?;
    let stored = field_value(&value);
    // A scale a collider cannot take is refused here, and the world left as it was: a
    // step would refuse it, with the game already changed. Inside a `world.apply` the
    // writes are held to it together, at the end.
    let physics = &session.game.physics;
    let before = (scales(component_name, field) && physics.simulated() && !physics.batch)
        .then(|| session.world().clone());
    session.world_mut().set(entity, component, field, value).map_err(RemoteError::World)?;
    if let Some(before) = before {
        if let Err(refused) = session.game.physics.scaled(&session.game.world) {
            *session.world_mut() = before;
            return Err(refused);
        }
    }
    Ok(json!({"entity": id(entity), "component": component_name, "field": field, "value": stored}))
}

/// Whether a field is one a collider's shape follows its thing's scale by: a scale, or
/// the shape that must take it.
pub(crate) fn scales(component: &str, field: &str) -> bool {
    matches!(
        (component, field),
        ("Scale", "x" | "y") | ("Transform", "sx" | "sy" | "sz") | ("Collider", "shape")
    )
}

pub(crate) fn world_components(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let file = session.path().file_name().map(|name| name.to_string_lossy().into_owned());
    let declared = &session.game.declared;
    let about = session.about();
    let world = session.world();
    let components: Vec<Value> = world
        .components()
        .map(|component| {
            let schema = world.schema(component);
            let fields: Vec<Value> = schema
                .fields()
                .iter()
                .map(|field| {
                    let kind = match field.default {
                        FieldValue::F32(_) => "f32",
                        FieldValue::I32(_) => "i32",
                        FieldValue::F64(_) => "f64",
                        FieldValue::U32(_) => "u32",
                        FieldValue::Bool(_) => "bool",
                        FieldValue::Str(_) => "str",
                    };
                    let role = match field.role {
                        Role::Plain => None,
                        Role::Color => Some("color"),
                        Role::Entity => Some("entity"),
                    };
                    let range = field.range.map(|range| json!({"min": range.min, "max": range.max, "step": range.step}));
                    let about = about.of(schema.name(), Some(&field.name));
                    let names: Vec<Value> = field.names.iter().map(|(name, number)| json!({"name": name, "number": number})).collect();
                    json!({"name": field.name, "type": kind, "default": field_value(&field.default), "role": role, "range": range, "words": field.words, "names": names, "about": about})
                })
                .collect();
            // Where the project file declares it, for an editor to open; null for one of
            // the engine's own.
            let line = declared.iter().find(|(name, _)| name == schema.name()).map(|(_, line)| line);
            let said = about.of(schema.name(), None);
            json!({"name": schema.name(), "about": said, "fields": fields, "declared": line.map(|line| json!({"file": file, "line": line}))})
        })
        .collect();
    Ok(json!({"components": components}))
}

pub(crate) fn scene_load(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let name = args.text("name");
    session.load_scene(name)?;
    Ok(json!({"scene": name, "step": session.steps(), "checksum": checksum(session)}))
}

pub(crate) fn script_reload(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let name = args.text("name");
    if !session.scripts().iter().any(|script| script == name) {
        return Err(RemoteError::UnknownName {
            what: "script",
            name: name.to_owned(),
            known: session.scripts().to_vec(),
        });
    }
    // While the debugger holds a script stopped, the swap waits for that step to end.
    let queued = session.stopped();
    let source = args.text("source");
    // A save of this very code was taken in before this command, and its client now hands it
    // over as well: it is loaded once. Handed over again, it is loaded again.
    let saved = session.game.saved_code.iter().position(|script| script == name);
    let took = saved.map(|at| session.game.saved_code.remove(at)).is_some();
    if !took || queued || !session.runs(name, source) {
        session.reload(name, source)?;
    }
    Ok(json!({"name": name, "step": session.steps(), "queued": queued}))
}

pub(crate) fn script_state(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let only = args.get("name").and_then(Value::as_str);
    if let Some(name) = only.filter(|name| !session.scripts().iter().any(|script| script == name)) {
        return Err(RemoteError::UnknownName {
            what: "script",
            name: name.to_owned(),
            known: session.scripts().to_vec(),
        });
    }
    let (mut states, mut kinds) = (Map::new(), Map::new());
    for script in session.scripts().iter().filter(|script| only.is_none_or(|only| only == *script)) {
        let state = session.world().state(script).map_or_else(|| json!({}), data_value);
        states.insert(script.clone(), state);
        let known: Map<String, Value> = session
            .game
            .scripts
            .kinds(script)
            .into_iter()
            .map(|(key, kind)| (key.to_owned(), json!(kind)))
            .collect();
        if !known.is_empty() {
            kinds.insert(script.clone(), Value::Object(known));
        }
    }
    Ok(json!({"step": session.steps(), "states": states, "kinds": kinds}))
}

/// Every name `[input.keys]` binds, with the code a browser gives the key: the keys, a
/// pad's sticks, the pointer's motions. A stick's and a motion's code is its name.
fn bound_names() -> impl Iterator<Item = (String, String)> {
    let sticks = frost_platform::Stick::all().map(|stick| stick.name());
    let motions = frost_platform::Relative::all().map(|motion| motion.name());
    frost_platform::Key::all()
        .map(|key| (key.name(), key.code().to_string()))
        .chain(sticks.chain(motions).map(|name| (name.to_owned(), name.to_owned())))
}

/// Every name `[input.keys]` binds: what `input.keys` lists as `names` and what
/// `frost schema --kind project` says a bound key may be.
pub fn bindable() -> Vec<String> {
    bound_names().map(|(name, _)| name).collect()
}

pub(crate) fn input_keys(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let keys: Vec<Value> = session
        .keys()
        .iter()
        .map(|binding| match &binding.negative {
            None => json!({"action": binding.action, "player": binding.player, "key": binding.positive, "negative": null, "positive": null}),
            Some(negative) => json!({"action": binding.action, "player": binding.player, "key": null, "negative": negative, "positive": binding.positive}),
        })
        .collect();
    let names: Vec<Value> = bound_names().map(|(name, code)| json!({"name": name, "code": code})).collect();
    let pointer = session.pointer().map(|bound| json!({"x": bound.x, "y": bound.y, "player": bound.player}));
    let fingers: Vec<Value> = session
        .fingers()
        .iter()
        .map(|slot| {
            let [x, y, w, h] = slot.region;
            json!({"region": {"x": x, "y": y, "w": w, "h": h}, "x": slot.x, "y": slot.y, "press": slot.press, "player": slot.player, "stick": slot.stick, "shown": slot.shown, "label": slot.label, "made": slot.generated})
        })
        .collect();
    Ok(json!({"keys": keys, "names": names, "pointer": pointer, "fingers": fingers}))
}

pub(crate) fn tuning_set(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let name = args.text("name");
    let value = args.get("value").and_then(Value::as_f64).unwrap_or_default();
    session.tune(name, value)?;
    // Whether a script reads the value each time or copied it once is not known here.
    let applies = format!(
        "Now, where a script reads tuning.{name} as it uses it. Where one copied it into a variable of its own as it loaded, not until game.reset or game.seek, which load the game with the value in place."
    );
    Ok(json!({"name": name, "value": value, "step": session.steps(), "applies": applies}))
}

pub(crate) fn input_history(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let tuned: Vec<Value> = session
        .tuned()
        .into_iter()
        .map(|(step, name, value)| json!({"step": step, "name": name, "value": value}))
        .collect();
    Ok(json!({
        "step": session.steps(),
        "seed": session.seed(),
        "recording": session.recording(),
        "tuning": tuned,
        "edits": session.edits(),
    }))
}

/// Plain data as JSON. A table whose keys are exactly 1 to n is a list; a table with no
/// keys is an empty object; any other table is an object, with a number key written as
/// text. A number that is not finite has no JSON number, and is written as the text
/// `"Infinity"`, `"-Infinity"` or `"NaN"`: what JavaScript's `Number` and Python's
/// `float` read back, and three things apart, where a null would be all three and an
/// absent value too.
pub(crate) fn data_value(data: &Data) -> Value {
    // A whole number is written without a fraction, so a counter reads `3` and not `3.0`.
    let finite = |number: f64| match number {
        whole if whole.fract() == 0.0 && whole.abs() < 9_007_199_254_740_992.0 => json!(whole as i64),
        other if other.is_finite() => json!(other),
        nan if nan.is_nan() => json!("NaN"),
        up if up > 0.0 => json!("Infinity"),
        _ => json!("-Infinity"),
    };
    match data {
        Data::Bool(value) => json!(value),
        Data::Number(value) => finite(*value),
        Data::Text(value) => json!(value),
        Data::Numbers(_) => json!(data.text()),
        Data::Table(entries) => {
            let listed = entries
                .iter()
                .enumerate()
                .all(|(at, (key, _))| matches!(key, DataKey::Number(key) if *key == (at + 1) as f64));
            if listed && !entries.is_empty() {
                return entries.iter().map(|(_, value)| data_value(value)).collect();
            }
            let named = entries.iter().map(|(key, value)| {
                let key = match key {
                    DataKey::Number(key) => key.to_string(),
                    DataKey::Text(key) => key.to_string(),
                };
                (key, data_value(value))
            });
            Value::Object(named.collect())
        }
    }
}

pub(crate) fn events_read(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let (world, only) = (session.world(), args.get("name").and_then(Value::as_str));
    let events: Vec<Value> = world
        .new_events()
        .iter()
        .map(|event| (world.event_name(event.id), event))
        .filter(|(name, _)| only.is_none_or(|only| only == *name))
        .map(|(_, event)| event_value(world, event))
        .collect();
    Ok(json!({"step": session.steps(), "events": events}))
}

/// One event as the protocol writes it.
pub(crate) fn event_value(world: &World, event: &frost_core::Event) -> Value {
    json!({
        "name": world.event_name(event.id),
        "entity": event.entity.map(id),
        "other": event.other.map(id),
        "value": event.value.as_ref().map(field_value),
    })
}

pub(crate) fn physics_read(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let [shapes, contacts, joints, vehicles] = session.game.physics.drawn();
    let paused = session.world().state(frost_core::PHYSICS_PAUSED) == Some(&frost_core::Data::Bool(true));
    Ok(json!({
        "step": session.steps(), "paused": paused, "shapes": shapes, "contacts": contacts, "joints": joints,
        "vehicles": vehicles,
    }))
}

pub(crate) fn ui_tree(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let (player, game) = (session.shown_player(), &mut session.game);
    let (leaves, modal) = game.interface.tree(&game.world, player, &mut game.painter)?;
    let called = |entity: Entity| game.world.name_of(entity).map_or_else(|| id(entity), str::to_owned);
    let focus = leaves.iter().find(|leaf| leaf.focused).map(|leaf| called(leaf.entity));
    let nodes: Vec<Value> = leaves
        .iter()
        .map(|leaf| {
            json!({
                "entity": id(leaf.entity),
                "name": game.world.name_of(leaf.entity),
                "parent": leaf.parent.map(id),
                "x": number(leaf.at.0),
                "y": number(leaf.at.1),
                "w": number(leaf.size.0),
                "h": number(leaf.size.1),
                "turn": number(leaf.turn),
                "shown": leaf.shown,
                "kind": leaf.kind,
                "value": leaf.value.as_ref().map(field_value),
                "off": leaf.off,
                "locked": leaf.locked,
                "text": leaf.text,
            })
        })
        .collect();
    let modal = modal.map(called);
    Ok(json!({"step": session.steps(), "focus": focus, "modal": modal, "nodes": nodes}))
}

pub(crate) fn ui_focus(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let node = entity(session, args.text("entity"))?;
    frost_core::ask_focus(&mut session.game.world, node);
    session.game.settle()?;
    let game = &mut session.game;
    let user = game.world.eyes(frost_core::PlayerId(0)).owner(node).unwrap_or(frost_core::PlayerId(0));
    let (leaves, _) = game.interface.tree(&game.world, user, &mut game.painter)?;
    let called = |entity: Entity| game.world.name_of(entity).map_or_else(|| id(entity), str::to_owned);
    let focus = leaves.iter().find(|leaf| leaf.focused).map(|leaf| called(leaf.entity));
    Ok(json!({"step": session.steps(), "focus": focus}))
}

pub(crate) fn audio_requests(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let since = args.get("since").and_then(Value::as_u64).unwrap_or(0);
    let music =
        session.music().map(|(name, since, paused)| json!({"name": name, "since": since, "paused": paused}));
    let requests: Vec<Value> = session
        .sound_requests()
        .iter()
        .filter(|(step, _)| *step >= since)
        .map(|(step, request)| {
            if let Some(mut value) = crate::sound::loop_json(request) {
                value["request"] = value["how"].take();
                value.as_object_mut().unwrap().remove("how");
                value["step"] = json!(step);
                return value;
            }
            let (mut seconds, mut place, mut on) = (None, None, None);
            let (kind, name, volume, pitch) = match request {
                SoundRequest::Play { name, volume, pitch, pan, .. } => {
                    place = Some(*pan);
                    ("play", Some(name.as_str()), Some(*volume), Some(*pitch))
                }
                SoundRequest::Loop { .. } | SoundRequest::SetLoop { .. } | SoundRequest::StopLoop(_) | SoundRequest::StopLoops | SoundRequest::Crossfade { .. } => unreachable!("handled above"),
                SoundRequest::Music { name, volume } => ("music", Some(name.as_str()), Some(*volume), None),
                SoundRequest::Haptic(kind, _) => ("haptic", Some(kind.name()), None, None),
                SoundRequest::StopMusic { seconds: over } => {
                    seconds = Some(*over);
                    ("stop", None, None, None)
                }
                SoundRequest::Volume(volume) => ("volume", None, Some(*volume), None),
                SoundRequest::EffectsVolume(volume) => ("effects", None, Some(*volume), None),
                SoundRequest::Mono(to) => {
                    on = Some(*to);
                    ("mono", None, None, None)
                }
                SoundRequest::PauseMusic => ("pause", None, None, None),
                SoundRequest::ResumeMusic => ("resume", None, None, None),
                SoundRequest::MusicVolume { volume, seconds: over } => {
                    seconds = Some(*over);
                    ("fade", None, Some(*volume), None)
                }
            };
            let mut said = json!({"step": step, "request": kind, "name": name, "volume": volume, "pitch": pitch, "pan": place, "seconds": seconds});
            // Said only of the one request that has it, so every other line is as it was.
            if let Some(on) = on {
                said["on"] = json!(on);
            }
            if let Some(player) = request.player() {
                said["player"] = json!(player.0);
            }
            said
        })
        .collect();
    Ok(
        json!({"step": session.steps(), "made": session.sounds_made(), "sounds": session.sounds(), "requests": requests, "music": music}),
    )
}

pub(crate) fn script_reloads(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let millis = |time: Option<Duration>| time.map(|time| milliseconds(time.as_nanos() as u64));
    let reloads: Vec<Value> = session
        .reloads()
        .iter()
        .map(|reload| {
            json!({
                "number": reload.number,
                "script": reload.script,
                "step": reload.step,
                "source": if reload.from_file { "file" } else { "command" },
                "ok": reload.error.is_none(),
                "error": reload.error,
                "ms_to_step": millis(reload.to_step),
                "ms_to_screen": millis(reload.to_screen),
                "ms_from_save": millis(reload.save_to_screen),
                "ms_compile": millis(reload.compile),
                "state": reload.state,
            })
        })
        .collect();
    Ok(json!({"reloads": reloads}))
}

pub(crate) fn profile_frame(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    match args.get("step") {
        None => {}
        Some(Value::Number(step)) if step.as_u64().is_some_and(|step| step > 0) => {
            return Ok(crate::query::recorded(step.as_u64().unwrap_or_default(), session.steps()));
        }
        Some(other) => {
            let problem = format!("\"step\" is {other}, and it is a step, 1 or more.");
            return Err(RemoteError::BadParams { command: "profile.frame".into(), problem });
        }
    }
    // A frame that only answered a read draws nothing, and is not the one a person asks of.
    let Some((step, frame)) = frost_profile::last_drawn_frame() else {
        let why = match frost_profile::frame_number() {
            1 => "no frame has ended yet: nothing has been asked or played",
            _ => "no frame drew a picture: this session has no window and drew nothing (frame.capture draws one; frost bench --draw and frost profile summary draw each step)",
        };
        return Ok(
            json!({"frame": 0, "step": null, "total_ms": 0.0, "spans": [], "counters": [], "why": why}),
        );
    };
    let spans: Vec<Value> = frame
        .spans
        .iter()
        .map(|span| {
            json!({
                "name": span.name,
                "count": span.count,
                "total_ms": milliseconds(span.total_ns),
                "max_ms": milliseconds(span.max_ns),
            })
        })
        .collect();
    let counters: Vec<Value> =
        frame.counters.iter().map(|counter| json!({"name": counter.name, "value": counter.value})).collect();
    Ok(json!({
        "frame": frame.number,
        "step": step,
        "total_ms": milliseconds(frame.total_ns),
        "spans": spans,
        "counters": counters,
        "gpu": crate::profiling::gpu_of(frame.number),
        "why": null,
    }))
}

/// Nanoseconds as milliseconds, to the microsecond.
pub(crate) fn milliseconds(nanos: u64) -> f64 {
    (nanos / 1_000) as f64 / 1_000.0
}

/// The step count and the checksum: the result of every command that moves the clock.
pub(crate) fn clock(session: &Session) -> Value {
    json!({"step": session.steps(), "checksum": checksum(session)})
}

/// The checksum as text, because a 64-bit number does not survive JSON's doubles.
fn checksum(session: &Session) -> String {
    format!("{:016x}", session.checksum())
}

/// An entity's stable id: `e`, its slot, a dot, its generation. A slot is reused after a
/// despawn with the next generation, so an id never comes to mean a different entity.
pub(crate) fn id(entity: Entity) -> String {
    format!("e{}.{}", entity.index(), entity.generation())
}

/// Finds a living entity by name or by id. A name wins over an id.
pub(crate) fn entity(session: &Session, text: &str) -> Result<Entity, RemoteError> {
    thing(&session.game, text)
}

/// [`entity`], for a game with no session around it.
pub(crate) fn thing(game: &Game, text: &str) -> Result<Entity, RemoteError> {
    let world = &game.world;
    world.named(text).or_else(|| by_id(world, text)).ok_or_else(|| RemoteError::UnknownEntity {
        entity: text.to_owned(),
        scene: game.scene_now.clone(),
        step: game.time.steps(),
    })
}

/// The living entity whose id, as [`id`] writes it, is `text`: found by its slot, not by
/// writing the id of every living entity (87,000 in a city) to compare.
pub(crate) fn by_id(world: &World, text: &str) -> Option<Entity> {
    let (slot, _) = text.strip_prefix('e')?.split_once('.')?;
    let entity = world.entity_at(slot.parse().ok()?)?;
    (id(entity) == text).then_some(entity)
}

pub(crate) fn component(world: &World, name: &str) -> Result<ComponentId, RemoteError> {
    world.component(name).ok_or_else(|| RemoteError::UnknownName {
        what: "component",
        name: name.to_owned(),
        known: world.components().map(|component| world.schema(component).name().to_owned()).collect(),
    })
}

/// Standard base64 with padding (RFC 4648), as `frame.capture` returns a picture and as
/// a WebSocket handshake needs.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group =
            chunk.iter().fold(0u32, |group, byte| group << 8 | u32::from(*byte)) << (8 * (3 - chunk.len()));
        for at in 0..4 {
            match at <= chunk.len() {
                true => text.push(ALPHABET[(group >> (18 - 6 * at)) as usize & 63] as char),
                false => text.push('='),
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_test_vectors() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (plain, encoded) in cases {
            assert_eq!(base64(plain.as_bytes()), encoded);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn floats_are_written_the_short_way_and_non_finite_ones_as_null() {
        assert_eq!(number(0.1).to_string(), "0.1");
        assert_eq!(number(118.0).to_string(), "118.0");
        assert_eq!(number(f32::NAN), Value::Null);
        assert_eq!(number(f32::INFINITY), Value::Null);
    }

    #[test]
    fn a_kept_number_that_is_not_finite_is_written_as_text_that_tells_which() {
        let kept = |number: f64| data_value(&Data::Number(number)).to_string();
        assert_eq!(kept(f64::INFINITY), "\"Infinity\"");
        assert_eq!(kept(f64::NEG_INFINITY), "\"-Infinity\"");
        assert_eq!(kept(f64::NAN), "\"NaN\"");
        assert_eq!(kept(-0.0), "0");
        assert_eq!(kept(2.5), "2.5");
    }
}
