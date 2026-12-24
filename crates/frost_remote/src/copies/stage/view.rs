//! One file of the Stage: the game's, with every hand's standing edits put on it.
//!
//! It is a function of the two and nothing else, so wherever the same edits are known the
//! same file is shown. Edits of different pieces are all in it. At one place they are put on
//! in the order of their clocks (`Edit::order`), the later over the earlier: a value is the
//! latest's, and a text of several lines has every hand's lines but those a later hand
//! changed too (`merge::weave`). What a hand took away is away, unless another hand has an
//! edit there, or of something in it, that the one who took it away had not seen.

use std::collections::{BTreeSet, HashMap};

use super::super::merge;
use super::edits::{Edit, Place, To};
use super::pieces::{said, split, New};

/// A file of the Stage.
pub(super) struct Shown {
    /// What is in it: `None` when the Stage has no such file.
    pub(super) bytes: Option<Vec<u8>>,
    pub(super) under: Vec<Under>,
    pub(super) waits: Vec<Waits>,
}

/// A place where the edits of several hands stand, and the hand whose edit shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Under {
    pub(super) at: Place,
    pub(super) hands: Vec<String>,
    pub(super) shows: String,
}

/// A hand's edit that is not in the file, or not whole, and why.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Waits {
    pub(super) hand: String,
    pub(super) path: String,
    pub(super) why: String,
}

/// The file `path` as the Stage shows it: `game` is the game's own (none: it has none), `edits`
/// the edits that stand in it, by place, as `State::of` gives them.
pub(super) fn show(path: &str, game: Option<&[u8]>, edits: &[&Edit]) -> Shown {
    let mut view = View { path, under: Vec::new(), waits: Vec::new() };
    let bytes = match game.map(std::str::from_utf8).transpose() {
        _ if edits.is_empty() => game.map(<[u8]>::to_vec),
        Ok(text) if !edits.iter().any(|edit| matches!(edit.to, To::Bytes(_))) => {
            view.place(&[], text, edits).map(String::into_bytes)
        }
        _ => view.whole(game, edits),
    };
    Shown { bytes, under: view.under, waits: view.waits }
}

/// The piece at the place `keys` of the file `path`, `text` now (none: not there), with `edits` in
/// it, which are in the order of their places.
pub(super) fn show_in(path: &str, keys: &[String], text: Option<&str>, edits: &[&Edit]) -> Option<String> {
    View { path, under: Vec::new(), waits: Vec::new() }.place(keys, text, edits)
}

struct View<'v> {
    path: &'v str,
    under: Vec<Under>,
    waits: Vec<Waits>,
}

impl View<'_> {
    /// The edits made at the place `keys` and under it that show there, the earliest first:
    /// `None` when it is taken away.
    fn standing<'e>(&mut self, keys: &[String], edits: &[&'e Edit]) -> Option<Vec<&'e Edit>> {
        let here = |edit: &Edit| edit.at.keys.len() == keys.len();
        let away = |edit: &Edit| here(edit) && edit.to == To::Gone;
        let kept_from = |taker: &Edit| {
            edits.iter().any(|other| other.hand != taker.hand && other.clock > taker.seen && !away(other))
        };
        let taker =
            edits.iter().filter(|edit| away(edit) && !kept_from(edit)).max_by_key(|edit| edit.order());
        let mut stand: Vec<&Edit> = edits.iter().copied().filter(|edit| !away(edit)).collect();
        stand.sort_by_key(|edit| edit.order());
        let hands: BTreeSet<&str> = edits.iter().map(|edit| edit.hand.as_str()).collect();
        if hands.len() > 1 && edits.iter().any(|edit| here(edit)) {
            let shows = taker.or(stand.last()).map_or_else(String::new, |edit| edit.hand.clone());
            let at = Place { path: self.path.to_owned(), keys: keys.to_vec() };
            self.under.push(Under { at, hands: hands.into_iter().map(str::to_owned).collect(), shows });
        }
        taker.is_none().then_some(stand)
    }

    /// The text at the place `keys`, `text` in the game (none: it has none), with `edits` in it.
    fn place(&mut self, keys: &[String], text: Option<&str>, edits: &[&Edit]) -> Option<String> {
        let here = |edit: &Edit| edit.at.keys.len() == keys.len();
        let mut stand = self.standing(keys, edits)?;
        let mut shown = text.map(str::to_owned);
        if text.is_none() {
            // What was made where the game has nothing is the latest maker's, and every hand's
            // changes since are changes of that.
            let made = |edit: &&Edit| here(edit) && edit.to.made().is_some();
            if let Some(maker) =
                stand.iter().copied().filter(made).max_by_key(|edit| (edit.first, &edit.hand))
            {
                shown = maker.to.made().map(str::to_owned);
                stand.retain(|edit| match made(edit) {
                    true => edit.hand == maker.hand && edit.to.text() != edit.to.made(),
                    false => edit.clock >= maker.first,
                });
            }
        }
        // An edit of the whole of it parts what was made in it before from what was after.
        for run in stand.chunk_by(|a, b| here(a) == here(b)) {
            shown = match here(run[0]) {
                true => self.lines(shown.as_deref(), run),
                false => {
                    let mut run = run.to_vec();
                    run.sort_by(|a, b| (&a.at, &a.hand).cmp(&(&b.at, &b.hand)));
                    self.inside(keys, shown.as_deref(), &run)
                }
            };
        }
        shown
    }

    /// A text with the edits of the whole of it, `run`, the earliest first, each hand's lines over
    /// it.
    fn lines(&mut self, text: Option<&str>, run: &[&Edit]) -> Option<String> {
        let Some(text) = text else {
            // A change to what was there has nothing to change.
            run.iter().for_each(|edit| self.wait(edit, "which the game no longer has"));
            return None;
        };
        let rows = self.path.ends_with(".toml");
        let own = |edit: &Edit| match &edit.to {
            To::Text { base, text, .. } => (base.clone(), text.clone()),
            _ => (None, text.to_owned()),
        };
        // Those made of this very text go on it together; then each made of another (a landing has
        // changed it since, or its hand had others' lines before it) goes on what shows by then.
        let of_this = run.iter().take_while(|edit| own(edit).0.is_none_or(|base| base == text)).count();
        let sides: Vec<String> = run[..of_this].iter().map(|edit| own(edit).1).collect();
        let (mut shown, under) =
            merge::weave(text, &sides.iter().map(String::as_str).collect::<Vec<_>>(), rows);
        // Of a scene or a project file `under` says it all: a value is one hand's.
        let mut gone: Vec<(usize, usize)> = under.into_iter().filter(|_| !rows).collect();
        for (at, edit) in run.iter().enumerate().skip(of_this) {
            let (base, now) = own(edit);
            shown = merge::weave(base.as_deref().unwrap_or(text), &[&shown, &now], rows).0;
            for (before, edit) in run[..at].iter().enumerate().filter(|_| !rows) {
                let (base, now) = own(edit);
                let there = merge::holds(&shown, base.as_deref().unwrap_or(text), &now);
                if !there && !gone.iter().any(|(side, _)| *side == before) {
                    gone.push((before, at));
                }
            }
        }
        for (side, over) in gone {
            self.wait(
                run[side],
                &format!("in lines {} changed too, later: that change shows", run[over].hand),
            );
        }
        Some(shown)
    }

    /// A text with the edits of its pieces, `edits`, by their places.
    fn inside(&mut self, keys: &[String], text: Option<&str>, edits: &[&Edit]) -> Option<String> {
        let Some(level) = text.and_then(|text| split(self.path, keys, text)) else {
            let why = match text {
                Some(_) => "which the game's file no longer has by itself",
                None => "which the game no longer has",
            };
            edits.iter().for_each(|edit| self.wait(edit, why));
            return text.map(str::to_owned);
        };
        let depth = keys.len();
        let mut now: HashMap<&str, Option<String>> = HashMap::new();
        let mut new = Vec::new();
        for of_one in edits.chunk_by(|a, b| a.at.keys[depth] == b.at.keys[depth]) {
            let key = of_one[0].at.keys[depth].as_str();
            let own = level.find(key).map(|piece| piece.text);
            let shown = self.place(&of_one[0].at.keys[..=depth], own, of_one);
            if own.is_some() {
                now.insert(key, shown);
                continue;
            }
            // New ones are in the order they were first put there.
            let put = of_one.iter().filter_map(|edit| match &edit.to {
                To::Text { after: Some(after), .. } if edit.at.keys.len() == depth + 1 => {
                    Some((edit.first, edit.hand.as_str(), after.as_str()))
                }
                _ => None,
            });
            new.extend(put.min().zip(shown).map(|(put, text)| (put, key, text)));
        }
        new.sort();
        let new: Vec<New> =
            new.iter().map(|((.., after), key, text)| New { key, after, text: text.as_str() }).collect();
        Some(level.with(&now, &new))
    }

    /// A file that is no text on some side: one hand's whole, the latest's.
    fn whole(&mut self, game: Option<&[u8]>, edits: &[&Edit]) -> Option<Vec<u8>> {
        let mut shown = game.map(<[u8]>::to_vec);
        for edit in self.standing(&[], edits)? {
            match &edit.to {
                To::Bytes(bytes) => shown = Some(bytes.clone()),
                To::Text { text, .. } if edit.at.keys.is_empty() => shown = Some(text.clone().into_bytes()),
                _ => self.wait(edit, "which the game's file no longer has by itself"),
            }
        }
        shown
    }

    fn wait(&mut self, edit: &Edit, why: &str) {
        self.waits.push(Waits {
            hand: edit.hand.clone(),
            path: self.path.to_owned(),
            why: format!("its change to {}, {why}", said(&edit.at)),
        });
    }
}
