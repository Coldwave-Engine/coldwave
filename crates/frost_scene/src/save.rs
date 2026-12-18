//! Writing a scene back to text. The output is stable: the same world gives the same
//! bytes, so scenes diff cleanly in git.

use std::fmt::Write;

use frost_core::{Value, World};

/// Writes the world's named entities as TOML: entities in name order, components in the
/// order they were declared, fields in schema order. An entity with no name has no key
/// to be written under and is left out.
pub fn save(world: &World) -> String {
    let mut out = String::new();
    for (name, entity) in world.names() {
        let entity = &entity;
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = writeln!(out, "[{}]", key(name));
        for component in world.components().filter(|c| world.has(*entity, *c)) {
            let schema = world.schema(component);
            let fields: Vec<String> = schema
                .fields()
                .iter()
                .map(|field| {
                    let value = world.get(*entity, component, &field.name).expect("the entity has it");
                    format!("{} = {}", key(&field.name), literal(&value))
                })
                .collect();
            if fields.is_empty() {
                let _ = writeln!(out, "{} = {{}}", key(schema.name()));
            } else {
                let _ = writeln!(out, "{} = {{ {} }}", key(schema.name()), fields.join(", "));
            }
        }
    }
    out
}

/// A TOML key: bare when it can be, quoted otherwise.
fn key(name: &str) -> String {
    let bare = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare {
        name.to_owned()
    } else {
        string(name)
    }
}

fn literal(value: &Value) -> String {
    match value {
        Value::F32(x) if x.is_nan() => "nan".to_owned(),
        Value::F64(x) if x.is_nan() => "nan".to_owned(),
        Value::F32(x) if x.is_infinite() => if *x > 0.0 { "inf" } else { "-inf" }.to_owned(),
        Value::F64(x) if x.is_infinite() => if *x > 0.0 { "inf" } else { "-inf" }.to_owned(),
        // `{:?}` keeps a decimal point and prints the shortest text that reads back exactly.
        Value::F32(x) => format!("{x:?}"),
        Value::F64(x) => format!("{x:?}"),
        Value::I32(x) => x.to_string(),
        Value::U32(x) => x.to_string(),
        Value::Bool(x) => x.to_string(),
        Value::Str(x) => string(x),
    }
}

fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
