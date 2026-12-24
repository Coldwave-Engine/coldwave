//! A saved file that says what the game was already told: an editor sets a value in the
//! running game and writes the same value into the scene or the project file, or hands a
//! script's code over and saves it. Nothing is to be loaded for it.
//!
//! The session works this out itself, from its own record of what clients set and from the
//! file's text before and after. Nobody is asked whether a save is theirs: a client that
//! could say so would hide a person's save made in the same file a moment before.
//!
//! A scene a person saves by hand goes the same way when all it changes is fields of
//! named things the game has: they are written into the running game as a client's
//! `world.apply` writes them, and the game goes on with its scripts' state. Anything
//! more (a thing added, removed or renamed, a part added or removed) and the game starts
//! again from its files; but on the Stage (`copies/stage/world.rs`), whose game is every hand's and
//! goes on, a thing or a part put in or taken out is so in the running world too.

use std::path::Path;

use frost_core::{ComponentId, Entity, Value, World};

use crate::commands::{field_value, id};
use crate::error::RemoteError;
use crate::game::{load_parts, Parts};
use crate::reloads::Changed;
use crate::session::Session;

/// How far a value in a file may be from the number set: editors write four decimals.
const ROUNDED: f64 = 0.000_051;

impl Session {
    /// Takes in a saved scene of the game it is in, the world, the steps and the snapshots
    /// staying, when nothing of its things differs (a comment, the layout), when every
    /// difference is a field a client set to that value since the game was loaded, or
    /// when every difference is a field of a named thing the game still has: those are
    /// written into the running game as `world.apply` writes them for a client, so a
    /// value changed by hand shows at once and the game goes on. `None` when anything
    /// else differs (a thing added, removed or renamed, a part added or removed), when a
    /// write is refused, or when the scene does not load: the game starts again from its
    /// files.
    pub(crate) fn held_scene(&mut self, file: &Path) -> Option<Result<Changed, RemoteError>> {
        let of = |parts: &Parts| parts.iter().any(|(known, _)| known == file);
        let now = self.game.scenes.iter().position(|(name, _)| *name == self.game.scene_now)?;
        // A scene the game is not in is not of this world: nothing says it was told of it.
        if self.game.scenes.iter().enumerate().any(|(at, (_, parts))| at != now && of(parts)) {
            return None;
        }
        let old = &self.game.scenes[now].1;
        let at = old.iter().position(|(known, _)| known == file)?;
        let text = self.source.read(file).ok()?;
        if frost_scene::includes(&old[at].1).ok()? != frost_scene::includes(&text).ok()? {
            return None;
        }
        let mut new = old.clone();
        new[at].1 = text;
        let ((before, _), (after, placed)) = (self.scratch(old)?, self.scratch(&new)?);
        if before.checksum() != after.checksum() {
            if !self.told_of(&before, &after) {
                let writes = writes(&before, &after, self.copies.goes_on)?;
                #[cfg(feature = "render")]
                if self.copies.goes_on {
                    let read = (self.path.as_path(), self.path.parent()?, &self.source);
                    self.game.painter.more_models(&after, read, &mut self.game.files).then_some(())?;
                    self.game.painter.give_models(&mut self.game.physics, (&after, &[]), None);
                }
                let writes =
                    serde_json::Map::from_iter([("writes".to_owned(), serde_json::Value::Array(writes))]);
                crate::catalogue::call(self, crate::catalogue::Trust::Write, "world.apply", &writes).ok()?;
            }
            // The recording played from these files starts with other values.
            self.frames.drop_all();
        }
        let folder = self.folder().to_owned();
        let scene = self.game.scene_now.clone();
        let written = crate::written::Written::placed(&scene, &new, &placed, &after, &folder);
        self.game.rewrite_scene(now, new, written);
        Some(Ok(Changed::Swapped(self.named(file))))
    }

    /// A file's name from the project's folder, with `/` between its parts.
    fn named(&self, file: &Path) -> String {
        frost_platform::slashed(file.strip_prefix(self.folder()).unwrap_or(file))
    }

    /// The things `parts` write, in a world of their own with this game's components, and
    /// what each part placed where.
    fn scratch(&self, parts: &Parts) -> Option<(World, Vec<frost_scene::Loaded>)> {
        let mut world = World::new();
        for component in self.game.world.components() {
            world.declare(self.game.world.schema(component).clone()).ok()?;
        }
        let placed = load_parts(&mut world, parts, &mut Vec::new()).ok()?;
        Some((world, placed))
    }

    /// Whether every difference from `old` to `new` was set in the game by a client.
    fn told_of(&self, old: &World, new: &World) -> bool {
        if !old.names().map(|(name, _)| name).eq(new.names().map(|(name, _)| name)) {
            return false;
        }
        new.names().all(|(name, after)| {
            let Some(before) = old.named(name) else { return false };
            new.components().all(|component| {
                if old.has(before, component) != new.has(after, component) {
                    return false;
                }
                !new.has(after, component)
                    || self.fields_told_of(name, component, (old, before), (new, after))
            })
        })
    }

    fn fields_told_of(
        &self,
        name: &str,
        component: ComponentId,
        (old, before): (&World, Entity),
        (new, after): (&World, Entity),
    ) -> bool {
        let schema = new.schema(component);
        schema.fields().iter().all(|field| {
            let (was, is) = (old.get(before, component, &field.name), new.get(after, component, &field.name));
            match (was, is) {
                (Ok(was), Ok(is)) => was == is || self.set_to(name, schema.name(), &field.name, &is),
                _ => false,
            }
        })
    }

    /// Whether the last client to set this field of the thing named `name` set it to `value`.
    fn set_to(&self, name: &str, component: &str, field: &str, value: &Value) -> bool {
        let Some(thing) = self.game.world.named(name).map(id) else { return false };
        let set = self.game.edits.iter().rev().filter_map(|edit| edit.made.as_ref()).find(|made| {
            let says = |key: &str, what: &str| made.result.get(key).and_then(|v| v.as_str()) == Some(what);
            made.command == "world.set"
                && says("entity", &thing)
                && says("component", component)
                && says("field", field)
        });
        let Some(set) = set.and_then(|made| made.result.get("value")) else { return false };
        let value = field_value(value);
        match (set.as_f64(), value.as_f64()) {
            (Some(set), Some(value)) => (set - value).abs() <= ROUNDED,
            _ => *set == value,
        }
    }

    /// Whether a script runs the code `source` already, handed over by the last swap of it.
    pub(crate) fn runs(&self, script: &str, source: &str) -> bool {
        let last = self.reloads().iter().rev().find(|reload| reload.script == script);
        last.is_some_and(|reload| reload.error.is_none())
            && self
                .game
                .reloaded
                .history
                .iter()
                .rev()
                .find(|(_, name, _)| name == script)
                .is_some_and(|(_, _, code)| code == source)
    }
}

/// The `world.apply` writes that make the things of `old` those of `new`, each a field of
/// a named thing set to its new value: `None` when that is not all that differs (a thing
/// added, removed or renamed, a part added or removed, an unnamed thing changed), unless
/// `whole` has those made too. Proved, where nothing is added or removed, by making the writes
/// in a copy of `old`, which must then be `new` to the checksum.
fn writes(old: &World, new: &World, whole: bool) -> Option<Vec<serde_json::Value>> {
    let (mut writes, mut made, mut same) = (Vec::new(), old.clone(), true);
    for (name, _) in old.names().filter(|(name, _)| new.named(name).is_none()) {
        same = false;
        writes.push(serde_json::json!({"op": "despawn", "entity": name}));
    }
    // What one part says: the last of all what a thing is under, which may be made after it.
    let fields = |entity: Entity, component: ComponentId| {
        let named = new.schema(component).fields().iter();
        let said = named
            .filter_map(|field| Some((field.name.clone(), new.get(entity, component, &field.name).ok()?)));
        said.map(|(field, is)| (field, field_value(&is))).collect::<serde_json::Map<_, _>>()
    };
    let mut under = Vec::new();
    for (name, after) in new.names() {
        let Some(before) = old.named(name) else {
            same = false;
            let its = new.components().filter(|component| new.has(after, *component));
            let its =
                its.map(|component| (new.schema(component).name().to_owned(), fields(after, component)));
            let (parent, its): (Vec<_>, Vec<_>) = its.partition(|(name, _)| name == frost_core::PARENT);
            let its: serde_json::Map<_, _> = its.into_iter().map(|(name, its)| (name, its.into())).collect();
            writes.push(serde_json::json!({"op": "spawn", "name": name, "components": its}));
            under.extend(parent.into_iter().map(|(component, fields)| {
                serde_json::json!({"op": "insert", "entity": name, "component": component, "fields": fields})
            }));
            continue;
        };
        for component in new.components() {
            let (had, has) = (old.has(before, component), new.has(after, component));
            let schema = new.schema(component);
            if had != has {
                same = false;
                let mut write = serde_json::json!({
                    "op": if has { "insert" } else { "remove" }, "entity": name, "component": schema.name(),
                });
                if has {
                    write["fields"] = fields(after, component).into();
                }
                match has && schema.name() == frost_core::PARENT {
                    true => under.push(write),
                    false => writes.push(write),
                }
            }
            if !(had && has) {
                continue;
            }
            for field in schema.fields() {
                let is = new.get(after, component, &field.name).ok()?;
                if old.get(before, component, &field.name).ok()? == is {
                    continue;
                }
                made.set(before, component, &field.name, is.clone()).ok()?;
                writes.push(serde_json::json!({
                    "op": "set", "entity": name, "component": schema.name(),
                    "field": field.name, "value": field_value(&is),
                }));
            }
        }
    }
    writes.append(&mut under);
    match same {
        true => made.checksum() == new.checksum(),
        false => whole,
    }
    .then_some(writes)
}
