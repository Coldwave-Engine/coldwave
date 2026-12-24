//! What `frost check` says of a scene's values that stray from what their fields declare: a
//! number outside its range (`W0427`), a word that is none of the field's (`W0428`), and in 3D
//! the places and turns `placed.rs` warns of. Nothing stops such a value: the scene loads.

use std::path::{Path, PathBuf};

use frost_core::{Field, Value, World};

/// The warnings about the scene in `file`, which `world` holds: a line each, its code first.
pub(crate) fn warnings(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let shown = frost_platform::slashed(file);
    let mut found = Vec::new();
    for component in world.components() {
        let schema = world.schema(component);
        for field in schema.fields().iter().filter(|field| field.range.is_some() || field.words.is_some()) {
            for entity in world.entities(component) {
                let Ok(value) = world.get(entity, component, &field.name) else { continue };
                let Some((code, value, why)) = stray(field, &value) else { continue };
                let who =
                    world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
                let (component, field) = (schema.name(), &field.name);
                let message = format!("{code} {shown}: {who} has {component}.{field} = {value}, {why}");
                found.push((file.to_owned(), message));
            }
        }
    }
    found.extend(crate::placed::warnings(world, file));
    found.extend(crate::parts::fogged::warnings(world, file));
    found.extend(crate::parts::focused::warnings(world, file));
    found.extend(crate::parts::pictured::warnings(world, file));
    found
}

/// Of a value `field` is not meant to hold: the warning's code, the value as a scene writes
/// it, and what is wrong with it.
fn stray(field: &Field, value: &Value) -> Option<(&'static str, String, String)> {
    let number = match value {
        Value::Str(word) => {
            let words = field.words.filter(|words| !words.contains(&word.as_str()))?;
            if *value == field.default {
                return None;
            }
            let words: Vec<&str> = words.iter().copied().filter(|word| !word.is_empty()).collect();
            let meant = frost_core::meant::did_you_mean(word, words.iter().copied());
            let why = format!("which is none of its words.{meant} Its words: {}.", words.join(", "));
            return Some(("W0428", format!("\"{word}\""), why));
        }
        Value::Bool(_) => return None,
        Value::I32(x) => x.to_string(),
        Value::U32(x) => x.to_string(),
        Value::F64(x) => x.to_string(),
        Value::F32(x) => x.to_string(),
    };
    let range = field.range.filter(|range| range.excludes(value))?;
    let why = format!(
        "outside the {} to {} the component declares for it. Nothing stops it; change the value, or the range if it is meant.",
        range.min, range.max
    );
    Some(("W0427", number, why))
}
