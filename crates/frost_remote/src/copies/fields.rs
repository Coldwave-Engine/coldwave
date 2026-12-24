//! Scene and project files merged by what they hold, not by their lines (`copy.land`,
//! `copy.rebase`). A file is things, each a table at its top by its name (`[ball]`, which
//! a scene's names keep unique and stable), each thing has parts (`Rect = { w = 64 }`
//! under it, or a table of its own, `[ball.Tilemap]`), and a part has fields (`w`). Keys
//! above the first table are parts of no thing (a project file's `scene`, `replay`).
//!
//! What a copy changed since its base is put onto the game's file as it is now, thing by
//! thing, part by part, field by field: changes to other things, other parts or other
//! fields of one part are all taken, with no hand. Things and parts are sets: one a side
//! added is added, after the one it follows on that side (after any the other side added
//! there, so things added at the end stay in the order they landed); one a side took away
//! is taken away, unless the other side changed it, which is a clash. The order of things
//! is a list by name: kept, or one side's when only that side reordered them. A field
//! changed on both sides in two ways is a clash, said with its thing, part and field and
//! each side's value: no side wins silently, but for the run `frost test --write` writes
//! (`replay`, `checkpoints` at the top of a project file), which a landing writes again
//! and a rebase takes from the game. A value written over lines (a tilemap's `rows`, a
//! long list) changed on both sides is merged by its lines (`merge.rs`).
//!
//! Every byte neither side changed, and every comment, is kept as the game has it. A file
//! that is not TOML on all three sides, or that this reading cannot follow (an array of
//! tables, `[[...]]`; a thing whose tables are apart), is not merged here: the caller
//! merges it by lines.

use std::ops::Range;

use super::merge;

/// One field (or a part, or a whole thing) changed on both sides since the base, in two
/// ways: by its thing, part and field, with the base's value and each side's (`None`:
/// not there, or taken away), and the line of each side's, from 1.
#[derive(Debug, PartialEq)]
pub(crate) struct Clash {
    pub(crate) thing: Option<String>,
    pub(crate) part: Option<String>,
    pub(crate) field: Option<String>,
    pub(crate) base: Option<String>,
    pub(crate) ours: Option<String>,
    pub(crate) theirs: Option<String>,
    pub(crate) lines: (Option<usize>, Option<usize>),
}

/// The keys at the top of a project file that `frost test --write` writes: a run, which
/// the merged game's own test writes again.
pub(super) const RUN: [&str; 2] = ["replay", "checkpoints"];

/// A key and its value: `span` from the first line above it that is only a comment or
/// blank to the end of its last line, `value` the value's own text, and for an inline
/// table its fields.
pub(super) struct Entry {
    pub(super) key: String,
    pub(super) span: Range<usize>,
    pub(super) value: Range<usize>,
    pub(super) fields: Option<Vec<Field>>,
}

/// A field of an inline table: `span` from its key to the end of its value.
pub(super) struct Field {
    pub(super) key: String,
    pub(super) span: Range<usize>,
    pub(super) value: Range<usize>,
}

/// A table: its header with the comments above it (empty for a thing with no table of
/// its own), its keys, and for a part, its key (`Tilemap` of `[room.Tilemap]`).
pub(super) struct Table {
    pub(super) key: String,
    pub(super) head: Range<usize>,
    pub(super) entries: Vec<Entry>,
}

/// A thing: its own table and its parts that are tables, in the file's order.
pub(super) struct Thing {
    pub(super) name: String,
    pub(super) own: Table,
    pub(super) parts: Vec<Table>,
}

/// A file read as things.
pub(super) struct Doc<'t> {
    pub(super) text: &'t str,
    pub(super) top: Vec<Entry>,
    pub(super) things: Vec<Thing>,
    pub(super) tail: Range<usize>,
}

/// `base` with the changes `ours` and `theirs` each made to it, by thing, part and field;
/// or every clash between them; or `None` when one of the three cannot be read that way.
pub(crate) fn merge(base: &str, ours: &str, theirs: &str) -> Option<Result<String, Vec<Clash>>> {
    let (b, o, t) = (Doc::read(base)?, Doc::read(ours)?, Doc::read(theirs)?);
    let mut clashes = Vec::new();
    let merged = Merging { b: &b, o: &o, t: &t, clashes: &mut clashes }.doc();
    if !clashes.is_empty() {
        return Some(Err(clashes));
    }
    // What it wrote must be TOML again; if not, the lines decide.
    toml::de::DeTable::parse(&merged).ok()?;
    Some(Ok(merged))
}

/// What `ours` changed of `base`, by thing and field: each thing changed, added or taken
/// away, and each field changed (`thing.part.field`; `thing.part` for a value that is not
/// an inline table's field; `part` for a key above the first table). `None` when either is
/// not a file this reading follows.
pub(crate) fn touched(base: &str, ours: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (b, o) = (Doc::read(base)?, Doc::read(ours)?);
    let (mut things, mut changed) = (Vec::new(), Vec::new());
    entries_touched(&b, &o, None, &b.top, &o.top, &mut changed);
    let mut names: Vec<&str> = b.things.iter().chain(&o.things).map(|thing| thing.name.as_str()).collect();
    names.dedup();
    let mut seen = Vec::new();
    for name in names {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let (bt, ot) = (
            b.things.iter().find(|thing| thing.name == name),
            o.things.iter().find(|thing| thing.name == name),
        );
        let text = |doc: &Doc, thing: Option<&Thing>| thing.map(|thing| doc.of(&thing.span()).to_owned());
        if text(&b, bt) == text(&o, ot) {
            continue;
        }
        things.push(name.to_owned());
        let none = Vec::new();
        entries_touched(
            &b,
            &o,
            Some(name),
            bt.map_or(&none, |thing| &thing.own.entries),
            ot.map_or(&none, |thing| &thing.own.entries),
            &mut changed,
        );
        let mut keys: Vec<&str> = bt
            .into_iter()
            .chain(ot)
            .flat_map(|thing| thing.parts.iter().map(|part| part.key.as_str()))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            fn part<'a>(thing: Option<&'a Thing>, key: &str) -> Option<&'a Table> {
                thing.and_then(|thing| thing.parts.iter().find(|part| part.key == key))
            }
            let (bp, op) = (part(bt, key), part(ot, key));
            let prefix = format!("{name}.{key}");
            entries_touched(
                &b,
                &o,
                Some(&prefix),
                bp.map_or(&none, |part| &part.entries),
                op.map_or(&none, |part| &part.entries),
                &mut changed,
            );
        }
    }
    Some((things, changed))
}

/// Each key of one table that `o` changed of `b`, under `prefix`, into `changed`: an
/// inline table on both sides by its fields.
fn entries_touched(
    b: &Doc,
    o: &Doc,
    prefix: Option<&str>,
    be: &[Entry],
    oe: &[Entry],
    changed: &mut Vec<String>,
) {
    let mut keys: Vec<&str> = be.iter().chain(oe).map(|entry| entry.key.as_str()).collect();
    let mut seen = Vec::new();
    keys.retain(|key| {
        let new = !seen.contains(key);
        seen.push(key);
        new
    });
    let named = |key: &str| match prefix {
        Some(prefix) => format!("{prefix}.{key}"),
        None => key.to_owned(),
    };
    for key in keys {
        let (one, other) = (find_entry(be, key), find_entry(oe, key));
        let value =
            |doc: &Doc, entry: Option<&Entry>| entry.map(|entry| doc.of(&entry.value).trim().to_owned());
        if value(b, one) == value(o, other) {
            continue;
        }
        match (one.and_then(|entry| entry.fields.as_ref()), other.and_then(|entry| entry.fields.as_ref())) {
            (Some(was), Some(is)) => {
                let mut fields: Vec<&str> = was.iter().chain(is).map(|field| field.key.as_str()).collect();
                fields.sort_unstable();
                fields.dedup();
                for field in fields {
                    let of = |doc: &Doc, list: &[Field]| {
                        find_field(list, field).map(|field| doc.of(&field.value).trim().to_owned())
                    };
                    if of(b, was) != of(o, is) {
                        changed.push(format!("{}.{field}", named(key)));
                    }
                }
            }
            _ => changed.push(named(key)),
        }
    }
}

impl<'t> Doc<'t> {
    pub(super) fn read(text: &'t str) -> Option<Doc<'t>> {
        toml::de::DeTable::parse(text).ok()?;
        let b = text.as_bytes();
        let mut doc = Doc { text, top: Vec::new(), things: Vec::new(), tail: 0..0 };
        // Where the comments and blank lines above the next item start.
        let (mut at, mut above) = (0, 0);
        // Whether keys now go to the current thing's own table (false) or its last part.
        let mut in_part = false;
        while at < b.len() {
            let start = blanks(b, at);
            match b.get(start) {
                None => break,
                Some(b'\n' | b'\r' | b'#') => at = line_end(b, start),
                Some(b'[') => {
                    if b.get(start + 1) == Some(&b'[') {
                        return None;
                    }
                    let (path, after) = key(text, start + 1)?;
                    if b.get(after) != Some(&b']') {
                        return None;
                    }
                    let end = rest_of_line(b, after + 1)?;
                    let head = above..end;
                    let (name, rest) = match path.split_once('.') {
                        Some((name, rest)) => (name.to_owned(), Some(rest.to_owned())),
                        None => (path.clone(), None),
                    };
                    let current = doc.things.last().map(|thing| thing.name.as_str());
                    if current != Some(name.as_str()) {
                        // A thing's tables are together: one that comes back is not read.
                        if doc.things.iter().any(|thing| thing.name == name) {
                            return None;
                        }
                        let own =
                            Table { key: String::new(), head: head.start..head.start, entries: Vec::new() };
                        doc.things.push(Thing { name, own, parts: Vec::new() });
                    }
                    let thing = doc.things.last_mut()?;
                    match rest {
                        None if thing.own.head.is_empty() && thing.parts.is_empty() => {
                            thing.own.head = head;
                            in_part = false;
                        }
                        None => return None,
                        Some(rest) => {
                            if thing.parts.iter().any(|part| part.key == rest) {
                                return None;
                            }
                            thing.parts.push(Table { key: rest, head, entries: Vec::new() });
                            in_part = true;
                        }
                    }
                    (at, above) = (end, end);
                }
                Some(_) => {
                    let (name, after) = key(text, start)?;
                    if b.get(after) != Some(&b'=') {
                        return None;
                    }
                    let from = blanks(b, after + 1);
                    let to = value_end(b, from)?;
                    let end = rest_of_line(b, to)?;
                    let fields = match b.get(from) {
                        Some(b'{') => Some(fields(text, from, to)?),
                        _ => None,
                    };
                    let entry = Entry { key: name, span: above..end, value: from..to, fields };
                    let table = match doc.things.last_mut() {
                        None => &mut doc.top,
                        Some(thing) if in_part => &mut thing.parts.last_mut()?.entries,
                        Some(thing) => &mut thing.own.entries,
                    };
                    if table.iter().any(|known| known.key == entry.key) {
                        return None;
                    }
                    table.push(entry);
                    (at, above) = (end, end);
                }
            }
        }
        doc.tail = above..b.len();
        Some(doc)
    }

    fn of(&self, range: &Range<usize>) -> &'t str {
        &self.text[range.clone()]
    }

    fn line(&self, at: usize) -> usize {
        self.text[..at].matches('\n').count() + 1
    }
}

impl Thing {
    /// Where the thing's text starts and ends.
    pub(super) fn span(&self) -> Range<usize> {
        let start = self.own.head.start;
        let ends = self.own.entries.iter().map(|entry| entry.span.end);
        let parts = self.parts.iter().flat_map(|part| {
            std::iter::once(part.head.end).chain(part.entries.iter().map(|entry| entry.span.end))
        });
        start..ends.chain(parts).chain([self.own.head.end]).max().unwrap_or(start)
    }
}

/// Past spaces and tabs.
fn blanks(b: &[u8], mut at: usize) -> usize {
    while matches!(b.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    at
}

/// Past the end of the line `at` is on, its line ending with it.
pub(super) fn line_end(b: &[u8], at: usize) -> usize {
    b[at..].iter().position(|&c| c == b'\n').map_or(b.len(), |found| at + found + 1)
}

/// After a value or a header: blanks and a comment to the end of the line, and past it;
/// `None` when anything else is there.
fn rest_of_line(b: &[u8], at: usize) -> Option<usize> {
    let at = blanks(b, at);
    match b.get(at) {
        None => Some(b.len()),
        Some(b'#' | b'\n') => Some(line_end(b, at)),
        Some(b'\r') if b.get(at + 1) == Some(&b'\n') => Some(at + 2),
        _ => None,
    }
}

/// A key, maybe dotted and quoted, from `at`: as one text with `.` between its parts,
/// and where it ends (past the blanks after it).
fn key(text: &str, at: usize) -> Option<(String, usize)> {
    let b = text.as_bytes();
    let mut parts = Vec::new();
    let mut at = blanks(b, at);
    loop {
        match b.get(at)? {
            b'"' | b'\'' => {
                let end = string_end(b, at)?;
                parts.push(&text[at + 1..end - 1]);
                at = end;
            }
            _ => {
                let bare =
                    b[at..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'-');
                let length = bare.count();
                if length == 0 {
                    return None;
                }
                parts.push(&text[at..at + length]);
                at += length;
            }
        }
        at = blanks(b, at);
        if b.get(at) != Some(&b'.') {
            return Some((parts.join("."), at));
        }
        at = blanks(b, at + 1);
    }
}

/// Past the string that starts at `at` (a quote), one line or many.
pub(super) fn string_end(b: &[u8], at: usize) -> Option<usize> {
    let quote = b[at];
    let basic = quote == b'"';
    if b.get(at + 1) == Some(&quote) && b.get(at + 2) == Some(&quote) {
        let mut i = at + 3;
        while i < b.len() {
            match b[i] {
                b'\\' if basic => i += 2,
                c if c == quote && b.get(i + 1) == Some(&quote) && b.get(i + 2) == Some(&quote) => {
                    let mut end = i + 3;
                    // Up to two quotes of the text itself before the three that close it.
                    while end < i + 5 && b.get(end) == Some(&quote) {
                        end += 1;
                    }
                    return Some(end);
                }
                _ => i += 1,
            }
        }
        return None;
    }
    let mut i = at + 1;
    while i < b.len() {
        match b[i] {
            b'\\' if basic => i += 2,
            b'\n' => return None,
            c if c == quote => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Where the value that starts at `at` ends: past its closing bracket or quote, or for a
/// number, a word or a date, at the comma, bracket, comment or line end after it.
fn value_end(b: &[u8], at: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = at;
    let back = |mut end: usize| {
        while end > at && matches!(b[end - 1], b' ' | b'\t') {
            end -= 1;
        }
        Some(end)
    };
    while i < b.len() {
        match b[i] {
            b'"' | b'\'' => {
                i = string_end(b, i)?;
                if depth == 0 {
                    return Some(i);
                }
                continue;
            }
            b'[' | b'{' => depth += 1,
            b']' | b'}' if depth == 0 => return back(i),
            b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            b'#' if depth > 0 => {
                i = line_end(b, i);
                continue;
            }
            b'#' | b',' | b'\n' | b'\r' if depth == 0 => return back(i),
            _ => {}
        }
        i += 1;
    }
    (depth == 0).then(|| back(b.len())).flatten()
}

/// The fields of the inline table `text[from..to]`.
fn fields(text: &str, from: usize, to: usize) -> Option<Vec<Field>> {
    let b = text.as_bytes();
    let mut found = Vec::new();
    let mut at = from + 1;
    loop {
        while at < to && matches!(b[at], b' ' | b'\t' | b'\n' | b'\r' | b',') {
            at += 1;
        }
        if at >= to || b[at] == b'}' {
            return Some(found);
        }
        if b[at] == b'#' {
            at = line_end(b, at);
            continue;
        }
        let (name, after) = key(text, at)?;
        if b.get(after) != Some(&b'=') {
            return None;
        }
        let start = blanks(b, after + 1);
        let end = value_end(b, start)?;
        found.push(Field { key: name, span: at..end, value: start..end });
        at = end;
    }
}

/// The keys of both sides in the order they come to: the base's order as the side that
/// kept it has it, or the other's when only one side reordered; each key one side added
/// after the key it follows there, and after any the other side added there. `None` when
/// both sides reordered what all three have, in two ways.
fn order(base: &[&str], ours: &[&str], theirs: &[&str]) -> Option<Vec<String>> {
    fn common<'k>(side: &[&'k str], all: [&[&str]; 3]) -> Vec<&'k str> {
        side.iter().copied().filter(|key| all.iter().all(|one| one.contains(key))).collect()
    }
    let all = [base, ours, theirs];
    let (was, one, other) = (common(base, all), common(ours, all), common(theirs, all));
    if one != was && other != was && one != other {
        return None;
    }
    let (first, second) = if one != was { (ours, theirs) } else { (theirs, ours) };
    let mut keys: Vec<String> = first.iter().map(|key| (*key).to_owned()).collect();
    for (at, key) in second.iter().enumerate() {
        if keys.iter().any(|known| known == key) {
            continue;
        }
        let before = second[..at].iter().rev().find_map(|key| keys.iter().position(|known| known == key));
        let mut put = before.map_or(0, |found| found + 1);
        while put < keys.len() && !base.contains(&keys[put].as_str()) && !second.contains(&keys[put].as_str())
        {
            put += 1;
        }
        keys.insert(put, (*key).to_owned());
    }
    Some(keys)
}

/// Appends `piece` to `out` on a line of its own.
fn put(out: &mut String, piece: &str) {
    if !out.is_empty() && !out.ends_with('\n') && !piece.is_empty() {
        out.push('\n');
    }
    out.push_str(piece);
}

/// The names a clash gives: its thing, part and field.
#[derive(Clone, Default)]
struct Named {
    thing: Option<String>,
    part: Option<String>,
    field: Option<String>,
}

impl Named {
    fn under(&self, key: &str) -> Named {
        let mut named = self.clone();
        match (&named.thing, &named.part) {
            (Some(_), None) | (None, None) => named.part = Some(key.to_owned()),
            _ => named.field = Some(key.to_owned()),
        }
        named
    }
}

struct Merging<'m, 't> {
    b: &'m Doc<'t>,
    o: &'m Doc<'t>,
    t: &'m Doc<'t>,
    clashes: &'m mut Vec<Clash>,
}

impl<'t> Merging<'_, 't> {
    fn doc(&mut self) -> String {
        let mut out = String::new();
        let top = self.entries(&Named::default(), &self.b.top, &self.o.top, &self.t.top, true);
        put(&mut out, &top);
        let names = |doc: &Doc| doc.things.iter().map(|thing| thing.name.clone()).collect::<Vec<_>>();
        let (bn, on, tn) = (names(self.b), names(self.o), names(self.t));
        let Some(keys) = order(&refs(&bn), &refs(&on), &refs(&tn)) else {
            self.clashes.push(Clash {
                thing: None,
                part: None,
                field: None,
                base: Some(bn.join(", ")),
                ours: Some(on.join(", ")),
                theirs: Some(tn.join(", ")),
                lines: (None, None),
            });
            return out;
        };
        let find = |doc: &Doc, name: &str| doc.things.iter().position(|thing| thing.name == name);
        for name in &keys {
            let (b, o, t) = (find(self.b, name), find(self.o, name), find(self.t, name));
            let (bt, ot, tt) = (
                b.map(|at| &self.b.things[at]),
                o.map(|at| &self.o.things[at]),
                t.map(|at| &self.t.things[at]),
            );
            let text = |doc: &Doc<'t>, thing: Option<&Thing>| thing.map(|thing| doc.of(&thing.span()));
            let (was, one, other) = (text(self.b, bt), text(self.o, ot), text(self.t, tt));
            match (ot, tt) {
                _ if one == other || one == was => put(&mut out, other.unwrap_or_default()),
                _ if other == was => put(&mut out, one.unwrap_or_default()),
                (Some(ot), Some(tt)) => {
                    let merged = self.thing(name, bt, ot, tt);
                    put(&mut out, &merged);
                }
                _ => {
                    let line =
                        |doc: &Doc, thing: Option<&Thing>| thing.map(|thing| doc.line(thing.span().start));
                    let said = |text: Option<&str>| text.map(|_| "changed".to_owned());
                    self.clashes.push(Clash {
                        thing: Some(name.clone()),
                        part: None,
                        field: None,
                        base: was.map(|_| "there".to_owned()),
                        ours: said(one),
                        theirs: said(other),
                        lines: (line(self.o, ot), line(self.t, tt)),
                    });
                    put(&mut out, other.unwrap_or_default());
                }
            }
        }
        let tail = match (self.b.of(&self.b.tail), self.o.of(&self.o.tail), self.t.of(&self.t.tail)) {
            (was, one, other) if one == was => other,
            (was, one, other) if other == was => one,
            (_, _, other) => other,
        };
        put(&mut out, tail);
        out
    }

    /// A thing both sides changed.
    fn thing(&mut self, name: &str, b: Option<&Thing>, o: &Thing, t: &Thing) -> String {
        let named = Named { thing: Some(name.to_owned()), ..Named::default() };
        let mut out = String::new();
        let head = self.text_of_three(
            &named,
            b.map(|b| self.b.of(&b.own.head)),
            Some(self.o.of(&o.own.head)),
            Some(self.t.of(&t.own.head)),
            (Some(self.o.line(o.own.head.start)), Some(self.t.line(t.own.head.start))),
        );
        put(&mut out, &head);
        let none = Vec::new();
        let own =
            self.entries(&named, b.map_or(&none, |b| &b.own.entries), &o.own.entries, &t.own.entries, true);
        put(&mut out, &own);
        // Its parts that are tables, as a set in a list.
        let keys = part_keys;
        let bk = b.map(keys).unwrap_or_default();
        let Some(order) = order(&bk, &keys(o), &keys(t)) else {
            self.clashes.push(Clash {
                thing: Some(name.to_owned()),
                part: None,
                field: None,
                base: Some(bk.join(", ")),
                ours: Some(keys(o).join(", ")),
                theirs: Some(keys(t).join(", ")),
                lines: (None, None),
            });
            return out;
        };
        let find = |thing: Option<&Thing>, key: &str| -> Option<usize> {
            thing.and_then(|thing| thing.parts.iter().position(|part| part.key == key))
        };
        for key in &order {
            let parts = (find(b, key), find(Some(o), key), find(Some(t), key));
            let (bp, op, tp) = (
                parts.0.map(|at| &b.expect("found").parts[at]),
                parts.1.map(|at| &o.parts[at]),
                parts.2.map(|at| &t.parts[at]),
            );
            let text = |doc: &Doc<'t>, part: &Table| {
                let end = part.entries.last().map_or(part.head.end, |entry| entry.span.end);
                doc.of(&(part.head.start..end)).to_owned()
            };
            let (b_text, o_text, t_text) = (
                bp.map(|part| text(self.b, part)),
                op.map(|part| text(self.o, part)),
                tp.map(|part| text(self.t, part)),
            );
            let part_named = named.under(key);
            match (b_text.as_deref(), o_text.as_deref(), t_text.as_deref()) {
                (_, Some(one), Some(other)) if one == other => put(&mut out, other),
                (Some(was), Some(one), other) if one == was => put(&mut out, other.unwrap_or_default()),
                (Some(was), one, Some(other)) if other == was => put(&mut out, one.unwrap_or_default()),
                (None, Some(one), None) => put(&mut out, one),
                (None, None, Some(other)) => put(&mut out, other),
                (_, Some(_), Some(_)) => {
                    let (op, tp) = (op.expect("there"), tp.expect("there"));
                    let head = self.text_of_three(
                        &part_named,
                        bp.map(|part| self.b.of(&part.head)),
                        Some(self.o.of(&op.head)),
                        Some(self.t.of(&tp.head)),
                        (Some(self.o.line(op.head.end - 1)), Some(self.t.line(tp.head.end - 1))),
                    );
                    put(&mut out, &head);
                    let entries = self.entries(
                        &part_named,
                        bp.map_or(&none, |part| &part.entries),
                        &op.entries,
                        &tp.entries,
                        false,
                    );
                    put(&mut out, &entries);
                }
                (was, one, other) => self.clashes.push(Clash {
                    thing: part_named.thing.clone(),
                    part: part_named.part.clone(),
                    field: None,
                    base: was.map(str::to_owned),
                    ours: one.map(str::to_owned),
                    theirs: other.map(str::to_owned),
                    lines: (
                        op.map(|part| self.o.line(part.head.end - 1)),
                        tp.map(|part| self.t.line(part.head.end - 1)),
                    ),
                }),
            }
        }
        out
    }

    /// One text the three sides each have (or not): by the rule of three, or a clash.
    fn text_of_three(
        &mut self,
        named: &Named,
        b: Option<&str>,
        o: Option<&str>,
        t: Option<&str>,
        lines: (Option<usize>, Option<usize>),
    ) -> String {
        match (b, o, t) {
            (_, one, other) if one == other => other.unwrap_or_default().to_owned(),
            (was, one, other) if one == was => other.unwrap_or_default().to_owned(),
            (was, one, other) if other == was => one.unwrap_or_default().to_owned(),
            (was, one, other) => {
                self.clashes.push(Clash {
                    thing: named.thing.clone(),
                    part: named.part.clone(),
                    field: named.field.clone(),
                    base: was.map(|text| text.trim().to_owned()),
                    ours: one.map(|text| text.trim().to_owned()),
                    theirs: other.map(|text| text.trim().to_owned()),
                    lines,
                });
                other.unwrap_or_default().to_owned()
            }
        }
    }

    /// The keys of one table merged as a set in a list, each by the rule of three, an
    /// inline table on both sides field by field when `inline`.
    fn entries(&mut self, named: &Named, b: &[Entry], o: &[Entry], t: &[Entry], inline: bool) -> String {
        let keys = |entries: &[Entry]| entries.iter().map(|entry| entry.key.clone()).collect::<Vec<_>>();
        let (bk, ok, tk) = (keys(b), keys(o), keys(t));
        // Keys in a table have no order that means anything: the game's, and the copy's added after.
        let order = order(&refs(&bk), &refs(&tk), &refs(&tk)).unwrap_or_default();
        let order: Vec<String> =
            order.into_iter().chain(ok.iter().filter(|key| !tk.contains(key)).cloned()).collect();
        let mut out = String::new();
        let find = find_entry;
        for key in &order {
            let (be, oe, te) = (find(b, key), find(o, key), find(t, key));
            let value = |doc: &Doc<'t>, entry: Option<&Entry>| entry.map(|entry| doc.of(&entry.value));
            let span = |doc: &Doc<'t>, entry: Option<&Entry>| entry.map(|entry| doc.of(&entry.span));
            let (bv, ov, tv) = (value(self.b, be), value(self.o, oe), value(self.t, te));
            let (bs, os, ts) = (span(self.b, be), span(self.o, oe), span(self.t, te));
            let here = named.under(key);
            let run = named.thing.is_none() && named.part.is_none() && RUN.contains(&key.as_str());
            match (bs, os, ts) {
                (_, one, other) if one == other => put(&mut out, other.unwrap_or_default()),
                (was, one, other) if one == was => put(&mut out, other.unwrap_or_default()),
                (was, one, other) if other == was => put(&mut out, one.unwrap_or_default()),
                // The same value, written with other comments above: the game's.
                _ if ov == tv && ov.is_some() => put(&mut out, ts.unwrap_or_default()),
                _ if run => put(&mut out, ts.unwrap_or_default()),
                (_, Some(_), Some(_)) if inline && fields_on_both(be, oe, te) => {
                    let text = self.fields(&here, be, oe.expect("there"), te.expect("there"));
                    put(&mut out, &text);
                }
                (_, Some(one), Some(other)) if one.contains('\n') && other.contains('\n') => {
                    match merge::merge(bs.unwrap_or_default(), one, other) {
                        Ok(lines) => put(&mut out, &lines),
                        Err(_) => {
                            self.clash(&here, (bv, ov, tv), (oe, te));
                            put(&mut out, other);
                        }
                    }
                }
                (_, _, other) => {
                    self.clash(&here, (bv, ov, tv), (oe, te));
                    put(&mut out, other.unwrap_or_default());
                }
            }
        }
        out
    }

    fn clash(
        &mut self,
        named: &Named,
        values: (Option<&str>, Option<&str>, Option<&str>),
        at: (Option<&Entry>, Option<&Entry>),
    ) {
        self.clashes.push(Clash {
            thing: named.thing.clone(),
            part: named.part.clone(),
            field: named.field.clone(),
            base: values.0.map(str::to_owned),
            ours: values.1.map(str::to_owned),
            theirs: values.2.map(str::to_owned),
            lines: (
                at.0.map(|entry| self.o.line(entry.value.start)),
                at.1.map(|entry| self.t.line(entry.value.start)),
            ),
        });
    }

    /// An inline table both sides changed, field by field: the game's text with the copy's
    /// changes put in, a field it added at the end.
    fn fields(&mut self, named: &Named, b: Option<&Entry>, o: &Entry, t: &Entry) -> String {
        let none = Vec::new();
        let (bf, of, tf) = (
            b.and_then(|b| b.fields.as_ref()).unwrap_or(&none),
            o.fields.as_ref().expect("inline"),
            t.fields.as_ref().expect("inline"),
        );
        let value = |doc: &Doc<'t>, field: Option<&Field>| field.map(|field| doc.of(&field.value));
        // Edits of the game's entry, by where they are in its file.
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut added = Vec::new();
        let find = find_field;
        let mut keys: Vec<&str> = tf.iter().map(|field| field.key.as_str()).collect();
        keys.extend(of.iter().map(|field| field.key.as_str()).filter(|key| find(tf, key).is_none()));
        keys.extend(
            bf.iter().map(|field| field.key.as_str()).filter(|key| !keys.contains(key)).collect::<Vec<_>>(),
        );
        for key in keys {
            let (bx, ox, tx) = (find(bf, key), find(of, key), find(tf, key));
            let (bv, ov, tv) = (value(self.b, bx), value(self.o, ox), value(self.t, tx));
            let here = named.under(key);
            match (bv, ov, tv) {
                (_, one, other) if one == other => {}
                (was, one, _) if one == was => {}
                (was, Some(one), other) if other == was => match tx {
                    Some(tx) => edits.push((tx.value.clone(), one.to_owned())),
                    None => added.push(self.o.of(&ox.expect("there").span).to_owned()),
                },
                (Some(was), None, Some(other)) if other == was => {
                    let tx = tx.expect("there");
                    let at = tf.iter().position(|field| field.key == key).unwrap_or_default();
                    let range = match (tf.get(at + 1), at.checked_sub(1).and_then(|before| tf.get(before))) {
                        (Some(next), _) => tx.span.start..next.span.start,
                        (None, Some(before)) => before.span.end..tx.span.end,
                        (None, None) => tx.span.clone(),
                    };
                    edits.push((range, String::new()));
                }
                _ => {
                    let lines = (
                        ox.map(|field| self.o.line(field.value.start)),
                        tx.map(|field| self.t.line(field.value.start)),
                    );
                    self.clashes.push(Clash {
                        thing: here.thing,
                        part: here.part,
                        field: here.field,
                        base: bv.map(str::to_owned),
                        ours: ov.map(str::to_owned),
                        theirs: tv.map(str::to_owned),
                        lines,
                    });
                }
            }
        }
        if !added.is_empty() {
            match tf.last() {
                Some(last) => edits.push((last.span.end..last.span.end, format!(", {}", added.join(", ")))),
                None => edits.push((t.value.clone(), format!("{{ {} }}", added.join(", ")))),
            }
        }
        edits.sort_by_key(|(range, _)| range.start);
        let mut out = String::new();
        let mut at = t.span.start;
        for (range, with) in edits {
            out.push_str(&self.t.text[at..range.start.max(at)]);
            out.push_str(&with);
            at = range.end.max(at);
        }
        out.push_str(&self.t.text[at..t.span.end]);
        out
    }
}

fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

fn part_keys(thing: &Thing) -> Vec<&str> {
    thing.parts.iter().map(|part| part.key.as_str()).collect()
}

fn find_entry<'e>(entries: &'e [Entry], key: &str) -> Option<&'e Entry> {
    entries.iter().find(|entry| entry.key == key)
}

fn find_field<'f>(fields: &'f [Field], key: &str) -> Option<&'f Field> {
    fields.iter().find(|field| field.key == key)
}

/// Whether an entry is an inline table on both sides (and in the base, when it is there).
fn fields_on_both(b: Option<&Entry>, o: Option<&Entry>, t: Option<&Entry>) -> bool {
    let inline = |entry: Option<&Entry>| entry.is_some_and(|entry| entry.fields.is_some());
    inline(o) && inline(t) && (b.is_none() || inline(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "include = [\"common.toml\"]

# The ball.
[ball]
Transform = { x = 0, y = 270 }
Rect = { w = 64, h = 64, color = 0x203040 }

[gate]
Transform = { x = 1000, y = 0 }

[room.Tilemap]
legend = \"#.\"
rows = \"\"\"
####
#..#
####
\"\"\"
";

    fn merged(ours: &str, theirs: &str) -> String {
        merge(BASE, ours, theirs).expect("read").expect("no clash")
    }

    #[test]
    fn changes_to_other_things_parts_and_fields_are_all_taken() {
        let ours = BASE.replace("x = 0, y = 270", "x = 5, y = 270").replace("x = 1000", "x = 900");
        let theirs = BASE.replace("x = 0, y = 270", "x = 0, y = 300").replace("h = 64,", "h = 32,");
        let both = BASE
            .replace("x = 0, y = 270", "x = 5, y = 300")
            .replace("h = 64,", "h = 32,")
            .replace("x = 1000", "x = 900");
        assert_eq!(merged(&ours, &theirs), both);
        // Two parts of one thing on lines that touch: a line merge refuses this.
        let ours = BASE.replace("y = 270 }", "y = 271 }");
        let theirs = BASE.replace("w = 64,", "w = 60,");
        assert!(merge::merge(BASE, &ours, &theirs).is_err(), "lines touch");
        assert_eq!(
            merged(&ours, &theirs),
            BASE.replace("y = 270 }", "y = 271 }").replace("w = 64,", "w = 60,")
        );
    }

    #[test]
    fn the_same_field_two_ways_is_a_clash_naming_it_and_both_values() {
        let ours = BASE.replace("color = 0x203040", "color = 0xff0000");
        let theirs = BASE.replace("color = 0x203040", "color = 0x00ff00");
        let clashes = merge(BASE, &ours, &theirs).unwrap().unwrap_err();
        assert_eq!(
            clashes,
            [Clash {
                thing: Some("ball".into()),
                part: Some("Rect".into()),
                field: Some("color".into()),
                base: Some("0x203040".into()),
                ours: Some("0xff0000".into()),
                theirs: Some("0x00ff00".into()),
                lines: (Some(6), Some(6)),
            }]
        );
        // The same value on both sides is no clash.
        assert_eq!(merged(&ours, &ours), ours);
    }

    #[test]
    fn things_and_fields_added_on_both_sides_are_all_kept_in_landing_order() {
        let ours = format!("{BASE}\n[one]\nRect = {{ w = 1, h = 1 }}\n");
        let theirs = format!("{BASE}\n[two]\nRect = {{ w = 2, h = 2 }}\n");
        assert_eq!(merged(&ours, &theirs), format!("{theirs}\n[one]\nRect = {{ w = 1, h = 1 }}\n"));
        // A field added on each side to one part, and a part added.
        let ours = BASE.replace("y = 0 }", "y = 0, z = 1 }");
        let theirs = BASE.replace("[gate]\n", "[gate]\nRotation = { angle = 90 }\n");
        assert_eq!(merged(&ours, &theirs), theirs.replace("y = 0 }", "y = 0, z = 1 }"));
    }

    #[test]
    fn a_thing_taken_away_goes_unless_the_other_side_changed_it() {
        let ours = BASE.replace("[gate]\nTransform = { x = 1000, y = 0 }\n\n", "");
        let theirs = BASE.replace("color = 0x203040", "color = 0x00ff00");
        assert_eq!(merged(&ours, &theirs), theirs.replace("[gate]\nTransform = { x = 1000, y = 0 }\n\n", ""));
        let changed = BASE.replace("x = 1000", "x = 1");
        let clashes = merge(BASE, &ours, &changed).unwrap().unwrap_err();
        assert_eq!((clashes[0].thing.as_deref(), clashes[0].ours.as_deref()), (Some("gate"), None));
        // A field taken away.
        let ours = BASE.replace("w = 64, h = 64, color", "w = 64, color");
        assert_eq!(merged(&ours, &theirs), theirs.replace("w = 64, h = 64, color", "w = 64, color"));
    }

    #[test]
    fn a_tilemap_s_rows_are_merged_by_their_lines_and_comments_are_kept() {
        let ours = BASE.replace("####\n\"\"\"", "#..#\n\"\"\"").replace("# The ball.", "# The ball, red.");
        let theirs = BASE.replace("\"\"\"\n####\n", "\"\"\"\n#  #\n");
        let both = theirs.replace("####\n\"\"\"", "#..#\n\"\"\"").replace("# The ball.", "# The ball, red.");
        assert_eq!(merged(&ours, &theirs), both);
    }

    #[test]
    fn a_project_file_s_run_is_the_game_s_and_its_other_keys_merge() {
        let base = "scene = \"s.toml\"\nreplay = { steps = 600, checksum = \"aaaa\" }\ncheckpoints = [[256, \"1\"]]\n\n[window]\nsize = [960, 540]\n";
        let ours = base.replace("aaaa", "bbbb").replace("\"1\"", "\"2\"").replace("s.toml", "t.toml");
        let theirs = base.replace("aaaa", "cccc").replace("\"1\"", "\"3\"").replace("960", "640");
        let both = theirs.replace("s.toml", "t.toml");
        assert_eq!(merge(base, &ours, &theirs).unwrap().unwrap(), both);
    }

    #[test]
    fn what_cannot_be_read_by_things_is_left_to_the_lines() {
        assert!(merge("[[a]]\nx = 1\n", "[[a]]\nx = 2\n", "[[a]]\nx = 1\ny = 1\n").is_none());
        assert!(merge("x = \n", "x = 1\n", "x = 2\n").is_none(), "not TOML");
        assert!(merge("[a]\n[b]\n[a.c]\n", "[a]\n[b]\n[a.c]\nx = 1\n", "[a]\n[b]\n").is_none(), "apart");
    }
}
