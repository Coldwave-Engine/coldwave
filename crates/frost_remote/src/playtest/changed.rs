//! What changed last in a play: the last change of each of the five values that changed
//! last. The values are the game's own: the fields of the components the project declares,
//! the plain values at the top of each script's `state`, and the scene. A value that changes
//! in step after step is a motion or a count and no news, so a change is told only when
//! neither the step before nor the step after changed the same value again. The world's
//! versions say what to look at: a step that writes nothing costs nothing here.

use std::collections::BTreeMap;

use frost_core::{ComponentId, Data, DataKey, World};
use serde_json::{json, Value};

use super::short;
use crate::commands::{data_value, field_value, id};
use crate::game::Game;

/// The most values told of.
const MOST: usize = 5;

/// A component that more things have than this is a crowd, and what one of a crowd holds is
/// not told of.
const CROWD: usize = 64;

/// What a table in a script's `state` is here: that one came or went is told, and not what
/// is in it.
static TABLE: std::sync::LazyLock<Data> = std::sync::LazyLock::new(Data::empty);

/// The values followed: see the top of this file.
pub(super) struct Changes {
    states: Vec<State>,
    parts: Vec<Part>,
    scene: Followed<String>,
    /// What the things and the keys of `state` that are gone since had changed last, one row
    /// for each name.
    gone: Vec<Row>,
}

/// The plain values at the top of a script's `state`.
struct State {
    script: String,
    /// `boss.luau's `, or nothing in a game of one script.
    whose: String,
    version: u64,
    held: BTreeMap<String, Followed<Option<Data>>>,
}

/// A component the project declares, and each thing that has it, by its name or its id.
struct Part {
    component: ComponentId,
    /// `Game.mode`, in the order of the component's fields.
    fields: Vec<String>,
    version: u64,
    things: BTreeMap<String, Vec<Followed<Option<frost_core::Value>>>>,
}

/// A value, and the last change of it that is news.
struct Followed<T> {
    now: T,
    /// The last step that changed it, 0 for none.
    moved: u64,
    /// That step's change, until the step after it changes the value too.
    fresh: Option<Change<T>>,
    /// The last one before it.
    told: Option<Change<T>>,
}

struct Change<T> {
    step: u64,
    was: T,
    now: T,
}

/// One change, for the answer.
struct Row {
    step: u64,
    what: String,
    was: Value,
    now: Value,
}

impl<T: Clone + PartialEq> Followed<T> {
    fn new(now: T) -> Self {
        Self { now, moved: 0, fresh: None, told: None }
    }

    fn look(&mut self, step: u64, now: T) {
        if now == self.now {
            return;
        }
        let was = std::mem::replace(&mut self.now, now.clone());
        let before = self.fresh.take();
        if self.moved == 0 || self.moved + 1 < step {
            self.told = before.or(self.told.take());
            self.fresh = Some(Change { step, was, now });
        }
        self.moved = step;
    }

    fn row(&self, what: String, shown: impl Fn(&T) -> Value) -> Option<Row> {
        let change = self.fresh.as_ref().or(self.told.as_ref())?;
        Some(Row { step: change.step, what, was: shown(&change.was), now: shown(&change.now) })
    }
}

impl Changes {
    /// Follows `game` from where it stands.
    pub(super) fn of(game: &Game) -> Self {
        let world = &game.world;
        let own = game.read_as.iter().flat_map(|project| &project.components);
        let parts = own.filter_map(|schema| {
            let fields = schema.fields().iter().map(|field| format!("{}.{}", schema.name(), field.name));
            let (component, fields) = (world.component(schema.name())?, fields.collect());
            Some(Part { component, fields, version: 0, things: BTreeMap::new() })
        });
        // The engine keeps a few there too (`nav`, `frame.background`).
        let scripts = game.script_names.iter().filter(|script| world.state(script).is_some());
        let alone = scripts.clone().count() == 1;
        let states = scripts.map(|script| State {
            script: script.clone(),
            whose: if alone { String::new() } else { format!("{script}'s ") },
            version: 0,
            held: BTreeMap::new(),
        });
        let mut changes = Self {
            states: states.collect(),
            parts: parts.collect(),
            scene: Followed::new(game.scene_now.clone()),
            gone: Vec::new(),
        };
        changes.look(game, 0);
        changes
    }

    /// Looks at the game as step `step` left it.
    pub(super) fn look(&mut self, game: &Game, step: u64) {
        for state in &mut self.states {
            state.look(game, step, &mut self.gone);
        }
        for part in &mut self.parts {
            part.look(game, step, &mut self.gone);
        }
        self.gone.sort_by_key(|row| std::cmp::Reverse(row.step));
        self.gone.truncate(MOST);
        self.scene.look(step, game.scene_now.clone());
    }

    /// The last changes, the oldest first: `{step, what, was, now}` each. `game` is the one
    /// that was followed, as it stands now.
    pub(super) fn last(mut self, game: &Game) -> Vec<Value> {
        // What went and is there again is told of as it is now.
        let there = |row: &Row| {
            let states = self.states.iter().flat_map(State::names);
            states.chain(self.parts.iter().flat_map(Part::names)).any(|name| name == row.what)
        };
        self.gone.retain(|row| !there(row));
        let states: Vec<Row> = self.states.iter().flat_map(|state| state.rows(&game.world)).collect();
        self.gone.extend(self.parts.iter().flat_map(Part::rows));
        // A script that keeps `state.wave` and shows it as `Game.wave` says one thing twice.
        let shown = |row: &Row| {
            let key = |what: &str| what.rsplit('.').next().map(str::to_owned);
            self.gone.iter().any(|field| {
                (field.step, &field.now, key(&field.what)) == (row.step, &row.now, key(&row.what))
            })
        };
        let mut rows: Vec<Row> = states.into_iter().filter(|row| !shown(row)).collect();
        rows.append(&mut self.gone);
        rows.extend(self.scene.row("scene".to_owned(), |name| json!(name)));
        rows.sort_by_key(|row| row.step);
        let first = rows.len().saturating_sub(MOST);
        rows.drain(first..)
            .map(|row| json!({"step": row.step, "what": row.what, "was": short(row.was), "now": short(row.now)}))
            .collect()
    }
}

impl State {
    fn look(&mut self, game: &Game, step: u64, gone: &mut Vec<Row>) {
        let version = game.world.state_version(&self.script);
        if version == std::mem::replace(&mut self.version, version) {
            return;
        }
        let Some(Data::Table(entries)) = game.world.state(&self.script) else { return };
        let mut held = std::mem::take(&mut self.held);
        for (key, value) in entries {
            let DataKey::Text(key) = key else { continue };
            let value = match value {
                Data::Table(_) | Data::Numbers(_) => &TABLE,
                plain => plain,
            };
            // A key that was not there a step ago held nothing; at the start all are new.
            let first = if step == 0 { Some(value.clone()) } else { None };
            let mut followed = held.remove(key.as_str()).unwrap_or_else(|| Followed::new(first));
            followed.look(step, Some(value.clone()));
            self.held.insert(key.to_string(), followed);
        }
        for (key, mut followed) in held {
            followed.look(step, None);
            // One that went in this step and is back in the next is a motion like any other.
            if followed.moved == step {
                self.held.insert(key, followed);
            } else {
                keep(gone, self.row(&game.world, &key, &followed));
            }
        }
    }

    fn names(&self) -> impl Iterator<Item = String> + '_ {
        self.held.keys().map(|key| self.name(key))
    }

    fn name(&self, key: &str) -> String {
        format!("{}state.{key}", self.whose)
    }

    fn rows(&self, world: &World) -> Vec<Row> {
        self.held.iter().filter_map(|(key, followed)| self.row(world, key, followed)).collect()
    }

    fn row(&self, world: &World, key: &str, followed: &Followed<Option<Data>>) -> Option<Row> {
        let shown = |value: &Option<Data>| match value {
            Some(Data::Table(_)) => json!("a table"),
            Some(plain) => thing(world, plain).unwrap_or_else(|| data_value(plain)),
            None => Value::Null,
        };
        followed.row(self.name(key), shown)
    }
}

impl Part {
    fn look(&mut self, game: &Game, step: u64, gone: &mut Vec<Row>) {
        let world = &game.world;
        let schema = world.schema(self.component);
        let names = || schema.fields().iter().map(|field| field.name.as_ref());
        // The version of a field moves too when a thing gains or loses the component.
        let version = names().filter_map(|field| world.version(self.component, field)).max();
        let version = version.unwrap_or_else(|| world.rows_version(self.component));
        if version == std::mem::replace(&mut self.version, version) {
            return;
        }
        let mut before = std::mem::take(&mut self.things);
        let several = before.len() > 1;
        let has = [self.component];
        let mut things: Vec<_> = world.query(&has).take(CROWD + 1).collect();
        if things.len() > CROWD {
            things.clear();
        }
        for thing in things {
            let name = world.name_of(thing).map_or_else(|| id(thing), str::to_owned);
            let now = names().map(|field| world.get(thing, self.component, field).ok());
            let held = match before.remove(&name) {
                Some(mut held) => {
                    held.iter_mut().zip(now).for_each(|(followed, now)| followed.look(step, now));
                    held
                }
                None => now.map(Followed::new).collect(),
            };
            self.things.insert(name, held);
        }
        for (name, held) in &before {
            keep(gone, self.of(several.then_some(name), held));
        }
    }

    fn names(&self) -> impl Iterator<Item = String> + '_ {
        let several = self.things.len() > 1;
        let all = self.things.keys().flat_map(|thing| self.fields.iter().map(move |field| (thing, field)));
        all.map(move |(thing, field)| name(several.then_some(thing), field))
    }

    fn rows(&self) -> Vec<Row> {
        let several = self.things.len() > 1;
        self.things.iter().flat_map(|(name, held)| self.of(several.then_some(name), held)).collect()
    }

    /// What one thing changed last, named when it is one of several.
    fn of(&self, thing: Option<&String>, held: &[Followed<Option<frost_core::Value>>]) -> Vec<Row> {
        let shown = |value: &Option<frost_core::Value>| value.as_ref().map_or(Value::Null, field_value);
        let row = |(followed, field): (&Followed<_>, &String)| followed.row(name(thing, field), shown);
        held.iter().zip(&self.fields).filter_map(row).collect()
    }
}

/// `field` of a thing, named when it is one of several.
fn name(thing: Option<&String>, field: &str) -> String {
    thing.map_or_else(|| field.to_owned(), |thing| format!("{thing}'s {field}"))
}

/// Keeps `rows`, of what is gone, each in the place of an older one of its name.
fn keep(gone: &mut Vec<Row>, rows: impl IntoIterator<Item = Row>) {
    for row in rows {
        gone.retain(|older| older.what != row.what);
        gone.push(row);
    }
}

/// The id of the living thing that a number of a script's is, when it can be nothing else: a
/// script has a thing as `4294967296 * generation + index`, which in the first generation is
/// a number like any other.
fn thing(world: &World, value: &Data) -> Option<Value> {
    const SLOTS: f64 = 4_294_967_296.0;
    let Data::Number(number) = *value else { return None };
    let thing = world.entity_at((number % SLOTS) as u32).filter(|_| number >= SLOTS)?;
    (f64::from(thing.generation()) == (number / SLOTS).floor()).then(|| json!(id(thing)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last change told of a value that held `values`, one a step from step 0.
    fn told(values: &[i32]) -> Option<(u64, i32, i32)> {
        let mut followed = Followed::new(values[0]);
        for (step, value) in values.iter().enumerate().skip(1) {
            followed.look(step as u64, *value);
        }
        let change = followed.fresh.or(followed.told)?;
        Some((change.step, change.was, change.now))
    }

    #[test]
    fn a_change_the_steps_around_it_repeat_is_a_motion_and_the_last_one_that_is_not_is_told() {
        assert_eq!(told(&[5, 5, 4, 4]), Some((2, 5, 4)));
        assert_eq!(told(&[5, 4]), Some((1, 5, 4)), "in the first step");
        assert_eq!(told(&[0, 1, 2, 3]), None, "a count");
        assert_eq!(told(&[5, 5, 4, 4, 9, 10, 11, 11]), Some((2, 5, 4)), "a motion after it hides nothing");
        assert_eq!(told(&[5, 5, 4, 4, 3, 3]), Some((4, 4, 3)));
        assert_eq!(told(&[5, 5, 5]), None);
    }

    /// Follows a game whose one script does `body` in each step, `state.n` being the step's
    /// number, for `steps` steps.
    fn followed(body: &str, steps: u64) -> (crate::Session, Changes) {
        let script = format!("state.n = 0\nfunction step()\n    state.n += 1\n    {body}\nend\n");
        let project = "scene = 's.toml'\nscripts = ['main.luau']\n[components.Game]\nhp = 3\n";
        let files = [("game.toml", project), ("s.toml", "[game.Game]\n"), ("main.luau", script.as_str())];
        let files = files.map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()));
        let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        let mut changes = Changes::of(&session.game);
        for step in 1..=steps {
            session.step().unwrap();
            changes.look(&session.game, step);
        }
        (session, changes)
    }

    /// A script that keeps something under a new name in every step and lets go of an old
    /// one: what was is told, and only a few of the names are held for it.
    #[test]
    fn what_a_script_let_go_of_is_let_go_of_here() {
        let shots = "state['shot' .. state.n] = true; state['shot' .. state.n - 3] = nil";
        let (session, changes) = followed(shots, 50);
        // `n`, the three there are and the one that went in this step.
        assert_eq!((changes.states[0].held.len(), changes.gone.len()), (5, MOST));
        assert_eq!(changes.last(&session.game).len(), MOST);
    }

    /// One name is one place of the few there are, however often what it names came and went.
    #[test]
    fn what_comes_and_goes_is_told_of_once_and_hides_nothing_before_it() {
        let aims = "if state.n == 15 then set(find('game'), 'Game', 'hp', 2) end
    state.target = if state.n % 20 < 10 then nil else state.n - state.n % 20";
        let hurt = json!({"step": 15, "what": "Game.hp", "was": 3, "now": 2});
        for (steps, target) in [
            (104, json!({"step": 100, "what": "state.target", "was": 80, "now": null})),
            (114, json!({"step": 110, "what": "state.target", "was": null, "now": 100})),
        ] {
            let (session, changes) = followed(aims, steps);
            assert_eq!(changes.last(&session.game), [hurt.clone(), target]);
        }
    }
}
