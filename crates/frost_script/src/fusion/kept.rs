//! What a script's static fields hold, handed out and taken back by value: the two
//! functions the door calls so that the world can keep the static fields as it keeps a
//! script's `[State]` struct, and put them back with a snapshot, a seek and a rollback.
//!
//! They are trees like a script's own, written here from the types of the script's static
//! fields and compiled with the rest. `#keep` gives the fields as a run of numbers,
//! `#back` makes them again from such a run. The .NET host's generated code writes and
//! reads the same run of the same fields (`dotnet/Fusion.Kept.cs`), so the two routes keep
//! one text in the world, number for number.
//!
//! ```text
//! run      the mark of these static fields (a number of their names and types, so that a
//!          run of other fields is never put back); how many objects there are; the
//!          roots; then every static field in the trees' order
//! roots    for each static field, each array, list or object it is or has in a struct of
//!          its own: its number (as a reference below, never followed by what it holds)
//! number   one number: a truth 0 or 1, a `char` its code unit, a `float` as the `double`
//!          it is; a `long` or `ulong` is two, the low 32 bits and the high
//! struct   its fields in order; a nullable is whether it has a value, and the value if so
//! string   0 for none, else its length and one, then its code units
//! array    0 for none, 1 for one of no elements, else its number and one; the first time
//!          in the fields, then its length and its elements
//! list     0 for none, else its number and one; the first time, its count and elements
//! object   0 for none, else its number and one; the first time, the number of its class
//!          when it is of a class above or below another or with an interface, and its
//!          fields in order. A dictionary: how many slots it has used, its last freed slot
//!          and one, then each slot: 1 with its key and value, or 0 with the slot freed
//!          before it and one. A set: the same, each slot that holds an item with the item
//! ```
//!
//! An object's number is its place in the order they are first met, from 1. Two fields
//! that hold one object hold one again when put back. A string and an array of no elements
//! have no number: nothing can tell two of them apart.
//!
//! These trees alone make a whole number of an address (`addr`, `as`, `area`), to tell
//! whether an object was met before. A script's own trees may not (`game.rs` refuses them),
//! so `escape.rs`'s proof stands for every script.

use std::collections::HashMap;

use super::rings::{numbered, Rings};
use super::tree::{Module, Scalar, Type};
use super::{fold, read, text};

mod deep;

/// The static fields the engine's library has added since a world could be kept, by the
/// change that added them, oldest first. A run kept before a change (its mark is that of the
/// fields without those it and every later change added) is put back with each field it
/// lacks at -1 (a number) or empty (a list), which the library takes for "kept before it had
/// the field" (`lib/Coroutine.cs`: `passes`, then the heap of waits). A run of any other mark
/// stops the put back, which the host says. The same list is `AddedStatics` in
/// `dotnet/Fusion.Kept.cs`.
const ADDED: [&[&str]; 2] =
    [&["Coroutine.passes"], &["Coroutine.free", "Coroutine.order", "Coroutine.later", "Coroutine.ranks"]];

/// The change of [`ADDED`] that added the field of this name (as the trees declare it), if one did.
fn added(name: &str) -> Option<usize> {
    ADDED.iter().position(|names| names.contains(&name))
}

/// The static fields of the engine's library that change in every pass, whatever sleeps:
/// the passes ended of `Coroutine` and of `Awaits` (`lib/Coroutine.cs`, `lib/Job.cs`). The
/// keeper gives, after the run, where in it each one's number is, and a player reads each
/// one's word in the statics area (`counter` lines of the description): a step that changed
/// nothing else is handed over by writing those numbers into the last run
/// (`fusion_host.rs`, `quiet`). Every other field is compared byte for byte.
pub const COUNTERS: [&str; 2] = ["Coroutine.passes", "Awaits.now"];

/// The script's counters ([`COUNTERS`]) among its static fields (named anew, `prefix`
/// before each), in the trees' order: the order of the keeper's numbers after the run.
pub fn counters(prefix: &str, statics: &[(String, Type)]) -> Vec<String> {
    let counter = |name: &str| {
        COUNTERS.contains(&name.strip_prefix(prefix).unwrap_or(name))
            && statics.iter().any(|(at, of)| at == name && *of == Type::Scalar(Scalar::I32))
    };
    statics.iter().filter(|(name, _)| counter(name)).map(|(name, _)| name.clone()).collect()
}

/// How a type is written in the trees.
pub(super) fn word(of: &Type) -> String {
    match of {
        Type::Scalar(scalar) => format!("{scalar:?}").to_lowercase(),
        Type::Struct(name) | Type::Object(name) => name.clone(),
        Type::Array(element) => format!("{}[]", word(element)),
        Type::Span(element) => format!("{}[:]", word(element)),
        Type::List(element) => format!("{}[+]", word(element)),
        Type::Ref(element) => format!("{}&", word(element)),
        Type::Str => "str".to_owned(),
    }
}

/// Which class an object of a class above or below another is: the trees say it for
/// each class a static field can come to hold (`(kind CLASS NUMBER)`).
pub type Kinds = Vec<(String, u32)>;

struct Made<'a> {
    module: &'a Module,
    kinds: &'a Kinds,
    prefix: &'a str,
    text: String,
    /// The functions written so far for a type: to keep it, to make it again, to note it.
    keeps: HashMap<String, String>,
    backs: HashMap<String, String>,
    notes: HashMap<String, String>,
    count: usize,
    /// The types whose objects can hold one another as deep as a game likes, which are walked
    /// with what is still to be walked in a list, not by calls (`kept/deep.rs`).
    rings: Rings,
    deep: deep::Deep,
}

const NEXT: &str = "(call {P}#next (local in) (local at))";
const ONE: &str = "(set 0 (index (local seen) (i32 0)) (bin add i32 (index (local seen) (i32 0)) (i32 1)))";
/// An entry of the dictionary in `x`, its slot `i`.
const KEY: &str = "(field (index (field (local x) entries) (local i)) Key)";
const VALUE: &str = "(field (index (field (local x) entries) (local i)) Value)";
/// How many slots the dictionary or the set in `x` has used and its last freed one, handed out.
const SLOTS: &str = "(let 0 used i32 (field (local x) used))
(do 0 (list.add (local out) (conv i32 f64 (local used))))
(do 0 (list.add (local out) (conv i32 f64 (bin add i32 (field (local x) freeList) (i32 1)))))
";
/// What the numbers' object `id` was made as, noted.
const KNOWN: &str = "(set 0 (index (local made) (local id)) (addr (local x)))\n";
/// The number of the class of the object in `x`, handed out.
const KIND: &str = "(let 0 kind i32 (field (local x) class.id))
(do 0 (list.add (local out) (conv i32 f64 (local kind))))
";

impl Made<'_> {
    fn fields(&self, name: &str) -> Result<&[(String, Type)], String> {
        self.module
            .structure(name)
            .map(|one| one.fields.as_slice())
            .ok_or_else(|| format!("no struct is called `{name}`"))
    }

    fn next(&self) -> String {
        NEXT.replace("{P}", self.prefix)
    }

    fn fresh(&mut self, letter: char) -> String {
        self.count += 1;
        format!("{}#{letter}{}", self.prefix, self.count)
    }

    /// Whether an object keeps the number of its class in its first field.
    fn numbered(&self, name: &str) -> bool {
        numbered(self.module, name)
    }

    /// Whether a struct is a nullable, as the walk shapes one: whether it has a value, and it.
    fn nullable(&self, name: &str) -> bool {
        name.strip_prefix(self.prefix).is_some_and(|own| own.starts_with("N."))
            && self.fields(name).is_ok_and(|fields| {
                matches!(fields, [(has, Type::Scalar(Scalar::Bool)), (value, _)] if has == "Has" && value == "Value")
            })
    }

    /// Whether a class is the engine's `class` made for a list of types: `CLASS<...>`
    /// after the script's own mark.
    fn engine(name: &str, class: &str) -> bool {
        let made = |own: &str| own.strip_prefix(class).is_some_and(|rest| rest.starts_with('<'));
        made(name)
            || name.split_once('.').is_some_and(|(mark, own)| {
                made(own) && mark.starts_with('s') && mark[1..].parse::<u32>().is_ok()
            })
    }

    /// Whether a class is the engine's dictionary, made for a pair of types
    /// (`lib/FusedDictionary.cs`).
    fn dictionary(name: &str) -> bool {
        Self::engine(name, "FusedDictionary")
    }

    /// Whether a class is the engine's set, made for a type of item (`lib/FusedSet.cs`):
    /// kept as a dictionary is, a slot an item. A set of strings is its own class.
    fn set(name: &str) -> bool {
        Self::engine(name, "FusedSet") || Self::strings(name).is_some()
    }

    /// The script's own mark before the engine's set of strings (`lib/FusedStrings.cs`),
    /// when a class is that.
    fn strings(name: &str) -> Option<&str> {
        Self::library(name, "FusedStrings")
    }

    /// The script's own mark before one of the engine's classes made for no type, when a
    /// class is that one.
    fn library<'a>(name: &'a str, class: &str) -> Option<&'a str> {
        let mark = name.strip_suffix(class)?;
        let marked = |mark: &str| mark.starts_with('s') && mark[1..].parse::<u32>().is_ok();
        (mark.is_empty() || mark.strip_suffix('.').is_some_and(marked)).then_some(mark)
    }

    /// The fields of an object the world keeps: every one but the engine table's count of
    /// its changes (`lib/FusedTable.cs`, `Version`), which a `foreach` over its paths reads
    /// and which is no more a part of a game's world than .NET's own enumerator version is;
    /// a table made again counts from nothing. The same as `Fusion.Kept.cs` leaves out.
    fn kept(&self, name: &str) -> Result<Vec<(String, Type)>, String> {
        let table = Self::library(name, "FusedTable").is_some();
        Ok(self.fields(name)?.iter().filter(|(field, _)| !(table && field == "Version")).cloned().collect())
    }

    /// A function of one of the dictionary's or the set's own methods, as the walk names it.
    fn method(class: &str, name: &str) -> String {
        if let Some(mark) = Self::strings(class) {
            return format!("{mark}fusedstrings_{name}");
        }
        let base = if Self::set(class) { "FusedSet" } else { "FusedDictionary" };
        let at = class.find(&format!("{base}<")).unwrap_or(0);
        format!("{}{}{}_{name}", &class[..at], base.to_lowercase(), &class[at + base.len()..])
    }

    /// The type of a set's items, by its array of them.
    fn item(&self, name: &str) -> Result<Type, String> {
        match self.fields(name)?.iter().find(|(known, _)| known == "items") {
            Some((_, Type::Array(element))) => Ok((**element).clone()),
            _ => Err(format!("`{name}` has no `items`; this is a fault of the engine's")),
        }
    }

    /// An item's hash as the set's own methods work it out (`lib/FusedSet.cs`, where it
    /// is the item's `GetHashCode`): a whole number itself, a `long` its halves together;
    /// and a string's by the set of strings' own `Hash`.
    fn hash(class: &str, of: &Type) -> Result<String, String> {
        match of {
            Type::Scalar(Scalar::I32) => Ok("(local item)".to_owned()),
            Type::Scalar(Scalar::I64) => {
                Ok("(conv i64 i32 (bin xor i64 (local item) (bin shr i64 (local item) (i64 32))))".to_owned())
            }
            Type::Str if Self::strings(class).is_some() => {
                Ok(format!("(call {} (local item))", Self::method(class, "hash")))
            }
            other => {
                Err(format!("a set of `{}` in a static field; this is a fault of the engine's", word(other)))
            }
        }
    }

    /// The statement that says, in `at`, where the number of what `x` is is kept while the
    /// fields are handed out: the one spot that works it out, whatever its type.
    fn place(&self, _of: &Type) -> &'static str {
        "(let 0 at i32 (bin shru i32 (bin sub i32 (addr (local x)) (area 0)) (i32 3)))"
    }

    /// The statements that hand out a value of a type.
    fn keep(&mut self, of: &Type, value: &str) -> Result<String, String> {
        let add = |number: String| format!("(do 0 (list.add (local out) {number}))\n");
        Ok(match of {
            Type::Scalar(scalar) => match scalar {
                Scalar::Bool => add(format!("(if f64 {value} (f64 1) (f64 0))")),
                Scalar::F64 => add(value.to_owned()),
                Scalar::I64 | Scalar::U64 => {
                    let wide = format!("(conv {} u64 {value})", word(of));
                    add(format!("(conv u32 f64 (conv u64 u32 {wide}))"))
                        + &add(format!("(conv u32 f64 (conv u64 u32 (bin shru u64 {wide} (u64 32))))"))
                }
                other => add(format!("(conv {} f64 {value})", word(&Type::Scalar(*other)))),
            },
            Type::Str => {
                let name = format!("{}#ks", self.prefix);
                if self.keeps.insert("str".to_owned(), name.clone()).is_none() {
                    self.text.push_str(&format!(
                        "(fn {name} (params (value out f64[+]) (value x str)) (returns)
  (if 0 (isnull (local x)) ((do 0 (list.add (local out) (f64 0))) (return 0)) ())
  (do 0 (list.add (local out) (conv i32 f64 (bin add i32 (length (local x)) (i32 1)))))
  (for 0 i (i32 0) (length (local x)) (do 0 (list.add (local out) (conv char f64 (index (local x) (local i))))))
)\n"
                    ));
                }
                format!("(do 0 (call {name} (local out) {value}))\n")
            }
            Type::Span(_) | Type::Ref(_) => {
                return Err(format!("a static field cannot hold a `{}`", word(of)))
            }
            _ => {
                let key = word(of);
                let name = match self.keeps.get(&key) {
                    Some(name) => name.clone(),
                    None if self.deep(of) => self.keeps_deep(of)?,
                    None => {
                        let name = self.fresh('k');
                        self.keeps.insert(key.clone(), name.clone());
                        let body = self.keeper(of)?;
                        let given = self.given(deep::Way::Keep);
                        self.text.push_str(&format!(
                            "(fn {name} (params {given} (value x {key})) (returns)\n{body})\n"
                        ));
                        name
                    }
                };
                format!("(do 0 (call {name} {} {value}))\n", self.handed(deep::Way::Keep))
            }
        })
    }

    /// The statements that begin the function that hands out an array, a list or an object
    /// in `x`: its number, and the end of it when it is none or was met before.
    fn met(&self, of: &Type) -> String {
        let mut body =
            "(if 0 (isnull (local x)) ((do 0 (list.add (local out) (f64 0))) (return 0)) ())\n".to_owned();
        if matches!(of, Type::Array(_)) {
            body += "(if 0 (bin eq i32 (length (local x)) (i32 0)) ((do 0 (list.add (local out) (f64 1))) (return 0)) ())\n";
        }
        // Its number: a new one when it was never met; below zero while what it holds is
        // still to be handed out.
        body += &format!(
            "{}
(let 0 id i32 (index (local seen) (local at)))
(if 0 (bin eq i32 (local id) (i32 0)) ({ONE} (set 0 (local id) (bin sub i32 (i32 0) (index (local seen) (i32 0))))) ())
(if 0 (bin gt i32 (local id) (i32 0)) ((do 0 (list.add (local out) (conv i32 f64 (bin add i32 (local id) (i32 1))))) (return 0)) ())
(set 0 (index (local seen) (local at)) (bin sub i32 (i32 0) (local id)))
(do 0 (list.add (local out) (conv i32 f64 (bin sub i32 (i32 1) (local id)))))\n",
            self.place(of)
        );
        body
    }

    /// The statements of the function that hands out a struct, an array, a list or an
    /// object in `x`.
    fn keeper(&mut self, of: &Type) -> Result<String, String> {
        if let Type::Struct(name) = of {
            let fields = self.fields(name)?.to_vec();
            if self.nullable(name) {
                let value = self.keep(&fields[1].1, "(field (local x) Value)")?;
                return Ok(format!(
                    "(if 0 (field (local x) Has) ((do 0 (list.add (local out) (f64 1)))\n{value}) ((do 0 (list.add (local out) (f64 0)))))\n"
                ));
            }
            let mut body = String::new();
            for (field, kind) in fields {
                body += &self.keep(&kind, &format!("(field (local x) {field})"))?;
            }
            return Ok(body);
        }
        let mut body = self.met(of);
        match of {
            Type::Array(element) | Type::List(element) => {
                body += "(do 0 (list.add (local out) (conv i32 f64 (length (local x)))))\n";
                // Numbers each one number, as `keep` writes them, all at once (`emit/append.rs`).
                if matches!(**element, Type::Scalar(Scalar::F32 | Scalar::F64 | Scalar::I32 | Scalar::U32)) {
                    body += "(do 0 (list.addall (local out) (local x)))\n";
                } else {
                    let each = self.keep(element, "(index (local x) (local i))")?;
                    body += &format!("(for 0 i (i32 0) (length (local x))\n{each})\n");
                }
            }
            Type::Object(name) if Self::dictionary(name) => {
                // Slot by slot, as .NET's own goes over one: a slot that holds a key, or
                // one a removed key left, which says the slot freed before it.
                let (key, value) = self.pair(name)?;
                let key = self.keep(&key, KEY)?;
                let value = self.keep(&value, VALUE)?;
                body += &format!(
                    "{SLOTS}(for 0 i (i32 0) (local used)
  (let 0 free i32 (field (index (field (local x) entries) (local i)) Next))
  (if 0 (bin lt i32 (local free) (i32 -1))
   ((do 0 (list.add (local out) (f64 0))) (do 0 (list.add (local out) (conv i32 f64 (bin sub i32 (i32 -2) (local free))))))
   ((do 0 (list.add (local out) (f64 1)))
{key}{value}))
)\n"
                );
            }
            Type::Object(name) if Self::set(name) => {
                let item = self.item(name)?;
                let item = self.keep(&item, "(index (field (local x) items) (local i))")?;
                body += &format!(
                    "{SLOTS}(for 0 i (i32 0) (local used)
  (let 0 free i32 (index (field (local x) nexts) (local i)))
  (if 0 (bin lt i32 (local free) (i32 -1))
   ((do 0 (list.add (local out) (f64 0))) (do 0 (list.add (local out) (conv i32 f64 (bin sub i32 (i32 -2) (local free))))))
   ((do 0 (list.add (local out) (f64 1)))
{item}))
)\n"
                );
            }
            Type::Object(name) if self.numbered(name) => {
                // Which class it is, then that class's own fields.
                body += KIND;
                for (class, number) in self.kinds.clone() {
                    let mut fields = String::new();
                    for (field, kind) in self.fields(&class)?.to_vec().into_iter().skip(1) {
                        fields += &self.keep(&kind, &format!("(field (local one) {field})"))?;
                    }
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 one {class} (as {class} (addr (local x))))\n{fields}(return 0)) ())\n"
                    );
                }
                body += "(stop 0)\n";
            }
            Type::Object(name) => {
                for (field, kind) in self.kept(name)? {
                    body += &self.keep(&kind, &format!("(field (local x) {field})"))?;
                }
            }
            _ => unreachable!("a number and a string are handed out where they stand"),
        }
        Ok(body)
    }

    /// The key and the value of one of the engine's dictionaries, by the fields of its slots.
    fn pair(&self, name: &str) -> Result<(Type, Type), String> {
        let fault = |what: &str| format!("`{name}` has no `{what}`; this is a fault of the engine's");
        let entry = match self.fields(name)?.iter().find(|(known, _)| known == "entries") {
            Some((_, Type::Array(element))) => match &**element {
                Type::Struct(entry) => entry.clone(),
                _ => return Err(fault("entries")),
            },
            _ => return Err(fault("entries")),
        };
        let of = |field: &str| match self.fields(&entry)?.iter().find(|(known, _)| known == field) {
            Some((_, kind)) => Ok(kind.clone()),
            None => Err(fault(field)),
        };
        Ok((of("Key")?, of("Value")?))
    }

    /// The statement that notes a root: an array, a list or an object a static field is.
    fn note(&mut self, of: &Type, value: &str) -> String {
        let key = word(of);
        let name = match self.notes.get(&key) {
            Some(name) => name.clone(),
            None => {
                let name = self.fresh('n');
                self.notes.insert(key.clone(), name.clone());
                let empty = if matches!(of, Type::Array(_)) {
                    "(if 0 (bin eq i32 (length (local x)) (i32 0)) ((do 0 (list.add (local out) (f64 1))) (return 0)) ())\n"
                } else {
                    ""
                };
                self.text.push_str(&format!(
                    "(fn {name} (params (value out f64[+]) (value seen i32[]) (value x {key})) (returns)
(if 0 (isnull (local x)) ((do 0 (list.add (local out) (f64 0))) (return 0)) ())
{empty}{}
(if 0 (bin eq i32 (index (local seen) (local at)) (i32 0)) ({ONE} (set 0 (index (local seen) (local at)) (bin sub i32 (i32 0) (index (local seen) (i32 0))))) ())
(let 0 id i32 (index (local seen) (local at)))
(do 0 (list.add (local out) (conv i32 f64 (bin add i32 (if i32 (bin lt i32 (local id) (i32 0)) (bin sub i32 (i32 0) (local id)) (local id)) (i32 1)))))
)\n",
                    self.place(of)
                ));
                name
            }
        };
        format!("(do 0 (call {name} (local out) (local seen) {value}))\n")
    }

    /// Each array, list or object a value of this type is or has in a struct of its own.
    fn roots(&self, of: &Type, value: &str, found: &mut Vec<(Type, String)>) -> Result<(), String> {
        match of {
            Type::Struct(name) if self.nullable(name) => {}
            Type::Struct(name) => {
                for (field, kind) in self.fields(name)? {
                    self.roots(kind, &format!("(field {value} {field})"), found)?;
                }
            }
            Type::Array(_) | Type::List(_) | Type::Object(_) => found.push((of.clone(), value.to_owned())),
            _ => {}
        }
        Ok(())
    }

    /// The expression that makes a value of a type again from the numbers.
    fn back(&mut self, of: &Type) -> Result<String, String> {
        let next = self.next();
        Ok(match of {
            Type::Scalar(scalar) => match scalar {
                Scalar::Bool => format!("(bin ne f64 {next} (f64 0))"),
                Scalar::F64 => next,
                Scalar::Char => format!("(conv i32 char (conv f64 i32 {next}))"),
                Scalar::U64 => format!("(call {}#wide (local in) (local at))", self.prefix),
                Scalar::I64 => format!("(conv u64 i64 (call {}#wide (local in) (local at)))", self.prefix),
                other => format!("(conv f64 {} {next})", word(&Type::Scalar(*other))),
            },
            Type::Str => format!("(call {}#bs (local in) (local at))", self.prefix),
            Type::Span(_) | Type::Ref(_) => {
                return Err(format!("a static field cannot hold a `{}`", word(of)))
            }
            _ => {
                let key = word(of);
                let name = match self.backs.get(&key) {
                    Some(name) => name.clone(),
                    None if self.deep(of) => self.backs_deep(of)?,
                    None => {
                        let name = self.fresh('b');
                        self.backs.insert(key.clone(), name.clone());
                        let body = self.maker(of)?;
                        let given = self.given(deep::Way::Back);
                        self.text
                            .push_str(&format!("(fn {name} (params {given}) (returns {key})\n{body})\n"));
                        name
                    }
                };
                format!("(call {name} {})", self.handed(deep::Way::Back))
            }
        })
    }

    /// The statements that make the dictionary `name` again as `x`, with room for its slots.
    fn slots(&self, name: &str) -> String {
        let (next, start) = (self.next(), Self::method(name, "initialize"));
        format!(
            "(let 0 x {name} (lasting (newobject {name})))\n{KNOWN}(let 0 used i32 (conv f64 i32 {next}))
(let 0 last i32 (bin sub i32 (conv f64 i32 {next}) (i32 1)))
(if 0 (bin gt i32 (local used) (i32 0)) ((do 0 (call {start} (local x) (local used)))) ())
(set 0 (field (local x) used) (local used))
(set 0 (field (local x) freeList) (local last))
"
        )
    }

    /// The statement that makes a dictionary's slot `i` again: its key in the slot it had, its
    /// bucket found again by this module's own hash; a freed one saying the one freed before
    /// it. With its value, of this type, when it is not given one after.
    fn slot(&mut self, name: &str, value: Option<&Type>) -> Result<String, String> {
        let (key_of, _) = self.pair(name)?;
        let (key_back, next) = (self.back(&key_of)?, self.next());
        let (hash, bucket) = (Self::method(name, "hash"), Self::method(name, "bucket"));
        let (made, given) = match value {
            Some(of) => (
                format!("\n    (let 0 value {} {})", word(of), self.back(of)?),
                format!("\n    (set 0 {VALUE} (local value))"),
            ),
            None => (String::new(), String::new()),
        };
        Ok(format!(
            "  (if 0 (bin eq f64 {next} (f64 0))
   ((set 0 (field (index (field (local x) entries) (local i)) Next) (bin sub i32 (i32 -2) (conv f64 i32 {next})))
    (set 0 (field (local x) freeCount) (bin add i32 (field (local x) freeCount) (i32 1))))
   ((let 0 key {} {key_back}){made}
    (let 0 hash i32 (call {hash} (local x) (local key)))
    (let 0 bucket i32 (call {bucket} (local x) (local hash)))
    (set 0 (field (index (field (local x) entries) (local i)) Hash) (local hash))
    (set 0 (field (index (field (local x) entries) (local i)) Next) (bin sub i32 (index (field (local x) buckets) (local bucket)) (i32 1)))
    (set 0 {KEY} (local key)){given}
    (set 0 (index (field (local x) buckets) (local bucket)) (bin add i32 (local i) (i32 1)))))
",
            word(&key_of),
        ))
    }

    /// The statements that give each field of `one` its value again.
    fn filled(&mut self, fields: &[(String, Type)]) -> Result<String, String> {
        let mut body = String::new();
        for (field, kind) in fields {
            body += &format!("(set 0 (field (local one) {field}) {})\n", self.back(kind)?);
        }
        Ok(body)
    }

    /// The statements that begin the function that makes an array, a list or an object again:
    /// its number (`id`), and the end of it when it is none or was made before.
    fn known(&self, of: &Type) -> String {
        let (next, key) = (self.next(), word(of));
        let mut body = format!(
            "(let 0 r i32 (conv f64 i32 {next}))\n(if 0 (bin eq i32 (local r) (i32 0)) ((return 0 (null {key}))) ())\n"
        );
        if let Type::Array(element) = of {
            body += &format!(
                "(if 0 (bin eq i32 (local r) (i32 1)) ((return 0 (lasting (newarray {} (i32 0))))) ())\n",
                word(element)
            );
        }
        body += &format!(
            "(let 0 id i32 (bin sub i32 (local r) (i32 1)))\n(if 0 (bin ne i32 (index (local made) (local id)) (i32 0)) ((return 0 (as {key} (index (local made) (local id))))) ())\n"
        );
        body
    }

    /// The statements of the function that makes a struct, an array, a list or an object again.
    fn maker(&mut self, of: &Type) -> Result<String, String> {
        let next = self.next();
        let key = word(of);
        if let Type::Struct(name) = of {
            if self.nullable(name) {
                let kind = self.fields(name)?[1].1.clone();
                let value = self.back(&kind)?;
                return Ok(format!(
                    "(if 0 (bin eq f64 {next} (f64 0)) ((let 0 none {key}[] (newarray {key} (i32 1))) (return 0 (index (local none) (i32 0)))) ())\n(let 0 value {} {value})\n(return 0 (new {name} (Has (bool 1)) (Value (local value))))\n",
                    word(&kind)
                ));
            }
            let (mut body, mut given) = (String::new(), String::new());
            for (at, (field, kind)) in self.fields(name)?.to_vec().into_iter().enumerate() {
                body += &format!("(let 0 f{at} {} {})\n", word(&kind), self.back(&kind)?);
                given += &format!(" ({field} (local f{at}))");
            }
            return Ok(format!("{body}(return 0 (new {name}{given}))\n"));
        }
        let mut body = self.known(of);
        let known = KNOWN;
        match of {
            Type::Array(element) => {
                let each = self.back(element)?;
                body += &format!(
                    "(let 0 n i32 (conv f64 i32 {next}))\n(let 0 x {key} (lasting (newarray {} (local n))))\n{known}(for 0 i (i32 0) (local n) (set 0 (index (local x) (local i)) {each}))\n",
                    word(element)
                );
            }
            Type::List(element) => {
                let each = self.back(element)?;
                body += &format!(
                    "(let 0 n i32 (conv f64 i32 {next}))\n(let 0 x {key} (lasting (newlist {} (local n))))\n{known}(for 0 i (i32 0) (local n) (do 0 (list.add (local x) {each})))\n",
                    word(element)
                );
            }
            Type::Object(name) if Self::dictionary(name) => {
                let (_, value) = self.pair(name)?;
                let (started, slot) = (self.slots(name), self.slot(name, Some(&value))?);
                body += &format!("{started}(for 0 i (i32 0) (local used)\n{slot})\n");
            }
            Type::Object(name) if Self::set(name) => {
                // Each item in the slot it had, its bucket found again by the set's own hash.
                let item_of = self.item(name)?;
                let (item_back, hash) = (self.back(&item_of)?, Self::hash(name, &item_of)?);
                let (start, bucket) = (Self::method(name, "initialize"), Self::method(name, "bucket"));
                body += &format!(
                    "(let 0 x {name} (lasting (newobject {name})))\n{known}(let 0 used i32 (conv f64 i32 {next}))
(let 0 last i32 (bin sub i32 (conv f64 i32 {next}) (i32 1)))
(if 0 (bin gt i32 (local used) (i32 0)) ((do 0 (call {start} (local x) (local used)))) ())
(set 0 (field (local x) used) (local used))
(set 0 (field (local x) freeList) (local last))
(for 0 i (i32 0) (local used)
  (if 0 (bin eq f64 {next} (f64 0))
   ((set 0 (index (field (local x) nexts) (local i)) (bin sub i32 (i32 -2) (conv f64 i32 {next})))
    (set 0 (field (local x) freeCount) (bin add i32 (field (local x) freeCount) (i32 1))))
   ((let 0 item {} {item_back})
    (let 0 hash i32 {hash})
    (let 0 bucket i32 (call {bucket} (local x) (local hash)))
    (set 0 (index (field (local x) hashes) (local i)) (local hash))
    (set 0 (index (field (local x) nexts) (local i)) (bin sub i32 (index (field (local x) buckets) (local bucket)) (i32 1)))
    (set 0 (index (field (local x) items) (local i)) (local item))
    (set 0 (index (field (local x) buckets) (local bucket)) (bin add i32 (local i) (i32 1)))))
)\n",
                    word(&item_of),
                );
            }
            Type::Object(name) if self.numbered(name) => {
                body += &format!("(let 0 kind i32 (conv f64 i32 {next}))\n");
                for (class, number) in self.kinds.clone() {
                    let fields: Vec<_> = self.fields(&class)?.iter().skip(1).cloned().collect();
                    let filled = self.filled(&fields)?;
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 one {class} (lasting (newobject {class}))) (set 0 (field (local one) class.id) (i32 {number})) (set 0 (index (local made) (local id)) (addr (local one)))\n{filled}(return 0 (as {key} (addr (local one))))) ())\n"
                    );
                }
                body += &format!("(stop 0)\n(return 0 (null {key}))\n");
                return Ok(body);
            }
            Type::Object(name) => {
                let fields = self.kept(name)?;
                let filled = self.filled(&fields)?;
                body += &format!("(let 0 one {name} (lasting (newobject {name})))\n(let 0 x {name} (local one))\n{known}{filled}");
            }
            _ => unreachable!("a number and a string are made where they stand"),
        }
        body += "(return 0 (local x))\n";
        Ok(body)
    }
}

/// The two functions of a script whose static fields are `statics` (as the module names
/// them), added to the module: what hands the fields out, and what takes them back.
/// Nothing for a script with no static field. Called for each script in turn, its `saves`
/// pushed after each.
pub fn add(
    module: &mut Module,
    prefix: &str,
    statics: &[(String, Type)],
    kinds: &Kinds,
    (mark, befores): (u32, &[(u32, usize)]),
) -> Result<Option<(String, String)>, String> {
    if statics.is_empty() {
        return Ok(None);
    }
    let rings = Rings::of(module, statics.iter().map(|(_, of)| of), &|_| kinds.clone());
    let mut made = Made {
        module,
        kinds,
        prefix,
        text: String::new(),
        keeps: HashMap::new(),
        backs: HashMap::new(),
        notes: HashMap::new(),
        count: 0,
        rings,
        deep: deep::Deep::default(),
    };
    let mut roots = Vec::new();
    // How many roots each field has: a run kept before a field was has none of its roots.
    let mut rooted = Vec::new();
    for (name, of) in statics {
        let had = roots.len();
        made.roots(of, &format!("(static {name})"), &mut roots)?;
        rooted.push(roots.len() - had);
    }
    // Handing out: the count's place, the roots, the fields.
    let mut keep = String::new();
    for (of, value) in &roots {
        keep += &made.note(of, value);
    }
    let counted = counters(prefix, statics);
    for (name, of) in statics {
        if let Some(k) = counted.iter().position(|counter| counter == name) {
            keep += &format!("(let 0 counter.{k} f64 (conv i32 f64 (length (local out))))\n");
        }
        keep += &made.keep(of, &format!("(static {name})"))?;
    }
    // Where each counter's number is, after the run: the player takes them off.
    for k in 0..counted.len() {
        keep += &format!("(do 0 (list.add (local out) (local counter.{k})))\n");
    }
    let size = if roots.is_empty() {
        "(i32 2)"
    } else {
        "(bin add i32 (bin shru i32 (bin sub i32 (area 1) (area 0)) (i32 3)) (i32 2))"
    };
    let (keeper, backer) = (format!("{prefix}#keep"), format!("{prefix}#back"));
    // Taking back: the numbers' cursor, each object made so far by its number, the fields.
    let mut back = String::new();
    // The fields are named anew by now (`s0.` before each).
    let added = |name: &str| added(name.strip_prefix(prefix).unwrap_or(name));
    // `from`: the first change whose fields the run lacks (all of them, from the mark's own).
    if !befores.is_empty() {
        let is = |of: u32| format!("(bin eq f64 (index (local in) (i32 0)) (f64 {of}))");
        back += &format!(
            "(let 0 from i32 (i32 -1))\n(if 0 {} ((set 0 (local from) (i32 {}))) ())\n",
            is(mark),
            ADDED.len()
        );
        for &(was, from) in befores {
            // Its numbers start after its own roots, fewer than the fields now have.
            let first = 2 + statics
                .iter()
                .zip(&rooted)
                .filter(|((name, _), _)| added(name).is_none_or(|change| change < from))
                .map(|(_, n)| n)
                .sum::<usize>();
            back += &format!(
                "(if 0 {} ((set 0 (local from) (i32 {from})) (set 0 (index (local at) (i32 0)) (i32 {first}))) ())\n",
                is(was)
            );
        }
        back += "(if 0 (bin lt i32 (local from) (i32 0)) ((stop 0)) ())\n";
    } else {
        // A module with no field added since a world could be kept: a run of any other mark
        // is refused, as one of a module with such fields is, and not read as its fields.
        back += &format!("(if 0 (bin ne f64 (index (local in) (i32 0)) (f64 {mark})) ((stop 0)) ())\n");
    }
    for (name, of) in statics {
        let value = made.back(of)?;
        back += &match added(name) {
            Some(change) => {
                let lacked = match of {
                    Type::List(element) => format!("(lasting (newlist {} (i32 0)))", word(element)),
                    _ => "(i32 -1)".to_owned(),
                };
                format!(
                    "(if 0 (bin le i32 (local from) (i32 {change})) ((set 0 (static {name}) {lacked})) ((set 0 (static {name}) {value})))\n"
                )
            }
            None => format!("(set 0 (static {name}) {value})\n"),
        };
    }
    let text = format!(
        "{}(fn {prefix}#next (params (value in f64[:]) (value at i32[])) (returns f64)
(let 0 was i32 (index (local at) (i32 0)))
(set 0 (index (local at) (i32 0)) (bin add i32 (local was) (i32 1)))
(return 0 (index (local in) (local was)))
)
(fn {prefix}#wide (params (value in f64[:]) (value at i32[])) (returns u64)
(let 0 low u64 (conv f64 u64 {next}))
(let 0 high u64 (conv f64 u64 {next}))
(return 0 (bin or u64 (bin shl u64 (local high) (u64 32)) (local low)))
)
(fn {prefix}#bs (params (value in f64[:]) (value at i32[])) (returns str)
(let 0 n i32 (conv f64 i32 {next}))
(if 0 (bin eq i32 (local n) (i32 0)) ((return 0 (null str))) ())
(let 0 chars char[] (newarray char (bin sub i32 (local n) (i32 1))))
(for 0 i (i32 0) (bin sub i32 (local n) (i32 1)) (set 0 (index (local chars) (local i)) (conv i32 char (conv f64 i32 {next}))))
(return 0 (lasting (fromchars (local chars) (i32 0) (bin sub i32 (local n) (i32 1)))))
)
(fn {keeper} (params) (returns f64[+])
(let 0 out f64[+] (newlist f64 (i32 64)))
(let 0 seen i32[] (newarray i32 {size}))
{todo_keep}(do 0 (list.add (local out) (f64 {mark})))
(do 0 (list.add (local out) (f64 0)))
{keep}(set 0 (index (local out) (i32 1)) (conv i32 f64 (index (local seen) (i32 0))))
(return 0 (local out))
)
(fn {backer} (params (value in f64[:])) (returns)
(let 0 at i32[] (newarray i32 (i32 1)))
(let 0 made i32[] (newarray i32 (bin add i32 (conv f64 i32 (index (local in) (i32 1))) (i32 2))))
(set 0 (index (local at) (i32 0)) (i32 {first}))
{todo_back}{back})
",
        made.text,
        next = made.next(),
        first = roots.len() + 2,
        todo_keep = made.begun(deep::Way::Keep),
        todo_back = made.begun(deep::Way::Back),
    );
    let mut more = text::parse(&text).and_then(|forms| read::read(&forms)).map_err(|error| {
        format!(
            "the trees that keep the static fields of `{prefix}`: {error}; this is a fault of the engine's"
        )
    })?;
    // The module's own trees were told its classes as they were read: only what is added is
    // (where each script told the whole module again: scripts times module, 73 % of emitting
    // 300 scripts).
    fold::objects_of(&mut more, module);
    module.functions.append(&mut more.functions);
    Ok(Some((keeper, backer)))
}

/// The mark of a script's static fields: a number of their names and types as the trees
/// declare them (before the module names them anew), which the .NET host's generated code
/// works out of the same lines (`Fusion.KeptMark`).
pub fn mark(statics: &[(String, Type)]) -> u32 {
    let mut hash = 2_166_136_261_u32;
    for (name, of) in statics {
        for byte in format!("{name} {}\n", word(of)).bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
        }
    }
    hash
}

/// The marks of runs kept before a change of [`ADDED`], newest first, when the script has a
/// field it added: each with the first change whose fields such a run lacks (of its fields
/// without those, named as the trees declare them, as [`mark`]'s).
pub fn before(statics: &[(String, Type)]) -> Vec<(u32, usize)> {
    let mut befores = Vec::new();
    let mut last = statics.len();
    for from in (0..ADDED.len()).rev() {
        let older: Vec<_> = statics
            .iter()
            .filter(|(name, _)| added(name).is_none_or(|change| change < from))
            .cloned()
            .collect();
        if older.len() < last {
            last = older.len();
            befores.push((mark(&older), from));
        }
    }
    befores
}

/// The static fields the world keeps, by value: all of a module's but its own (`own` in the
/// trees, of a class not marked `[FusionCompile]`), which .NET does not keep either.
pub(super) fn held(module: &Module) -> Vec<(String, Type)> {
    let kept = module.statics.iter().enumerate().filter(|(at, _)| !module.own.contains(at));
    kept.map(|(_, field)| field.clone()).collect()
}

/// The methods of the engine's dictionary and of its set these trees call for a static field that can
/// come to hold one: the fold must leave them in the module, whatever the script's own
/// code calls. A dictionary no static field can reach is left as it was.
pub fn reaches(module: &Module) -> Vec<String> {
    let fields = |name: &str| module.structure(name).map(|one| &one.fields);
    let (mut seen, mut next): (Vec<String>, Vec<Type>) =
        (Vec::new(), module.statics.iter().map(|(_, of)| of.clone()).collect());
    // A class above or below another: an object held as one may be any the trees number.
    let kinds =
        |next: &mut Vec<Type>| next.extend(module.kinds.iter().map(|(name, _)| Type::Object(name.clone())));
    let mut found = Vec::new();
    while let Some(of) = next.pop() {
        match of {
            Type::Array(element) | Type::List(element) | Type::Span(element) | Type::Ref(element) => {
                next.push(*element);
            }
            Type::Struct(name) | Type::Object(name) if !seen.contains(&name) => {
                if Made::dictionary(&name) {
                    found.extend(["initialize", "hash", "bucket"].map(|method| Made::method(&name, method)));
                }
                if Made::set(&name) {
                    found.extend(["initialize", "bucket"].map(|method| Made::method(&name, method)));
                }
                if Made::strings(&name).is_some() {
                    found.push(Made::method(&name, "hash"));
                }
                if fields(&name)
                    .is_some_and(|fields| fields.first().is_some_and(|(field, _)| field == "class.id"))
                {
                    kinds(&mut next);
                }
                next.extend(fields(&name).into_iter().flatten().map(|(_, of)| of.clone()));
                seen.push(name);
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{counters, COUNTERS};
    use crate::fusion::tree::{Scalar, Type};

    /// The words a player leaves out of its byte compare are exactly the two counters of
    /// passes, by name and as whole numbers: any other static field of the library (one
    /// added later too) is compared byte for byte, and a step that writes it is walked.
    /// .NET's generated code hands the same counters over without a walk (`KeptCounters` in
    /// `dotnet/Fusion.Kept.cs`): one list in meaning, held to the same names.
    #[test]
    fn dotnet_s_counters_are_fusion_s() {
        let source = include_str!("../../dotnet/Fusion.Kept.cs");
        let line = source.lines().find(|line| line.contains("string[] KeptCounters")).unwrap();
        let named: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        assert_eq!(named, COUNTERS);
    }

    #[test]
    fn only_the_library_s_two_counters_of_passes_are_left_out_of_the_compare() {
        assert_eq!(COUNTERS, ["Coroutine.passes", "Awaits.now"]);
        let int = Type::Scalar(Scalar::I32);
        let statics: Vec<(String, Type)> = [
            ("s0.Coroutine.made", int.clone()),
            ("s0.Coroutine.passes", int.clone()),
            ("s0.Coroutine.waits", Type::List(Box::new(Type::Scalar(Scalar::F32)))),
            ("s0.Awaits.made", int.clone()),
            ("s0.Awaits.now", int.clone()),
            ("s0.Awaits.later", int.clone()),
            ("s0.Game.passes", int.clone()),
            ("s0.Game.now", int.clone()),
        ]
        .into_iter()
        .map(|(name, of)| (name.to_owned(), of))
        .collect();
        assert_eq!(counters("s0.", &statics), ["s0.Coroutine.passes", "s0.Awaits.now"]);
        // Of another type, a field of that name is no counter.
        let other = vec![("s0.Coroutine.passes".to_owned(), Type::Scalar(Scalar::F32))];
        assert!(counters("s0.", &other).is_empty());
        // Each is a whole number the library declares and counts up in its pass.
        let (coroutine, job) =
            (include_str!("../../dotnet/lib/Coroutine.cs"), include_str!("../../dotnet/lib/Job.cs"));
        assert!(coroutine.contains("static int passes;") && coroutine.contains("passes++;"));
        assert!(job.contains("static int made, now, onSlot, onId;") && job.contains("now++;"));
    }
}
