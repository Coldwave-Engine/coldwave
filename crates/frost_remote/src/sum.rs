//! `world.checksum`: the checksum of the whole world, or of the parts a client names.
//!
//! A part is written as text:
//!
//! ```text
//! "Transform"            every field of a component, and which entities have it
//! "Transform.x"          one field
//! "state"                everything every script keeps in `state`
//! "state:main.luau"      one script's
//! "state:main.luau:steps"  one key of one script's
//! "entities"             which entity slots are alive
//! "names"                which entity has which name
//! "random"               where the random source stands
//! "captures"             which players' pointers the game asked to capture
//! "meshes"               the meshes scripts built (`mesh.make`)
//! "ball.Transform"       one thing's component, by the thing's name
//! "ball.Transform.x"     one field of one thing's
//! "ball"                 the whole thing: that it is there, its name and every part
//! ```
//!
//! A thing's part is that thing's alone: left out, the same field of every other thing
//! is still covered, and two worlds whose `ball.Transform.x` differs and nothing else
//! have the same checksum without it. A name that is no thing in a world (yet, or any
//! more) is covered as no thing there. A component's name comes first: a thing named as
//! a component is read as the component.
//!
//! With `paired`, things are told apart by name, not by slot: the named things in the
//! order of their names, then the others in the order of their slots, `state` folded as it
//! is written. Two worlds that differ only in which slot each thing is in (a thing added to
//! a scene moves every thing made after it), and keep no thing's number, have the same
//! paired checksum. A test of a change (`change.test`, `frost test --says`) compares two
//! games so with [`same_paired`]. A number a script keeps is a number there, never read as
//! a thing: a script's thing is a number like any other, so nothing can tell, and a test
//! that guessed could pass a real difference. Only what the engine keeps of its own, at the
//! places its crate names (the menus' focus), is read as a thing.
//!
//! `only` keeps the parts it lists and `without` leaves out the parts it lists; with
//! both, a part must be in `only` and not in `without`. With neither, the checksum is
//! the one every other command answers. The physics' own memory is in no checksum:
//! what it decides shows in the components it writes.

use frost_core::{Data, DataKey, Entity, Part, World};
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::commands::component;
use crate::error::RemoteError;
use crate::session::Session;

/// One entry of `only` or `without`.
enum Named<'a> {
    Entities,
    Names,
    Random,
    Captures,
    Meshes,
    Component(&'a str, Option<&'a str>),
    State(Option<&'a str>, Option<&'a str>),
    /// One thing's component, or one field of it: the thing's name, the component's, the field.
    Thing(&'a str, &'a str, Option<&'a str>),
    /// A whole thing, by its name.
    Whole(&'a str),
}

impl<'a> Named<'a> {
    fn read(session: &Session, text: &'a str) -> Result<Self, RemoteError> {
        let world = session.world();
        match text {
            "entities" => return Ok(Named::Entities),
            "names" => return Ok(Named::Names),
            "random" => return Ok(Named::Random),
            "captures" => return Ok(Named::Captures),
            "meshes" => return Ok(Named::Meshes),
            "state" => return Ok(Named::State(None, None)),
            _ => {}
        }
        if let Some(rest) = text.strip_prefix("state:") {
            // A script's name may have a colon of its own, so the names decide.
            let scripts = session.scripts().iter().map(String::as_str);
            let found = scripts.filter_map(|script| match rest.strip_prefix(script) {
                Some("") => Some((script.len(), None)),
                Some(key) => key.strip_prefix(':').map(|key| (script.len(), Some(key))),
                None => None,
            });
            let (length, key) =
                found.max_by_key(|(length, _)| *length).ok_or_else(|| RemoteError::UnknownName {
                    what: "script",
                    name: rest.to_owned(),
                    known: session.scripts().to_vec(),
                })?;
            return Ok(Named::State(Some(&rest[..length]), key));
        }
        let (name, field) = match text.split_once('.') {
            Some((name, field)) => (name, Some(field)),
            None => (text, None),
        };
        let found = component(world, name);
        // Not a component: a thing's name, and its part after it.
        if let (Err(_), Some(rest)) = (&found, field) {
            let (part, field) = match rest.split_once('.') {
                Some((part, field)) => (part, Some(field)),
                None => (rest, None),
            };
            if let Ok(id) = component(world, part) {
                return Self::field_of(world, id, part, field).map(|field| Named::Thing(name, part, field));
            }
        }
        if found.is_err() && field.is_none() && world.named(name).is_some() {
            return Ok(Named::Whole(name));
        }
        Self::field_of(world, found?, name, field).map(|field| Named::Component(name, field))
    }

    /// `field` of the component `name`, when it has one by that name.
    fn field_of<'f>(
        world: &World,
        id: frost_core::ComponentId,
        name: &str,
        field: Option<&'f str>,
    ) -> Result<Option<&'f str>, RemoteError> {
        let schema = world.schema(id);
        match field.filter(|field| !schema.fields().iter().any(|known| known.name == *field)) {
            Some(field) => Err(RemoteError::BadParams {
                command: "world.checksum".to_owned(),
                problem: {
                    let known: Vec<&str> = schema.fields().iter().map(|field| field.name.as_str()).collect();
                    let meant = frost_core::meant::did_you_mean(field, known.iter().copied());
                    format!("`{name}` has no field \"{field}\".{meant} Its fields: {}.", known.join(", "))
                },
            }),
            None => Ok(field),
        }
    }

    /// Whether this is a thing's part that is inside `part`, a field of every thing.
    fn inside(&self, part: Part) -> bool {
        match (self, part) {
            (Named::Thing(_, name, only), Part::Field { component, field }) => {
                *name == component && only.is_none_or(|only| only == field)
            }
            _ => false,
        }
    }

    fn covers(&self, part: Part) -> bool {
        match (self, part) {
            (Named::Entities, Part::Entities)
            | (Named::Names, Part::Names)
            | (Named::Random, Part::Random)
            | (Named::Captures, Part::Captures)
            | (Named::Meshes, Part::Meshes) => true,
            (Named::Component(name, only), Part::Field { component, field }) => {
                *name == component && only.is_none_or(|only| only == field)
            }
            (Named::State(of, only), Part::State { script, key }) => {
                of.is_none_or(|of| of == script) && only.is_none_or(|only| only == key)
            }
            _ => false,
        }
    }
}

/// The checksum of the parts of `world` that `only` and `without` leave. A thing's part
/// in `without` leaves its field out of the world's checksum, and that field of every
/// other thing is folded in after; one in `only` folds in that thing's alone.
fn of(world: &World, only: Option<&[Named]>, without: &[Named]) -> u64 {
    let kept = |part: Part| {
        only.is_none_or(|only| only.iter().any(|named| named.covers(part)))
            && !without.iter().any(|named| named.covers(part))
    };
    let mut hash = world.checksum_of(|part| kept(part) && !without.iter().any(|named| named.inside(part)));
    // Each field a thing's part left out, with the things left out of it.
    let mut fields: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for named in without {
        let Named::Thing(thing, name, _) = named else { continue };
        let Some(id) = world.component(name) else { continue };
        for field in world.schema(id).fields() {
            let part = Part::Field { component: name, field: &field.name };
            if !kept(part) || !named.inside(part) {
                continue;
            }
            match fields.iter_mut().find(|(one, other, _)| one == name && *other == field.name) {
                Some((.., things)) => things.push(thing),
                None => fields.push((name, &field.name, vec![thing])),
            }
        }
    }
    for (name, field, things) in fields {
        let Some(id) = world.component(name) else { continue };
        fnv(&mut hash, format!("{name}.{field}").as_bytes());
        for entity in world.entities(id) {
            if world.name_of(entity).is_some_and(|named| things.contains(&named)) {
                continue;
            }
            fnv(&mut hash, &entity.index().to_le_bytes());
            value(&mut hash, world.get(entity, id, field).ok());
        }
    }
    for named in only.into_iter().flatten() {
        let Named::Thing(thing, name, field) = named else { continue };
        if without
            .iter()
            .any(|left| matches!(left, Named::Thing(other, part, _) if other == thing && part == name))
        {
            continue;
        }
        fnv(&mut hash, format!("{thing}.{name}").as_bytes());
        let id = world.component(name);
        let entity = world.named(thing).filter(|entity| id.is_some_and(|id| world.has(*entity, id)));
        let (Some(entity), Some(id)) = (entity, id) else {
            fnv(&mut hash, b"none");
            continue;
        };
        for known in
            world.schema(id).fields().iter().filter(|known| field.is_none_or(|field| field == known.name))
        {
            value(&mut hash, world.get(entity, id, &known.name).ok());
        }
    }
    hash
}

/// Each living thing's place in the paired order, by slot (`u32::MAX`: none, or one of
/// `gone`), and how many have one: the named by name (`names` is in name order), then the
/// rest in the order of their slots. When the parts left out have `entities` (a change
/// that says it makes or takes away things), a thing with no name is placed by its slot
/// itself, as every other checksum places it: one made in the middle moves no other.
fn places(world: &World, without: &[Named]) -> (Vec<u32>, usize) {
    let gone = gone(without);
    let by_slot = without.iter().any(|named| matches!(named, Named::Entities));
    let named: Vec<Entity> =
        world.names().filter(|(name, _)| !gone.contains(name)).map(|(_, entity)| entity).collect();
    let slots = world.living().map(|entity| entity.index() as usize + 1).max().unwrap_or(0);
    let mut place = vec![u32::MAX; slots];
    for (at, entity) in named.iter().enumerate() {
        place[entity.index() as usize] = at as u32;
    }
    // The unnamed after every named one, counted among themselves: a named thing added
    // moves none of them.
    let mut count = 0;
    for entity in world.living().filter(|entity| world.name_of(*entity).is_none()) {
        place[entity.index() as usize] = (1 << 31) + if by_slot { entity.index() } else { count };
        count += 1;
    }
    (place, named.len() + count as usize)
}

/// The whole things `without` leaves out.
fn gone<'a>(without: &[Named<'a>]) -> Vec<&'a str> {
    without
        .iter()
        .filter_map(|named| if let Named::Whole(thing) = named { Some(*thing) } else { None })
        .collect()
}

/// [`of`] with things paired by name (see the top of this file). What scripts keep is
/// folded as written, unless `states` is false: then it is left out.
fn paired(world: &World, only: Option<&[Named]>, without: &[Named], states: bool) -> u64 {
    let kept = |part: Part| {
        only.is_none_or(|only| only.iter().any(|named| named.covers(part)))
            && !without.iter().any(|named| named.covers(part))
    };
    let gone = gone(without);
    let (place, count) = places(world, without);
    let placed = |entity: Entity| place.get(entity.index() as usize).copied().filter(|at| *at != u32::MAX);
    // A named thing is folded by its name, another by its place.
    let key = |hash: &mut u64, at: u32, entity: Entity| match world.name_of(entity) {
        Some(name) => fnv(hash, name.as_bytes()),
        None => fnv(hash, &at.to_le_bytes()),
    };
    let mut hash = 0xCBF2_9CE4_8422_2325;
    if kept(Part::Entities) {
        fnv(&mut hash, &(count as u64).to_le_bytes());
    }
    if kept(Part::Names) {
        for (name, entity) in world.names().filter(|(name, _)| !gone.contains(name)) {
            fnv(&mut hash, name.as_bytes());
            fnv(&mut hash, &[u8::from(placed(entity).is_some())]);
        }
    }
    for id in world.components() {
        let schema = world.schema(id);
        let name = schema.name();
        let fields = schema.fields();
        let covered: Vec<bool> =
            fields.iter().map(|field| kept(Part::Field { component: name, field: &field.name })).collect();
        if !covered.iter().any(|covered| *covered)
            && !(fields.is_empty() && kept(Part::Field { component: name, field: "" }))
        {
            continue;
        }
        let left_out = |entity: Entity, field: Option<&str>| {
            world.name_of(entity).is_some_and(|thing| {
                without.iter().any(|named| match named {
                    Named::Thing(other, part, only) => {
                        *other == thing
                            && *part == name
                            && (only.is_none() || only.zip(field).is_some_and(|(one, other)| one == other))
                    }
                    _ => false,
                })
            })
        };
        // Each row with its place, in the paired order, and its row in the columns.
        let mut rows: Vec<(u32, Entity, usize)> = world
            .entities(id)
            .enumerate()
            .filter_map(|(row, entity)| placed(entity).map(|at| (at, entity, row)))
            .collect();
        rows.sort_unstable();
        let things = without.iter().any(|named| matches!(named, Named::Thing(..)));
        fnv(&mut hash, name.as_bytes());
        for (at, entity, _) in &rows {
            if !things || !left_out(*entity, None) {
                key(&mut hash, *at, *entity);
            }
        }
        for (field, _) in fields.iter().zip(&covered).filter(|(_, covered)| **covered) {
            fnv(&mut hash, field.name.as_bytes());
            let column = Column::of(world, id, &field.name);
            for (at, entity, row) in
                rows.iter().filter(|(_, entity, _)| !things || !left_out(*entity, Some(&field.name)))
            {
                key(&mut hash, *at, *entity);
                column.fold(&mut hash, *row);
            }
        }
    }
    for named in only.into_iter().flatten() {
        match named {
            Named::Thing(thing, name, field) => {
                fnv(&mut hash, format!("{thing}.{name}").as_bytes());
                let id = world.component(name);
                let entity = world.named(thing).filter(|entity| id.is_some_and(|id| world.has(*entity, id)));
                let (Some(entity), Some(id)) = (entity, id) else {
                    fnv(&mut hash, b"none");
                    continue;
                };
                for known in world
                    .schema(id)
                    .fields()
                    .iter()
                    .filter(|known| field.is_none_or(|field| field == known.name))
                {
                    value(&mut hash, world.get(entity, id, &known.name).ok());
                }
            }
            Named::Whole(thing) if !gone.contains(thing) => {
                fnv(&mut hash, thing.as_bytes());
                let Some(entity) = world.named(thing) else {
                    fnv(&mut hash, b"none");
                    continue;
                };
                for id in world.components().filter(|id| world.has(entity, *id)) {
                    fnv(&mut hash, world.schema(id).name().as_bytes());
                    for known in world.schema(id).fields() {
                        value(&mut hash, world.get(entity, id, &known.name).ok());
                    }
                }
            }
            _ => {}
        }
    }
    for (script, state) in world.states().filter(|(_, state)| states && !empty(state)) {
        let key = |key: &DataKey| match key {
            DataKey::Text(key) => kept(Part::State { script, key }),
            DataKey::Number(key) => kept(Part::State { script, key: &key.to_string() }),
        };
        let Data::Table(entries) = state else {
            if kept(Part::State { script, key: "" }) {
                fnv(&mut hash, script.as_bytes());
                raw(&mut hash, state);
            }
            continue;
        };
        let part: Vec<&(DataKey, Data)> = entries.iter().filter(|(one, _)| key(one)).collect();
        if !part.is_empty() {
            fnv(&mut hash, script.as_bytes());
            raw(&mut hash, &Data::Table(part.into_iter().cloned().collect()));
        }
    }
    if kept(Part::Random) {
        fnv(&mut hash, &world.checksum_of(|part| part == Part::Random).to_le_bytes());
    }
    if kept(Part::Captures) && world.capture_mask() != 0 {
        fnv(&mut hash, &world.checksum_of(|part| part == Part::Captures).to_le_bytes());
    }
    if kept(Part::Meshes) && world.meshes().next().is_some() {
        fnv(&mut hash, &world.checksum_of(|part| part == Part::Meshes).to_le_bytes());
    }
    hash
}

/// Folds what a script keeps into `hash`, as it is written.
fn raw(hash: &mut u64, value: &Data) {
    let key = |hash: &mut u64, key: &DataKey| match key {
        DataKey::Text(text) => {
            fnv(hash, &[3]);
            fnv(hash, &(text.len() as u64).to_le_bytes());
            fnv(hash, text.as_bytes());
        }
        DataKey::Number(number) => fnv(hash, &[&[2], &number.to_bits().to_le_bytes()[..]].concat()),
    };
    match value {
        Data::Bool(value) => fnv(hash, &[1, u8::from(*value)]),
        Data::Number(number) => fnv(hash, &[&[2], &number.to_bits().to_le_bytes()[..]].concat()),
        Data::Text(text) => key(hash, &DataKey::Text(text.clone())),
        Data::Numbers(_) => key(hash, &DataKey::Text(value.text().unwrap_or_default().into_owned())),
        Data::Table(entries) => {
            fnv(hash, &[4]);
            fnv(hash, &(entries.len() as u64).to_le_bytes());
            for (one, value) in entries {
                key(hash, one);
                raw(hash, value);
            }
        }
    }
}

/// The paths of what `script` keeps that it declares are things, in either game (C#'s
/// `Thing` fields of its `[State]`; `Scripts::kinds`), each split at its dots. A change
/// that adds a thing and the declaration together is held by its own declaration: a
/// number there is compared as the thing it is in each game, so two that are not the same
/// thing still differ, and one that is no thing's is compared as a number.
fn things(one: &Session, other: &Session, script: &str) -> Vec<Vec<String>> {
    let declared = |session: &Session| -> Vec<String> {
        session
            .game
            .scripts
            .kinds(script)
            .into_iter()
            .filter(|(_, kind)| *kind == "thing")
            .map(|(path, _)| path.to_owned())
            .collect()
    };
    let mut paths = declared(one);
    for path in declared(other) {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths.into_iter().map(|path| path.split('.').map(str::to_owned).collect()).collect()
}

/// Whether the keys `path` down to a value are the declared `pattern`'s, `*` any key.
fn matches(pattern: &[String], path: &[String]) -> bool {
    pattern.len() == path.len() && pattern.iter().zip(path).all(|(one, other)| one == "*" || one == other)
}

/// Where in what the engine keeps under `name` (a table of `numbers` numbers) a thing is
/// kept as its slot and its generation, each the first of the two: as the crate that keeps
/// it says. Nowhere for any other name: a script's numbers are numbers.
fn handles(name: &str, numbers: usize) -> Vec<usize> {
    if name == frost_core::UI_FOCUS {
        return vec![0];
    }
    #[cfg(feature = "ui")]
    {
        let (kept, places) = frost_ui::kept_things(numbers);
        if name == kept {
            return places;
        }
    }
    let _ = numbers;
    Vec::new()
}

fn empty(state: &Data) -> bool {
    matches!(state, Data::Table(entries) if entries.is_empty())
}

/// A key of one script's state named below its top (`state:main.luau:hero.e`): the script
/// and the keys down to it. A test of a change holds or leaves out that value alone.
fn deeper<'a>(named: &Named<'a>) -> Option<(&'a str, &'a str)> {
    match named {
        Named::State(Some(script), Some(path)) if path.contains('.') => Some((script, path)),
        _ => None,
    }
}

/// Whether a key of a script's state is the text or number `key` is.
fn is_key(one: &DataKey, key: &str) -> bool {
    match one {
        DataKey::Text(text) => text == key,
        DataKey::Number(number) => number.to_string() == key,
    }
}

/// The value at `path` (keys with a dot between) in `data`, when there is one.
fn at_path<'d>(data: &'d Data, path: &str) -> Option<&'d Data> {
    path.split('.').try_fold(data, |data, key| match data {
        Data::Table(entries) => entries.iter().find(|(one, _)| is_key(one, key)).map(|(_, value)| value),
        _ => None,
    })
}

/// `data` without the value at `path`.
fn without_path(data: &mut Data, path: &str) {
    let (above, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut at = Some(data);
    for key in above.split('.').filter(|key| !key.is_empty()) {
        at = match at {
            Some(Data::Table(entries)) => {
                entries.iter_mut().find(|(one, _)| is_key(one, key)).map(|(_, value)| value)
            }
            _ => None,
        };
    }
    if let Some(Data::Table(entries)) = at {
        entries.retain(|(one, _)| !is_key(one, last));
    }
}

/// Whether two games stand the same in the parts `only` keeps and `without` leaves, each
/// read in its own game (one that is no part of a game is left out there), things paired
/// by name (`paired`), and what scripts keep compared value by value, a number only the
/// same as the same number; what the engine keeps of its own holds a thing as its slot and
/// generation where its crate says (`handles`), the same when the two things are paired.
/// `None` when `only` is no part of either game. What a test of a change asks at
/// every step (`frost test --says`, `change.test`, `copy.land`).
pub fn same_paired(one: &Session, other: &Session, only: Option<&str>, without: &[&str]) -> Option<bool> {
    let read = |session: &Session| -> (Option<Vec<Named<'_>>>, Vec<Named<'_>>) {
        let only = only.map(|part| Named::read(session, part).into_iter().collect::<Vec<_>>());
        let without = without.iter().filter_map(|part| Named::read(session, part).ok()).collect();
        (only, without)
    };
    let ((one_only, one_without), (other_only, other_without)) = (read(one), read(other));
    if one_only.as_ref().is_some_and(Vec::is_empty) && other_only.as_ref().is_some_and(Vec::is_empty) {
        return None;
    }
    let (one_world, other_world) = (one.world(), other.world());
    // Two worlds the same slot by slot are the same paired: the quick answer first.
    // A key said below the top of a script's state is held or left out alone, which only
    // the comparison value by value below does.
    let slot_by_slot = |world: &World, only: &Option<Vec<Named>>, without: &[Named]| {
        let whole = only.iter().flatten().chain(without).any(|named| matches!(named, Named::Whole(_)));
        let below = only.iter().flatten().any(|named| deeper(named).is_some());
        (!whole && !below).then(|| of(world, only.as_deref(), without))
    };
    if let (Some(mine), Some(theirs)) = (
        slot_by_slot(one_world, &one_only, &one_without),
        slot_by_slot(other_world, &other_only, &other_without),
    ) {
        if mine == theirs {
            return Some(true);
        }
    }
    if paired(one_world, one_only.as_deref(), &one_without, false)
        != paired(other_world, other_only.as_deref(), &other_without, false)
    {
        return Some(false);
    }
    let kept = |only: &Option<Vec<Named>>, without: &[Named], script: &str, key: &str| {
        let part = Part::State { script, key };
        only.as_ref().is_none_or(|only| only.iter().any(|named| named.covers(part)))
            && !without.iter().any(|named| named.covers(part))
    };
    let (one_place, _) = places(one_world, &one_without);
    let (other_place, _) = places(other_world, &other_without);
    // A number a script keeps is a number: two that differ differ, whatever they could be.
    let number = |a: f64, b: f64| a.to_bits() == b.to_bits();
    let key = |a: &DataKey, b: &DataKey| match (a, b) {
        (DataKey::Text(a), DataKey::Text(b)) => a == b,
        (DataKey::Number(a), DataKey::Number(b)) => number(*a, *b),
        _ => false,
    };
    /// Whether two values a script keeps are the same, `path` the keys down to them: a
    /// number by `number`, which is told the path.
    fn same(
        a: &Data,
        b: &Data,
        path: &mut Vec<String>,
        number: &dyn Fn(&[String], f64, f64) -> bool,
        key: &dyn Fn(&DataKey, &DataKey) -> bool,
    ) -> bool {
        match (a, b) {
            (Data::Bool(a), Data::Bool(b)) => a == b,
            (Data::Number(a), Data::Number(b)) => number(path, *a, *b),
            (Data::Text(a), Data::Text(b)) => a == b,
            (Data::Numbers(_), _) | (_, Data::Numbers(_)) => a == b,
            (Data::Table(a), Data::Table(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|((ka, va), (kb, vb))| {
                        if !key(ka, kb) {
                            return false;
                        }
                        path.push(match ka {
                            DataKey::Text(text) => text.clone(),
                            DataKey::Number(number) => number.to_string(),
                        });
                        let same = same(va, vb, path, number, key);
                        path.pop();
                        same
                    })
            }
            _ => false,
        }
    }
    let states = |world: &'_ World, only: &Option<Vec<Named>>, without: &[Named]| -> Vec<(String, Data)> {
        let mut found = Vec::new();
        for (script, state) in world.states().filter(|(_, state)| !empty(state)) {
            let part = match state {
                Data::Table(entries) => {
                    let text = |key: &DataKey| match key {
                        DataKey::Text(key) => key.clone(),
                        DataKey::Number(key) => key.to_string(),
                    };
                    let kept: Vec<(DataKey, Data)> = entries
                        .iter()
                        .filter(|(one, _)| kept(only, without, script, &text(one)))
                        .cloned()
                        .collect();
                    if kept.is_empty() {
                        continue;
                    }
                    Data::Table(kept)
                }
                other if kept(only, without, script, "") => other.clone(),
                _ => continue,
            };
            found.push((script.to_owned(), part));
        }
        // A key below the top left out: the value at it goes. One asked for alone: it is
        // all that is compared of that script's.
        for (script, path) in without.iter().filter_map(deeper) {
            for (_, data) in found.iter_mut().filter(|(one, _)| one == script) {
                without_path(data, path);
            }
        }
        for (script, path) in only.iter().flatten().filter_map(deeper) {
            let value =
                world.states().find(|(one, _)| *one == script).and_then(|(_, data)| at_path(data, path));
            let kept = value.map(|value| (DataKey::Text(path.to_owned()), value.clone()));
            found.push((script.to_owned(), Data::Table(kept.into_iter().collect())));
        }
        found
    };
    let (mine, theirs) =
        (states(one_world, &one_only, &one_without), states(other_world, &other_only, &other_without));
    // What the engine keeps of its own holds a thing as two numbers, its slot and its
    // generation, at places its crate names (`handles`): only there is a number a thing.
    let slot_pair = |world: &World, place: &[u32], index: f64, generation: f64| {
        let entity = (index >= 0.0 && index.fract() == 0.0 && index < 4_294_967_296.0)
            .then(|| world.entity_at(index as u32))
            .flatten()?;
        let at = place.get(entity.index() as usize).copied().filter(|at| *at != u32::MAX)?;
        (f64::from(entity.generation()) == generation).then(|| {
            (world.name_of(entity).map(str::to_owned), if world.name_of(entity).is_some() { 0 } else { at })
        })
    };
    let engine = |name: &str, x: &Data, y: &Data| {
        let numbers = |data: &Data| match data {
            Data::Table(entries) => entries
                .iter()
                .map(|(_, value)| if let Data::Number(number) = value { Some(*number) } else { None })
                .collect::<Option<Vec<f64>>>(),
            _ => None,
        };
        match (numbers(x), numbers(y)) {
            (Some(a), Some(b)) if a.len() == b.len() => {
                let things = handles(name, a.len());
                let mut at = 0;
                while at < a.len() {
                    let pair = things.contains(&at)
                        && at + 1 < a.len()
                        && slot_pair(one_world, &one_place, a[at], a[at + 1])
                            .zip(slot_pair(other_world, &other_place, b[at], b[at + 1]))
                            .is_some_and(|(one, other)| one == other);
                    if pair {
                        at += 2;
                    } else if a[at].to_bits() == b[at].to_bits() {
                        at += 1;
                    } else {
                        return false;
                    }
                }
                true
            }
            _ => same(x, y, &mut Vec::new(), &|_, a, b| number(a, b), &key),
        }
    };
    // A thing as a script keeps it: `generation * 2^32 + slot`, as its name or place.
    let thing = |world: &World, place: &[u32], number: f64| -> Option<(Option<String>, u32)> {
        if number < 0.0 || number.fract() != 0.0 || number >= 9_007_199_254_740_992.0 {
            return None;
        }
        let whole = number as u64;
        let entity = world.entity_at((whole & 0xFFFF_FFFF) as u32)?;
        let at = place.get(entity.index() as usize).copied().filter(|at| *at != u32::MAX)?;
        (u64::from(entity.generation()) == whole >> 32).then(|| {
            (world.name_of(entity).map(str::to_owned), if world.name_of(entity).is_some() { 0 } else { at })
        })
    };
    let scripts = one.scripts();
    Some(
        mine.len() == theirs.len()
            && mine.iter().zip(&theirs).all(|((a, x), (b, y))| {
                a == b
                    && if scripts.iter().any(|script| script == a) {
                        let declared = things(one, other, a);
                        // A number a script declared a thing (C#'s `Thing` fields): the same
                        // when the two things are, by name or order; -1 is no thing.
                        let as_number = |path: &[String], x: f64, y: f64| {
                            number(x, y)
                                || (declared.iter().any(|pattern| matches(pattern, path))
                                    && thing(one_world, &one_place, x)
                                        .zip(thing(other_world, &other_place, y))
                                        .is_some_and(|(one, other)| one == other))
                        };
                        same(x, y, &mut Vec::new(), &as_number, &key)
                    } else {
                        engine(a, x, y)
                    }
            }),
    )
}

/// One field's column, read once for every row.
enum Column<'w> {
    F32(&'w [f32]),
    I32(&'w [i32]),
    Bool(&'w [bool]),
    Str(&'w [String]),
    None,
}

impl<'w> Column<'w> {
    fn of(world: &'w World, id: frost_core::ComponentId, field: &str) -> Self {
        if let Some(values) = world.column_f32(id, field) {
            Column::F32(values)
        } else if let Some(values) = world.column_i32(id, field) {
            Column::I32(values)
        } else if let Some(values) = world.column_bool(id, field) {
            Column::Bool(values)
        } else if let Some(values) = world.column_str(id, field) {
            Column::Str(values)
        } else {
            Column::None
        }
    }

    /// Folds row `row`'s value as [`value`] folds it.
    fn fold(&self, hash: &mut u64, row: usize) {
        let got = match self {
            Column::F32(values) => values.get(row).map(|value| frost_core::Value::F32(*value)),
            Column::I32(values) => values.get(row).map(|value| frost_core::Value::I32(*value)),
            Column::Bool(values) => values.get(row).map(|value| frost_core::Value::Bool(*value)),
            Column::Str(values) => {
                if let Some(text) = values.get(row) {
                    fnv(hash, &[4]);
                    fnv(hash, &(text.len() as u64).to_le_bytes());
                    fnv(hash, text.as_bytes());
                    return;
                }
                None
            }
            Column::None => None,
        };
        value(hash, got);
    }
}

/// Folds `bytes` into `hash` (FNV-1a).
fn fnv(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
}

/// Folds one field's value into `hash`, its kind with it.
fn value(hash: &mut u64, value: Option<frost_core::Value>) {
    match value {
        None => fnv(hash, &[0]),
        Some(frost_core::Value::F32(value)) => {
            fnv(hash, &[&[1], &value.to_bits().to_le_bytes()[..]].concat())
        }
        Some(frost_core::Value::I32(value)) => fnv(hash, &[&[2], &value.to_le_bytes()[..]].concat()),
        Some(frost_core::Value::U32(value)) => fnv(hash, &[&[6], &value.to_le_bytes()[..]].concat()),
        Some(frost_core::Value::F64(value)) => {
            fnv(hash, &[&[5], &frost_core::bits(value).to_le_bytes()[..]].concat())
        }
        Some(frost_core::Value::Bool(value)) => fnv(hash, &[3, u8::from(value)]),
        Some(frost_core::Value::Str(value)) => {
            fnv(hash, &[4]);
            fnv(hash, &(value.len() as u64).to_le_bytes());
            fnv(hash, value.as_bytes());
        }
    }
}

/// Whether two parts said (each `PART[@STEP][!]`) overlap in `session`'s game: the same,
/// one inside the other, or a whole thing and a part of it; one thing's part and another
/// thing's never do. What a test of a change holds a part said to the parts landings said
/// with.
pub fn parts_overlap(session: &Session, one: &str, other: &str) -> bool {
    crate::copies::overlap(session, one, other)
}

/// Every part of `session`'s game a change could differ in, as `world.checksum` names
/// them: `entities`, `names`, `random`, `captures`, each component, and each script's
/// state (`state:SCRIPT`). What a test of a change asks one by one when no value it can
/// show differs.
pub fn parts_of(session: &Session) -> Vec<String> {
    let world = session.world();
    let mut parts: Vec<String> = ["entities", "names", "random", "captures"].map(str::to_owned).to_vec();
    parts.extend(world.components().map(|id| world.schema(id).name().to_owned()));
    parts.extend(session.scripts().iter().map(|script| format!("state:{script}")));
    parts
}

/// A part as `world.checksum` names it, read in `session`'s game: the thing it is of, when
/// it is one thing's (`ball.Transform.x`), and the rest (`Transform.x`).
pub(crate) fn of_thing<'p>(session: &Session, part: &'p str) -> (Option<&'p str>, &'p str) {
    let part = part.trim_end_matches('!');
    let bare = part.rsplit_once('@').map_or(part, |(part, _)| part);
    match Named::read(session, bare) {
        Ok(Named::Thing(thing, ..)) => (Some(thing), &bare[thing.len() + 1..]),
        Ok(Named::Whole(thing)) => (Some(thing), ""),
        // A bare name that is no part and no thing of this game: a thing still to come (one
        // a change adds), not a part of every thing.
        Err(_)
            if !bare.contains(['.', ':'])
                && !matches!(bare, "entities" | "names" | "random" | "captures" | "state") =>
        {
            (Some(bare), "")
        }
        _ => (None, bare),
    }
}

pub(crate) fn world_checksum(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let read = |name: &str| {
        let Some(list) = args.get(name).and_then(Value::as_array) else { return Ok(None) };
        let named = list.iter().filter_map(Value::as_str).map(|text| Named::read(session, text));
        named.collect::<Result<Vec<_>, _>>().map(Some)
    };
    let (only, without) = (read("only")?, read("without")?.unwrap_or_default());
    let whole = only.iter().flatten().chain(&without).any(|named| matches!(named, Named::Whole(_)));
    let sum = match args.get("paired").and_then(Value::as_bool).unwrap_or(false) || whole {
        true => paired(session.world(), only.as_deref(), &without, true),
        false => of(session.world(), only.as_deref(), &without),
    };
    Ok(json!({"step": session.steps(), "checksum": format!("{sum:016x}")}))
}
