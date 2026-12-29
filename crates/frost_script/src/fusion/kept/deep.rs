//! Objects that hold one another as deep as a game likes (`fusion/rings.rs`), handed out and
//! made again: one after another, as the run has them, and never by a function that calls
//! itself. Memory is the only limit on how deep they go.
//!
//! What is still to be walked is a list of whole numbers, `todo`, last begun first, four for
//! each thing: which type it is, its address, how far in it the walk is, and at which of its
//! elements or slots. `todo`'s own first number is how many of its numbers are in use. It lies in
//! the walk's room, made from its start on like the run beside it: a room too small stops the
//! walk, which begins again in one twice as large, and the largest there can be is refused by
//! name (`fusion_host.rs`, `unwritten`).
//!
//! ```text
//! #kN  #bN   a type's way in from outside the ring: the next, then the walk until `todo` is
//!            as it was
//! #eN        meets one thing: its number, and what the run says of it before what it holds;
//!            one met for the first time is put on `todo`
//! #sN        walks the thing at `todo`'s end from where it is to the next thing it holds,
//!            and meets that; or to its end, and takes it off
//! #wN        the walk of a ring: the last thing on `todo`, by its type, until all are done
//! ```
//!
//! A struct is no thing of its own: it is walked where it lies, in what holds it.
use std::collections::HashMap;

use super::{word, Made, KEY, KIND, KNOWN, SLOTS, VALUE};
use crate::fusion::tree::Type;

/// The two walks: handing the static fields out, and making them again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Way {
    Keep,
    Back,
}

/// The functions written so far.
#[derive(Default)]
pub(super) struct Deep {
    /// What meets a thing of a type.
    meets: HashMap<(Way, String), String>,
    /// By ring, what walks a thing of each of its types, by the number `todo` has for it.
    steps: HashMap<(Way, usize), Vec<(String, String)>>,
    /// The walk of a ring.
    walks: HashMap<(Way, usize), String>,
}

/// What a thing holds, in the order the run has it.
struct Part {
    /// When it is there: a nullable's value, a slot's.
    when: Option<String>,
    what: What,
}

enum What {
    /// Handed out, or made again, by these statements.
    Now(String),
    /// A thing of the same ring, at this place.
    Thing(Type, String),
}

const TOP: &str = "(index (local todo) (i32 0))";
/// The thing the function walks taken off `todo`, all it holds walked.
const DONE: &str = "(set 0 (index (local todo) (i32 0)) (local own))\n";
/// Whether a slot of a dictionary holds a key.
const HELD: &str = "(bin ge i32 (field (index (field (local x) entries) (local i)) Next) (i32 -1))";

/// One of the four numbers of the thing the function walks.
fn own(at: u32) -> String {
    format!("(index (local todo) (bin add i32 (local own) (i32 {at})))")
}

impl Made<'_> {
    /// Whether a type is walked here: an array, a list or an object on a ring.
    pub(super) fn deep(&self, of: &Type) -> bool {
        !matches!(of, Type::Struct(_)) && self.rings.ring(of).is_some()
    }

    /// What every function of a walk takes, before what it walks.
    pub(super) fn given(&self, way: Way) -> String {
        let mut given = match way {
            Way::Keep => "(value out f64[+]) (value seen i32[])",
            Way::Back => "(value in f64[:]) (value at i32[]) (value made i32[])",
        }
        .to_owned();
        if self.rings.any() {
            given += " (value todo i32[+])";
        }
        given
    }

    /// The same, handed on in a call.
    pub(super) fn handed(&self, way: Way) -> String {
        let given = self.given(way);
        let names = given.split("(value ").skip(1).filter_map(|one| one.split(' ').next());
        names.map(|name| format!("(local {name})")).collect::<Vec<_>>().join(" ")
    }

    /// The statements that begin `todo`, where a script's static fields have a use for it:
    /// handing out, as large as it comes to be; making again, with room for every object there
    /// is, since the player makes the room for that once (`fusion_again.rs`, `room_for`).
    pub(super) fn begun(&self, way: Way) -> String {
        let room = match way {
            _ if !self.rings.any() => return String::new(),
            Way::Keep => "(i32 64)",
            Way::Back => {
                "(bin add i32 (bin shl i32 (conv f64 i32 (index (local in) (i32 1))) (i32 2)) (i32 8))"
            }
        };
        format!("(let 0 todo i32[+] (newlist i32 {room}))\n(do 0 (list.add (local todo) (i32 1)))\n")
    }

    /// The function that hands out a type on a ring.
    pub(super) fn keeps_deep(&mut self, of: &Type) -> Result<String, String> {
        let (key, given, handed) = (word(of), self.given(Way::Keep), self.handed(Way::Keep));
        let (meet, walk, name) = (self.meets(Way::Keep, of)?, self.walk(Way::Keep, of)?, self.fresh('k'));
        self.keeps.insert(key.clone(), name.clone());
        self.text.push_str(&format!(
            "(fn {name} (params {given} (value x {key})) (returns)
(let 0 from i32 {TOP})
(do 0 (call {meet} {handed} (local x)))
(do 0 (call {walk} {handed} (local from)))
)\n"
        ));
        Ok(name)
    }

    /// The function that makes a type on a ring again.
    pub(super) fn backs_deep(&mut self, of: &Type) -> Result<String, String> {
        let (key, given, handed) = (word(of), self.given(Way::Back), self.handed(Way::Back));
        let (meet, walk, name) = (self.meets(Way::Back, of)?, self.walk(Way::Back, of)?, self.fresh('b'));
        self.backs.insert(key.clone(), name.clone());
        self.text.push_str(&format!(
            "(fn {name} (params {given}) (returns {key})
(let 0 from i32 {TOP})
(let 0 x {key} (call {meet} {handed}))
(do 0 (call {walk} {handed} (local from)))
(return 0 (local x))
)\n"
        ));
        Ok(name)
    }

    /// The walk of the ring a type is on, whose functions are all written: each type of a
    /// ring leads to every other.
    fn walk(&mut self, way: Way, of: &Type) -> Result<String, String> {
        let ring = self.rings.ring(of).ok_or("a type on no ring; this is a fault of the engine's")?;
        if let Some(name) = self.deep.walks.get(&(way, ring)) {
            return Ok(name.clone());
        }
        let (name, given, handed) = (self.fresh('w'), self.given(way), self.handed(way));
        self.deep.walks.insert((way, ring), name.clone());
        let mut each = String::new();
        for (at, (step, key)) in self.deep.steps[&(way, ring)].iter().enumerate() {
            each += &format!(
                "(if 0 (bin eq i32 (local type) (i32 {at})) ((do 0 (call {step} {handed} (as {key} (local thing)) (local own)))) ())\n"
            );
        }
        self.text.push_str(&format!(
            "(fn {name} (params {given} (value from i32)) (returns)
(while 0 (bin gt i32 {TOP} (local from))
(let 0 own i32 (bin sub i32 {TOP} (i32 4)))
(let 0 type i32 {})
(let 0 thing i32 {})
{each})
)\n",
            own(0),
            own(1)
        ));
        Ok(name)
    }

    /// The statement that puts the thing at `address` on `todo`.
    fn put(&mut self, way: Way, of: &Type, address: &str) -> String {
        let name = format!("{}#todo", self.prefix);
        if self.keeps.insert("#todo".to_owned(), name.clone()).is_none() {
            self.text.push_str(&format!(
                "(fn {name} (params (value todo i32[+]) (value type i32) (value thing i32)) (returns)
(let 0 own i32 {TOP})
(while 0 (bin lt i32 (length (local todo)) (bin add i32 (local own) (i32 4))) (do 0 (list.add (local todo) (i32 0))))
(set 0 {} (local type))
(set 0 {} (local thing))
(set 0 {} (i32 0))
(set 0 {} (i32 0))
(set 0 {TOP} (bin add i32 (local own) (i32 4)))
)\n",
                own(0),
                own(1),
                own(2),
                own(3)
            ));
        }
        let key = word(of);
        let at = self
            .rings
            .ring(of)
            .and_then(|ring| self.deep.steps[&(way, ring)].iter().position(|(_, known)| *known == key));
        format!("(do 0 (call {name} (local todo) (i32 {}) (addr {address})))\n", at.unwrap_or_default())
    }

    /// The function that meets a thing of a type on a ring, written with the one that walks
    /// it and those of everything it holds.
    fn meets(&mut self, way: Way, of: &Type) -> Result<String, String> {
        let key = word(of);
        if let Some(name) = self.deep.meets.get(&(way, key.clone())) {
            return Ok(name.clone());
        }
        let (name, step) = (self.fresh('e'), self.fresh('s'));
        self.deep.meets.insert((way, key.clone()), name.clone());
        let ring = self.rings.ring(of).ok_or("a type on no ring; this is a fault of the engine's")?;
        self.deep.steps.entry((way, ring)).or_default().push((step.clone(), key.clone()));
        let given = self.given(way);
        let (signature, meets) = match way {
            Way::Keep => (format!("(params {given} (value x {key})) (returns)"), self.met_first(of)),
            Way::Back => (format!("(params {given}) (returns {key})"), self.made_first(of)?),
        };
        self.text.push_str(&format!("(fn {name} {signature}\n{meets})\n"));
        let walks = self.walks(way, of)?;
        self.text.push_str(&format!(
            "(fn {step} (params {given} (value x {key}) (value own i32)) (returns)
(let 0 part i32 {})
{walks})\n",
            own(2)
        ));
        Ok(name)
    }

    /// The statements that hand out what the run says of a thing before what it holds.
    fn met_first(&mut self, of: &Type) -> String {
        let mut body = self.met(of);
        body += match of {
            Type::Object(name) if Self::dictionary(name) => SLOTS,
            Type::Object(name) if self.numbered(name) => KIND,
            Type::Object(_) => "",
            _ => "(do 0 (list.add (local out) (conv i32 f64 (length (local x)))))\n",
        };
        body + &self.put(Way::Keep, of, "(local x)")
    }

    /// The statements that make a thing again as far as the run says it before what it holds,
    /// and give it back.
    fn made_first(&mut self, of: &Type) -> Result<String, String> {
        let (key, next) = (word(of), self.next());
        let known = self.known(of);
        let count = format!("(let 0 n i32 (conv f64 i32 {next}))\n");
        let made = match of {
            Type::Array(element) => {
                format!("{count}(let 0 x {key} (lasting (newarray {} (local n))))\n{KNOWN}", word(element))
            }
            // Every element there from the start, each given what it holds in its turn.
            Type::List(element) => format!(
                "{count}(let 0 x {key} (lasting (newlist {0} (local n))))\n{KNOWN}(let 0 none {0}[] (newarray {0} (i32 1)))\n(for 0 i (i32 0) (local n) (do 0 (list.add (local x) (index (local none) (i32 0)))))\n",
                word(element)
            ),
            Type::Object(name) if Self::dictionary(name) => self.slots(name),
            Type::Object(name) if self.numbered(name) => {
                let mut body = format!("{known}(let 0 kind i32 (conv f64 i32 {next}))\n");
                let put = self.put(Way::Back, of, "(local one)");
                for (class, number) in self.kinds {
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 one {class} (lasting (newobject {class}))) (set 0 (field (local one) class.id) (i32 {number})) (set 0 (index (local made) (local id)) (addr (local one)))\n{put}(return 0 (as {key} (addr (local one))))) ())\n"
                    );
                }
                return Ok(format!("{body}(stop 0)\n(return 0 (null {key}))\n"));
            }
            _ => format!("(let 0 x {key} (lasting (newobject {key})))\n{KNOWN}"),
        };
        Ok(format!("{known}{made}{}(return 0 (local x))\n", self.put(Way::Back, of, "(local x)")))
    }

    /// The statements that walk what a thing holds, from where `part` says.
    fn walks(&mut self, way: Way, of: &Type) -> Result<String, String> {
        let mut parts = Vec::new();
        let count = match of {
            Type::Array(element) | Type::List(element) => {
                self.parts(way, element, "(index (local x) (local i))", None, &mut parts)?;
                "(length (local x))"
            }
            Type::Object(name) if Self::dictionary(name) => {
                let (key, value) = self.pair(name)?;
                let now = match way {
                    Way::Keep => format!(
                        "(let 0 free i32 (field (index (field (local x) entries) (local i)) Next))
(if 0 (bin lt i32 (local free) (i32 -1))
 ((do 0 (list.add (local out) (f64 0))) (do 0 (list.add (local out) (conv i32 f64 (bin sub i32 (i32 -2) (local free))))))
 ((do 0 (list.add (local out) (f64 1)))
{}))\n",
                        self.keep(&key, KEY)?
                    ),
                    Way::Back => self.slot(name, None)?,
                };
                parts.push(Part { when: None, what: What::Now(now) });
                self.parts(way, &value, VALUE, Some(HELD), &mut parts)?;
                "(field (local x) used)"
            }
            Type::Object(name) if self.numbered(name) => {
                let mut body = "(let 0 kind i32 (field (local x) class.id))\n".to_owned();
                for (class, number) in self.kinds {
                    let fields: Vec<_> = self.fields(class)?.iter().skip(1).cloned().collect();
                    let held = self.held_by(way, &fields, "one")?;
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 one {class} (as {class} (addr (local x))))\n{held}{DONE}(return 0)) ())\n"
                    );
                }
                // A class the trees do not number.
                return Ok(body + "(stop 0)\n");
            }
            Type::Object(name) => {
                let fields = self.kept(name)?;
                return Ok(self.held_by(way, &fields, "x")? + DONE);
            }
            _ => unreachable!("a struct is walked where it lies"),
        };
        let each = self.laid(way, parts, true)?;
        Ok(format!(
            "(let 0 i i32 {})\n(while 0 (bin lt i32 (local i) {count})\n{each}(set 0 (local part) (i32 0))\n(set 0 (local i) (bin add i32 (local i) (i32 1)))\n)\n{DONE}",
            own(3)
        ))
    }

    /// The statements that walk the fields of the object `one`.
    fn held_by(&mut self, way: Way, fields: &[(String, Type)], one: &str) -> Result<String, String> {
        let mut parts = Vec::new();
        for (field, of) in fields {
            self.parts(way, of, &format!("(field (local {one}) {field})"), None, &mut parts)?;
        }
        self.laid(way, parts, false)
    }

    /// What a value at a place holds, added to `parts`: a struct of the ring field by field.
    fn parts(
        &mut self,
        way: Way,
        of: &Type,
        place: &str,
        when: Option<&str>,
        parts: &mut Vec<Part>,
    ) -> Result<(), String> {
        let part = |what| Part { when: when.map(str::to_owned), what };
        if self.deep(of) {
            parts.push(part(What::Thing(of.clone(), place.to_owned())));
            return Ok(());
        }
        let name = match of {
            Type::Struct(name) if self.rings.ring(of).is_some() => name,
            _ => {
                let now = self.now(way, of, place)?;
                parts.push(part(What::Now(now)));
                return Ok(());
            }
        };
        let fields = self.fields(name)?.to_vec();
        if self.nullable(name) {
            let has = format!("(field {place} Has)");
            let now = self.now(way, &fields[0].1, &has)?;
            parts.push(part(What::Now(now)));
            let when = when.map_or(has.clone(), |when| format!("(andalso {when} {has})"));
            return self.parts(way, &fields[1].1, &format!("(field {place} Value)"), Some(&when), parts);
        }
        for (field, of) in &fields {
            self.parts(way, of, &format!("(field {place} {field})"), when, parts)?;
        }
        Ok(())
    }

    /// The statements that hand out, or give, a value at a place that is on no ring.
    fn now(&mut self, way: Way, of: &Type, place: &str) -> Result<String, String> {
        match way {
            Way::Keep => self.keep(of, place),
            Way::Back => Ok(format!("(set 0 {place} {})\n", self.back(of)?)),
        }
    }

    /// The statements of `parts`: from the one `part` says on, up to the first thing met that
    /// is to be walked before the rest. Then where to go on is kept (and at which element, for
    /// those of one of many), and the function ends.
    fn laid(&mut self, way: Way, parts: Vec<Part>, one_of_many: bool) -> Result<String, String> {
        let (mut body, mut group, mut at) = (String::new(), String::new(), 0);
        let which = match one_of_many {
            true => format!("(set 0 {} (local i)) ", own(3)),
            false => String::new(),
        };
        for Part { when, what } in parts {
            let (does, ends) = match what {
                What::Now(does) => (does, false),
                What::Thing(of, place) => {
                    let (meet, handed) = (self.meets(way, &of)?, self.handed(way));
                    let meets = match way {
                        Way::Keep => format!("(do 0 (call {meet} {handed} {place}))\n"),
                        Way::Back => format!("(set 0 {place} (call {meet} {handed}))\n"),
                    };
                    (meets, true)
                }
            };
            let does = if ends {
                format!(
                    "{does}(if 0 (bin gt i32 {TOP} (bin add i32 (local own) (i32 4))) ({which}(set 0 {} (i32 {})) (return 0)) ())\n",
                    own(2),
                    at + 1
                )
            } else {
                does
            };
            group += &match when {
                Some(when) => format!("(if 0 {when} ({does}) ())\n"),
                None => does,
            };
            if ends {
                body += &format!("(if 0 (bin le i32 (local part) (i32 {at})) ({group}) ())\n");
                (group, at) = (String::new(), at + 1);
            }
        }
        if !group.is_empty() {
            body += &format!("(if 0 (bin le i32 (local part) (i32 {at})) ({group}) ())\n");
        }
        Ok(body)
    }
}
