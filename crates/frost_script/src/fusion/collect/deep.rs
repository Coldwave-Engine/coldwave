//! Objects that hold one another as deep as a game likes (`fusion/rings.rs`), moved with no
//! function that calls itself. Nothing says no, however deep they go: it takes no memory but
//! a word for each such type.
//!
//! The copies lie right after the table, so nothing may be made between them, and what is
//! still to be done has no list of its own: a thing met has its copy made at once, with
//! nothing in it yet, and is chained to those of its type that wait, their first in `wait`.
//! The chain goes through the copies: each holds, where its first address will be (a list,
//! where its version will be), the old address of the next. Then they are filled one after
//! another, which may chain others, until none waits.
//!
//! ```text
//! #dN        a type's way in from outside the ring: meets the thing, then the ring's walk
//! #mN        meets one thing: where it will be, its copy made and chained the first time
//! #fN        fills the copy of a thing that waited
//! #wN        the walk of a ring: fills what waits, type by type, until nothing does
//! ```
use std::collections::HashMap;

use super::{word, Made, LIST, MOVED, PLACE};
use crate::fusion::tree::Type;

/// The functions written so far.
#[derive(Default)]
pub(super) struct Deep {
    /// What meets a thing of a type.
    meets: HashMap<String, String>,
    /// By ring, what fills a thing of each of its types, with the type's word in `wait`.
    fills: HashMap<usize, Vec<(String, String, usize)>>,
    /// The walk of a ring.
    walks: HashMap<usize, String>,
    /// How many words `wait` has.
    pub(super) waits: usize,
}

impl Made<'_> {
    /// Whether a type is moved here: an array, a list or an object on a ring.
    pub(super) fn deep(&self, of: &Type) -> bool {
        !matches!(of, Type::Struct(_)) && self.rings.ring(of).is_some()
    }

    /// The function that moves a type on a ring, and all it holds.
    pub(super) fn moves_deep(&mut self, of: &Type) -> Result<String, String> {
        let (key, name) = (word(of), format!("#d{}", self.moves.len()));
        self.moves.insert(key.clone(), name.clone());
        let meet = self.meets(of)?;
        let ring = self.rings.ring(of).ok_or("a type on no ring; this is a fault of the engine's")?;
        let walk = format!("#w{ring}");
        if self.deep.walks.insert(ring, walk.clone()).is_none() {
            let mut each = String::new();
            for (fill, key, wait) in &self.deep.fills[&ring] {
                let first = format!("(index (local wait) (i32 {wait}))");
                each += &format!(
                    "(while 0 (bin ne i32 {first} (i32 0)) (do 0 (call {fill} (local fwd) (local wait) (as {key} {first}))) (set 0 (local more) (bool 1)))\n"
                );
            }
            self.text.push_str(&format!(
                "(fn {walk} (params (value fwd i32[]) (value wait i32[])) (returns)
(let 0 more bool (bool 1))
(while 0 (local more)
(set 0 (local more) (bool 0))
{each})
)\n"
            ));
        }
        self.text.push_str(&format!(
            "(fn {name} (params (value fwd i32[]) (value wait i32[]) (value x {key})) (returns {key})
(let 0 to {key} (call {meet} (local fwd) (local wait) (local x)))
(do 0 (call {walk} (local fwd) (local wait)))
(return 0 (local to))
)\n"
        ));
        Ok(name)
    }

    /// The function that meets a thing of a type on a ring, written with the one that fills it
    /// and those of everything it holds.
    fn meets(&mut self, of: &Type) -> Result<String, String> {
        let key = word(of);
        if let Some(name) = self.deep.meets.get(&key) {
            return Ok(name.clone());
        }
        let wait = self.deep.waits;
        let (name, fill) = (format!("#m{wait}"), format!("#f{wait}"));
        self.deep.waits += 1;
        self.deep.meets.insert(key.clone(), name.clone());
        let ring = self.rings.ring(of).ok_or("a type on no ring; this is a fault of the engine's")?;
        self.deep.fills.entry(ring).or_default().push((fill.clone(), key.clone(), wait));
        let made = self.made(of, wait)?;
        self.text.push_str(&format!(
            "(fn {name} (params (value fwd i32[]) (value wait i32[]) (value x {key})) (returns {key})
{}{made})\n",
            Self::known(&key)
        ));
        let fills = self.fills(of, wait)?;
        self.text.push_str(&format!(
            "(fn {fill} (params (value fwd i32[]) (value wait i32[]) (value x {key})) (returns)
(let 0 copy i32 (bin sub i32 (index (local fwd) {PLACE}) (index (local fwd) (i32 0))))
{fills})\n"
        ));
        Ok(name)
    }

    /// The statements that make the copy of a thing met for the first time, chain it, and give
    /// back where it will be.
    fn made(&mut self, of: &Type, wait: usize) -> Result<String, String> {
        let key = word(of);
        let first = format!("(index (local wait) (i32 {wait}))");
        let chained = |place: String, held: &str| {
            format!("(set 0 {place} (as {held} {first}))\n(set 0 {first} (addr (local x)))\n")
        };
        let mut body = String::new();
        match of {
            Type::Array(element) => {
                let (place, held) = self.first(element, "(index (local one) (i32 0))")?;
                body += &format!(
                    "(let 0 n i32 (length (local x)))\n(let 0 one {key} (newarray {} (local n)))\n{MOVED}(if 0 (bin gt i32 (local n) (i32 0)) ({}) ())\n",
                    word(element),
                    chained(place, &held)
                );
            }
            Type::List(element) => {
                body += &format!(
                    "(let 0 one {key} (newlist {} (length (local x))))\n{MOVED}(let 0 head {LIST} (as {LIST} (addr (local one))))\n(set 0 (field (local head) version) {first})\n(set 0 {first} (addr (local x)))\n",
                    word(element)
                );
            }
            Type::Object(name) if self.numbered(name) => {
                body += "(let 0 kind i32 (field (local x) class.id))\n";
                for (class, number) in self.kinds_of(name) {
                    // One that holds nothing of the ring waits for nothing: filled here.
                    let mut fields = Vec::new();
                    for (field, of) in self.fields(&class)?.iter().skip(1) {
                        fields.push((format!("(field (local one) {field})"), field.clone(), of.clone()));
                    }
                    let on = fields.iter().find(|(_, _, of)| self.rings.ring(of).is_some()).cloned();
                    let does = match on {
                        Some((place, _, of)) => {
                            let (place, held) = self.first(&of, &place)?;
                            chained(place, &held)
                        }
                        None => {
                            let fields: Vec<_> =
                                fields.into_iter().map(|(_, field, of)| (field, of)).collect();
                            format!(
                                "(let 0 old {class} (as {class} (addr (local x))))\n{}",
                                self.filled(&fields, "old")?
                            )
                        }
                    };
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 one {class} (newobject {class}))\n{MOVED}(set 0 (field (local one) class.id) (i32 {number}))\n{does}(return 0 (as {key} (local to)))) ())\n"
                    );
                }
                // A class the trees do not number: nothing was changed, and the step stops.
                return Ok(body + &format!("(stop 0)\n(return 0 (null {key}))\n"));
            }
            _ => {
                let (place, held) = self.first(&Type::Struct(key.clone()), "(local one)")?;
                body += &format!("(let 0 one {key} (newobject {key}))\n{MOVED}{}", chained(place, &held));
            }
        }
        Ok(body + &format!("(return 0 (as {key} (local to)))\n"))
    }

    /// Where the first address of the ring is in a value at a place, and its type.
    fn first(&self, of: &Type, place: &str) -> Result<(String, String), String> {
        let Type::Struct(name) = of else { return Ok((place.to_owned(), word(of))) };
        let mut fields = self.fields(name)?.iter();
        let (field, of) = fields
            .find(|(_, of)| self.rings.ring(of).is_some())
            .ok_or_else(|| format!("`{name}` holds nothing of its ring; this is a fault of the engine's"))?;
        self.first(of, &format!("(field {place} {field})"))
    }

    /// The statements that fill the copy at `copy` with what `x` holds, moved.
    fn fills(&mut self, of: &Type, wait: usize) -> Result<String, String> {
        let key = word(of);
        let first = format!("(index (local wait) (i32 {wait}))");
        // The next of the chain is the first that waits now.
        let next = |place: &str| format!("(set 0 {first} (addr {place}))\n");
        Ok(match of {
            Type::Array(element) => {
                let (place, _) = self.first(element, "(index (local one) (i32 0))")?;
                let each =
                    self.value(element, "(index (local one) (local i))", "(index (local x) (local i))")?;
                format!(
                    "(let 0 one {key} (as {key} (local copy)))\n{}(for 0 i (i32 0) (length (local x))\n{each})\n",
                    next(&place)
                )
            }
            Type::List(element) => {
                let each =
                    self.value(element, "(index (local one) (local i))", "(index (local x) (local i))")?;
                // The copy's own array moves with it, once it is full.
                format!(
                    "(let 0 one {key} (as {key} (local copy)))
(let 0 head {LIST} (as {LIST} (local copy)))
(set 0 {first} (field (local head) version))
(set 0 (field (local head) version) (i32 0))
(for 0 i (i32 0) (length (local x))
(do 0 (list.add (local one) (index (local x) (local i))))
{each})
(set 0 (field (local head) items) (bin add i32 (field (local head) items) (index (local fwd) (i32 0))))\n"
                )
            }
            Type::Object(name) if self.numbered(name) => {
                let mut body = "(let 0 kind i32 (field (local x) class.id))\n".to_owned();
                for (class, number) in self.kinds_of(name) {
                    let fields: Vec<_> = self.fields(&class)?.iter().skip(1).cloned().collect();
                    let Some((field, on)) = fields.iter().find(|(_, of)| self.rings.ring(of).is_some())
                    else {
                        continue;
                    };
                    let (place, _) = self.first(on, &format!("(field (local one) {field})"))?;
                    let mut each = next(&place);
                    for (field, of) in &fields {
                        each += &self.value(
                            of,
                            &format!("(field (local one) {field})"),
                            &format!("(field (local old) {field})"),
                        )?;
                    }
                    body += &format!(
                        "(if 0 (bin eq i32 (local kind) (i32 {number})) ((let 0 old {class} (as {class} (addr (local x))))\n(let 0 one {class} (as {class} (local copy)))\n{each}) ())\n"
                    );
                }
                body
            }
            _ => {
                let held = Type::Struct(key.clone());
                let (place, _) = self.first(&held, "(local one)")?;
                let mut each = next(&place);
                for (field, of) in self.fields(&key)?.to_vec() {
                    each += &self.value(
                        &of,
                        &format!("(field (local one) {field})"),
                        &format!("(field (local x) {field})"),
                    )?;
                }
                format!("(let 0 one {key} (as {key} (local copy)))\n{each}")
            }
        })
    }

    /// The statements that give the place `to` what the place `from` holds, moved: a struct of
    /// the ring field by field, where it lies.
    fn value(&mut self, of: &Type, to: &str, from: &str) -> Result<String, String> {
        if self.deep(of) {
            let meet = self.meets(of)?;
            return Ok(format!("(set 0 {to} (call {meet} (local fwd) (local wait) {from}))\n"));
        }
        let name = match of {
            Type::Struct(name) if self.rings.ring(of).is_some() => name,
            _ => return Ok(format!("(set 0 {to} {})\n", self.moved(of, from)?)),
        };
        let mut body = String::new();
        for (field, of) in self.fields(name)?.to_vec() {
            body += &self.value(&of, &format!("(field {to} {field})"), &format!("(field {from} {field})"))?;
        }
        Ok(body)
    }
}
