//! What each hand changed, in a form that merges by itself.
//!
//! An edit says what one hand made of one place: a file, or one piece of it (`pieces.rs`).
//! Every hand writes only its own slots and counts its edits, and a [`State`] keeps for each
//! place and hand the edit with the greatest count. Joining two states is that maximum, so
//! however edits come in, late, twice or in any order, two states that have them all are the
//! same.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{json, Value};

use super::pieces::inside;

/// A place in the game's files: a file, or by its keys a piece of it, a piece of that piece,
/// and so on (`["ball", "Rect", "w"]` in a scene, `["step"]` in a script). In the order of
/// places a piece comes after what it is a piece of, and before that one's sisters.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Place {
    pub(super) path: String,
    pub(super) keys: Vec<String>,
}

/// What an edit makes of its place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum To {
    /// As the game has it: the hand took its change back. Kept, so that an older edit that
    /// comes in late does not stand again.
    Game,
    /// Taken away.
    Gone,
    /// This text, made of the text `base`. What its hand put where nothing was says the piece it
    /// comes after: it has no `base`, until the hand changes the whole of it again, and then what
    /// it was at first.
    Text { base: Option<String>, text: String, after: Option<String> },
    /// A whole file that is no text.
    Bytes(Vec<u8>),
}

impl To {
    /// The text it puts there, when it puts one.
    pub(super) fn text(&self) -> Option<&str> {
        match self {
            To::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// What its hand put where nothing was, as that was at first: what others change of it since
    /// is a change of this.
    pub(super) fn made(&self) -> Option<&str> {
        match self {
            To::Text { base, text, after: Some(_) } => Some(base.as_ref().unwrap_or(text)),
            _ => None,
        }
    }

    fn json(&self) -> Value {
        match self {
            To::Game => json!("game"),
            To::Gone => json!("gone"),
            To::Text { base, text, after } => json!({"base": base, "text": text, "after": after}),
            // Only its folder has it: found there again, it is told again.
            To::Bytes(_) => Value::Null,
        }
    }

    fn read(said: &Value) -> Option<To> {
        let text = |key: &str| said[key].as_str().map(str::to_owned);
        match said.as_str() {
            Some("game") => Some(To::Game),
            Some("gone") => Some(To::Gone),
            _ => Some(To::Text { base: text("base"), text: text("text")?, after: text("after") }),
        }
    }
}

/// One edit.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edit {
    /// Whose it is: the name of the copy it was made in.
    pub(super) hand: String,
    /// The hand's own count of its edits.
    pub(super) n: u64,
    /// When it was made, by the Stage's clock, which counts looks that found something.
    pub(super) clock: u64,
    /// The clock at which the hand first put something here: a new thing changed again keeps
    /// its place among the others put there.
    pub(super) first: u64,
    /// The greatest clock of the others' edits the hand had in view.
    pub(super) seen: u64,
    pub(super) at: Place,
    pub(super) to: To,
}

impl Edit {
    /// What decides which of two edits shows: the later, and of two at one time the one
    /// whose hand's name comes later.
    pub(super) fn order(&self) -> (u64, &str) {
        (self.clock, &self.hand)
    }

    /// As a copy's record keeps it, so that a later session knows whose was the last word.
    pub(crate) fn json(&self) -> Value {
        json!({
            "path": self.at.path, "keys": self.at.keys, "to": self.to.json(),
            "n": self.n, "clock": self.clock, "first": self.first, "seen": self.seen,
        })
    }

    /// The edit of the hand `hand` a record keeps ([`Edit::json`]).
    pub(crate) fn read(hand: &str, said: &Value) -> Option<Edit> {
        let number = |key: &str| said[key].as_u64();
        let keys = said["keys"].as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
        Some(Edit {
            hand: hand.to_owned(),
            n: number("n")?,
            clock: number("clock")?,
            first: number("first")?,
            seen: number("seen")?,
            at: Place { path: said["path"].as_str()?.to_owned(), keys },
            to: To::read(&said["to"])?,
        })
    }
}

/// Every edit known, a slot for each place and hand.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct State(BTreeMap<(Place, String), Arc<Edit>>);

impl State {
    /// Takes an edit in, unless its hand's slot there holds it or a later one: whether it
    /// was new.
    pub(super) fn join(&mut self, edit: &Arc<Edit>) -> bool {
        let slot = (edit.at.clone(), edit.hand.clone());
        let new = self.0.get(&slot).is_none_or(|had| had.n < edit.n);
        if new {
            self.0.insert(slot, edit.clone());
        }
        new
    }

    /// What the hand `hand` has to say now that the changes of its file `path` are `found`, each
    /// by the keys of its place: an edit where its slot has another, made at `clock` with
    /// others' edits in view up to `seen`, and one that takes back each edit of its own no
    /// longer found. `n` is the hand's count. An edit that says the same of another base (its
    /// copy was rebased) is as old as it was. What the hand changes in a thing it made itself is
    /// told place by place too, for others may have changed the rest of it.
    pub(super) fn told(
        &self,
        hand: &str,
        path: &str,
        found: Vec<(Vec<String>, To)>,
        (clock, seen): (u64, u64),
        n: &mut u64,
    ) -> Vec<Arc<Edit>> {
        let mut had: BTreeMap<&[String], &Arc<Edit>> =
            self.of(path).filter(|edit| edit.hand == hand).map(|edit| (&edit.at.keys[..], edit)).collect();
        let mut pieces = Vec::new();
        for (keys, to) in found {
            let first = had.get(&keys[..]).and_then(|slot| slot.to.made());
            match (first, &to) {
                (Some(first), To::Text { base: None, text, after }) if first != text => {
                    let mut of_it = inside(path, &keys, first, text);
                    let whole = of_it.iter().any(|(at, _)| *at == keys);
                    let (base, text) = match whole {
                        true => (Some(first.to_owned()), text.clone()),
                        false => (None, first.to_owned()),
                    };
                    of_it.retain(|(at, _)| *at != keys);
                    pieces.push((keys, To::Text { base, text, after: after.clone() }));
                    pieces.append(&mut of_it);
                }
                _ => pieces.push((keys, to)),
            }
        }
        let mut told = Vec::new();
        let mut tell = |keys: Vec<String>, to: To, first: u64, (clock, seen): (u64, u64)| {
            *n += 1;
            let at = Place { path: path.to_owned(), keys };
            told.push(Arc::new(Edit { hand: hand.to_owned(), n: *n, clock, first, seen, at, to }));
        };
        for (keys, to) in pieces {
            let slot = had.remove(&keys[..]);
            if slot.is_none_or(|slot| slot.to != to) {
                let when = match slot {
                    Some(slot) if slot.to.text().is_some_and(|text| to.text() == Some(text)) => {
                        (slot.clock, slot.seen)
                    }
                    _ => (clock, seen),
                };
                tell(keys, to, slot.map_or(clock, |slot| slot.first), when);
            }
        }
        for edit in had.into_values() {
            tell(edit.at.keys.clone(), To::Game, edit.first, (clock, seen));
        }
        told
    }

    /// Has the slots of the hand `hand` in the file `path` be as `other` has them, which knows every
    /// edit this one does.
    pub(super) fn follow(&mut self, other: &State, hand: &str, path: &str) {
        for edit in other.all_of(path).filter(|edit| edit.hand == hand) {
            self.join(edit);
        }
    }

    /// The edits that stand in the file `path`, by place, and at one place by hand.
    pub(super) fn of<'s>(&'s self, path: &'s str) -> impl Iterator<Item = &'s Arc<Edit>> {
        self.all_of(path).filter(|edit| edit.to != To::Game)
    }

    /// The edits of the file `path`, those taken back too.
    fn all_of<'s>(&'s self, path: &'s str) -> impl Iterator<Item = &'s Arc<Edit>> {
        let from = (Place { path: path.to_owned(), keys: Vec::new() }, String::new());
        self.0.range(from..).take_while(move |((at, _), _)| at.path == path).map(|(_, edit)| edit)
    }

    /// Every edit of the hand `hand`, those taken back too.
    pub(super) fn by(&self, hand: &str) -> Vec<Arc<Edit>> {
        self.0.values().filter(|edit| edit.hand == hand).cloned().collect()
    }

    /// Every edit that stands.
    pub(super) fn standing(&self) -> impl Iterator<Item = &Arc<Edit>> {
        self.0.values().filter(|edit| edit.to != To::Game)
    }
}
