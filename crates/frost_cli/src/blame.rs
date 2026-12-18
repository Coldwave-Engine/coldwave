//! `frost blame`: why a value is what it is, or what is drawn at a pixel.
//!
//! ```text
//! $ frost blame fixtures/platformer/game.toml --step 400 hero.Transform.x --history 2
//! hero.Transform.x is 595.0 at step 400
//!   script main.luau:59 in place: steps 1 to 400, 400 writes, from 56.0
//!     called from main.luau:555 in draw
//!     called from main.luau:644 in turn
//!   script main.luau:42 in sprite: step 0, 1 write, from 0.0
//!     called from main.luau:183 in build
//!     called from main.luau:659 in start
//! $ frost blame fixtures/ballast/game.toml --step 60 --pixel 240,484
//! pixel 240,484 at step 60: 1 drawn there
//!   hold (e14.0): Sprite, layer -10, covers 255 of 255
//!     made by scene common.toml:13 in step 0
//!     Transform.x is 240.0: scene common.toml:14: step 0, 1 write, from 0.0
//!     Transform.y is 135.0: scene common.toml:14: step 0, 1 write, from 0.0
//!     Sprite.layer is -10: scene common.toml:15: step 0, 1 write, from 0
//! ```
//!
//! The game is loaded with the world keeping who writes each field, played on its
//! recorded input (or the recording `--input` names) to the step asked, and asked what
//! the protocol's `blame.value` or `blame.pixel` answers; `--json` prints that answer
//! as it is, on one line. Nothing is drawn and no window is opened.

use std::fs;
use std::path::PathBuf;

use frost_remote::{RemoteError, Session, Trust};
use serde_json::{json, Map, Value};

use crate::run::RunError;

const USAGE: &str = "Usage: frost blame GAME.toml [--input RUN.toml] [--step N] (ENTITY.COMPONENT.FIELD [--history N] | --pixel X,Y) [--json]";

/// `frost help blame` prints this.
pub(crate) const HELP: &str = "\
frost blame: why a value is what it is

Usage:
  frost blame GAME.toml [--input RUN.toml] [--step N] ENTITY.COMPONENT.FIELD [--history N] [--json]
  frost blame GAME.toml [--input RUN.toml] [--step N] --pixel X,Y [--json]

The game is played with no window on its recorded input, or on the recording --input
names, to step N (left out: the steps of the project's `replay`, or 0), with the world
keeping who writes every field. Then one question is answered.

ENTITY.COMPONENT.FIELD  Who wrote the field last: hero.Transform.x. ENTITY is a name or
                        an id (e12.0). The answer is the value, then one line a run of
                        writes, the latest first: who, in which steps, how many writes,
                        and the value before. --history N gives up to N runs (1 to 8;
                        left out: 1). A run is every write by one writer with no other
                        writer between.
--pixel X,Y             What is drawn at a pixel of the frame, X from its left edge and
                        Y from its top, as in a picture of it: every entity that draws
                        there, the one in front first, with the component it draws
                        with, its layer, who made it, and who last wrote its place
                        (Transform.x, Transform.y) and its layer. No picture is taken.
--json                  Print the answer of the protocol's blame.value or blame.pixel
                        instead, as one line of JSON.

Who a writer is:
  scene FILE:LINE              a line of a scene file, when the scene was loaded
  script FILE:LINE in NAME     a line of a script, and the function it is in: the line
                               that called the engine. Under it, `called from`: up to
                               two functions that called that one, the nearest first,
                               so a write through a helper names who used the helper
  physics, ui, animation       one of the engine's systems. Physics adds what a mover
                               stood on; it does not say what a body hit
  a client                     a command of the protocol, with the trust it had
  the default                  nobody wrote it: it is what the component declares

Over the protocol the same is blame.on, blame.value, blame.entity and blame.pixel
(`frost protocol blame.value`). Keeping writers changes nothing in the game: checksums
and frames are the same with it. It costs about a tenth of a step while it is on, and
nothing while it is off.";

/// What was asked.
enum Asked {
    Field(String, usize),
    Pixel(u64, u64),
}

/// A function of a script on the way to a write: its file and line, and its name.
pub(crate) fn frame(frame: &Value) -> String {
    let place = format!("{}:{}", frame["file"].as_str().unwrap_or("?"), frame["line"]);
    match frame["function"].as_str() {
        Some(function) => format!("{place} in {function}"),
        None => place,
    }
}

/// Who wrote, in words, from the `writer` of an answer. `named` is an entity as a
/// reader knows it: its scene name beside its id.
pub(crate) fn who(writer: &Value, named: &dyn Fn(&str) -> String) -> String {
    let text = |key: &str| writer[key].as_str().unwrap_or("?").to_owned();
    match writer["kind"].as_str().unwrap_or_default() {
        "scene" => format!("scene {}:{}", text("file"), writer["line"]),
        "script" => format!("script {}", frame(writer)),
        "system" => match writer.get("on") {
            Some(Value::String(ground)) => format!("{}, standing on {}", text("system"), named(ground)),
            Some(_) => format!("{}, standing on an entity that is gone", text("system")),
            None => text("system"),
        },
        "client" => format!("a client with {} trust", text("trust")),
        "default" => "the default: nobody wrote it".to_owned(),
        "unknown" => "not known: it was written before writes were kept".to_owned(),
        _ => "the engine".to_owned(),
    }
}

/// Prints the functions that called a script's writing line, the nearest first, each on
/// a line under it.
fn callers(writer: &Value, indent: &str) {
    for caller in writer["callers"].as_array().into_iter().flatten() {
        println!("{indent}called from {}", frame(caller));
    }
}

/// A run of writes on one line: who, when, how many, and the value before.
fn run(writer: &Value, named: &dyn Fn(&str) -> String) -> String {
    let Some(writes) = writer["writes"].as_u64() else { return who(writer, named) };
    let steps = match (&writer["first"], &writer["last"]) {
        (first, last) if first == last => format!("step {first}"),
        (first, last) => format!("steps {first} to {last}"),
    };
    let count = if writes == 1 { "1 write".to_owned() } else { format!("{writes} writes") };
    format!("{}: {steps}, {count}, from {}", who(writer, named), writer["old"])
}

/// `frost blame`: reads the arguments, plays the game and prints the answer.
pub(crate) fn blame(args: &[String]) -> Result<(), RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut input, mut step, mut field) = (None, None, None, None);
    let (mut pixel, mut history, mut as_json) = (None, None, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        let number = |text: &String, what: &str| {
            text.parse::<u64>().map_err(|_| wrong(format!("`{arg}` needs {what}, and `{text}` is not one.")))
        };
        match arg.as_str() {
            "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--json" => as_json = true,
            "--input" => input = Some(PathBuf::from(value("a recording file name")?)),
            "--step" => step = Some(number(value("a step")?, "a whole number of steps")?),
            "--history" => history = Some(number(value("a number of runs")?, "a number of runs, 1 to 8")?),
            "--pixel" => {
                let text = value("a pixel as X,Y")?;
                let at = text
                    .split_once(',')
                    .ok_or_else(|| wrong(format!("`--pixel` is X,Y, and `{text}` is not.")));
                let (x, y) = at?;
                pixel = Some((
                    number(&x.to_owned(), "a pixel as X,Y")?,
                    number(&y.to_owned(), "a pixel as X,Y")?,
                ));
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost blame`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            name if field.is_none() => field = Some(name.to_owned()),
            extra => {
                return Err(wrong(format!(
                    "`{extra}` is a second field. `frost blame` answers one question."
                )))
            }
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    let asked = match (field, pixel) {
        (Some(field), None) => Asked::Field(field, history.unwrap_or(1) as usize),
        (None, Some((x, y))) if history.is_none() => Asked::Pixel(x, y),
        (None, Some(_)) => return Err(wrong("`--history` goes with a field, not with `--pixel`.".into())),
        (Some(_), Some(_)) => return Err(wrong("a field or `--pixel`, not both.".into())),
        (None, None) => {
            return Err(wrong(
                "what about? Name a field as ENTITY.COMPONENT.FIELD, or a pixel with `--pixel X,Y`.".into(),
            ))
        }
    };

    let mut session = Session::load(&game)?;
    crate::run::warn("frost blame", &session);
    let ask = |session: &mut Session, command: &str, params: Value| {
        let params = params.as_object().cloned().unwrap_or_else(Map::new);
        frost_remote::call(session, Trust::Write, command, &params)
    };
    // Writers are kept from the first write, so the answer goes back to the scene files.
    ask(&mut session, "blame.on", json!({}))?;
    if let Some(file) = &input {
        let text = fs::read_to_string(file)
            .map_err(|error| RemoteError::Read { path: file.clone(), reason: error.to_string() })?;
        session.play_recording(file, &text)?;
    }
    let step = step.or(session.replay().map(|replay| replay.steps)).unwrap_or(0);
    match input {
        // A seek would load the game again, and with it the project's own recording: the
        // one --input names is played step by step, as `frost run --input` plays it.
        Some(_) => {
            while session.steps() < step {
                session.step_recorded()?;
            }
        }
        None => session.seek(step)?,
    }
    // An entity an answer names by id is printed with its scene name, when it has one.
    let living = ask(&mut session, "world.entities", json!({}))?;
    let pair =
        |entity: &Value| Some((entity["id"].as_str()?.to_owned(), entity["name"].as_str()?.to_owned()));
    let names: Vec<(String, String)> =
        living["entities"].as_array().into_iter().flatten().filter_map(pair).collect();
    let named = |id: &str| match names.iter().find(|(known, _)| known == id) {
        Some((_, name)) => format!("{name} ({id})"),
        None => id.to_owned(),
    };
    match asked {
        Asked::Field(name, history) => {
            // An id has a dot in it (e12.0), so the name is read from its end.
            let mut parts = name.rsplitn(3, '.');
            let (Some(field), Some(component), Some(entity)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(wrong(format!(
                    "`{name}` is not ENTITY.COMPONENT.FIELD, as in hero.Transform.x."
                )));
            };
            let params =
                json!({"entity": entity, "component": component, "field": field, "history": history});
            let answer = ask(&mut session, "blame.value", params)?;
            if as_json {
                println!("{answer}");
                return Ok(());
            }
            println!("{name} is {} at step {step}", answer["value"]);
            let runs = answer["history"].as_array().filter(|runs| !runs.is_empty());
            for writer in runs.map_or(std::slice::from_ref(&answer["writer"]), Vec::as_slice) {
                println!("  {}", run(writer, &named));
                callers(writer, "    ");
            }
        }
        Asked::Pixel(x, y) => {
            let answer = ask(&mut session, "blame.pixel", json!({"x": x, "y": y}))?;
            if as_json {
                println!("{answer}");
                return Ok(());
            }
            let hits = answer["hits"].as_array().map_or(&[][..], Vec::as_slice);
            match hits.len() {
                0 => println!("pixel {x},{y} at step {step}: nothing is drawn there but the background"),
                1 => println!("pixel {x},{y} at step {step}: 1 drawn there"),
                count => {
                    println!("pixel {x},{y} at step {step}: {count} drawn there, the one in front first")
                }
            }
            for hit in hits {
                let id = hit["entity"].as_str().unwrap_or_default();
                let name = named(id);
                let kind = hit["kind"].as_str().unwrap_or_default();
                let added = if hit["added"] == true { ", added to what is behind" } else { "" };
                println!("  {name}: {kind}, layer {}, covers {} of 255{added}", hit["layer"], hit["alpha"]);
                match &hit["made"] {
                    Value::Null => println!("    made before writes were kept"),
                    made => println!("    made by {} in step {}", who(made, &named), made["step"]),
                }
                callers(&hit["made"], "      ");
                for placed in hit["placed"].as_array().into_iter().flatten() {
                    let component = placed["component"].as_str().unwrap_or_default();
                    let field = placed["field"].as_str().unwrap_or_default();
                    println!(
                        "    {component}.{field} is {}: {}",
                        placed["value"],
                        run(&placed["writer"], &named)
                    );
                    callers(&placed["writer"], "      ");
                }
            }
        }
    }
    Ok(())
}
