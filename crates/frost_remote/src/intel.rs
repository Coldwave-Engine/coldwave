//! What the game's text names, for an editor and an agent: `graph.uses` (every place a
//! part, field, thing, event, action, tuning key or clip is named) and `script.complete` (what
//! names go at a place in a script). Both read the text: the scripts and libraries
//! through `frost_script::syntax`, which scans the calls to the engine's own functions, and
//! the scene and project files through their TOML. Every answer says so (`read`), and
//! counts columns in UTF-16 code units (`columns`), as an editor's text model does.

use std::path::Path;

use frost_platform::slashed;
use frost_script::syntax::{self, Named};
use serde_json::{json, Value};
use toml::de::{DeTable, DeValue};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// How an answer was read, said in every one.
const READ: &str = "text";
/// The unit its columns count.
const COLUMNS: &str = "utf16";

fn bad(command: &str, problem: String) -> RemoteError {
    RemoteError::BadParams { command: command.to_owned(), problem }
}

/// The kind a request names.
fn kind(command: &str, text: &str) -> Result<Named, RemoteError> {
    use Named::*;
    Ok(match text {
        "part" => Part,
        "field" => Field,
        "thing" => Thing,
        "event" => Event,
        "action" => Action,
        "tuning" => Tuning,
        "clip" => Clip,
        other => {
            return Err(bad(
                command,
                format!(
                    "\"kind\" is \"{other}\": one of part, field, thing, event, action, tuning and clip."
                ),
            ))
        }
    })
}

/// The line (from 1) and the column (from 1, in UTF-16 code units) of byte `at`.
fn place_of(text: &str, at: usize) -> (u32, u32) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() as u32 + 1;
    let start = before.rfind('\n').map_or(0, |newline| newline + 1);
    let column = before[start..].encode_utf16().count() as u32 + 1;
    (line, column)
}

/// The game's Luau files, each by its name from the project file's folder with its text:
/// the scripts, then the libraries.
fn luau_files(session: &Session) -> Vec<(String, String)> {
    let folder = session.folder().to_owned();
    session
        .files()
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "luau"))
        .filter_map(|file| {
            let text = session.source.read(file).ok()?;
            Some((slashed(file.strip_prefix(&folder).unwrap_or(file)), text))
        })
        .collect()
}

/// One place a name is written.
struct Found {
    file: String,
    line: u32,
    column: u32,
    how: &'static str,
}

/// Where the scene files and the project file name `name` as `wanted`.
fn in_files(session: &Session, wanted: Named, name: &str, part: Option<&str>, found: &mut Vec<Found>) {
    let folder = session.folder().to_owned();
    let mut look = |file: &Path, scene: bool| {
        let Ok(text) = session.source.read(file) else { return };
        let Ok(table) = DeTable::parse(&text) else { return };
        let named = slashed(file.strip_prefix(&folder).unwrap_or(file));
        let mut at = |start: usize, how| {
            let (line, column) = place_of(&text, start);
            found.push(Found { file: named.clone(), line, column, how });
        };
        for (key, value) in table.get_ref().iter() {
            let top = key.get_ref().as_ref();
            if scene {
                // [thing] Part = { field = ... }
                if wanted == Named::Thing && top == name {
                    at(key.span().start, "scene");
                }
                let DeValue::Table(parts) = value.get_ref() else { continue };
                for (part_key, fields) in parts.iter() {
                    let part_name = part_key.get_ref().as_ref();
                    if wanted == Named::Part && part_name == name {
                        at(part_key.span().start, "scene");
                    }
                    let DeValue::Table(fields) = fields.get_ref() else { continue };
                    if wanted == Named::Field && part.is_none_or(|part| part == part_name) {
                        for (field, _) in fields.iter().filter(|(field, _)| field.get_ref().as_ref() == name)
                        {
                            at(field.span().start, "scene");
                        }
                    }
                    // Clip = { name = "run" }: the clip the thing starts with.
                    if wanted == Named::Clip && part_name == "Clip" {
                        for (field, clip) in fields.iter() {
                            if field.get_ref().as_ref() == "name" && clip.get_ref().as_str() == Some(name) {
                                // Past the opening quote, where the name's text begins.
                                at(clip.span().start + 1, "scene");
                            }
                        }
                    }
                }
                continue;
            }
            match (top, value.get_ref()) {
                ("components", DeValue::Table(parts)) => {
                    for (part_key, fields) in parts.iter() {
                        let part_name = part_key.get_ref().as_ref();
                        if wanted == Named::Part && part_name == name {
                            at(part_key.span().start, "project");
                        }
                        let DeValue::Table(fields) = fields.get_ref() else { continue };
                        if wanted == Named::Field && part.is_none_or(|part| part == part_name) {
                            for (field, _) in
                                fields.iter().filter(|(field, _)| field.get_ref().as_ref() == name)
                            {
                                at(field.span().start, "project");
                            }
                        }
                    }
                }
                ("clips", DeValue::Table(keys)) if wanted == Named::Clip => {
                    for (key, _) in keys.iter().filter(|(key, _)| key.get_ref().as_ref() == name) {
                        at(key.span().start, "project");
                    }
                }
                ("tuning", DeValue::Table(keys)) if wanted == Named::Tuning => {
                    for (key, _) in keys.iter().filter(|(key, _)| key.get_ref().as_ref() == name) {
                        at(key.span().start, "project");
                    }
                }
                ("input", DeValue::Table(input)) if wanted == Named::Action => {
                    for (key, value) in input.iter() {
                        match (key.get_ref().as_ref(), value.get_ref()) {
                            ("actions", DeValue::Array(actions)) => {
                                for action in
                                    actions.iter().filter(|action| action.get_ref().as_str() == Some(name))
                                {
                                    // Past the opening quote, where the name's text begins.
                                    at(action.span().start + 1, "project");
                                }
                            }
                            ("keys", DeValue::Table(keys)) => {
                                for (key, _) in keys.iter().filter(|(key, _)| key.get_ref().as_ref() == name)
                                {
                                    at(key.span().start, "project");
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    };
    look(session.path(), false);
    for scene in &session.game.scene_files {
        look(scene, true);
    }
}

/// `graph.uses`.
pub(crate) fn graph_uses(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let wanted = kind("graph.uses", args.text("kind"))?;
    let name = args.text("name");
    let part = Some(args.text("part")).filter(|part| !part.is_empty());
    let mut found = Vec::new();
    for (file, text) in luau_files(session) {
        for one in syntax::uses(&text).into_iter().filter(|one| one.named == wanted && one.name == name) {
            if wanted == Named::Field
                && part.is_some_and(|part| one.part.as_deref().is_some_and(|of| of != part))
            {
                continue;
            }
            found.push(Found { file: file.clone(), line: one.line, column: one.column, how: one.how });
        }
    }
    in_files(session, wanted, name, part, &mut found);
    let uses: Vec<Value> = found
        .into_iter()
        .map(|one| json!({"file": one.file, "line": one.line, "column": one.column, "how": one.how}))
        .collect();
    Ok(json!({"uses": uses, "read": READ, "columns": COLUMNS}))
}

/// One name `script.complete` offers.
fn item(label: &str, kind: &str, detail: String, about: &str) -> Value {
    json!({"label": label, "kind": kind, "detail": detail, "about": about})
}

/// `script.complete`.
pub(crate) fn script_complete(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let file = args.text("file");
    let (line, column) =
        (args.get("line").and_then(Value::as_u64), args.get("column").and_then(Value::as_u64));
    let (Some(line), Some(column)) = (line, column) else {
        return Err(bad("script.complete", "\"line\" and \"column\" are whole numbers from 1.".into()));
    };
    let source = match args.get("source").and_then(Value::as_str) {
        Some(source) => source.to_owned(),
        None => {
            let path = session.folder().join(file);
            session.source.read(&path)?
        }
    };
    let empty = json!({"from": column, "items": [], "read": READ, "columns": COLUMNS});
    let Some(place) = syntax::place(&source, line as u32, column as u32) else { return Ok(empty) };
    let mut items = Vec::new();
    match place.named {
        Named::Part => {
            for schema in session.components() {
                let fields: Vec<&str> = schema.fields().iter().map(|field| field.name.as_str()).collect();
                items.push(item(schema.name(), "part", fields.join(", "), "A part, by its name."));
            }
        }
        Named::Field => {
            let schemas = session
                .components()
                .filter(|schema| place.part.as_deref().is_none_or(|part| part == schema.name()));
            for schema in schemas {
                for field in schema.fields() {
                    let (kind, default) = (kind_of(&field.default), luau(&field.default));
                    let detail = format!("{}.{}: {kind} = {default}", schema.name(), field.name);
                    items.push(item(&field.name, "field", detail, "A field of the part before it."));
                }
            }
        }
        Named::Thing => {
            let world = session.world();
            let mut names: Vec<String> = world.names().map(|(name, _)| name.to_owned()).collect();
            names.sort();
            names.dedup();
            for name in names {
                items.push(item(&name, "thing", String::new(), "A thing of the scene, by its name."));
            }
        }
        Named::Event => {
            let mut names: Vec<String> = luau_files(session)
                .iter()
                .flat_map(|(_, text)| syntax::uses(text))
                .filter(|one| one.named == Named::Event)
                .map(|one| one.name)
                .collect();
            names.sort();
            names.dedup();
            for name in names {
                items.push(item(&name, "event", String::new(), "An event a script sends or reads."));
            }
        }
        Named::Action => {
            for action in session.actions() {
                items.push(item(action, "action", String::new(), "An input action of the project."));
            }
        }
        Named::Tuning => {
            for (entry, value) in session.game.tuning.values() {
                items.push(item(
                    &entry.name,
                    "tuning",
                    format!("{value}"),
                    "A number of the project's [tuning].",
                ));
            }
        }
        // No place in a script is a clip's alone: its name is a field's value.
        Named::Clip => {}
        Named::Sound | Named::Scene | Named::Library => {
            let (extension, kind): (&[&str], &str) = match place.named {
                Named::Sound => (&["wav", "ogg"], "sound"),
                Named::Scene => (&["toml"], "scene"),
                _ => (&["luau"], "library"),
            };
            let folder = session.folder().to_owned();
            for path in session.files() {
                let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else { continue };
                if extension.contains(&ext) && path != session.path() {
                    let name = slashed(path.strip_prefix(&folder).unwrap_or(path));
                    items.push(item(&name, kind, String::new(), "A file of the game."));
                }
            }
        }
    }
    items.retain(|one| one["label"].as_str().is_some_and(|label| label.starts_with(&place.typed)));
    Ok(json!({"from": place.from, "items": items, "read": READ, "columns": COLUMNS}))
}

/// A value as a script writes it: `0`, `1.5`, `true`, `"idle"`.
fn luau(value: &frost_core::Value) -> String {
    match value {
        frost_core::Value::F32(number) => number.to_string(),
        frost_core::Value::I32(number) => number.to_string(),
        frost_core::Value::U32(number) => number.to_string(),
        frost_core::Value::F64(number) => number.to_string(),
        frost_core::Value::Bool(yes) => yes.to_string(),
        frost_core::Value::Str(text) => format!("{text:?}"),
    }
}

fn kind_of(value: &frost_core::Value) -> &'static str {
    match value {
        frost_core::Value::F32(_) | frost_core::Value::F64(_) => "number",
        frost_core::Value::U32(_) => "unsigned whole number",
        frost_core::Value::I32(_) => "whole number",
        frost_core::Value::Bool(_) => "true or false",
        frost_core::Value::Str(_) => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_counted_in_lines_and_utf16_columns() {
        let text = "a\nxé😀y\n";
        assert_eq!(place_of(text, 0), (1, 1));
        assert_eq!(place_of(text, 2), (2, 1));
        let y = text.find('y').unwrap();
        assert_eq!(place_of(text, y), (2, 5), "x, é and the two units of 😀");
    }
}
