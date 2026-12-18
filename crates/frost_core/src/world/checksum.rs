//! The checksum of a part of the world: [`World::checksum_of`].
//!
//! The whole checksum says two worlds are the same. A tool that looks for the states a
//! game can be in wants less: two moments that differ only in how long the game has
//! run, or in what a particle is doing, are the same place to it. So the checksum can
//! be taken of the parts a caller keeps.

use super::World;
use crate::column::{fnv, Column};
use crate::data::{self, Data, DataKey};

/// One part of what the world's checksum covers, as [`World::checksum_of`] asks about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part<'a> {
    /// Which entity slots are alive, and how many times each has been reused.
    Entities,
    /// One field of a component, in every entity that has the component. Which entities
    /// have a component is covered when any of its fields is.
    Field {
        /// The component's name.
        component: &'a str,
        /// The field's name.
        field: &'a str,
    },
    /// One key of what a script keeps between steps: a key of its `state` table, as
    /// text (a number key as a script would print it).
    State {
        /// The script's name.
        script: &'a str,
        /// The key.
        key: &'a str,
    },
    /// The meshes scripts built ([`World::mesh`]): each by its name and the hash of its
    /// content.
    Meshes,
    /// Which entity has which name.
    Names,
    /// Where the random source stands.
    Random,
    /// Which players' pointers the game asked to capture ([`World::capture`]).
    Captures,
}

impl World {
    /// [`World::checksum`] of the same world with what is kept under `from` kept under
    /// `to` instead: the checksum this world has once the script `from` is named `to`,
    /// since a script's `state` is kept under its file's name. `project.rename` plays a
    /// renamed script's recorded run with it, to hold the run as it was and write what it
    /// comes to now, both from one play.
    pub fn checksum_renamed(&self, from: &str, to: &str) -> u64 {
        self.summed(Some((from, to)))
    }

    /// [`World::checksum`] of the same world with each text that is one of `texts`' first
    /// read as its second: in a component's text field, and as a value anywhere in a
    /// script's `state` (not as a key). The checksum this world has once a file it names
    /// (a picture in a `Sprite`'s `image`) is named another way. `project.rename` plays a
    /// renamed picture's recorded run with it, as it plays a script's with
    /// [`World::checksum_renamed`].
    pub fn checksum_retexted(&self, texts: &[(&str, &str)]) -> u64 {
        self.hashed(None, texts)
    }

    /// The whole checksum, with one state's name read as another when `renamed` says.
    pub(super) fn summed(&self, renamed: Option<(&str, &str)>) -> u64 {
        self.hashed(renamed, &[])
    }

    fn hashed(&self, renamed: Option<(&str, &str)>, texts: &[(&str, &str)]) -> u64 {
        let swapped = |text: &str| texts.iter().find(|(from, _)| *from == text).map(|(_, to)| *to);
        let mut hash = 0xCBF2_9CE4_8422_2325;
        for (generation, alive) in self.generations.iter().zip(&self.alive) {
            fnv(&mut hash, &generation.to_le_bytes());
            fnv(&mut hash, &[u8::from(*alive)]);
        }
        for store in &self.stores {
            for index in &store.rows {
                fnv(&mut hash, &index.to_le_bytes());
            }
            for (column, field) in store.columns.iter().zip(store.schema.fields()) {
                match (texts.is_empty(), column) {
                    (false, Column::Str(values)) => {
                        if field.added && column.all(&field.default) {
                            continue;
                        }
                        if field.added {
                            data::text(&mut hash, "added");
                            data::text(&mut hash, &field.name);
                        }
                        for value in values {
                            let value = swapped(value).unwrap_or(value);
                            fnv(&mut hash, &(value.len() as u64).to_le_bytes());
                            fnv(&mut hash, value.as_bytes());
                        }
                    }
                    _ => super::hash_column(&mut hash, column, field),
                }
            }
        }
        // A state with nothing in it is the same as no state, whichever way it came about.
        let kept = self.states.iter().filter(|(_, (state, _))| !state.is_empty());
        match renamed.filter(|(from, _)| self.states.contains_key(*from)) {
            None => {
                for (name, (state, _)) in kept {
                    data::text(&mut hash, name);
                    state.hash_swapped(&mut hash, texts);
                }
            }
            // In the order of the names as they would be: a name moves among the others.
            Some((from, to)) => {
                let mut named: Vec<(&str, &Data)> = kept
                    .map(|(name, (state, _))| (if name == from { to } else { name.as_str() }, state))
                    .collect();
                named.sort_by(|one, other| one.0.cmp(other.0));
                for (name, state) in named {
                    data::text(&mut hash, name);
                    state.hash_into(&mut hash);
                }
            }
        }
        self.hash_meshes(&mut hash);
        for (name, entity) in &self.names {
            data::text(&mut hash, name);
            fnv(&mut hash, &entity.index.to_le_bytes());
        }
        fnv(&mut hash, &self.rng.state().to_le_bytes());
        // Fed only once a game asked for a capture, so a game that never does keeps the
        // checksums it had before there was one.
        if self.captures != 0 {
            data::text(&mut hash, "captures");
            fnv(&mut hash, &self.captures.to_le_bytes());
        }
        hash
    }

    /// Feeds each mesh scripts built: its name and its content's hash. None fed while there
    /// are none, so a game that builds none keeps the checksums it had before there were.
    fn hash_meshes(&self, hash: &mut u64) {
        for (name, kept) in &self.meshes {
            data::text(hash, "mesh");
            data::text(hash, name);
            fnv(hash, &kept.hash.to_le_bytes());
        }
    }

    /// The checksum of the parts `kept` says yes to. With every part kept it is
    /// [`World::checksum`]; with fewer, two worlds that differ only in the rest have
    /// the same.
    pub fn checksum_of(&self, kept: impl Fn(Part) -> bool) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325;
        if kept(Part::Entities) {
            for (generation, alive) in self.generations.iter().zip(&self.alive) {
                fnv(&mut hash, &generation.to_le_bytes());
                fnv(&mut hash, &[u8::from(*alive)]);
            }
        }
        for store in &self.stores {
            let component = store.schema.name();
            let fields = store.schema.fields();
            let covered: Vec<bool> =
                fields.iter().map(|field| kept(Part::Field { component, field: &field.name })).collect();
            // A component with no fields is the fact of having it: covered unless every
            // part of the world's components was left out, which a caller says by name.
            let any = covered.iter().any(|covered| *covered)
                || (fields.is_empty() && kept(Part::Field { component, field: "" }));
            if any {
                for index in &store.rows {
                    fnv(&mut hash, &index.to_le_bytes());
                }
            }
            for ((column, field), _) in
                store.columns.iter().zip(fields).zip(&covered).filter(|(_, covered)| **covered)
            {
                super::hash_column(&mut hash, column, field);
            }
        }
        for (script, (state, _)) in self.states.iter().filter(|(_, (state, _))| !state.is_empty()) {
            let Data::Table(entries) = state else {
                if kept(Part::State { script, key: "" }) {
                    data::text(&mut hash, script);
                    state.hash_into(&mut hash);
                }
                continue;
            };
            let covered = |key: &DataKey| match key {
                DataKey::Text(key) => kept(Part::State { script, key }),
                DataKey::Number(key) => kept(Part::State { script, key: &key.to_string() }),
            };
            // With every key kept the state is fed whole, as the whole checksum feeds it.
            let part: Vec<(DataKey, Data)> = match entries.iter().all(|(key, _)| covered(key)) {
                true => {
                    data::text(&mut hash, script);
                    state.hash_into(&mut hash);
                    continue;
                }
                false => entries.iter().filter(|(key, _)| covered(key)).cloned().collect(),
            };
            if !part.is_empty() {
                data::text(&mut hash, script);
                Data::Table(part).hash_into(&mut hash);
            }
        }
        if kept(Part::Meshes) {
            self.hash_meshes(&mut hash);
        }
        if kept(Part::Names) {
            for (name, entity) in &self.names {
                data::text(&mut hash, name);
                fnv(&mut hash, &entity.index.to_le_bytes());
            }
        }
        if kept(Part::Random) {
            fnv(&mut hash, &self.rng.state().to_le_bytes());
        }
        if kept(Part::Captures) && self.captures != 0 {
            data::text(&mut hash, "captures");
            fnv(&mut hash, &self.captures.to_le_bytes());
        }
        hash
    }
}
