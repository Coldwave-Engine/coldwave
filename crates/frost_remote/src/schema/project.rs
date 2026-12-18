//! A project file's schema: the keys the reader takes ([`crate::project::keys`]), each
//! with what the reference says of it. The words are read out of the reference's own
//! example project (`reference.md`: the `#` lines above a key or a table, or after a
//! key), so the schema says of a key what `frost reference project` says.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};
use toml::de::DeTable;

use crate::project::keys::{self, Key, Kind};

/// What the reference's example project says, by a key's path (`window`, `input.players`).
fn said() -> BTreeMap<String, String> {
    // Each example: the whole project file, and the tables shown again further down.
    let examples = crate::REFERENCE.split("```toml\n").skip(1).filter_map(|rest| rest.split("```").next());
    let (mut out, mut table, mut block, mut open) = (BTreeMap::new(), String::new(), Vec::new(), 0i32);
    for line in examples.flat_map(|example| std::iter::once("").chain(example.lines())) {
        let line = line.trim();
        // Inside a list written over several lines: its lines are no keys.
        if open > 0 {
            open += depth(line);
            continue;
        }
        // A key left as a comment (`# test_of = "game.toml"`) is a key all the same.
        // Prose that happens to hold an `=` is not one: what is set must be a value.
        let set = |rest: &&str| named(rest).is_some() && DeTable::parse(aside(rest).0).is_ok();
        let written = line.strip_prefix("# ").filter(set).unwrap_or(line);
        if line.is_empty() {
            block.clear();
        } else if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            table = format!("{name}.");
            if !block.is_empty() {
                out.insert(name.to_owned(), block.join(" "));
            }
            block.clear();
        } else if let Some(name) = named(written) {
            let (value, after) = aside(&written[name.len()..]);
            let about = if after.is_empty() { block.join(" ") } else { after.to_owned() };
            if !about.is_empty() {
                out.insert(format!("{table}{name}"), about);
            }
            block.clear();
            if written == line {
                open = depth(value);
            }
        } else if let Some(words) = line.strip_prefix('#') {
            block.push(words.trim().to_owned());
        }
    }
    out
}

/// The key a line sets, if it sets one: `name = ...`.
fn named(line: &str) -> Option<&str> {
    let end = line.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))?;
    (end > 0 && line[end..].starts_with(" = ")).then(|| &line[..end])
}

/// A line's value and the comment after it, which a `#` outside a string begins.
fn aside(line: &str) -> (&str, &str) {
    let mut quoted = false;
    for (at, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return (&line[..at], line[at + 1..].trim()),
            _ => {}
        }
    }
    (line, "")
}

/// How many more lists and tables a line opens than it closes.
fn depth(line: &str) -> i32 {
    let value = aside(line).0;
    let count = |open: [char; 2]| value.chars().filter(|c| open.contains(c)).count() as i32;
    count(['[', '{']) - count([']', '}'])
}

/// The first sentence of `words`.
fn sentence(words: &str) -> &str {
    words.find(". ").map_or(words, |end| &words[..=end])
}

struct Game<'a> {
    three: bool,
    actions: Vec<String>,
    said: &'a BTreeMap<String, String>,
}

impl Game<'_> {
    /// The keys `keys` as an object's properties. `path` is where they are, when that is
    /// a place the reference's example has. A key says what the example says at it (the
    /// comment after it or right above it) and nothing guessed from a sentence elsewhere.
    fn keys(&self, keys: &[Key], path: Option<&str>) -> Map<String, Value> {
        let mut out = Map::new();
        for key in keys {
            let at =
                path.map(
                    |path| if path.is_empty() { key.name.to_owned() } else { format!("{path}.{}", key.name) },
                );
            let own = at.as_ref().and_then(|at| self.said.get(at)).map(String::as_str);
            let kind = match (at.as_deref(), &key.kind) {
                (Some("physics"), _) => &Kind::Table(keys::physics(self.three)),
                (Some("navigation"), _) => &Kind::Table(keys::navigation(self.three)),
                (_, kind) => kind,
            };
            let mut made = self.kind(kind, at.as_deref());
            if let (Some(about), Some(made)) = (own, made.as_object_mut()) {
                made.insert("description".into(), sentence(about).trim_end_matches('.').into());
                if sentence(about).len() < about.len() {
                    let ours = made.entry("x-frost").or_insert_with(|| json!({}));
                    ours["about"] = about.into();
                }
            }
            out.insert(key.name.to_owned(), made);
        }
        out
    }

    fn kind(&self, kind: &Kind, path: Option<&str>) -> Value {
        match kind {
            Kind::Text => json!({"type": "string"}),
            Kind::Whole => json!({"type": "integer"}),
            Kind::Number => json!({"type": "number"}),
            Kind::Flag => json!({"type": "boolean"}),
            Kind::Colour => {
                json!({"type": "integer", "minimum": 0, "maximum": 0xff_ffff, "x-frost": {"role": "color"}})
            }
            Kind::Words(words) => json!({"type": "string", "enum": words}),
            Kind::Action if self.actions.is_empty() => {
                json!({"type": "string", "x-frost": {"role": "action"}})
            }
            Kind::Action => json!({"type": "string", "enum": self.actions, "x-frost": {"role": "action"}}),
            Kind::Bound => json!({"type": "string", "enum": crate::bindable(), "x-frost": {"role": "key"}}),
            Kind::List(of) => json!({"type": "array", "items": self.kind(of, None)}),
            Kind::Table(keys) => {
                json!({"type": "object", "properties": self.keys(keys, path), "additionalProperties": false})
            }
            Kind::Map(of) => json!({"type": "object", "additionalProperties": self.kind(of, None)}),
            Kind::Actions(keys, of) => {
                let mut properties = self.keys(keys, None);
                let each = self.kind(of, None);
                // With the game's actions known, each is a key and nothing else is.
                for action in &self.actions {
                    properties.entry(action.clone()).or_insert_with(|| each.clone());
                }
                let rest = if self.actions.is_empty() { each } else { Value::Bool(false) };
                json!({"type": "object", "properties": properties, "additionalProperties": rest})
            }
            Kind::Either(kinds) => {
                json!({"anyOf": kinds.iter().map(|kind| self.kind(kind, None)).collect::<Vec<_>>()})
            }
            Kind::Any => json!({}),
        }
    }
}

fn find<'a, 'i>(table: Option<&'a DeTable<'i>>, name: &str) -> Option<&'a toml::de::DeValue<'i>> {
    table?.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref())
}

/// The schema of a project file. `game` is a project file's text: the schema is then
/// that game's, with a 3D game's keys and its `actions` as the words an action may be.
/// It need not be a project the reader takes: a file being written is what is completed.
pub fn project(game: Option<&str>) -> Value {
    let root = game.and_then(|text| DeTable::parse(text).ok());
    let root = root.as_ref().map(|root| root.get_ref());
    let three = find(root, "space").and_then(|space| space.as_str()) == Some("3d");
    let input = find(root, "input").and_then(|input| input.as_table());
    let actions = find(input, "actions").and_then(|actions| actions.as_array());
    let actions: Vec<String> = actions
        .into_iter()
        .flatten()
        .filter_map(|action| action.get_ref().as_str().map(str::to_owned))
        .collect();
    let said = said();
    let game = Game { three, actions, said: &said };
    json!({
        "$schema": "http://json-schema.org/draft-04/schema#",
        "title": "A Coldwave project file",
        "x-frost": {"kind": "project", "space": if three { "3d" } else { "2d" }},
        "type": "object",
        "required": ["scene"],
        "properties": game.keys(keys::ROOT, Some("")),
        "additionalProperties": false
    })
}
