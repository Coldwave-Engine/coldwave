//! The scene reader: a run of things written as scenes are almost always written, read
//! straight from the bytes into what `load` makes of them, with no tree and no spans. A
//! player has it for a game with large scenes (the `reader` feature); every tool has it.
//!
//! It knows one small part of TOML and gives up on the whole run at anything else, or at
//! anything it is not sure of; the general parser then reads the run as before, so what is
//! valid, what is refused and every message are the parser's, never this reader's. Giving
//! up says nothing, so the reader carries no message.
//!
//! What it reads (the bytes of `toml_parser` 1.1.6, which `toml` 1.2.2 parses with: its
//! lexer, `lexer/mod.rs`, and its decoder of values, `decoder/scalar.rs` and `string.rs`):
//! - `[name]` headers, a bare key alone, with spaces or tabs inside the brackets;
//! - lines `Part = { field = value, ... }`, one line each, no comma after the last value;
//!   a field's value a scalar or, for `turn`, a table of scalars;
//! - blank lines, `#` comments (no control byte in them but a tab), LF and CRLF;
//! - keys of `A-Z a-z 0-9 _ -`;
//! - whole numbers `[+-]?(0|[1-9][0-9]*)` and `0x` with hex digits and no sign; floats,
//!   that with a fraction `.digits`, an exponent `[eE][+-]?digits` or both; `true` and
//!   `false`: each handed on as the decoder hands it on (`Lit`);
//! - basic strings `"..."` with no escape: tab, the printable bytes but `"` and `\`, and
//!   every byte from 0x80, which the decoder passes on as they are written (UTF-8 is
//!   passed through unchanged).
//!
//! It gives up on: `_` in a number, `0o`, `0b`, `0X`, a leading zero, `inf`, `nan`, dates,
//! multi-line and literal strings, escapes, quoted or dotted keys, `[thing.Part]` and
//! `[[...]]` headers, arrays, a newline or comment inside a table, a comma before `}`, a
//! lone CR, a value followed by anything but spaces, `,` or `}` (the parser joins a value
//! with what follows a space, as a date's time), and a table of more than [`MOST`] keys.
//!
//! It rests on what those two versions do. After an upgrade of `toml` or `toml_parser`,
//! run `cargo test -p frost_scene --test reader` and `cargo test -p frost_remote --test
//! scene_reader`, which load texts with this reader and with the parser alone and compare.

use std::ops::Range;

use frost_core::{ComponentId, Value, World};

use crate::load::{self, Lit, Loaded, Wanted};

/// A key with its value and its line: a thing's part (its value the range of its fields in
/// [`Run::fields`]), a field, or an axis of a turn (in [`Run::axes`]).
#[derive(Clone, Copy)]
struct Entry<'t> {
    key: &'t str,
    value: Lit<'t>,
    line: usize,
}

/// A thing: its name, the line of its header, its parts in [`Run::parts`].
struct Thing<'t> {
    name: &'t str,
    line: usize,
    parts: Range<usize>,
}

/// What making a run does to the world, in the order `load::thing` and `load::fill` do it
/// for the same things from the parser's tree.
enum Made<'t> {
    /// A thing: its name and the line of its header.
    Thing(&'t str, usize),
    Part(ComponentId),
    /// A field of the part before, written on a line.
    Set(usize, &'t str, Value),
    /// A 3D turn written on a line: the part's quaternion.
    Turn(usize, [f32; 4]),
}

/// A run of things as read and planned; kept from run to run of one text, so its room is
/// asked for once.
#[derive(Default)]
pub(crate) struct Run<'t> {
    things: Vec<Thing<'t>>,
    parts: Vec<Entry<'t>>,
    fields: Vec<Entry<'t>>,
    axes: Vec<Entry<'t>>,
    made: Vec<Made<'t>>,
}

/// Reads the run of things at `span` of `text`, whose first line is `line`, headers of
/// `names` in order and nothing else, and makes it in `world` as the parser's tree of it
/// would be made. False, with nothing made, where the reader gives up or the load would
/// refuse anything: a name the world has (looked for when it had any, `named`), a part or
/// a field it has not, a value of another type, a name of a number it does not give.
pub(crate) fn read<'t, 'n>(
    world: &mut World,
    loaded: &mut Loaded,
    (text, span, line): (&'t str, Range<usize>, usize),
    names: impl Iterator<Item = &'n str>,
    named: bool,
    run: &mut Run<'t>,
) -> bool {
    run.things.clear();
    run.parts.clear();
    run.fields.clear();
    run.axes.clear();
    run.made.clear();
    let mut bytes = Bytes { text, at: span.start, end: span.end, line };
    if bytes.run(names, run).is_none() || plan(world, run, named).is_none() {
        return false;
    }
    make(world, loaded, &mut run.made);
    true
}

/// The most keys of one table the reader takes: a table of more is the parser's. It keeps
/// the sort of a table's keys (by insertion, which is small) from growing with the square.
const MOST: usize = 64;

/// Sorts a table's entries by their keys, as the parser's tree holds them (a `BTreeMap`
/// of keys that compare as their text). False when two have one key, which the parser
/// refuses, or when there are more than [`MOST`].
fn by_key(entries: &mut [Entry<'_>]) -> bool {
    if entries.len() > MOST {
        return false;
    }
    for at in 1..entries.len() {
        let mut to = at;
        while to > 0 && entries[to - 1].key >= entries[to].key {
            if entries[to - 1].key == entries[to].key {
                return false;
            }
            entries.swap(to - 1, to);
            to -= 1;
        }
    }
    true
}

/// What the load makes of each thing read, into `run.made`, or None where it would refuse
/// anything. Nothing is changed.
fn plan(world: &World, run: &mut Run<'_>, named: bool) -> Option<()> {
    for thing in &run.things {
        if named && world.named(thing.name).is_some() {
            return None;
        }
        run.made.push(Made::Thing(thing.name, thing.line));
        for part in &run.parts[thing.parts.clone()] {
            let component = world.component(part.key)?;
            run.made.push(Made::Part(component));
            let schema = world.schema(component);
            let Lit::Table(from, to) = part.value else { return None };
            // A preset is written first, so what is written beside it changes it.
            let fields = &run.fields[from as usize..to as usize];
            let preset = schema.preset_field().map(|at| schema.fields()[at].name.as_str());
            let given = fields.iter().filter(|field| Some(field.key) == preset);
            for field in given.chain(fields.iter().filter(|field| Some(field.key) != preset)) {
                run.made.push(match load::wanted_by(schema, field.key, field.value)? {
                    Wanted::Set(value) => Made::Set(field.line, field.key, value),
                    Wanted::Turn => {
                        let Lit::Table(from, to) = field.value else { return None };
                        let mut degrees = [0.0; 3];
                        for axis in &run.axes[from as usize..to as usize] {
                            load::axis(&mut degrees, axis.key, axis.value)?;
                        }
                        Made::Turn(field.line, load::quaternion(degrees))
                    }
                });
            }
        }
    }
    Some(())
}

/// Makes what [`plan`] planned, which cannot fail.
fn make(world: &mut World, loaded: &mut Loaded, made: &mut Vec<Made<'_>>) {
    let (mut entity, mut component) = (None, None);
    for step in made.drain(..) {
        match (step, entity, component) {
            (Made::Thing(name, line), _, _) => {
                let (made, named) = load::spawned(world, loaded, name, line);
                debug_assert!(named, "planned: no living thing has the name");
                entity = Some(made);
            }
            (Made::Part(part), Some(entity), _) => {
                let inserted = world.insert(entity, part);
                debug_assert!(inserted.is_ok(), "the thing was just made");
                component = Some(part);
            }
            (Made::Set(line, field, value), Some(entity), Some(component)) => {
                load::wrote(world, (entity, component), field, value, line);
            }
            (Made::Turn(line, quaternion), Some(entity), Some(component)) => {
                load::turned(world, (entity, component), quaternion, line);
            }
            _ => debug_assert!(false, "a part follows its thing, a field its part"),
        }
    }
}

/// The bytes of a run, read once from the start to the end.
struct Bytes<'t> {
    text: &'t str,
    at: usize,
    end: usize,
    line: usize,
}

impl<'t> Bytes<'t> {
    fn peek(&self) -> Option<u8> {
        self.ahead(0)
    }

    fn ahead(&self, by: usize) -> Option<u8> {
        let at = self.at + by;
        if at < self.end {
            self.text.as_bytes().get(at).copied()
        } else {
            None
        }
    }

    fn take(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.at += 1)
    }

    fn blanks(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    /// A bare key.
    fn key(&mut self) -> Option<&'t str> {
        let start = self.at;
        while self.peek().is_some_and(bare) {
            self.at += 1;
        }
        (self.at > start).then(|| self.text.get(start..self.at)).flatten()
    }

    fn run<'n>(&mut self, mut names: impl Iterator<Item = &'n str>, into: &mut Run<'t>) -> Option<()> {
        loop {
            self.blanks();
            match self.peek() {
                None => break,
                Some(b'\n' | b'\r' | b'#') => self.line_end()?,
                Some(b'[') => {
                    let line = self.line;
                    self.at += 1;
                    self.blanks();
                    let name = self.key()?;
                    self.blanks();
                    self.take(b']')?;
                    self.line_end()?;
                    if names.next()? != name {
                        return None;
                    }
                    into.end_thing()?;
                    into.things.push(Thing { name, line, parts: into.parts.len()..into.parts.len() });
                }
                Some(byte) if bare(byte) && !into.things.is_empty() => {
                    let line = self.line;
                    let key = self.key()?;
                    self.blanks();
                    self.take(b'=')?;
                    self.blanks();
                    let from = into.fields.len();
                    self.table(&mut into.fields, Some(&mut into.axes), line)?;
                    self.line_end()?;
                    let value = Lit::Table(u32::try_from(from).ok()?, u32::try_from(into.fields.len()).ok()?);
                    into.parts.push(Entry { key, value, line });
                }
                Some(_) => return None,
            }
        }
        into.end_thing()?;
        names.next().is_none().then_some(())
    }

    /// The rest of a line after its content: spaces, a comment, the line's end.
    fn line_end(&mut self) -> Option<()> {
        self.blanks();
        if self.peek() == Some(b'#') {
            while let Some(byte) = self.peek() {
                match byte {
                    b'\n' | b'\r' => break,
                    b'\t' => {}
                    0..=0x1f | 0x7f => return None,
                    _ => {}
                }
                self.at += 1;
            }
        }
        match self.peek() {
            None => return Some(()),
            Some(b'\r') if self.ahead(1) == Some(b'\n') => self.at += 2,
            Some(b'\n') => self.at += 1,
            Some(_) => return None,
        }
        self.line += 1;
        Some(())
    }

    /// An inline table on one line, at its `{`: its entries into `entries`, sorted by key;
    /// a value that is a table, into `inner`, when there may be one.
    fn table(
        &mut self,
        entries: &mut Vec<Entry<'t>>,
        mut inner: Option<&mut Vec<Entry<'t>>>,
        line: usize,
    ) -> Option<()> {
        let from = entries.len();
        self.take(b'{')?;
        self.blanks();
        if self.take(b'}').is_none() {
            loop {
                let key = self.key()?;
                self.blanks();
                self.take(b'=')?;
                self.blanks();
                let value = match (self.peek()?, inner.as_deref_mut()) {
                    (b'{', Some(inner)) => {
                        let start = inner.len();
                        self.table(inner, None, line)?;
                        Lit::Table(u32::try_from(start).ok()?, u32::try_from(inner.len()).ok()?)
                    }
                    _ => self.scalar()?,
                };
                entries.push(Entry { key, value, line });
                self.blanks();
                match self.peek()? {
                    b',' => {
                        self.at += 1;
                        self.blanks();
                        if self.peek()? == b'}' {
                            return None;
                        }
                    }
                    b'}' => {
                        self.at += 1;
                        break;
                    }
                    _ => return None,
                }
            }
        }
        by_key(entries.get_mut(from..)?).then_some(())
    }

    /// A string, a number or a truth, ending where only spaces, `,` or `}` may follow.
    fn scalar(&mut self) -> Option<Lit<'t>> {
        let start = self.at;
        let value = if self.peek()? == b'"' {
            if self.ahead(1) == Some(b'"') && self.ahead(2) == Some(b'"') {
                return None;
            }
            self.at += 1;
            loop {
                match self.peek()? {
                    b'"' => break,
                    b'\t' | 0x20..=0x21 | 0x23..=0x5b | 0x5d..=0x7e | 0x80..=0xff => self.at += 1,
                    _ => return None,
                }
            }
            self.at += 1;
            Lit::Str(self.text.get(start + 1..self.at - 1)?)
        } else {
            while self.peek().is_some_and(|byte| byte.is_ascii_alphanumeric() || b"+-._".contains(&byte)) {
                self.at += 1;
            }
            atom(self.text.get(start..self.at)?)?
        };
        matches!(self.peek()?, b' ' | b'\t' | b',' | b'}').then_some(value)
    }
}

impl Run<'_> {
    /// Ends the last thing read, if any: its parts end here, sorted by their names.
    fn end_thing(&mut self) -> Option<()> {
        let Some(last) = self.things.last_mut() else { return Some(()) };
        last.parts.end = self.parts.len();
        by_key(self.parts.get_mut(last.parts.clone())?).then_some(())
    }
}

/// A byte of a bare key.
fn bare(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// A value that is not a string: a truth or a number this reader is sure of, as the
/// decoder hands it on.
fn atom(token: &str) -> Option<Lit<'_>> {
    match token {
        "true" => return Some(Lit::Bool(true)),
        "false" => return Some(Lit::Bool(false)),
        _ => {}
    }
    if let Some(digits) = token.strip_prefix("0x") {
        // `decode_zero_prefix`: the digits after the radix are what is kept.
        return (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then_some(Lit::Int(digits, 16));
    }
    let bytes = token.as_bytes();
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    // The whole part: 0, or no leading zero.
    let whole = digits(bytes, &mut at);
    if whole == 0 || (whole > 1 && bytes.get(at - whole) == Some(&b'0')) {
        return None;
    }
    let mut float = false;
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        if digits(bytes, &mut at) == 0 {
            return None;
        }
        float = true;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        if digits(bytes, &mut at) == 0 {
            return None;
        }
        float = true;
    }
    // What is left (a second dot, a letter, `_`) is a form this reader leaves to the parser.
    (at == bytes.len()).then_some(if float { Lit::Float(token) } else { Lit::Int(token, 10) })
}

/// How many decimal digits there are from `at`, which is moved past them.
fn digits(bytes: &[u8], at: &mut usize) -> usize {
    let start = *at;
    while bytes.get(*at).is_some_and(u8::is_ascii_digit) {
        *at += 1;
    }
    *at - start
}
