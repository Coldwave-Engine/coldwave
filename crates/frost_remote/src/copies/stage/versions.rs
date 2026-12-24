//! Every text a file of a copy that follows the Stage ever had, and what a save of it means.
//!
//! An editor saves a whole file, and may have read it long before others' changes came in. So a
//! save is held against every version the copy was given, not the last alone: a piece that is as
//! it was before another's change came in is an old text, not the hand's word, unless the same
//! save shows that the hand had read a version since. The others' change is then kept and the hand
//! told, and once it has been told, the same save again is its word.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::super::files::hash;
use super::super::merge;
use super::edits::{Edit, Place, To};
use super::pieces::{changes, piece, HEAD};
use super::view::{show, show_in};

/// A file's text; for one that is no text a mark of its bytes, which is as good to compare.
pub(super) fn text_of(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => format!("\0{:016x}", hash(bytes)),
    }
}

/// One place a version changed: its text before and then, none where it was not there.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Turn {
    pub(super) keys: Vec<String>,
    was: Option<String>,
    pub(super) now: Option<String>,
}

/// What took the file from one version to the next.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Step {
    /// Whether the copy's own hand saved it, or others' changes came in.
    pub(super) own: bool,
    /// The greatest clock of others' edits in the folder from then on.
    pub(super) seen: u64,
    pub(super) turns: Vec<Turn>,
}

/// A change of others that a save would have taken back.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Held {
    pub(super) keys: Vec<String>,
    /// What stands there, and what the save had.
    pub(super) kept: Option<String>,
    pub(super) had: Option<String>,
    /// The number of the event that told the hand so, and whether the hand has read it.
    pub(super) n: u64,
    pub(super) read: bool,
}

/// A file of the folder.
#[derive(Default, Debug)]
pub(super) struct Versions {
    /// Its last version: what the folder is known to hold.
    pub(super) text: Option<String>,
    pub(super) steps: Vec<Step>,
    pub(super) held: Vec<Held>,
}

/// What a save says: the hand's own changes of the version before it, how much of the others' it
/// had seen, and what it would have taken back.
pub(super) struct Meant {
    pub(super) word: Vec<(Vec<String>, To)>,
    pub(super) seen: u64,
    pub(super) held: Vec<Held>,
}

/// The two are one place, or one is in the other.
pub(super) fn meet(one: &[String], other: &[String]) -> bool {
    one.iter().zip(other).all(|(one, other)| one == other)
}

pub(super) fn text_at(path: &str, keys: &[String], text: Option<&str>) -> Option<String> {
    text.and_then(|text| piece(path, keys, 0, text)).map(str::to_owned)
}

/// Whether two texts of a piece are one, but for how its last line ends.
fn same(one: Option<&str>, other: Option<&str>) -> bool {
    let bare = |text: Option<&str>| text.map(|text| text.trim_end_matches(['\r', '\n']).to_owned());
    bare(one) == bare(other)
}

fn said(to: &To) -> Option<String> {
    match to {
        To::Bytes(bytes) => Some(text_of(bytes)),
        to => to.text().map(str::to_owned),
    }
}

/// Each place where the file `path` is not `now` as it was in `was`.
pub(super) fn turns(path: &str, was: Option<&str>, now: Option<&str>) -> Vec<Turn> {
    if was == now {
        return Vec::new();
    }
    let turn = |(keys, to): (Vec<String>, To)| Turn { was: text_at(path, &keys, was), now: said(&to), keys };
    changes(path, was, now.map(str::as_bytes)).into_iter().map(turn).collect()
}

/// A text of the file `path` with changes put on it, and why one of them could not be.
pub(super) fn with(
    path: &str,
    text: Option<&[u8]>,
    made: &[(Vec<String>, To)],
) -> (Option<Vec<u8>>, Option<String>) {
    let edits = edits(path, made.iter().cloned());
    let shown = show(path, text, &edits.iter().collect::<Vec<_>>());
    (shown.bytes, shown.waits.into_iter().next().map(|waits| waits.why))
}

fn edits(path: &str, made: impl Iterator<Item = (Vec<String>, To)>) -> Vec<Edit> {
    let edit = |(keys, to)| Edit {
        hand: String::new(),
        n: 0,
        clock: 0,
        first: 0,
        seen: 0,
        at: Place { path: path.to_owned(), keys },
        to,
    };
    let mut edits: Vec<Edit> = made.map(edit).collect();
    edits.sort_by(|one, other| one.at.cmp(&other.at));
    edits
}

impl Step {
    /// The text at the place `keys` before this step, `now` after it: `None` when it did not touch
    /// that place.
    fn before(&self, path: &str, keys: &[String], now: &Option<String>) -> Option<Option<String>> {
        let whole = self.turns.iter().find(|turn| turn.keys.len() <= keys.len() && meet(&turn.keys, keys));
        if let Some(turn) = whole {
            let was = turn.was.as_deref().and_then(|was| piece(path, keys, turn.keys.len(), was));
            return Some(was.map(str::to_owned));
        }
        let mut back = Vec::new();
        for turn in self.turns.iter().filter(|turn| meet(&turn.keys, keys)) {
            let to = match (&turn.was, &turn.now) {
                (None, _) => To::Gone,
                (Some(was), now) => {
                    To::Text { base: None, text: was.clone(), after: now.is_none().then(|| HEAD.to_owned()) }
                }
            };
            back.push((turn.keys.clone(), to));
        }
        if back.is_empty() {
            return None;
        }
        let back = edits(path, back.into_iter());
        Some(show_in(path, keys, now.as_deref(), &back.iter().collect::<Vec<_>>()))
    }

    fn json(&self, path: &str) -> Value {
        let turn = |turn: &Turn| json!([turn.keys, turn.was, turn.now]);
        json!({"path": path, "own": self.own, "seen": self.seen, "turns": self.turns.iter().map(turn).collect::<Vec<_>>()})
    }

    fn read(said: &Value) -> Option<(String, Step)> {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let turn = |said: &Value| {
            let keys = said[0].as_array()?.iter().filter_map(text).collect();
            Some(Turn { keys, was: text(&said[1]), now: text(&said[2]) })
        };
        let turns = said["turns"].as_array()?.iter().filter_map(turn).collect();
        Some((text(&said["path"])?, Step { own: said["own"] == true, seen: said["seen"].as_u64()?, turns }))
    }
}

/// The steps as lines of a copy's file of them, which only ever grows.
pub(super) fn lines(path: &str, steps: &[Step]) -> String {
    steps.iter().map(|step| step.json(path).to_string() + "\n").collect()
}

/// Each step a file of them has, with the path of its file.
pub(super) fn read(lines: &str) -> impl Iterator<Item = (String, Step)> + '_ {
    lines.lines().filter_map(|line| Step::read(&serde_json::from_str(line).ok()?))
}

impl Versions {
    /// The folder holds `now` from here on.
    pub(super) fn turn(&mut self, path: &str, now: Option<String>, own: bool, seen: u64) {
        let turns = turns(path, self.text.as_deref(), now.as_deref());
        if !turns.is_empty() {
            self.steps.push(Step { own, seen, turns });
        }
        self.text = now;
    }

    /// What the save `now` says of the last version.
    pub(super) fn meant(&self, path: &str, now: Option<&[u8]>, seen: u64) -> Meant {
        let found = changes(path, self.text.as_deref(), now);
        let least = self.least(path, &found).max(self.nearest(now));
        let mut meant = Meant { word: Vec::new(), seen, held: Vec::new() };
        for (keys, to) in found {
            let had = said(&to);
            let kept = text_at(path, &keys, self.text.as_deref());
            let known = |held: &&Held| held.keys == keys && held.kept == kept && held.had == had;
            let told = self.held.iter().find(known);
            if told.is_some_and(|held| held.read) {
                meant.word.push((keys, to));
                continue;
            }
            let (word, old) = self.word(path, &keys, to, least);
            if old {
                let (n, read) = told.map_or((0, false), |held| (held.n, held.read));
                meant.held.push(Held { keys: keys.clone(), kept, had, n, read });
            }
            meant.word.extend(word.map(|to| (keys, to)));
        }
        if !meant.held.is_empty() {
            // What came in after the version the save shows it had read, it had not seen.
            meant.seen = least.checked_sub(1).map_or(0, |at| self.steps[at].seen);
        }
        meant
    }

    /// The first version the hand can have made its save from: the first that had what another
    /// change brought in and the save has too. 0 is the text the copy was made with.
    fn least(&self, path: &str, found: &[(Vec<String>, To)]) -> usize {
        let mut least = 0;
        let mut looked = HashSet::new();
        for (at, step) in self.steps.iter().enumerate().rev() {
            if at < least {
                break;
            }
            for turn in &step.turns {
                if !looked.insert(&turn.keys) {
                    continue;
                }
                let has = match found.iter().find(|(keys, _)| meet(keys, &turn.keys)) {
                    Some((keys, to)) if *keys == turn.keys => said(to),
                    Some(_) => continue,
                    None => text_at(path, &turn.keys, self.text.as_deref()),
                };
                let mut had = self.steps[..=at].iter().enumerate().flat_map(|(at, step)| {
                    let here = step.turns.iter().filter(|other| other.keys == turn.keys);
                    here.flat_map(move |turn| [(0, &turn.was), (at + 1, &turn.now)])
                });
                if let Some((first, _)) = had.find(|(_, text)| same(text.as_deref(), has.as_deref())) {
                    least = least.max(first);
                }
            }
        }
        least
    }

    /// The version whose words the save `now` has most of, of two as near the earlier: what the hand
    /// changed itself is as far from one as from another.
    fn nearest<'t>(&'t self, now: Option<&'t [u8]>) -> usize {
        fn words(text: &str) -> impl Iterator<Item = &str> {
            text.split(['\n', ',', '{', '}']).map(str::trim).filter(|word| !word.is_empty())
        }
        // How many more of each the save has than the version, and all of these together.
        let mut more: HashMap<&str, i64> = HashMap::new();
        let mut far = 0;
        let mut count = |text: Option<&'t str>, by: i64| {
            for word in text.map(words).into_iter().flatten() {
                let had = more.entry(word).or_default();
                far += (*had + by).abs() - had.abs();
                *had += by;
            }
            far
        };
        count(now.and_then(|now| std::str::from_utf8(now).ok()), 1);
        let mut near = (count(self.text.as_deref(), -1), self.steps.len());
        for (at, step) in self.steps.iter().enumerate().rev() {
            let mut far = near.0;
            for turn in &step.turns {
                count(turn.now.as_deref(), 1);
                far = count(turn.was.as_deref(), -1);
            }
            if far <= near.0 {
                near = (far, at);
            }
        }
        near.1
    }

    /// What the change `to` at the place `keys` says when the save was made from the version `least`
    /// or a later one: the hand's word, changed from the version of the piece it is nearest to, and
    /// whether others' changes since then would have gone. No word where it is just an older text.
    fn word(&self, path: &str, keys: &[String], to: To, least: usize) -> (Option<To>, bool) {
        let now = said(&to);
        let far = |text: &Option<String>| Some(merge::apart(text.as_deref()?, now.as_deref()?));
        let last = text_at(path, keys, self.text.as_deref());
        let (mut value, mut given) = (last.clone(), false);
        let (mut near, mut base) = (far(&last), None);
        for step in self.steps[least..].iter().rev() {
            let Some(was) = step.before(path, keys, &value) else { continue };
            given |= !step.own;
            value = was;
            if given && same(value.as_deref(), now.as_deref()) {
                return (None, true);
            }
            if let Some(by) = far(&value).filter(|by| given && near.is_some_and(|near| *by <= near)) {
                (near, base) = (Some(by), value.clone());
            }
        }
        match (to, last, base) {
            (To::Text { base: Some(_), text, after }, Some(last), Some(base))
                if merge::weave(&base, &[&last, &text], path.ends_with(".toml")).0 != text =>
            {
                (Some(To::Text { base: Some(base), text, after }), true)
            }
            // Made of an older one it says the same as of the last.
            (to, ..) => (Some(to), false),
        }
    }
}

/// Whether the text at a place is a value on one line, which is one hand's whole.
pub(super) fn one_line(text: &str) -> bool {
    text.trim_end_matches(['\r', '\n']).lines().count() <= 1
}
