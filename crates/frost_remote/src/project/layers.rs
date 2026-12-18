//! The `[layers]` table of a project file: names for the game's drawing layers.
//!
//! ```toml
//! [layers]
//! backdrop = 0
//! tiles = 1
//! actors = 3
//! ```
//!
//! A layer is a whole number, the `layer` of a `Rect`, `Sprite`, `Text`, `Tilemap`,
//! `Shape` or `Emitter`, and stays one: a name is a way to write its number. A scene may
//! write `layer = "actors"` where it wrote `layer = 3`, and the world holds 3 either
//! way, so a game given names plays, sums and draws as it did. The names are kept on
//! those fields' schemas ([`frost_core::Schema::name_values`]), which is where the
//! scene loader, `world.components`, `game.info` and `frost schema` read them.

use super::{Item, ProjectError, Reader};

/// The components drawn by a `layer`: the fields the names are names of.
pub(crate) const DRAWN: [&str; 6] = ["Rect", "Sprite", "Text", "Tilemap", "Shape", frost_core::EMITTER];

impl Reader<'_> {
    /// Each name with its number, lowest number first.
    pub(super) fn layers(&self, item: Item<'_, '_>) -> Result<Vec<(String, i32)>, ProjectError> {
        let mut layers: Vec<(String, i32)> = Vec::new();
        for (name, item) in self.table("layers", item)? {
            let path = format!("layers.{}", name.get_ref());
            let bad = |problem: String| ProjectError::BadValue {
                path: path.clone(),
                problem,
                line: self.line(item.span().start),
            };
            let name = name.get_ref().to_string();
            let plain = name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
                && name
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-');
            if !plain {
                return Err(bad("is not a name a layer can have: a letter or `_`, then letters, digits, `_` and `-`, as in `actors = 3`.".to_owned()));
            }
            let written =
                item.get_ref().as_integer().ok_or_else(|| self.wrong(&path, "a whole number", item))?;
            let number = i64::from_str_radix(written.as_str(), written.radix()).ok();
            let Some(number) = number.and_then(|number| i32::try_from(number).ok()) else {
                return Err(bad(format!(
                    "is {}, but a layer is a whole number that fits 32 bits.",
                    written.as_str()
                )));
            };
            if let Some((other, _)) = layers.iter().find(|(_, taken)| *taken == number) {
                return Err(bad(format!("is {number}, which `{other}` names already: a layer has one name, so a tool can say which layer a thing is on. Give one of them another number, or keep one name.")));
            }
            layers.push((name, number));
        }
        layers.sort_by_key(|(_, number)| *number);
        Ok(layers)
    }
}

/// Gives the drawn components' `layer` the project's names, once they are declared.
pub(crate) fn name(world: &mut frost_core::World, layers: &[(String, i32)]) {
    for drawn in DRAWN {
        if let Some(component) = world.component(drawn) {
            world.name_values(component, "layer", layers);
        }
    }
}

/// The game's layers as an answer lists them: `[{name, number}]`, lowest number first.
#[cfg(feature = "protocol")]
pub(crate) fn listed(world: &frost_core::World) -> Vec<serde_json::Value> {
    let named = DRAWN.into_iter().filter_map(|name| world.component(name)).find_map(|component| {
        world.schema(component).fields().iter().find(|field| field.name == "layer").map(|field| &field.names)
    });
    named
        .into_iter()
        .flatten()
        .map(|(name, number)| serde_json::json!({"name": name, "number": number}))
        .collect()
}
