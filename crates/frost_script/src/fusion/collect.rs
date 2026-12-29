//! The collector of the persistent heap: what the static fields can still reach is moved
//! together at the heap's start, and everything else in it is let go of.
//!
//! It runs only between steps, when no method is running and the step's arena is empty
//! (`emit/statics.rs` says when). The roots are then exactly the static fields: nothing
//! else holds an address of the heap from one step to the next (`escape.rs`: the world's
//! columns and the kept struct hold numbers, a `ref` and a span are only ever locals, and
//! the arena is emptied). So there is no stack to read, and nothing to tell a store by.
//!
//! It is written here as trees, from the types of the static fields, and compiled with the
//! rest, as the functions that keep the static fields by value are (`kept.rs`): the world
//! is closed, so every type a static field can reach is known, and there is one function
//! for each. An object says nothing of what it is but the number of its class, where it is
//! of a class above or below another (`class.id`): everything else is known from the type
//! of the field that holds it. No object has a word more for the collector.
//!
//! ```text
//! #collect(from)   `from` is where the heap starts. Makes a table in the room past the
//!                  area (the arena while a collection runs, `emit/statics.rs`) with
//!                  a word for every eight bytes of the heap as far as it is used: where
//!                  what was at that address is now, 0 while it was not met. Then, for each
//!                  static field in the trees' order, copies what it holds into the room
//!                  right after the table, what that holds after it, and so on (each thing
//!                  first, then what its fields and elements hold, in their order), every
//!                  address in a copy already the one it will have in the heap. Then gives
//!                  the static fields their new addresses, and answers where the copies
//!                  start.
//! ```
//!
//! The caller (`emit/statics.rs`, a few instructions) copies them down over the heap's
//! start and sets the heap's next free address after them. Until then the heap and the
//! static fields are as they were: a collection that stops has changed nothing.
//!
//! Objects of types that can hold one another round and round are copied in another order,
//! by no function that calls itself, so none is too deep to collect (`collect/deep.rs`).
//!
//! What a move could show, and why it does not. No script's tree makes a number of an
//! address or compares two objects for being the same one (`game.rs`, the walk); a
//! dictionary's hash is of the key's value (a number, a string's code units, a `Thing`'s
//! place), never of where it is; a list is copied as long as its count, which
//! nothing can ask; a string and an array of no elements that two fields hold are one
//! again after it. The layout after a collection depends only on what the static fields
//! hold and their order, never on the order things were made in or on what was let go of.
//!
//! These trees make a whole number of an address (`addr`, `as`, `area`), as `kept.rs`'s
//! do and no script's may.

use std::collections::HashMap;

use super::kept::{word, Kinds};
use super::rings::{numbered, Rings};
use super::tree::{Module, Type};
use super::{fold, read, text};

mod deep;

/// What the collector is called in a module, and so what `emit` looks for.
pub const COLLECT: &str = "#collect";

struct Made<'a> {
    module: &'a Module,
    /// The classes a static field can come to hold an object of where they are above or
    /// below another, for each script by the mark before its names.
    kinds: &'a [(String, Kinds)],
    text: String,
    /// The function written so far that moves a type.
    moves: HashMap<String, String>,
    /// The types whose objects can hold one another as deep as a game likes (`collect/deep.rs`).
    rings: Rings,
    deep: deep::Deep,
}

/// A list as its three words (`emit/heap.rs`): the collector's own way to the second.
const LIST: &str = "#list";

/// Where the table keeps the new address of what is at `x`'s.
const PLACE: &str = "(bin shru i32 (bin sub i32 (addr (local x)) (area 0)) (i32 3))";
/// The address a copy will have in the heap: the table's first word is how far the heap's
/// start is from where the copies start.
const MOVED: &str = "(let 0 to i32 (bin add i32 (addr (local one)) (index (local fwd) (i32 0))))
(set 0 (index (local fwd) (local at)) (local to))\n";

impl Made<'_> {
    fn fields(&self, name: &str) -> Result<&[(String, Type)], String> {
        self.module
            .structs
            .iter()
            .find(|one| one.name == name)
            .map(|one| one.fields.as_slice())
            .ok_or_else(|| format!("no struct is called `{name}`"))
    }

    /// Whether a value of this type is or holds an address.
    fn holds(&self, of: &Type) -> bool {
        of.arena(&|name: &str| self.fields(name).ok()).is_some()
    }

    /// Whether a value of this type takes no memory: a struct or a class of no fields.
    fn nothing(&self, of: &Type) -> bool {
        match of {
            Type::Struct(name) => {
                self.fields(name).is_ok_and(|fields| fields.iter().all(|(_, of)| self.nothing(of)))
            }
            _ => false,
        }
    }

    /// The expression that is `value` with every address in it the new one.
    fn moved(&mut self, of: &Type, value: &str) -> Result<String, String> {
        if !self.holds(of) {
            return Ok(value.to_owned());
        }
        if matches!(of, Type::Span(_) | Type::Ref(_)) {
            return Err(format!("a static field cannot hold a `{}`", word(of)));
        }
        let key = word(of);
        let name = match self.moves.get(&key) {
            Some(name) => name.clone(),
            None if self.deep(of) => self.moves_deep(of)?,
            None => {
                let name = format!("#g{}", self.moves.len());
                self.moves.insert(key.clone(), name.clone());
                let body = self.mover(of)?;
                self.text.push_str(&format!(
                    "(fn {name} (params (value fwd i32[]){} (value x {key})) (returns {key})\n{body})\n",
                    if self.rings.any() { " (value wait i32[])" } else { "" }
                ));
                name
            }
        };
        let wait = if self.rings.any() { " (local wait)" } else { "" };
        Ok(format!("(call {name} (local fwd){wait} {value})"))
    }

    /// The statements that begin the function that moves what is at `x`: the end of it when
    /// that is none, or was moved before.
    fn known(key: &str) -> String {
        format!(
            "(if 0 (isnull (local x)) ((return 0 (null {key}))) ())
(let 0 at i32 {PLACE})
(if 0 (bin ne i32 (index (local fwd) (local at)) (i32 0)) ((return 0 (as {key} (index (local fwd) (local at))))) ())\n"
        )
    }

    /// The statements that give each field of `one` what the same field of `from` holds, moved.
    fn filled(&mut self, fields: &[(String, Type)], from: &str) -> Result<String, String> {
        let mut body = String::new();
        for (field, kind) in fields {
            let value = self.moved(kind, &format!("(field (local {from}) {field})"))?;
            body += &format!("(set 0 (field (local one) {field}) {value})\n");
        }
        Ok(body)
    }

    /// The statements of the function that moves a struct, an array, a list, a string or
    /// an object in `x` and gives it back as it will be.
    fn mover(&mut self, of: &Type) -> Result<String, String> {
        let key = word(of);
        if let Type::Struct(name) = of {
            let (mut body, mut given) = (String::new(), String::new());
            for (at, (field, kind)) in self.fields(name)?.to_vec().into_iter().enumerate() {
                let value = self.moved(&kind, &format!("(field (local x) {field})"))?;
                body += &format!("(let 0 f{at} {} {value})\n", word(&kind));
                given += &format!(" ({field} (local f{at}))");
            }
            return Ok(format!("{body}(return 0 (new {name}{given}))\n"));
        }
        let mut body = Self::known(&key);
        match of {
            Type::Str => {
                body += &format!(
                    "(let 0 one str (fromchars (as char[] (addr (local x))) (i32 0) (length (local x))))\n{MOVED}"
                );
            }
            Type::Array(element) => {
                let held = word(element);
                body += &format!(
                    "(let 0 n i32 (length (local x)))\n(let 0 one {key} (newarray {held} (local n)))\n{MOVED}"
                );
                if self.holds(element) {
                    let each = self.moved(element, "(index (local x) (local i))")?;
                    body += &format!(
                        "(for 0 i (i32 0) (local n) (set 0 (index (local one) (local i)) {each}))\n"
                    );
                } else {
                    body += "(do 0 (array.copy (local x) (i32 0) (local one) (i32 0) (local n)))\n";
                }
            }
            Type::List(element) => {
                // As long as its count: how much room a list has past that no script can ask.
                let each = self.moved(element, "(index (local x) (local i))")?;
                body += &format!(
                    "(let 0 n i32 (length (local x)))\n(let 0 one {key} (newlist {} (local n)))\n{MOVED}(for 0 i (i32 0) (local n) (do 0 (list.add (local one) {each})))\n",
                    word(element)
                );
                // The copy's own array moves with it: the list's second word is its address.
                body += &format!(
                    "(let 0 head {LIST} (as {LIST} (addr (local one))))\n(set 0 (field (local head) items) (bin add i32 (field (local head) items) (index (local fwd) (i32 0))))\n"
                );
            }
            Type::Object(name) if self.numbered(name) => {
                // Which class it is says how long it is and what its fields hold.
                body += "(let 0 kind i32 (field (local x) class.id))\n";
                for (class, number) in self.kinds_of(name) {
                    let fields: Vec<_> = self.fields(&class)?.iter().skip(1).cloned().collect();
                    let filled = self.filled(&fields, "old")?;
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 old {class} (as {class} (addr (local x))))\n(let 0 one {class} (newobject {class}))\n{MOVED}(set 0 (field (local one) class.id) (i32 {number}))\n{filled}(return 0 (as {key} (local to)))) ())\n"
                    );
                }
                // A class the trees do not number: nothing was changed, and the step stops.
                body += &format!("(stop 0)\n(return 0 (null {key}))\n");
                return Ok(body);
            }
            Type::Object(name) if self.nothing(&Type::Struct(name.clone())) => {
                // An object of no fields takes eight bytes in the persistent heap, so that
                // nothing else has its address (`emit/heap.rs`): its copy takes as many.
                body += &format!(
                    "(let 0 room i32[] (newarray i32 (i32 0)))\n(let 0 one {name} (as {name} (addr (local room))))\n{MOVED}"
                );
            }
            Type::Object(name) => {
                let fields = self.fields(name)?.to_vec();
                let filled = self.filled(&fields, "x")?;
                body += &format!("(let 0 one {name} (newobject {name}))\n{MOVED}{filled}");
            }
            _ => unreachable!("a number holds no address, and a struct was moved above"),
        }
        body += &format!("(return 0 (as {key} (local to)))\n");
        Ok(body)
    }

    /// Whether an object keeps the number of its class in its first field.
    fn numbered(&self, name: &str) -> bool {
        numbered(self.module, name)
    }

    /// The numbered classes of the script a class is of.
    fn kinds_of(&self, name: &str) -> Kinds {
        kinds_of(self.kinds, name)
    }
}

/// The numbered classes of the script the class `name` is of.
fn kinds_of(kinds: &[(String, Kinds)], name: &str) -> Kinds {
    let own = kinds.iter().filter(|(mark, _)| name.starts_with(mark.as_str()));
    own.flat_map(|(_, kinds)| kinds.iter().cloned()).collect()
}

/// The collector of a module whose static fields hold addresses, added to the module;
/// nothing for a module with no such field, which has no persistent heap.
pub fn add(module: &mut Module, kinds: &[(String, Kinds)]) -> Result<bool, String> {
    let statics = module.statics.clone();
    let rings = Rings::of(module, statics.iter().map(|(_, of)| of), &|name| kinds_of(kinds, name));
    let (text, moves, deep) = (String::new(), HashMap::new(), deep::Deep::default());
    let mut made = Made { module, kinds, text, moves, rings, deep };
    if !statics.iter().any(|(_, of)| made.holds(of)) {
        return Ok(false);
    }
    // Every root's new value first, then all of them given: a collection that stops on
    // the way has given none.
    let (mut found, mut given) = (String::new(), String::new());
    for (at, (name, of)) in statics.iter().enumerate() {
        if !made.holds(of) {
            continue;
        }
        let value = made.moved(of, &format!("(static {name})"))?;
        found += &format!("(let 0 r{at} {} {value})\n", word(of));
        given += &format!("(set 0 (static {name}) (local r{at}))\n");
    }
    let wait = match made.rings.any() {
        true => format!("(let 0 wait i32[] (newarray i32 (i32 {})))\n", made.deep.waits),
        false => String::new(),
    };
    // The table has a word for each eight bytes from the area's start to the heap's next
    // free address, and an even count of them, so that the copies start right after it.
    let text = format!(
        "(class {LIST} (count i32) (items i32) (version i32))\n{}(fn {COLLECT} (params (value from i32)) (returns i32)
{wait}(let 0 size i32 (bin add i32 (bin or i32 (bin add i32 (bin shru i32 (bin sub i32 (area 1) (area 0)) (i32 3)) (i32 2)) (i32 1)) (i32 1)))
(let 0 fwd i32[] (newarray i32 (local size)))
(let 0 start i32 (bin add i32 (addr (local fwd)) (bin add i32 (i32 8) (bin shl i32 (local size) (i32 2)))))
(set 0 (index (local fwd) (i32 0)) (bin sub i32 (local from) (local start)))
{found}{given}(return 0 (local start))
)
",
        made.text
    );
    let mut more = text::parse(&text).and_then(|forms| read::read(&forms)).map_err(|error| {
        format!("the trees that collect the persistent heap: {error}; this is a fault of the engine's")
    })?;
    // Its trees name the module's classes as structs; the module's name none of its own.
    fold::objects_of(&mut more, module);
    module.functions.append(&mut more.functions);
    module.structs.append(&mut more.structs);
    Ok(true)
}

/// When a module collects its persistent heap.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Collecting {
    /// Before a step, when the heap holds more than twice what the last collection left
    /// and `AHEAD` beside it, or more than half of it is used: what a game has.
    Half,
    /// Before a step, when more than half of the heap is used, whatever the last
    /// collection left: the rule before 15 Dec 2026, a test's, to hold that when a heap is
    /// collected is not seen.
    HalfOnly,
    /// Before every step, whatever is in the heap: a test's, so that every test of
    /// static fields is one of the collector too. Nothing a game does may differ by it.
    Every,
    /// Never: the module has no collector. A test's, to see what one is needed for.
    Never,
}

/// How much a module's persistent heap may gather past twice what its last collection left
/// before it is collected again: what a step of a game that keeps little copies before it
/// runs (`fusion_room.rs`, a stopped step's statics put back) stays near what it keeps.
pub const AHEAD: u32 = 64 << 10;

impl Collecting {
    /// What `FROST_FUSION_COLLECT` says (`every`, `half`, `never`) to a build with its
    /// checks on, a test's; a released `frost` reads nothing: its modules collect by [`AHEAD`].
    pub(super) fn said() -> Self {
        match std::env::var("FROST_FUSION_COLLECT").ok().filter(|_| cfg!(debug_assertions)).as_deref() {
            Some("every") => Collecting::Every,
            Some("half") => Collecting::HalfOnly,
            Some("never") => Collecting::Never,
            _ => Collecting::Half,
        }
    }

    /// The collector added to a module that has a persistent heap, and how much its heap
    /// may gather (`Module::collects`).
    pub(super) fn add(
        self,
        module: &mut Module,
        kinds: &[(String, super::kept::Kinds)],
    ) -> Result<Option<u32>, String> {
        let ahead = match self {
            Collecting::Never => return Ok(None),
            Collecting::Every => 0,
            Collecting::HalfOnly => crate::fusion::LASTING_MOST,
            Collecting::Half => AHEAD,
        };
        Ok(add(module, kinds)?.then_some(ahead))
    }
}
