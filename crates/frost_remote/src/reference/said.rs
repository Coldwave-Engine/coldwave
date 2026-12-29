//! A word the reference says in prose and in no table: a component of a list (`Fur`), one of its
//! fields (`Fur.wet`), a key of the project file or an effect (`ao`, `window`, `aces`). Found by
//! the passages that open with it, so what is written once in the reference is all there is.
use super::entries::Entry;

/// Where one passage of an entry begins and ends, and the word it opens with.
struct Passage<'a> {
    word: &'a str,
    text: &'a str,
}

/// A word at the start of `text`: letters, digits and `_`.
fn word(text: &str) -> &str {
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_'));
    &text[..end.unwrap_or(text.len())]
}

/// The word a line of the project example opens a passage with: a table (`[render]`), a key
/// (`msaa = 4`, commented out or not), a key said in a comment (`` `ao = { ... }` ``) or an
/// effect there (`"aces": `).
fn opens(line: &str) -> Option<&str> {
    let line = line.trim_start().trim_start_matches("# ");
    if let Some(table) = line.strip_prefix('[') {
        let named = word(table);
        return table[named.len()..].starts_with([']', '.']).then_some(named).filter(|name| !name.is_empty());
    }
    if let Some(effect) = line.strip_prefix('"') {
        let named = word(effect);
        return effect[named.len()..].starts_with("\":").then_some(named);
    }
    let line = line.trim_start_matches('`');
    let named = word(line);
    (!named.is_empty() && line[named.len()..].trim_start_matches(' ').starts_with("= ")).then_some(named)
}

/// The passages of an entry: a block of prose is one, opening with the first word it writes as
/// code; the project example is one for each word its lines open with.
fn passages(entry: &Entry) -> Vec<Passage<'_>> {
    let text = entry.text.as_str();
    if entry.fence.is_none() {
        let word = text.split('`').nth(1).map(word).unwrap_or_default();
        return vec![Passage { word, text }];
    }
    let mut found: Vec<(usize, &str)> = vec![(0, "")];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        found.extend(opens(line).map(|word| (at, word)));
        at += line.len();
    }
    let ends = found.iter().skip(1).map(|(at, _)| *at).chain([text.len()]);
    found.iter().zip(ends).map(|((at, word), end)| Passage { word, text: &text[*at..end] }).collect()
}

/// Whether `text` writes `name` as code: in backquotes or quotes, as a key or a table
/// (`[input.touch]`) there, as one of the keys such a part is written with, or `p3` as one of
/// `p0..p7`.
fn writes(text: &str, name: &str) -> bool {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if stem.len() < name.len() && &name[stem.len()..] != "0" && text.contains(&format!("{stem}0..")) {
        return true;
    }
    // Or as one of the keys of `Look = { normal, focus }`.
    let mut listed = text.split('`').skip(1).step_by(2).filter_map(|code| code.split_once("= {"));
    if listed.any(|(_, keys)| keys.split([',', '}']).any(|key| key.trim() == name)) {
        return true;
    }
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = &text[at + name.len()..];
        let ends = !after.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        let table = before == Some('.') && after.starts_with(']');
        ends && (table || matches!(before, Some('`' | '"')) || after.trim_start().starts_with("= "))
    })
}

/// What the reference says of `name`, with the page it is on: the passages that open with it (a
/// field's: with its component, and write the field), or with none the first that writes it.
/// `None` for a word it never writes as code.
pub(super) fn said(name: &str, entries: &[Entry]) -> Option<String> {
    let (part, field) = name.split_once('.').map_or((name, None), |(part, field)| (part, Some(field)));
    if part.is_empty() || word(part) != part {
        return None;
    }
    let all: Vec<(&Entry, Passage<'_>)> =
        entries.iter().flat_map(|entry| passages(entry).into_iter().map(move |one| (entry, one))).collect();
    let mut found: Vec<_> = all.iter().filter(|(_, one)| one.word == part).collect();
    if let Some(field) = field {
        found.retain(|(_, one)| writes(one.text, field));
    }
    if found.is_empty() {
        let of = |one: &Passage| one.text.contains(part) && writes(one.text, field.unwrap_or(part));
        let whole = all.iter().find(|(_, one)| field.is_some() && writes(one.text, name));
        found = whole.or_else(|| all.iter().find(|(_, one)| of(one))).into_iter().collect();
    }
    let page = found.first()?.0.page;
    let mut out = format!("# {name}\n\nPage: {page}\n\n");
    for (entry, one) in found {
        let text = one.text.trim();
        match &entry.fence {
            Some(language) => out += &format!("```{language}\n{text}\n```\n\n"),
            None => out += &format!("{text}\n\n"),
        }
    }
    Some(out)
}
