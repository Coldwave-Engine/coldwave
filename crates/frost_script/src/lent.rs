//! What one step of a script is lent and what the script keeps, written once for every
//! host of gameplay that is compiled before it runs: the C# host today (`csharp.rs`).
//! Nothing here calls out, and nothing here is `unsafe`: this works out where the world's
//! memory is and what the script's numbers are, and the host makes the call.
//!
//! **What is lent.** For each component a step takes, a pointer for each of its fields
//! in the schema's order (a number to write, in the world's own column; a truth to write,
//! in a copy of the column that is a byte a row, read back after the step with any byte
//! but 0 taken for true; none for text), then three more:
//! the slot of the thing at each row, the row of each slot, and how many times each slot
//! was used up ([`World::slots`], [`World::rows_by_slot`], [`World::uses`]), which are
//! read only. With them two counts a component, its rows and how long its list by slot
//! is, and one for the world: how many slots there are.
//!
//! **What is kept.** A script's one struct lives in the world under the script's name,
//! field by field ([`World::set_state`]), where a Luau script's `state` is. It crosses to
//! the script as numbers: a `bool` as 0 or 1, a `Thing` as the number a Luau script has
//! for an entity.
//!
//! **One not-a-number.** When a step returns, every not-a-number in the columns of
//! `float` and `double` the script may write, and in what it keeps, is written as the one
//! quiet not-a-number ([`one_nan32`]). So what a compiled step leaves in the world is the
//! same bytes whichever compiler made the step and whichever processor ran it. A column
//! the script only reads is left as it was: which those are the script's compiler says
//! ([`Written`]).

// A player whose Fusion code is machine code copies the columns (`fusion_room.rs`) and has
// no use for the loan itself, unless it also runs C# compiled by .NET.
#![cfg_attr(all(feature = "fusion-native", not(feature = "csharp")), allow(dead_code))]

use std::ffi::c_void;

use frost_core::{ComponentId, Data, DataKey, FieldType, Rows, RowsMut, World};

/// A component whose columns a step is lent: its fields in the schema's order.
pub(crate) type Lending = (ComponentId, Vec<(String, FieldType)>);

/// For each component a step is lent, which of its fields the script may write, in the
/// schema's order: what `dotnet/Written.cs` found, the same list for every host. A
/// component with no list here (a script compiled before there was one) may be written
/// everywhere.
pub(crate) type Written = Vec<Option<Vec<bool>>>;

/// One component's part of a [`Written`], from the names of the fields the script may
/// write, as the project names them.
pub(crate) fn written(fields: &[(String, FieldType)], may: &[&str]) -> Option<Vec<bool>> {
    Some(fields.iter().map(|(name, _)| may.contains(&name.as_str())).collect())
}

/// How many lists come after a component's fields: see the top of this file.
const LISTS: usize = 3;

/// One step's loan. Kept between steps so that a step allocates nothing.
#[derive(Default)]
pub(crate) struct Lent {
    fields: Vec<Vec<*mut c_void>>,
    components: Vec<*const *mut c_void>,
    counts: Vec<i32>,
    slots: i32,
    /// The copies of true-or-false columns, kept to be filled again, and how many of them
    /// this step uses.
    truths: Vec<Truths>,
    used: usize,
}

/// One true-or-false column as a step is lent it: which component and field of the step's
/// it is, and a byte for each row.
struct Truths {
    component: usize,
    /// The same component as the world has it, for a read while the step runs.
    id: ComponentId,
    field: usize,
    bytes: Vec<u8>,
}

impl Lent {
    /// Takes from `world` what a step over `components` is lent. Every pointer is good
    /// for as long as `world` stays borrowed for writing and untouched: the caller's to
    /// hold, until the step that reads them has returned.
    pub(crate) fn fill(&mut self, world: &mut World, components: &[Lending]) {
        self.fields.resize_with(components.len(), Vec::new);
        self.components.clear();
        self.counts.clear();
        self.used = 0;
        for (at, ((component, fields), pointers)) in components.iter().zip(&mut self.fields).enumerate() {
            let rows = world.len(*component);
            pointers.clear();
            for (field, (name, kind)) in fields.iter().enumerate() {
                pointers.push(match kind {
                    FieldType::F32 => world
                        .column_f32_mut(*component, name)
                        .map_or(std::ptr::null_mut(), |mut column| column.as_mut_ptr().cast()),
                    FieldType::F64 => world
                        .column_f64_mut(*component, name)
                        .map_or(std::ptr::null_mut(), |mut column| column.as_mut_ptr().cast()),
                    FieldType::I32 => world
                        .column_i32_mut(*component, name)
                        .map_or(std::ptr::null_mut(), |mut column| column.as_mut_ptr().cast()),
                    FieldType::U32 => world
                        .column_u32_mut(*component, name)
                        .map_or(std::ptr::null_mut(), |mut column| column.as_mut_ptr().cast()),
                    FieldType::Bool => {
                        world.column_bool(*component, name).map_or(std::ptr::null_mut(), |column| {
                            if self.used == self.truths.len() {
                                self.truths.push(Truths {
                                    component: at,
                                    id: *component,
                                    field,
                                    bytes: Vec::new(),
                                });
                            }
                            let copy = &mut self.truths[self.used];
                            self.used += 1;
                            (copy.component, copy.id, copy.field) = (at, *component, field);
                            copy.bytes.clear();
                            column.iter().for_each(|on| copy.bytes.push(u8::from(on)));
                            copy.bytes.as_mut_ptr().cast()
                        })
                    }
                    FieldType::Str => std::ptr::null_mut(),
                });
            }
            // Read on the other side, each as a list of whole numbers that cannot be written.
            let by_slot = world.rows_by_slot(*component);
            self.counts.extend([rows as i32, by_slot.len() as i32]);
            pointers.extend([
                world.slots(*component).as_ptr().cast_mut().cast::<c_void>(),
                by_slot.as_ptr().cast_mut().cast(),
                world.uses().as_ptr().cast_mut().cast(),
            ]);
            debug_assert_eq!(pointers.len(), fields.len() + LISTS);
            self.components.push(pointers.as_ptr());
        }
        self.slots = world.uses().len() as i32;
    }

    /// For each component, where its pointers are.
    pub(crate) fn columns(&self) -> *const *const *mut c_void {
        self.components.as_ptr()
    }

    /// Two counts a component: its rows, and how long its list of rows by slot is.
    pub(crate) fn counts(&self) -> *const i32 {
        self.counts.as_ptr()
    }

    /// How many slots the world has: how long the list of uses is.
    pub(crate) fn slots(&self) -> i32 {
        self.slots
    }

    /// What the step's copy of a true-or-false column has for `entity` now: what a read made
    /// while the step runs must give, as it gives a number the step's span wrote. `field` is
    /// the field's place in the schema. None when the step is not lent that column, or the
    /// thing has no row in it: the world's own column is then the one to read.
    #[cfg(feature = "csharp")]
    pub(crate) fn truth(
        &self,
        world: &World,
        entity: frost_core::Entity,
        component: ComponentId,
        field: usize,
    ) -> Option<bool> {
        let copy =
            self.truths[..self.used].iter().find(|copy| copy.id == component && copy.field == field)?;
        copy.bytes.get(world.row(entity, component)?).map(|byte| *byte != 0)
    }

    /// Writes what the step left in its copies of true-or-false columns into the world's
    /// own: any byte but 0 is true. `components` are the ones [`Lent::fill`] was given.
    pub(crate) fn give_back(&self, world: &mut World, components: &[Lending], written: &Written) {
        for (at, (component, fields)) in components.iter().enumerate() {
            let may = written.get(at).and_then(Option::as_ref);
            for (field, (name, kind)) in fields.iter().enumerate() {
                if may.is_some_and(|may| !may[field]) {
                    continue;
                }
                // Read first: a column is taken for writing, which marks every row of it
                // changed, only when it has a not-a-number that is not the one already.
                match kind {
                    FieldType::F32 if world.column_f32(*component, name).is_some_and(odd32) => {
                        world.column_f32_mut(*component, name).map(one_nan32)
                    }
                    FieldType::F64 if world.column_f64(*component, name).is_some_and(odd64) => {
                        world.column_f64_mut(*component, name).map(one_nan64)
                    }
                    _ => None,
                };
            }
        }
        for copy in &self.truths[..self.used] {
            let (component, fields) = &components[copy.component];
            if let Some(mut column) = world.column_bool_mut(*component, &fields[copy.field].0) {
                column.copy_from(copy.bytes.iter().map(|byte| *byte != 0));
            }
        }
    }
}

/// Writes every not-a-number of a column a script may write as the one quiet not-a-number
/// with no sign and no payload, `f32::NAN` (`7fc00000`).
///
/// Which not-a-number an addition, a subtraction, a multiplication or a division makes
/// is left open by IEEE 754, by WebAssembly and by every compiler: an optimiser may turn
/// `-f + a` into `a - f`, after which the processor hands back the other sign, and a
/// not-a-number made from nothing (`0/0`) is positive on Arm and negative on x86. The
/// world already reads them all alike (`frost_core::data::bits32`: its checksum and every
/// compare). Here the bytes are made alike too, so that .NET's two compilers, a browser's
/// and a C compiler's code leave the same world to the last bit. Inside a step the sign
/// and payload cannot become anything else in what Fusion compiles: no instruction it
/// writes reads them (`fusion/emit/held.rs` is the list, and holds every function to it).
/// A script .NET runs can read a number's bits (`BitConverter`), and then sees its
/// processor's inside the step, as any program does; what it leaves is one value still.
///
pub(crate) fn one_nan32(mut column: RowsMut<'_, f32>) {
    let rows = column.len();
    for start in (0..rows).step_by(64) {
        let some = start..(start + 64).min(rows);
        if some.clone().fold(false, |any, row| any | column.at(row).is_nan()) {
            for row in some {
                if column.at(row).is_nan() {
                    column.set(row, f32::NAN);
                }
            }
        }
    }
}

/// Whether a column has a not-a-number that is not the one. It only reads, every row.
pub(crate) fn odd32(column: Rows<'_, f32>) -> bool {
    // By its bits: a not-a-number is past infinity once its sign is let go of.
    let one = f32::NAN.to_bits();
    let odd = |any, x: f32| any | ((x.to_bits() & 0x7fff_ffff > 0x7f80_0000) & (x.to_bits() != one));
    (0..column.len()).step_by(1024).any(|start| column.part(start, 1024).iter().fold(false, odd))
}

/// [`odd32`] for a column of `double`.
pub(crate) fn odd64(column: Rows<'_, f64>) -> bool {
    let one = f64::NAN.to_bits();
    let odd = |any, x: f64| {
        any | ((x.to_bits() & (u64::MAX >> 1) > f64::INFINITY.to_bits()) & (x.to_bits() != one))
    };
    (0..column.len()).step_by(1024).any(|start| column.part(start, 1024).iter().fold(false, odd))
}

/// [`one_nan32`] for a column of `double`: `f64::NAN` (`7ff8000000000000`).
pub(crate) fn one_nan64(mut column: RowsMut<'_, f64>) {
    let rows = column.len();
    for start in (0..rows).step_by(64) {
        let some = start..(start + 64).min(rows);
        if some.clone().fold(false, |any, row| any | column.at(row).is_nan()) {
            for row in some {
                if column.at(row).is_nan() {
                    column.set(row, f64::NAN);
                }
            }
        }
    }
}

/// What a script keeps between steps, as the world has it and as the script is handed it.
pub(crate) struct Keeping {
    /// The script's name: what the world keeps the struct under.
    name: String,
    /// The fields in the order their numbers cross: a name, and whether it is a `bool`.
    fields: Vec<(String, bool)>,
    /// The structs of numbers among them, each by its field's name with how many numbers
    /// it has: a field named `Place.x` is `x` of the struct `Place`.
    inside: Vec<(String, usize)>,
    /// How many keys the fields are in the world: a struct is one.
    tops: usize,
    /// The same fields' places, in the order a table has its keys.
    sorted: Vec<usize>,
    /// The fields that are a thing of the game, in that order.
    #[cfg(feature = "csharp")]
    things: Vec<String>,
    /// The same fields' places in the order their numbers cross.
    #[cfg(feature = "csharp")]
    thing_at: Vec<usize>,
    /// What each field is before any step.
    fresh: Vec<f64>,
    /// The numbers as the world keeps them, which the step was handed: to tell what it
    /// changed.
    was: Vec<f64>,
    /// Whether the world has exactly these fields, and the version of its state that `was`
    /// and `lists` are what it says: while the world is at it there is nothing to read.
    whole: bool,
    seen: u64,
    /// For each field, whether it is a list (a `List<>` of numbers or truths), and
    /// of truths. A list's own number is how long it is; what it holds is in `lists`.
    listed: Vec<Option<bool>>,
    /// Each field's list as the world keeps it, read with the numbers: none for a field
    /// that is no list.
    lists: Vec<Vec<f64>>,
    /// What the script's static fields hold, by value, as the script's code has them now:
    /// what the world keeps under [`STATICS`], a run of numbers from Fusion or its text from
    /// .NET (`Data::Numbers`, one text either way). None for a script with no static field
    /// of a class Fusion compiles, and before the first time they were handed out.
    statics: Option<Data>,
    /// Whether the script's code may have its static fields otherwise than `statics`
    /// says: a step of it stopped part way.
    stale: bool,
    /// The version of the world's state that has the static fields as `statics` says.
    statics_seen: u64,
}

/// The key of a script's state under which the world keeps what its static fields hold: a
/// name no field of a `[State]` struct can have.
pub(crate) const STATICS: &str = "static fields";

/// Whether the hand-over of static fields that was not walked, or not walked by reflection,
/// is checked against the whole walk every step, stopping on any difference: on in every
/// build with debug assertions (every test and `frost test` of a checkout), and by
/// `FROST_FUSION_CHECK_KEPT=1` in a release one; `0` turns it off in any build, for a test of
/// what a game as shipped does, which walks nothing until something reads. Both routes ask it:
/// Fusion's host, and .NET's generated code (`dotnet/Fusion.Kept.cs`), which the answer to
/// `StaticsBack` tells.
pub(crate) fn checking_kept() -> bool {
    static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CHECK.get_or_init(|| {
        std::env::var_os("FROST_FUSION_CHECK_KEPT")
            .map_or(cfg!(debug_assertions), |on| on != "0" && (cfg!(debug_assertions) || on == "1"))
    })
}

/// The value a table has under a key that is text.
fn keyed<'a>(table: &'a [(DataKey, Data)], name: &str) -> Option<&'a (DataKey, Data)> {
    table.iter().find(|(key, _)| matches!(key, DataKey::Text(key) if key == name))
}

impl Keeping {
    /// What the script `name` keeps: its fields as `Name:kind` in the order their numbers
    /// cross, and each one's number before any step.
    pub(crate) fn new(name: &str, fields: &[String], fresh: &[f64]) -> Self {
        let kinds: Vec<(&str, &str)> = fields.iter().filter_map(|field| field.split_once(':')).collect();
        let fields: Vec<(String, bool)> =
            kinds.iter().map(|(field, kind)| ((*field).to_owned(), *kind == "bool")).collect();
        let listed: Vec<Option<bool>> =
            kinds.iter().map(|(_, kind)| kind.strip_prefix("list_").map(|of| of == "bool")).collect();
        let mut sorted: Vec<usize> = (0..fields.len()).collect();
        sorted.sort_by(|a, b| fields[*a].0.as_bytes().cmp(fields[*b].0.as_bytes()));
        #[cfg(feature = "csharp")]
        let things =
            sorted.iter().filter(|&&at| kinds[at].1 == "thing").map(|&at| kinds[at].0.to_owned()).collect();
        #[cfg(feature = "csharp")]
        let thing_at = (0..kinds.len()).filter(|&at| kinds[at].1 == "thing").collect();
        // A struct of numbers a script keeps crosses as fields named `Field.inner`, and the
        // world keeps it as a table under `Field`, as a Luau script's table is kept.
        let mut inside: Vec<(String, usize)> = Vec::new();
        for (field, _) in &fields {
            if let Some((outer, _)) = field.split_once('.') {
                match inside.iter_mut().find(|(known, _)| known == outer) {
                    Some((_, count)) => *count += 1,
                    None => inside.push((outer.to_owned(), 1)),
                }
            }
        }
        let tops = fields.iter().filter(|(field, _)| !field.contains('.')).count() + inside.len();
        Self {
            name: name.to_owned(),
            fields,
            inside,
            tops,
            sorted,
            #[cfg(feature = "csharp")]
            things,
            #[cfg(feature = "csharp")]
            thing_at,
            fresh: fresh.to_vec(),
            was: Vec::new(),
            whole: false,
            seen: 0,
            lists: vec![Vec::new(); listed.len()],
            listed,
            statics: None,
            stale: false,
            statics_seen: 0,
        }
    }

    /// What the world keeps of the script's static fields, when it differs from what the
    /// script's code has: the game was put back to another moment, or its code is new.
    /// The text to put back, or none within when the world keeps none (the fields are
    /// then to be as they are before any step).
    pub(crate) fn statics_wanted(&self, world: &World) -> Option<Option<Data>> {
        // The world is where this last wrote it: there is nothing to compare.
        if !self.stale && self.knows(world) {
            return None;
        }
        let held = self.statics_in(world);
        (self.stale || held != self.statics.as_ref()).then(|| held.cloned())
    }

    /// What the world keeps of the script's static fields, whatever the script's code has.
    pub(crate) fn statics_in<'a>(&self, world: &'a World) -> Option<&'a Data> {
        match world.state(&self.name) {
            Some(Data::Table(held)) => keyed(held, STATICS).map(|(_, held)| held),
            _ => None,
        }
    }

    /// Whether the world keeps the script's state from the write this knows of.
    pub(crate) fn knows(&self, world: &World) -> bool {
        self.statics_seen != 0 && world.state_version(&self.name) == self.statics_seen
    }

    /// The world's state of now has the static fields as the script's code has them.
    #[cfg(feature = "fusion")]
    pub(crate) fn statics_seen_in(&mut self, world: &World) {
        self.statics_seen = world.state_version(&self.name);
    }

    /// The world is owed what this has: its state's version from now on.
    #[cfg(feature = "fusion")]
    pub(crate) fn seen_at(&mut self, version: u64) {
        (self.seen, self.statics_seen) = (version, version);
    }

    /// What [`Keeping::read`] found is what the world is to keep.
    #[cfg(feature = "fusion")]
    pub(crate) fn taken_as_read(&mut self) {
        let (numbers, lists) = (std::mem::take(&mut self.was), std::mem::take(&mut self.lists));
        self.lists.resize_with(lists.len(), Vec::new);
        self.take(&numbers, &lists);
    }

    /// The script's code now has its static fields as `text` says (none: it has not
    /// handed them out since they were as before any step).
    #[cfg(feature = "fusion")]
    pub(crate) fn statics_are(&mut self, held: Option<Data>) {
        self.statics = held;
        self.stale = false;
    }

    /// A step of the script stopped part way: its code's static fields are to be put back
    /// to what the world keeps before it next runs (to what they are before any step, when
    /// the world keeps none yet).
    #[cfg(feature = "csharp")]
    pub(crate) fn statics_stale(&mut self) {
        self.stale = true;
    }

    /// Keeps what the script's static fields hold now in the world, with its `numbers`
    /// and `lists`, when it is not what the world has already.
    pub(crate) fn keep_statics(
        &mut self,
        world: &mut World,
        numbers: &[f64],
        lists: &[Vec<f64>],
        held: Data,
    ) {
        self.stale = false;
        if self.statics.as_ref() != Some(&held) || self.statics_wanted(world).is_some() {
            self.statics = Some(held);
            self.store(world, numbers, lists);
        }
    }

    /// What the script's code last handed out of its static fields, whatever the world keeps.
    #[cfg(feature = "fusion")]
    pub(crate) fn handed(&self) -> Option<&Data> {
        self.statics.as_ref()
    }

    /// What the world keeps of the script's static fields, when it is what the script's code
    /// last handed out (which a world put back, or new code, has not).
    pub(crate) fn statics_kept(&self, world: &World) -> Option<&Data> {
        self.statics.as_ref().filter(|_| self.statics_wanted(world).is_none())
    }

    /// The last run handed out, which the world keeps, with numbers written in at places of
    /// it (`pairs`: a place and a number each): what the static fields hold now when nothing
    /// else changed. False, with nothing kept, when the world does not keep the last run or a
    /// place is not in it.
    #[cfg(feature = "csharp")]
    pub(crate) fn statics_written(
        &mut self,
        world: &mut World,
        numbers: &[f64],
        lists: &[Vec<f64>],
        pairs: &[f64],
    ) -> bool {
        let Some(Data::Numbers(last)) = self.statics_kept(world) else { return false };
        if pairs.is_empty() {
            self.stale = false;
            return true;
        }
        let mut run = last.to_vec();
        for [place, number] in pairs.as_chunks::<2>().0 {
            let Some(at) = run.get_mut(*place as usize) else { return false };
            *at = *number;
        }
        self.statics_changed(world, numbers, lists, Data::Numbers(run.into()));
        true
    }

    /// Keeps `held` in the world as what the script's static fields hold now, known to be
    /// other than what the world keeps.
    pub(crate) fn statics_changed(
        &mut self,
        world: &mut World,
        numbers: &[f64],
        lists: &[Vec<f64>],
        held: Data,
    ) {
        (self.stale, self.statics) = (false, Some(held));
        self.store(world, numbers, lists);
    }

    /// The fields that are a thing of the game, in the order a table has its keys: each
    /// one's number is a thing as Luau has one, or -1 for no thing.
    #[cfg(feature = "csharp")]
    pub(crate) fn things(&self) -> &[String] {
        &self.things
    }

    /// Turns each thing a step made that the struct holds (a number of -2 for the first,
    /// -3 for the next) into the thing it became, now that the world has it: `made`, in
    /// the order they were made. One the step did not make is no thing.
    #[cfg(feature = "csharp")]
    pub(crate) fn arrived(&self, numbers: &mut [f64], made: &[frost_core::Entity]) {
        for &at in &self.thing_at {
            if numbers[at] <= -2.0 {
                let became = made.get((-numbers[at] - 2.0) as usize);
                numbers[at] = became.map_or(-1.0, |entity| {
                    f64::from(entity.generation()) * 4_294_967_296.0 + f64::from(entity.index())
                });
            }
        }
    }

    /// Whether the script keeps nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Fills `numbers` from what the world keeps under the script's name, a field the
    /// world has not from the struct's own start. False when the world keeps exactly
    /// these fields already, so that only a change needs storing.
    pub(crate) fn read(&mut self, world: &World, numbers: &mut [f64]) -> bool {
        let version = world.state_version(&self.name);
        if version != 0 && version == self.seen {
            numbers.copy_from_slice(&self.was);
            return self.whole;
        }
        let held = match world.state(&self.name) {
            Some(Data::Table(held)) => held.as_slice(),
            _ => &[],
        };
        // What the static fields hold is one more key, which is not one of the numbers.
        let statics = held.iter().any(|(key, _)| matches!(key, DataKey::Text(key) if key == STATICS));
        let mut whole = held.len() == self.tops + usize::from(statics) && statics == self.statics.is_some();
        // Each struct's table holds its fields and nothing else.
        whole &= self.inside.iter().all(|(outer, count)| {
            matches!(keyed(held, outer), Some((_, Data::Table(fields))) if fields.len() == *count)
        });
        for (at, (((name, _), number), fresh)) in
            self.fields.iter().zip(numbers.iter_mut()).zip(&self.fresh).enumerate()
        {
            let found = match name.split_once('.') {
                None => keyed(held, name),
                Some((outer, inner)) => match keyed(held, outer) {
                    Some((_, Data::Table(fields))) => keyed(fields, inner),
                    _ => None,
                },
            };
            if let Some(truths) = self.listed[at] {
                // A list as the world keeps one (and a Luau script's `state` does): keys 1 to
                // n. Anything else there is not this field's, which then starts empty.
                let list = &mut self.lists[at];
                list.clear();
                let kept = match found {
                    Some((_, Data::Table(items))) => items.iter().enumerate().all(|(place, item)| {
                        let number = match item {
                            (DataKey::Number(key), Data::Number(number))
                                if !truths && *key == (place + 1) as f64 =>
                            {
                                *number
                            }
                            (DataKey::Number(key), Data::Bool(on))
                                if truths && *key == (place + 1) as f64 =>
                            {
                                f64::from(u8::from(*on))
                            }
                            _ => return false,
                        };
                        list.push(number);
                        true
                    }),
                    _ => false,
                };
                if !kept {
                    list.clear();
                    whole = false;
                }
                *number = list.len() as f64;
                continue;
            }
            *number = match found {
                Some((_, Data::Number(number))) => *number,
                Some((_, Data::Bool(on))) => f64::from(u8::from(*on)),
                _ => {
                    whole = false;
                    *fresh
                }
            };
        }
        self.was.clear();
        self.was.extend_from_slice(numbers);
        (self.whole, self.seen) = (whole, version);
        whole
    }

    /// Hands `lists` each field's list as [`Keeping::read`] found it, for the step to ask
    /// for and to write back into. Only a host of C# asks: a build with Fusion alone has
    /// this file and no caller.
    #[cfg(feature = "csharp")]
    pub(crate) fn lend(&self, lists: &mut Vec<Vec<f64>>) {
        lists.clone_from(&self.lists);
    }

    /// Whether the last step changed a field, or a list (`lists`, as the step left them).
    pub(crate) fn changed(&self, numbers: &[f64], lists: &[Vec<f64>]) -> bool {
        let same = |now: &f64, was: &f64| now.to_bits() == was.to_bits();
        numbers.iter().zip(&self.was).any(|(now, was)| !same(now, was))
            || lists.iter().zip(&self.lists).any(|(now, was)| {
                now.len() != was.len() || !now.iter().zip(was).all(|(now, was)| same(now, was))
            })
    }

    /// Keeps the numbers and the lists in the world, with what the static fields hold.
    pub(crate) fn store(&mut self, world: &mut World, numbers: &[f64], lists: &[Vec<f64>]) {
        self.take(numbers, lists);
        let table = self.table(self.statics.clone());
        self.seen = world.set_state(&self.name, table);
        self.statics_seen = self.seen;
    }

    /// Takes the numbers and the lists a step left, as the world is to have them: a truth 0
    /// or 1, every not-a-number the one (see `one_nan32`).
    pub(crate) fn take(&mut self, numbers: &[f64], lists: &[Vec<f64>]) {
        let truth = |number: f64| f64::from(u8::from(number != 0.0));
        let one = |number: f64| if number.is_nan() { f64::NAN } else { number };
        self.was.resize(self.fields.len(), 0.0);
        for (at, (_, is_bool)) in self.fields.iter().enumerate() {
            self.was[at] = match self.listed[at] {
                Some(truths) => {
                    let kept = &mut self.lists[at];
                    kept.clear();
                    let left = lists.get(at).into_iter().flatten();
                    kept.extend(left.map(|number| if truths { truth(*number) } else { one(*number) }));
                    kept.len() as f64
                }
                None if *is_bool => truth(numbers[at]),
                None => one(numbers[at]),
            };
        }
        self.whole = true;
    }

    /// What the world keeps of the field at `at`: a list is a table with the keys 1 to n,
    /// which is what a Luau script's list is.
    fn value(&self, at: usize) -> Data {
        match self.listed[at] {
            Some(truths) => {
                let value =
                    |number: f64| if truths { Data::Bool(number != 0.0) } else { Data::Number(number) };
                let items = self.lists[at].iter().enumerate();
                Data::Table(
                    items
                        .map(|(place, number)| (DataKey::Number((place + 1) as f64), value(*number)))
                        .collect(),
                )
            }
            None if self.fields[at].1 => Data::Bool(self.was[at] != 0.0),
            None => Data::Number(self.was[at]),
        }
    }

    /// Writes what the world keeps of the script now over `table`, one it kept before: the
    /// keys are the same from step to step. False when they are not, with the table left as
    /// nothing is to be read of.
    #[cfg(feature = "fusion")]
    fn rewrite(&self, table: &mut [(DataKey, Data)], mut statics: Option<Data>) -> bool {
        let mut left = self.sorted.iter().map(|&at| (at, self.fields[at].0.as_str()));
        for (key, value) in table {
            let DataKey::Text(key) = key else { return false };
            let key: &str = key;
            if key == STATICS {
                let Some(held) = statics.take() else { return false };
                *value = held;
                continue;
            }
            let (Data::Table(fields), true) =
                (&mut *value, self.inside.iter().any(|(known, _)| known == key))
            else {
                let Some((at, _)) = left.next().filter(|(_, name)| *name == key) else { return false };
                *value = self.value(at);
                continue;
            };
            for (field, value) in fields.iter_mut() {
                let DataKey::Text(field) = field else { return false };
                let field: &str = field;
                let Some((at, name)) = left.next() else { return false };
                if name.split_once('.') != Some((key, field)) {
                    return false;
                }
                *value = self.value(at);
            }
        }
        statics.is_none() && left.next().is_none()
    }

    /// [`Keeping::table`], written over the one the world let go of where there is one: a
    /// script keeps the same fields from step to step, and only their values are new.
    #[cfg(feature = "fusion")]
    pub(crate) fn table_over(&self, last: Option<Data>, statics: Option<Data>) -> Data {
        if let Some(Data::Table(mut last)) = last {
            if self.rewrite(&mut last, statics.clone()) {
                return Data::Table(last);
            }
        }
        self.table(statics)
    }

    /// What the world keeps of the script: a key for each field ([`Keeping::value`]), and what
    /// its static fields hold.
    pub(crate) fn table(&self, statics: Option<Data>) -> Data {
        let rows = self.sorted.iter().map(|&at| (self.fields[at].0.as_str(), self.value(at)));
        // In the order of their names a struct's fields follow one another (a point sorts
        // before every letter and digit), and its table stands where its own name would.
        let mut table: Vec<(DataKey, Data)> = Vec::new();
        for (name, value) in rows {
            match (name.split_once('.'), table.last_mut()) {
                (Some((outer, inner)), Some((DataKey::Text(last), Data::Table(fields))))
                    if last == outer && self.inside.iter().any(|(known, _)| known == outer) =>
                {
                    fields.push((DataKey::Text(inner.into()), value));
                }
                (Some((outer, inner)), _) => table.push((
                    DataKey::Text(outer.into()),
                    Data::table(vec![(DataKey::Text(inner.into()), value)]),
                )),
                (None, _) => table.push((DataKey::Text(name.into()), value)),
            }
        }
        if let Some(held) = statics {
            let key = DataKey::Text(STATICS.into());
            let at = table.partition_point(|(other, _)| other.order(&key).is_lt());
            table.insert(at, (key, held));
        }
        Data::Table(table.into())
    }
}

/// The world's components as `Generator.cs` reads them: `Transform x:f32 y:f32`, a line each.
pub(crate) fn schema(world: &World) -> String {
    let mut text = String::new();
    for component in world.components() {
        let schema = world.schema(component);
        text.push_str(schema.name());
        for field in schema.fields() {
            let kind = match field.default.field_type() {
                FieldType::F32 => "f32",
                FieldType::I32 => "i32",
                FieldType::F64 => "f64",
                FieldType::U32 => "u32",
                FieldType::Bool => "bool",
                FieldType::Str => "str",
            };
            text.push_str(&format!(" {}:{kind}", field.name));
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod one {
    use frost_core::{Schema, Value, World};

    use super::{one_nan32, one_nan64};

    #[test]
    fn every_not_a_number_of_a_column_becomes_the_one_and_no_number_changes() {
        // Longer than one read of 64, with not-a-numbers of every kind at its edges.
        let odd = [0xffc0_0000_u32, 0x7fc0_0001, 0xff80_0001, 0x7fa0_0000, 0xffff_ffff];
        let mut column: Vec<f32> = (0..200).map(|row| row as f32 - 100.5).collect();
        column.extend([0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, f32::MIN_POSITIVE, 1e-45]);
        let numbers = column.clone();
        for (at, bits) in [0, 63, 64, 127, 205].into_iter().zip(odd) {
            column[at] = f32::from_bits(bits);
        }
        let mut world = World::new();
        let schema = |name: &str, fresh: Value| Schema::new(name).field("x", fresh);
        let singles = world.declare(schema("Singles", Value::F32(0.0))).unwrap();
        let wide = world.declare(schema("Doubles", Value::F64(0.0))).unwrap();
        let none = world.declare(schema("None", Value::F32(0.0))).unwrap();
        for part in std::iter::repeat_n(singles, column.len()).chain(std::iter::repeat_n(wide, 4)) {
            let thing = world.spawn();
            world.insert(thing, part).unwrap();
        }
        world.column_f32_mut(singles, "x").unwrap().copy_from(column);
        one_nan32(world.column_f32_mut(singles, "x").unwrap());
        let column = world.column_f32(singles, "x").unwrap().to_vec();
        for (at, (now, was)) in column.iter().zip(&numbers).enumerate() {
            match [0, 63, 64, 127, 205].contains(&at) {
                true => assert_eq!(now.to_bits(), 0x7fc0_0000, "row {at}"),
                false => assert_eq!(now.to_bits(), was.to_bits(), "row {at}"),
            }
        }
        let doubles =
            [1.5, f64::from_bits(0xfff8_0000_0000_0000), -0.0, f64::from_bits(0x7ff0_0000_0000_0001)];
        world.column_f64_mut(wide, "x").unwrap().copy_from(doubles);
        one_nan64(world.column_f64_mut(wide, "x").unwrap());
        let doubles: [f64; 4] = world.column_f64(wide, "x").unwrap().to_vec().try_into().unwrap();
        let bits = doubles.map(f64::to_bits);
        assert_eq!(
            bits,
            [1.5f64.to_bits(), 0x7ff8_0000_0000_0000, (-0.0f64).to_bits(), 0x7ff8_0000_0000_0000]
        );
        one_nan32(world.column_f32_mut(none, "x").unwrap());
    }
}

#[cfg(all(test, feature = "fusion"))]
mod tests {
    use super::Keeping;
    use frost_core::Data;

    /// A table written over the last one is the table made anew, whatever the step left; and
    /// one of other fields is not written over.
    #[test]
    fn a_table_written_over_the_last_is_the_one_made_anew() {
        let fields = ["Place.y:f32", "Hits:i32", "On:bool", "Place.x:f32", "Seen:list_f64", "zeal:f64"];
        let fields = fields.map(str::to_owned);
        let mut keeping = Keeping::new("main.cs", &fields, &[0.0; 6]);
        let run = |numbers: &[f64]| Some(Data::Numbers(numbers.into()));
        let mut last = None;
        for step in 0..4 {
            let at = f64::from(step);
            let lists = [vec![], vec![], vec![], vec![], vec![at; step as usize], vec![]];
            keeping.take(&[at, 2.0 * at, at % 2.0, f64::NAN, 0.0, -at], &lists);
            let table = keeping.table_over(last.take(), run(&[at, 7.0]));
            assert!(table == keeping.table(run(&[at, 7.0])), "step {step}");
            last = Some(table);
        }
        // With no static fields now, or other fields, or another order of them.
        let kept = last.expect("a table");
        assert!(keeping.table_over(Some(kept.clone()), None) == keeping.table(None));
        for other in [&fields[..5], &fields[1..], &["Place:f32".to_owned()], &[]] {
            let mut keeping = Keeping::new("main.cs", other, &vec![0.0; other.len()]);
            keeping.take(&vec![3.0; other.len()], &[]);
            for statics in [None, run(&[1.0])] {
                let over = keeping.table_over(Some(kept.clone()), statics.clone());
                assert!(over == keeping.table(statics), "{other:?}");
            }
        }
    }
}
