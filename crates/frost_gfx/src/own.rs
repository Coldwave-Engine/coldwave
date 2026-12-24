//! A game's own names in a module with the engine's. A material's or an effect's text stands in
//! one module with ours, where a name is one thing: a game's `struct Lamps` drew until we had one
//! too, and a helper it calls `mix` would be the `mix` our own text calls. So each name a game's
//! text declares at its top that is a word of ours has [`MARK`] after it in the module, wherever
//! the text means it. What a game declares is its own, and what the engine offers by name
//! (`thing`, `clock()`) is read by a game that declares nothing of that name. No line moves, a
//! text that meets no word of ours is in the module as it was written, and a refusal is told with
//! the names as the maker wrote them ([`crate::stage::wrong`]).

use crate::words::{words, Word};

/// What a name of a game's that ours has too ends with in the module. The page's side takes it
/// out of a browser's message as well (`browser_module.h`).
pub(crate) const MARK: &str = "_ofgame";

/// The names `texts`, a game's in one module, declare that are words of `ours`, the rest of it,
/// but for those `called`: the functions of the game's that ours calls.
pub(crate) fn met<'a>(texts: &[&'a str], called: &[&str], ours: &str) -> Vec<&'a str> {
    let named = |text: &&'a str| {
        let words = words(text);
        declared(&words).into_iter().map(|(_, name)| words[name].text).collect::<Vec<_>>()
    };
    let mut names: Vec<&str> = texts.iter().flat_map(named).collect();
    names.retain(|name| !called.contains(name));
    if names.is_empty() {
        return names;
    }
    // By its first letter and its length a word of ours is none of them, all but a few: a module
    // has tens of thousands.
    let long = |word: &[u8]| 1u32 << word.len().min(31);
    let mut like = [0u32; 256];
    for name in &names {
        like[usize::from(name.as_bytes()[0])] |= long(name.as_bytes());
    }
    let mut met = Vec::new();
    for word in ours.as_bytes().split(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_') {
        if word.first().is_some_and(|first| like[usize::from(*first)] & long(word) != 0) {
            let same = names.iter().position(|name| name.as_bytes() == word);
            met.extend(same.map(|at| names.swap_remove(at)));
        }
    }
    met
}

/// `text` as it stands in a module where ours has the names `met` too.
pub(crate) fn marked(text: &str, met: &[&str]) -> String {
    if met.is_empty() {
        return text.to_owned();
    }
    renamed(text, |name| met.contains(&name).then(|| [name, MARK].concat()))
}

/// `text` with what `to` gives for a name in its place, wherever the text means one declared at
/// the top of its module.
pub(crate) fn renamed(text: &str, to: impl Fn(&str) -> Option<String>) -> String {
    let words = words(text);
    let (mut out, mut from) = (String::with_capacity(text.len() * 5 / 4), 0);
    for (word, _) in words.iter().zip(meant(&words)).filter(|(_, meant)| *meant) {
        if let Some(name) = to(word.text) {
            out = out + &text[from..word.at] + &name;
            from = word.at + word.text.len();
        }
    }
    out + &text[from..]
}

/// What is declared at the top of the text `words` are of: the word that says what it is, and
/// the one that is its name.
pub(crate) fn declared(words: &[Word<'_>]) -> Vec<(usize, usize)> {
    let (mut found, mut deep) = (Vec::new(), 0);
    for (at, word) in words.iter().enumerate() {
        match word.text {
            "{" => deep += 1,
            "}" => deep -= 1,
            "fn" | "struct" | "const" | "override" | "alias" | "var" if deep == 0 => {
                let mut after = at + 1..words.len();
                // `var<private> name`.
                if words.get(at + 1).is_some_and(|word| word.text == "<") {
                    after.find(|at| words[*at].text == ">");
                }
                found.extend(after.next().map(|name| (at, name)));
            }
            _ => {}
        }
    }
    found
}

/// Which of `words` can mean a name declared at the top: none after a `.` or an `@`, no field
/// where its struct says it, and none of the language's own lists (`@builtin(position)`,
/// `var<private>`, `diagnostic(off, derivative_uniformity);`).
fn meant(words: &[Word<'_>]) -> Vec<bool> {
    let text = |at: usize| words.get(at).map_or("", |word| word.text);
    // The sign the list gone through ends at, and whether a struct's fields are.
    let (mut list, mut fields) = ("", false);
    let mut one = |at: usize| {
        let (before, this) = (at.checked_sub(1).map_or("", text), text(at));
        if !list.is_empty() {
            list = if this == list { "" } else { list };
            return false;
        }
        match (before, this) {
            ("@", "builtin" | "interpolate" | "diagnostic") => list = ")",
            ("var", "<") => list = ">",
            (_, "enable" | "requires" | "diagnostic") => list = ";",
            (_, "struct") => fields = true,
            (_, "}") => fields = false,
            _ => {}
        }
        !matches!(before, "@" | ".") && !(fields && text(at + 1) == ":")
    };
    (0..words.len()).map(&mut one).collect()
}

#[cfg(test)]
#[path = "own_tests.rs"]
pub(crate) mod tests;
