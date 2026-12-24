//! A text by its pieces, one level at a time, and the edits that take one text to another.
//!
//! A scene or project file is its things, a thing its parts and a part its fields, as a
//! landing reads them (`fields.rs`); what is above the first table is the heading's, by its
//! keys, and a list of names there (`scripts`) is those names. A script is its functions
//! (`functions.rs`). The pieces of a text put one after another are that text, byte for byte;
//! the first is its heading and the last what comes after the others, both always there, if
//! only empty. A text that cannot be read so is one piece, and goes by its lines.

use std::collections::HashMap;
use std::ops::Range;

use serde_json::{json, Value};

use super::super::fields::{line_end, string_end, Doc, Entry, Table, RUN};
use super::edits::{Place, To};
use super::functions::{functions, open, Found};

/// The key of a text's heading.
pub(super) const HEAD: &str = "";

/// The key of what comes after a text's other pieces.
const END: &str = "\n";

/// One piece of a text.
pub(super) struct Piece<'t> {
    pub(super) key: String,
    pub(super) text: &'t str,
    /// In a list, what parts it from the one before it (`, `).
    lead: &'t str,
}

/// A text by its pieces.
pub(super) struct Level<'t> {
    pieces: Vec<Piece<'t>>,
    /// Whether they are a list's, each after its lead; else each starts a line.
    list: bool,
    /// Where each is, by its key.
    at: HashMap<String, usize>,
}

/// A piece to put among a level's own, after the one it names.
pub(super) struct New<'n> {
    pub(super) key: &'n str,
    pub(super) after: &'n str,
    pub(super) text: &'n str,
}

/// The text `text` at the place `keys` of the file `path`, by its pieces: `None` for one that has
/// none.
pub(super) fn split<'t>(path: &str, keys: &[String], text: &'t str) -> Option<Level<'t>> {
    let (head, found, list) = match path.rsplit_once('.')?.1 {
        "toml" => by_things(keys, text)?,
        "luau" | "cs" => {
            let (head, found) = functions(path, keys.len(), text)?;
            (head, found, false)
        }
        _ => return None,
    };
    let mut level = Level { pieces: Vec::new(), list, at: HashMap::new() };
    level.push(HEAD.to_owned(), &text[..head], "");
    let mut done = head;
    for (key, range) in found {
        // Nothing of the text is between two pieces but what parts a list's.
        if !list && range.start != done {
            return None;
        }
        level.push(key, &text[range.clone()], &text[done..range.start]);
        done = range.end;
    }
    level.push(END.to_owned(), &text[done..], "");
    Some(level)
}

/// The pieces of a scene or project file, or of one piece of it: where the heading ends, each
/// by its key, and whether they are a list's.
fn by_things(keys: &[String], text: &str) -> Option<(usize, Vec<Found>, bool)> {
    let doc = Doc::read(text)?;
    let entries =
        |of: &[Entry]| of.iter().map(|entry| (entry.key.clone(), entry.span.clone())).collect::<Vec<_>>();
    let part = |part: &Table| {
        let end = part.entries.last().map_or(part.head.end, |entry| entry.span.end);
        (part.key.clone(), part.head.start..end)
    };
    let (head, found, list) = match (keys, &doc.top[..], &doc.things[..]) {
        ([], _, things) => {
            let head = things.first().map_or(doc.tail.start, |thing| thing.span().start);
            return Some((
                head,
                things.iter().map(|thing| (thing.name.clone(), thing.span())).collect(),
                false,
            ));
        }
        ([_], top, []) => (0, entries(top), false),
        ([_], [], [thing]) => {
            let mut found = entries(&thing.own.entries);
            found.extend(thing.parts.iter().map(part));
            (thing.own.head.end, found, false)
        }
        // A part that is a table of its own.
        (_, [], [thing]) if thing.own.head.is_empty() && thing.parts.len() == 1 => {
            (thing.parts[0].head.end, entries(&thing.parts[0].entries), false)
        }
        (_, [entry], []) => {
            let found = match &entry.fields {
                Some(fields) => fields.iter().map(|field| (field.key.clone(), field.span.clone())).collect(),
                None if keys[0] == HEAD => names(text, entry.value.start)?,
                None => return None,
            };
            (found.first()?.1.start, found, true)
        }
        _ => return None,
    };
    // What has a heading and nothing more is one piece.
    (!found.is_empty()).then_some((head, found, list))
}

/// Each string of the list that starts at `at`, by itself: `None` when anything else is in it.
fn names(text: &str, at: usize) -> Option<Vec<(String, Range<usize>)>> {
    let b = text.as_bytes();
    let mut found = Vec::new();
    let mut i = (b.get(at) == Some(&b'[')).then_some(at + 1)?;
    loop {
        match b.get(i)? {
            b' ' | b'\t' | b'\r' | b'\n' | b',' => i += 1,
            b'#' => i = line_end(b, i),
            b'"' | b'\'' => {
                let end = string_end(b, i)?;
                found.push((text[i..end].to_owned(), i..end));
                i = end;
            }
            b']' => return Some(found),
            _ => return None,
        }
    }
}

impl<'t> Level<'t> {
    /// Adds a piece: a second one of its name (a function written twice) is `name#2`.
    fn push(&mut self, mut key: String, text: &'t str, lead: &'t str) {
        if self.at.contains_key(&key) {
            let taken = |n: &usize| self.at.contains_key(&format!("{key}#{n}"));
            key = format!("{key}#{}", (2..).find(|n| !taken(n)).unwrap_or_default());
        }
        self.at.insert(key.clone(), self.pieces.len());
        self.pieces.push(Piece { key, text, lead });
    }

    pub(super) fn find(&self, key: &str) -> Option<&Piece<'t>> {
        self.at.get(key).map(|at| &self.pieces[*at])
    }

    #[cfg(test)]
    pub(super) fn pieces(&self) -> &[Piece<'t>] {
        &self.pieces
    }

    /// The text again, with the pieces `now` names as it has them (none: taken away) and
    /// the new ones: each after the piece it names, those put after one piece in their order,
    /// and each followed by those put after it. One whose piece is nowhere stands first.
    pub(super) fn with<T: AsRef<str>>(&self, now: &HashMap<&str, Option<T>>, new: &[New]) -> String {
        // By the piece they are put after, the last first.
        let mut after: HashMap<&str, Vec<&New>> = HashMap::new();
        for new in new.iter().rev() {
            after.entry(new.after).or_default().push(new);
        }
        let mut following = |key: &str| {
            let mut found = Vec::new();
            let mut left = after.remove(key).unwrap_or_default();
            while let Some(new) = left.pop() {
                found.push(new);
                left.extend(after.remove(new.key).unwrap_or_default());
            }
            found
        };
        let mut placed: Vec<Vec<&New>> = self.pieces.iter().map(|piece| following(&piece.key)).collect();
        for new in new {
            placed[0].extend(following(new.after));
        }
        let mut parts: Vec<(&str, &str)> = Vec::new();
        for (piece, new) in self.pieces.iter().zip(&placed) {
            let own =
                now.get(piece.key.as_str()).map_or(Some(piece.text), |now| now.as_ref().map(AsRef::as_ref));
            parts.extend(own.map(|own| (piece.lead, own)));
            parts.extend(new.iter().map(|new| ("", new.text)));
        }
        let usual = self.pieces.iter().map(|piece| piece.lead).find(|lead| !lead.is_empty()).unwrap_or(", ");
        // The heading is the first of them, and what comes after the others the last.
        let last = parts.len() - 1;
        let mut out = String::new();
        for (at, (lead, text)) in parts.into_iter().enumerate() {
            match self.list {
                true if at > 1 && at < last => out.push_str(if lead.is_empty() { usual } else { lead }),
                false if !out.is_empty() && !out.ends_with('\n') && !text.is_empty() => out.push('\n'),
                _ => {}
            }
            out.push_str(text);
        }
        out
    }
}

/// What takes the file `path` from `was` to `now` (none: not there; `was` none too for a file that
/// was no text): each piece that differs, by its keys, as deep as both can be read. Where such edits
/// would not give `now` again byte for byte (pieces in another order, other blanks between
/// them), the piece they are in is one edit. The run `frost test --write` writes into a project
/// file is left out: it is the game's own, as for a landing.
pub(super) fn changes(path: &str, was: Option<&str>, now: Option<&[u8]>) -> Vec<(Vec<String>, To)> {
    let mut found = Vec::new();
    match (was, now, now.and_then(|now| std::str::from_utf8(now).ok())) {
        (_, None, _) => found.push((Vec::new(), To::Gone)),
        (_, Some(now), None) => found.push((Vec::new(), To::Bytes(now.to_owned()))),
        (None, _, Some(now)) => {
            let after = Some(HEAD.to_owned());
            found.push((Vec::new(), To::Text { base: None, text: now.to_owned(), after }))
        }
        (Some(was), _, Some(now)) => within(path, &mut Vec::new(), was, now, &mut found),
    }
    let run = |keys: &[String]| keys.len() > 1 && keys[0] == HEAD && RUN.contains(&keys[1].as_str());
    found.retain(|(keys, _)| !run(keys));
    found
}

/// The same for the piece at the place `keys`, from `was` to `now`.
pub(super) fn inside(path: &str, keys: &[String], was: &str, now: &str) -> Vec<(Vec<String>, To)> {
    let mut found = Vec::new();
    within(path, &mut keys.to_vec(), was, now, &mut found);
    found
}

/// The piece at the place `keys` of `text`, which is itself the one at the first `from` of them.
pub(super) fn piece<'t>(path: &str, keys: &[String], from: usize, text: &'t str) -> Option<&'t str> {
    (from..keys.len()).try_fold(text, |text, depth| {
        split(path, &keys[..depth], text)?.find(&keys[depth]).map(|piece| piece.text)
    })
}

/// Why `text` can be no file of the game yet, when it is half written: a scene that is no TOML, a
/// script with a string or a comment left open.
pub(super) fn unread(path: &str, text: &str) -> Option<String> {
    match path.rsplit_once('.')?.1 {
        "toml" => toml::de::DeTable::parse(text).err().map(|error| error.message().to_owned()),
        "luau" | "cs" => open(path, text).then(|| "a string or a comment in it is left open".to_owned()),
        _ => None,
    }
}

/// The edits at `keys` and under it, into `found`.
fn within(path: &str, keys: &mut Vec<String>, was: &str, now: &str, found: &mut Vec<(Vec<String>, To)>) {
    if was == now {
        return;
    }
    if let (Some(old), Some(level)) = (split(path, keys, was), split(path, keys, now)) {
        // A last line left open is ended by the piece put after it, which is no change of it.
        let ended = |was: &str, now: &str| !was.is_empty() && now.strip_suffix('\n') == Some(was);
        for ended in [ended, |_: &str, _: &str| false] {
            let (mut changed, mut new, mut after) = (HashMap::new(), Vec::new(), HEAD);
            for piece in old.pieces.iter().filter(|piece| level.find(&piece.key).is_none()) {
                changed.insert(piece.key.as_str(), None);
            }
            for piece in &level.pieces {
                match old.find(&piece.key) {
                    None => new.push(New { key: &piece.key, after, text: piece.text }),
                    Some(had) if had.text != piece.text && !ended(had.text, piece.text) => {
                        changed.insert(piece.key.as_str(), Some(piece.text));
                    }
                    Some(_) => {}
                }
                after = &piece.key;
            }
            if old.with(&changed, &new) != now {
                continue;
            }
            for piece in &old.pieces {
                let Some(now) = changed.get(piece.key.as_str()) else { continue };
                keys.push(piece.key.clone());
                match now {
                    None => found.push((keys.clone(), To::Gone)),
                    Some(now) => within(path, keys, piece.text, now, found),
                }
                keys.pop();
            }
            for new in new {
                let to =
                    To::Text { base: None, text: new.text.to_owned(), after: Some(new.after.to_owned()) };
                found.push(([&keys[..], &[new.key.to_owned()]].concat(), to));
            }
            return;
        }
    }
    found.push((keys.clone(), To::Text { base: Some(was.to_owned()), text: now.to_owned(), after: None }));
}

/// A place as an answer gives it: its file, and in it the thing, the part and the field, or
/// the function. What is in a heading (a comment, a script's first lines) is what it heads.
pub(super) fn named(at: &Place) -> Value {
    let mut said = json!({"file": at.path});
    let mut keys = at.keys.iter().map(String::as_str);
    let plain = |key: &&str| *key != HEAD && *key != END;
    if at.path.ends_with(".toml") {
        for name in ["thing", "part"] {
            if let Some(key) = keys.next().filter(plain) {
                said[name] = json!(key);
            }
        }
    }
    let rest: Vec<&str> = keys.filter(plain).map(|key| key.split('(').next().unwrap_or(key)).collect();
    if !rest.is_empty() {
        let name = if at.path.ends_with(".toml") { "field" } else { "function" };
        said[name] = json!(rest.join("."));
    }
    said
}

/// A place in words: `ball.Rect.w of room1.toml`, `step of main.luau`, `main.luau`.
pub(super) fn said(at: &Place) -> String {
    let named = named(at);
    let keys: Vec<&str> =
        ["thing", "part", "field", "function"].iter().filter_map(|key| named[key].as_str()).collect();
    match keys.is_empty() {
        true => at.path.clone(),
        false => format!("{} of {}", keys.join("."), at.path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = "include = [\"common.toml\"]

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

# The end.
";

    /// The edits from `was` to `now`, each as its keys and its text (`-` for one taken away).
    fn told(path: &str, was: &str, now: &str) -> Vec<(String, String)> {
        let found = changes(path, Some(was), Some(now.as_bytes()));
        let text = |to: &To| match to {
            To::Text { text, .. } => text.clone(),
            _ => "-".into(),
        };
        found.iter().map(|(keys, to)| (keys.join("/"), text(to))).collect()
    }

    fn one(keys: &str, text: &str) -> Vec<(String, String)> {
        vec![(keys.into(), text.into())]
    }

    #[test]
    fn an_edit_is_the_smallest_piece_that_changed() {
        assert_eq!(told("a.toml", SCENE, SCENE), []);
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("y = 270", "y = 5")),
            one("ball/Transform/y", "y = 5")
        );
        assert_eq!(told("a.toml", SCENE, &SCENE.replace("h = 64, ", "")), one("ball/Rect/h", "-"));
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("y = 0 }", "y = 0, z = 1 }")),
            one("gate/Transform/z", "z = 1")
        );
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("#..#", "#@.#")),
            one("room/Tilemap/rows", "rows = \"\"\"\n####\n#@.#\n####\n\"\"\"\n")
        );
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("# The ball.", "# The ball, red.")),
            one("ball/", "\n# The ball, red.\n[ball]\n")
        );
        assert_eq!(told("a.toml", SCENE, &SCENE.replace("# The end.", "# Over.")), one("\n", "\n# Over.\n"));
        let added = "\n[lamp]\nRect = { w = 1 }\n";
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("\n# The end", &format!("{added}\n# The end"))),
            one("lamp", added)
        );
        assert_eq!(
            told("a.toml", SCENE, &SCENE.replace("[\"common.toml\"]", "[\"common.toml\", \"b.toml\"]")),
            one("/include/\"b.toml\"", "\"b.toml\"")
        );
    }

    #[test]
    fn what_the_pieces_would_not_give_again_is_one_edit_of_what_holds_them() {
        // Other blanks between the fields: the part. Things in another order: the file.
        let spaced = SCENE.replace("{ x = 1000, y = 0 }", "{x = 1000,y = 0}");
        assert_eq!(told("a.toml", SCENE, &spaced), one("gate/Transform", "Transform = {x = 1000,y = 0}\n"));
        let (a, b) = ("[a]\nx = 1\n", "[b]\nx = 1\n");
        assert_eq!(told("a.toml", &format!("{a}{b}"), &format!("{b}{a}")), one("", &format!("{b}{a}")));
        // Not a file of things, or not on one side: its lines.
        assert_eq!(told("a.toml", a, "[a\n"), one("", "[a\n"));
        assert_eq!(told("a.wgsl", "a\n", "b\n"), one("", "b\n"));
    }

    #[test]
    fn a_last_line_left_open_is_no_change_of_the_piece_it_ends() {
        let (was, now) = ("[a]\nx = 1", "[a]\nx = 1\n[b]\ny = 2\n");
        assert_eq!(told("a.toml", was, now), one("b", "[b]\ny = 2\n"));
        let (was, now) = ("function a()\nend", "function a()\nend\n\nfunction b()\nend\n");
        assert_eq!(told("a.luau", was, now), one("b", "\nfunction b()\nend\n"));
        // By itself it is a change, as a line put after the last is.
        assert_eq!(told("a.toml", "[a]\nx = 1", "[a]\nx = 1\n"), one("a/x", "x = 1\n"));
        assert_eq!(told("a.toml", "[a]\nx = 1\n", "[a]\nx = 1\n\n"), one("\n", "\n"));
    }

    #[test]
    fn a_function_put_between_two_leaves_both_as_they_were() {
        let was = "local SPEED = 5\n\nlocal function a()\n    go()\nend\n\nlocal JUMP = 3\n\nfunction step()\n    a()\nend\n";
        let new = "\n-- New.\nlocal function b()\nend\n";
        let now = was.replace("\nfunction step", &format!("{new}\nfunction step"));
        assert_eq!(told("a.luau", was, &now), one("b", new));
        assert_eq!(told("a.luau", was, &now.replace("JUMP = 3", "JUMP = 4"))[0].0, "a");
        assert_eq!(told("a.luau", was, &was.replace("SPEED = 5", "SPEED = 6")), one("", "local SPEED = 6\n"));
    }

    #[test]
    fn the_run_a_test_wrote_is_no_edit() {
        let was = "scene = \"s.toml\"\nreplay = { steps = 600, checksum = \"aaaa\" }\n";
        let now = was.replace("aaaa", "bbbb").replace("s.toml", "t.toml") + "checkpoints = [[256, \"1\"]]\n";
        assert_eq!(told("game.toml", was, &now), one("/scene", "scene = \"t.toml\"\n"));
    }

    #[test]
    fn a_place_is_said_by_what_it_is() {
        let at = |path: &str, keys: &[&str]| Place {
            path: path.into(),
            keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        };
        let field = at("a.toml", &["ball", "Rect", "w"]);
        assert_eq!(named(&field), json!({"file": "a.toml", "thing": "ball", "part": "Rect", "field": "w"}));
        assert_eq!(said(&field), "ball.Rect.w of a.toml");
        assert_eq!(named(&at("game.toml", &["", "scene"])), json!({"file": "game.toml", "part": "scene"}));
        assert_eq!(named(&at("a.toml", &["ball", ""])), json!({"file": "a.toml", "thing": "ball"}));
        let method = at("a.cs", &["Main", "Step(float dt)"]);
        assert_eq!(named(&method), json!({"file": "a.cs", "function": "Main.Step"}));
        assert_eq!(said(&at("a.luau", &[""])), "a.luau");
    }
}
