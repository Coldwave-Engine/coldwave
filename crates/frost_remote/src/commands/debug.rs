//! The `debug.` commands: the script debugger over the protocol. A client polls
//! `debug.state`; the server sends nothing by itself.

use frost_script::{DebugVariable, StepKind, StopReason};
use serde_json::{json, Value};

use super::id;
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// What a client shows the person while the scripts have no names for their locals.
pub(crate) const UNNAMED: &str = "Scripts were loaded before the debugger attached, so locals have no names: attach before the first step, or attach with scripts: \"reload\".";

/// [`UNNAMED`] while a debugger is attached to scripts compiled without names.
fn note(session: &Session) -> Option<&'static str> {
    (session.debugged() && !session.debug_host().named()).then_some(UNNAMED)
}

/// Refuses `command` when no debugger is attached.
fn attached(session: &Session, command: &'static str) -> Result<(), RemoteError> {
    match session.debugged() {
        true => Ok(()),
        false => Err(RemoteError::NoDebugger { command }),
    }
}

/// Refuses `command` when no debugger is attached or no script is stopped.
fn stopped(session: &Session, command: &'static str) -> Result<(), RemoteError> {
    attached(session, command)?;
    match session.stop() {
        Some(_) => Ok(()),
        None => Err(RemoteError::NotStopped { command }),
    }
}

/// Why a script stopped, as the protocol says it.
fn reason(reason: StopReason) -> &'static str {
    match reason {
        StopReason::Breakpoint => "breakpoint",
        StopReason::Step => "step",
        StopReason::Error => "error",
        StopReason::Pause => "pause",
    }
}

impl Session {
    /// The file, line and reason of the stop, while a script is stopped.
    pub(crate) fn stopped_at(&self) -> Option<(String, u32, &'static str)> {
        self.stop().map(|stop| (stop.file, stop.line, reason(stop.reason)))
    }
}

/// What every command that moves the debugger answers, and `debug.state`.
fn state(session: &Session) -> Value {
    let named = session.debugged() && session.debug_host().named();
    let errors = session.debugged().then(|| if session.stops_on_errors() { "stop" } else { "pass" });
    let Some(stop) = session.stop() else {
        return json!({
            "attached": session.debugged(), "named": named, "state": "running", "step": session.steps(),
            "process": std::process::id(),
            "reason": null, "file": null, "line": null, "column": null, "nil": null, "last_entity": null, "last_entity_name": null,
            "error": null, "pending_reload": session.waiting_reloads(), "stops": session.stops(),
            "errors": errors, "note": note(session),
        });
    };
    let reason = reason(stop.reason);
    json!({
        "attached": session.debugged(),
        "named": named,
        "process": std::process::id(),
        "stops": session.stops(),
        "errors": errors,
        "note": note(session),
        "pending_reload": session.waiting_reloads(),
        "state": "paused",
        "step": session.steps(),
        "reason": reason,
        "file": stop.file,
        "line": stop.line,
        "column": stop.column,
        "nil": crate::rpc::nil(stop.nil.as_ref()),
        "last_entity": stop.entity.as_ref().map(|(entity, _)| id(*entity)),
        "last_entity_name": stop.entity.as_ref().and_then(|(_, name)| name.clone()),
        "error": stop.error.map(|error| error.to_string()),
    })
}

/// A value as a client reads it. A number that names a living entity says which.
fn variable(session: &Session, variable: &DebugVariable) -> Value {
    let world = session.world();
    let entity = variable.entity.filter(|entity| world.is_alive(*entity));
    json!({
        "name": variable.name, "type": variable.kind, "value": variable.text, "ref": variable.reference,
        "entity": entity.map(id), "entity_name": entity.and_then(|entity| world.name_of(entity)),
    })
}

/// Whether a command asked for the loaded scripts to be compiled again: its `scripts`
/// parameter, "keep" when left out.
fn recompile(command: &'static str, args: &Args) -> Result<bool, RemoteError> {
    match args.get("scripts").and_then(Value::as_str) {
        None | Some("keep") => Ok(false),
        Some("reload") => Ok(true),
        Some(other) => Err(RemoteError::BadParams {
            command: command.into(),
            problem: format!("\"scripts\" is \"{other}\", but must be \"keep\" or \"reload\"."),
        }),
    }
}

pub(crate) fn debug_attach(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let errors = match args.get("errors").and_then(Value::as_str) {
        None => None,
        Some("stop") => Some(true),
        Some("pass") => Some(false),
        Some(other) => {
            return Err(RemoteError::BadParams {
                command: "debug.attach".into(),
                problem: format!("\"errors\" is \"{other}\", but must be \"stop\" or \"pass\"."),
            })
        }
    };
    session.debug_attach(recompile("debug.attach", args)?, errors)?;
    Ok(state(session))
}

pub(crate) fn debug_detach(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    session.debug_detach(recompile("debug.detach", args)?)?;
    Ok(state(session))
}

pub(crate) fn debug_breakpoints(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    attached(session, "debug.breakpoints")?;
    let file = args.text("file");
    let mut lines = Vec::new();
    for line in args.get("lines").and_then(Value::as_array).into_iter().flatten() {
        match line.as_u64().and_then(|line| u32::try_from(line).ok()).filter(|line| *line > 0) {
            Some(line) => lines.push(line),
            None => {
                return Err(RemoteError::BadParams {
                    command: "debug.breakpoints".into(),
                    problem: format!("\"lines\" has {line}, but a line is a whole number from 1."),
                })
            }
        }
    }
    let set: Vec<Value> = session
        .set_breakpoints(file, &lines)
        .into_iter()
        .map(|(asked, line)| json!({"asked": asked, "line": line}))
        .collect();
    Ok(json!({"file": file, "breakpoints": set}))
}

pub(crate) fn debug_pause(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    attached(session, "debug.pause")?;
    session.debug_pause();
    Ok(state(session))
}

pub(crate) fn debug_continue(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    stopped(session, "debug.continue")?;
    session.debug_resume(None)?;
    Ok(state(session))
}

pub(crate) fn debug_step(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let kind = match args.text("kind") {
        "over" => StepKind::Over,
        "into" => StepKind::Into,
        "out" => StepKind::Out,
        other => {
            return Err(RemoteError::BadParams {
                command: "debug.step".into(),
                problem: format!("\"kind\" is \"{other}\", but must be \"over\", \"into\" or \"out\"."),
            })
        }
    };
    stopped(session, "debug.step")?;
    session.debug_resume(Some(kind))?;
    Ok(state(session))
}

pub(crate) fn debug_state(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    Ok(state(session))
}

pub(crate) fn debug_stack(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    stopped(session, "debug.stack")?;
    let frames: Vec<Value> = session
        .debug_host()
        .stack()
        .iter()
        .enumerate()
        .map(|(at, frame)| json!({"frame": at, "file": frame.file, "line": frame.line, "column": frame.column, "function": frame.function}))
        .collect();
    Ok(json!({"frames": frames, "note": note(session)}))
}

/// The frame a command names, 0 when it names none, checked against the stack.
fn frame(session: &Session, args: &Args) -> Result<usize, RemoteError> {
    let asked = args.get("frame").and_then(Value::as_u64).unwrap_or(0);
    let frames = session.debug_host().stack().len();
    match usize::try_from(asked).ok().filter(|asked| *asked < frames) {
        Some(frame) => Ok(frame),
        None => Err(RemoteError::NoSuch {
            what: "frame",
            asked,
            hint: format!("debug.stack lists its {frames}, numbered from 0, the innermost first."),
        }),
    }
}

pub(crate) fn debug_scope(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    stopped(session, "debug.scope")?;
    let frame = frame(session, args)?;
    let (locals, upvalues) = session.debug_host().scope(frame).unwrap_or_default();
    let list = |values: &[DebugVariable]| {
        values.iter().map(|value| variable(session, value)).collect::<Vec<Value>>()
    };
    Ok(json!({"frame": frame, "locals": list(&locals), "upvalues": list(&upvalues), "note": note(session)}))
}

pub(crate) fn debug_expand(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    stopped(session, "debug.expand")?;
    let asked = args.get("ref").and_then(Value::as_u64).unwrap_or(0);
    let from = args.get("from").and_then(Value::as_u64).unwrap_or(0);
    let passed = usize::try_from(from).unwrap_or(usize::MAX);
    let found =
        u32::try_from(asked).ok().and_then(|reference| session.debug_host().expand(reference, passed));
    let Some((entries, more)) = found else {
        return Err(RemoteError::NoSuch {
            what: "reference",
            asked,
            hint: "A reference is the `ref` of a table that debug.scope, debug.expand or debug.evaluate returned since the script last stopped; when the script goes on, they are all forgotten.".into(),
        });
    };
    Ok(
        json!({"ref": asked, "from": from, "entries": entries.iter().map(|entry| variable(session, entry)).collect::<Vec<Value>>(), "more": more}),
    )
}

pub(crate) fn debug_evaluate(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    stopped(session, "debug.evaluate")?;
    let frame = frame(session, args)?;
    let value = match session.debug_evaluate(frame, args.text("text")) {
        Ok(value) => value,
        // Without names a local reads as nil, and the text most likely failed for that.
        Err(error) if note(session).is_some() => {
            return Err(RemoteError::Unnamed { error: error.to_string() })
        }
        Err(error) => return Err(error),
    };
    let mut shown = variable(session, &value);
    shown["step"] = json!(session.steps());
    shown["note"] = json!(note(session));
    shown.as_object_mut().map(|shown| shown.remove("name"));
    Ok(shown)
}
