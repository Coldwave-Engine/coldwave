//! A game's files as JSON Schema, for an editor that completes and checks TOML as it is
//! typed (Taplo, VS Code's Even Better TOML) and for ours. Nothing here is written by
//! hand: a scene's schema is made from the component schemas the world declares (a
//! field's type, default, words and range) and from the sentences `world.components`
//! gives ([`About`]: the reference's own rows, and a game's comments), so it says what
//! the loader takes and what the reference says, and cannot say anything else.
//!
//! The keywords are draft 4's and no later draft's, which is all Taplo promises to read:
//! `type`, `properties`, `additionalProperties`, `items`, `required`, `enum`, `default`,
//! `description`, `minimum`, `maximum`, `minItems`, `maxItems`, `anyOf`, `definitions`
//! and `$ref` (a test holds every schema to this list). What they cannot say is under
//! `x-frost`: a field's exact type, its role and the range it is meant to stay in.

use frost_core::{Role, Schema, Value as FieldValue};
use serde_json::{json, Map, Value};

use crate::About;

mod ground;
mod project;
#[cfg(test)]
mod tests;

pub use ground::ground;
pub use project::project;

/// A field as a scene writes it.
fn field(schema: &Schema, field: &frost_core::Field, about: &About) -> Value {
    let (kind, exact, default) = match &field.default {
        FieldValue::F32(x) => ("number", "f32", json!(x)),
        FieldValue::F64(x) => ("number", "f64", json!(x)),
        FieldValue::I32(x) => ("integer", "i32", json!(x)),
        FieldValue::U32(x) => ("integer", "u32", json!(x)),
        FieldValue::Bool(x) => ("boolean", "bool", json!(x)),
        FieldValue::Str(x) => ("string", "str", json!(x)),
    };
    let mut out = Map::new();
    out.insert("type".into(), kind.into());
    // A number that is not finite has no JSON: the field then says no default.
    if !default.is_null() {
        out.insert("default".into(), default);
    }
    if let Some(said) = about.of(schema.name(), Some(&field.name)) {
        out.insert("description".into(), said.into());
    }
    let mut ours = Map::new();
    ours.insert("type".into(), exact.into());
    match field.role {
        Role::Plain => {}
        Role::Color => drop(ours.insert("role".into(), "color".into())),
        Role::Entity => drop(ours.insert("role".into(), "entity".into())),
    }
    // What the loader refuses is said in the schema's own words; a range is what the
    // field is meant to hold and nothing enforces it (a scene outside it loads, and
    // `frost check` at most warns), so it is advice for a slider, under `x-frost`.
    match exact {
        "u32" => {
            out.insert("minimum".into(), 0.into());
            out.insert("maximum".into(), u32::MAX.into());
        }
        "i32" => {
            out.insert("minimum".into(), i32::MIN.into());
            out.insert("maximum".into(), i32::MAX.into());
        }
        _ => {}
    }
    if let Some(range) = field.range {
        ours.insert("range".into(), json!({"min": range.min, "max": range.max, "step": range.step}));
    }
    if let Some(words) = field.words {
        out.insert("enum".into(), json!(words));
    }
    // A number the game names may be written by its name: the whole number, or one of
    // the names, which is what the loader takes.
    if !field.names.is_empty() {
        let names: Vec<&str> = field.names.iter().map(|(name, _)| name.as_str()).collect();
        let number: Map<String, Value> =
            ["type", "minimum", "maximum"].iter().filter_map(|key| out.remove_entry(*key)).collect();
        out.insert("anyOf".into(), json!([number, {"type": "string", "enum": names}]));
        let named: Vec<Value> =
            field.names.iter().map(|(name, number)| json!({"name": name, "number": number})).collect();
        ours.insert("names".into(), named.into());
    }
    out.insert("x-frost".into(), Value::Object(ours));
    Value::Object(out)
}

/// A component as a scene writes it: its fields, and no other key.
fn component(schema: &Schema, about: &About) -> Value {
    let mut fields: Map<String, Value> =
        schema.fields().iter().map(|one| (one.name.clone(), field(schema, one, about))).collect();
    // A 3D `Transform` may write its turn in degrees: the loader makes the quaternion.
    if schema.field_index("qw").is_some() && schema.name() == "Transform" {
        let axis = json!({"type": "number", "default": 0.0});
        fields.insert(
            "turn".into(),
            json!({
                "type": "object",
                "description": "The turn in degrees, in place of the quaternion: yaw about y, then pitch about x, then roll about z.",
                "properties": {"x": axis, "y": axis, "z": axis},
                "additionalProperties": false
            }),
        );
    }
    let mut out = Map::new();
    out.insert("type".into(), "object".into());
    if let Some(said) = about.of(schema.name(), None) {
        out.insert("description".into(), said.into());
    }
    out.insert("properties".into(), Value::Object(fields));
    out.insert("additionalProperties".into(), false.into());
    Value::Object(out)
}

/// The schema of a scene file of a game with these components: every table at the top
/// is a thing, a thing's keys are components, a component's keys are its fields.
/// `about` is what the components and fields are ([`crate::Session::about`],
/// [`crate::Declared`]).
pub fn scene(schemas: &[&Schema], about: &About) -> Value {
    let three =
        schemas.iter().any(|schema| schema.name() == "Transform" && schema.field_index("qw").is_some());
    let mut definitions = Map::new();
    let parts: Map<String, Value> = schemas
        .iter()
        .map(|schema| (schema.name().to_owned(), json!({"$ref": format!("#/definitions/{}", schema.name())})))
        .collect();
    definitions.insert(
        "thing".into(),
        json!({
            "type": "object",
            "description": "A thing of the scene, by its name: the components it has, each with the fields it sets.",
            "properties": parts,
            "additionalProperties": false
        }),
    );
    for schema in schemas {
        definitions.insert(schema.name().to_owned(), component(schema, about));
    }
    json!({
        "$schema": "http://json-schema.org/draft-04/schema#",
        "title": "A Coldwave scene",
        "x-frost": {"kind": "scene", "space": if three { "3d" } else { "2d" }},
        "type": "object",
        "properties": {
            "include": {
                "type": "array",
                "items": {"type": "string"},
                "description": "Scenes this one starts with, by their paths from the project file's folder."
            }
        },
        "additionalProperties": {"$ref": "#/definitions/thing"},
        "definitions": definitions
    })
}
