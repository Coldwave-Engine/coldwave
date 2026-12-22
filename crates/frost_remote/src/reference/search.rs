//! Search that answers with summaries: each match is one line, its name, its page and
//! the one sentence that says what it is, ranked, the whole within the 4 KB an agent
//! reads of any answer. A call is matched in what its own entry is made from, so a word
//! finds the calls that are about it and not every call of a page that mentions it.
use super::{calls, entries, PAGES};
use std::collections::BTreeSet;

/// The most a search answers, in bytes: the protocol's rule for every core answer.
pub(super) const ANSWER: usize = 4096;

/// What a match is, in the order equal matches are listed: what a script calls first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Call,
    Page,
    Field,
    Command,
    Text,
}

/// How matches are ordered: the words a name has, what it is, the words its sentence has.
type Order = (i32, Kind, i32);

struct Candidate {
    name: String,
    page: &'static str,
    kind: Kind,
    /// The one sentence a match is listed with.
    said: String,
    /// Where its words are looked for.
    body: String,
}

/// The sentence a block of the reference is listed with: a component row's meaning, a
/// project example's first comment, else the block's first sentence without Markdown's
/// marks. Empty for a block that is a heading alone.
fn said_of(text: &str, fenced: bool) -> String {
    let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("```"));
    let plain = if fenced || text.trim_start().starts_with("```") {
        // Code is listed by its first comment, or with none by its first line alone.
        let comment = lines().find_map(|line| line.strip_prefix("# ").or(line.strip_prefix("-- ")));
        comment.or(lines().next()).unwrap_or_default().to_owned()
    } else if text.starts_with("| `") {
        let row = lines().next().unwrap_or_default().trim_end_matches('|').trim_end();
        row.rsplit(" | ").next().unwrap_or(row).to_owned()
    } else {
        lines().filter(|line| !line.starts_with('#')).collect::<Vec<_>>().join(" ")
    };
    let plain = plain.trim_start_matches(['-', ' ']).replace("**", "");
    if plain.is_empty() {
        return plain;
    }
    let said = calls::sentence(&plain).0;
    match said.char_indices().nth(200) {
        Some((end, _)) => format!("{}...", &said[..end]),
        None => said,
    }
}

fn candidates() -> Vec<Candidate> {
    let entries = entries();
    let mut all = Vec::new();
    // `state` the call is read as the page of that name, so it is listed as the page.
    for (name, _) in super::examples().filter(|(name, _)| !PAGES.iter().any(|(page, _)| page == name)) {
        let Some(page) = entries.iter().find(|e| e.names.iter().any(|n| n == name)).map(|e| e.page) else {
            continue;
        };
        let (said, body) = calls::summary(name, &entries);
        all.push(Candidate { name: name.to_owned(), page, kind: Kind::Call, said, body });
    }
    for (page, about) in PAGES {
        let body = match *page {
            "csharp" => include_str!("../../../../docs/csharp.md"),
            "csharp-flow" => include_str!("csharp-flow.md"),
            "export" => include_str!("export.md"),
            "protocol" => include_str!("protocol.md"),
            "words" => include_str!("words.md"),
            "optimize" => include_str!("optimize.md"),
            "playtest" => include_str!("playtest.md"),
            "ecs" => include_str!("ecs.md"),
            "shapes" => include_str!("shapes.md"),
            _ => "",
        };
        all.push(Candidate {
            name: (*page).to_owned(),
            page,
            kind: Kind::Page,
            said: (*about).to_owned(),
            body: format!("{about}\n{body}"),
        });
    }
    for entry in &entries {
        let own: Vec<&String> = entry.names.iter().filter(|name| !calls::is_call(name)).collect();
        let row = entry.fence.is_none() && entry.text.starts_with("| `");
        if own.is_empty() && !row {
            // What a page says of its calls in prose is found as the page.
            let about = PAGES.iter().find(|(page, _)| *page == entry.page).map_or("", |(_, about)| about);
            all.push(Candidate {
                name: entry.page.to_owned(),
                page: entry.page,
                kind: Kind::Page,
                said: about.to_owned(),
                body: entry.text.clone(),
            });
        }
        let said = said_of(&entry.text, entry.fence.is_some());
        for name in own.into_iter().filter(|_| !said.is_empty()) {
            let kind = if row { Kind::Field } else { Kind::Text };
            all.push(Candidate {
                name: name.clone(),
                page: entry.page,
                kind,
                said: said.clone(),
                body: entry.text.clone(),
            });
        }
    }
    for command in crate::catalogue::CATALOGUE {
        all.push(Candidate {
            name: format!("protocol.{}", command.name),
            page: "protocol",
            kind: Kind::Command,
            said: calls::sentence(command.summary).0,
            body: format!("{}\n{}", command.summary, command.about),
        });
    }
    all
}

/// Ranked matches, one line each: `name [page] sentence`. Entries that match every word
/// come first: an exact name, then the words a name has, then a call before a page
/// before a field before a command before other text, then the words its sentence has,
/// then by name. A word matches by
/// its stem too (`colliding` finds `collide`), and a name another engine has finds what
/// it is here (`Destroy` finds `despawn`). With no entry that has every word, those with
/// any are listed under a line that says so; with none at all, the line says so and
/// names the closest topics. Never empty for a query with a word in it, and never over
/// 4 KB: a last line says how many more there are. No clock, filesystem or game state
/// is read.
pub fn search(words: &str) -> String {
    let mut terms: Vec<String> = Vec::new();
    // Words that every text has ("change text at runtime") say nothing of what is asked.
    let asked: Vec<&str> = words
        .split_whitespace()
        .filter(|word| !SAYS_NOTHING.contains(&word.to_lowercase().as_str()))
        .collect();
    let asked = if asked.is_empty() { words.split_whitespace().collect() } else { asked };
    for word in &asked {
        terms.push(stem(&word.to_lowercase()));
        // A newcomer's word for what the reference calls otherwise.
        if let Some((_, here)) = SAID_HERE.iter().find(|(said, _)| *said == word.to_lowercase()) {
            terms.push((*here).to_owned());
        }
        if let Some(habit) = frost_core::meant::habit(word) {
            let here = habit.luau.trim_matches('`');
            terms.push(stem(&here.split_whitespace().next().unwrap_or(here).to_lowercase()));
        }
    }
    if terms.is_empty() {
        return String::new();
    }
    let query = words.to_lowercase();
    let candidates = candidates();
    // A habit's name and the name it stands for are one word asked: either will do.
    let wanted = asked.len();
    let listed = |all: bool, room: usize| {
        let mut results: Vec<(Order, &str, &str, &str)> = Vec::new();
        for candidate in &candidates {
            if let Some((score, said)) = rank(&query, &terms, (wanted, all), candidate) {
                let order = (-score, candidate.kind, -said);
                results.push((order, &candidate.name, candidate.page, &candidate.said));
            }
        }
        results.sort();
        let mut seen = BTreeSet::new();
        let lines: Vec<String> = results
            .into_iter()
            .filter(|(_, name, page, _)| seen.insert((*name, *page)))
            .map(|(_, name, page, said)| format!("{name} [{page}] {said}\n"))
            .collect();
        // Room is kept for the line that says how many were left out.
        let (mut out, mut shown) = (String::new(), 0);
        for line in &lines {
            if out.len() + line.len() > room - 80 {
                break;
            }
            out += line;
            shown += 1;
        }
        if shown < lines.len() {
            out += &format!("And {} more: add a word, or read a page named above.\n", lines.len() - shown);
        }
        out
    };
    let every = listed(true, ANSWER);
    if !every.is_empty() {
        return every;
    }
    let first = format!("No entry has every word of \"{words}\"; these have some of them:\n");
    let some = listed(false, ANSWER.saturating_sub(first.len()).max(200));
    if !some.is_empty() {
        return first + &some;
    }
    let mut topics: Vec<(usize, &str)> = PAGES
        .iter()
        .map(|(page, _)| (*page, page.to_lowercase()))
        .map(|(page, lower)| {
            (terms.iter().map(|term| frost_core::meant::distance(term, &lower)).min().unwrap_or(0), page)
        })
        .collect();
    topics.sort();
    let closest: Vec<&str> = topics.into_iter().take(5).map(|(_, page)| page).collect();
    format!(
        "Nothing matches \"{words}\". The closest topics: {}. Read one with `frost reference TOPIC`; `frost reference` lists them all.\n",
        closest.join(", ")
    )
}

/// A plain word a newcomer asks with, and the word the reference uses for it.
const SAID_HERE: [(&str, &str); 7] = [
    ("runtime", "script"),
    ("level", "scene"),
    ("levels", "scene"),
    ("progress", "save"),
    ("touch", "contact"),
    ("touching", "contact"),
    ("touches", "contact"),
];

/// Words a question is written with that every entry has: left out of what is matched,
/// unless they are all that was asked.
const SAYS_NOTHING: [&str; 22] = [
    "a", "an", "the", "to", "at", "in", "on", "of", "for", "by", "with", "and", "or", "is", "it", "how",
    "do", "i", "my", "can", "what", "when",
];

/// A word without the ending that varies with its use: `colliding`, `collides` and
/// `collided` all come to `collid`, which `collide` contains.
fn stem(word: &str) -> String {
    for ending in ["ing", "ies", "es", "ed", "s"] {
        if let Some(stem) = word.strip_suffix(ending) {
            if stem.chars().count() >= 4 {
                return stem.to_owned();
            }
        }
    }
    word.to_owned()
}

/// How well a candidate matches every one of `terms` (`all`), or any: how many of them
/// its name has (an exact name most of all), and for ties how many the sentence it is
/// listed with has. `wanted` is how many words were asked. `None` for no match.
fn rank(
    query: &str,
    terms: &[String],
    (wanted, all): (usize, bool),
    candidate: &Candidate,
) -> Option<(i32, i32)> {
    let lower = candidate.name.to_lowercase();
    let body = candidate.body.to_lowercase();
    let said = candidate.said.to_lowercase();
    let hit = |term: &&String| lower.contains(term.as_str()) || body.contains(term.as_str());
    let matched = terms.iter().filter(hit).count();
    if matched == 0 || (all && matched < wanted) {
        return None;
    }
    let named = terms.iter().filter(|t| lower.contains(t.as_str())).count() as i32;
    let in_said = terms.iter().filter(|t| said.contains(t.as_str())).count() as i32;
    // The name first, then the sentence it is listed with, then the block's first line: a
    // page that mentions every word somewhere ranks under one whose own sentence says them.
    // Then a block's own first line, its heading or bold lead (`**What is deterministic.**`).
    let lead = body.lines().find(|line| !line.trim().is_empty()).unwrap_or_default();
    let in_lead = terms.iter().filter(|t| lead.contains(t.as_str())).count() as i32;
    let score = match lower == query {
        true => 1000,
        // The sentence and the lead rank only what its name does not: a name ranks first.
        false if named > 0 => named * 10 + if all { 0 } else { matched as i32 },
        false => in_said * 3 + in_lead * 2 + if all { 0 } else { matched as i32 },
    };
    Some((score, in_said))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A newcomer's question finds what it asks: its little words do not match every
    /// page, a plain word finds the reference's own, and a component reads by its name.
    #[test]
    fn a_question_in_plain_words_finds_the_entry_it_asks_for() {
        let first = |query: &str| search(query).lines().next().unwrap_or_default().to_owned();
        assert!(
            first("change text at runtime").starts_with("scripts [scripts]"),
            "{}",
            search("change text at runtime")
        );
        assert!(first("save progress").starts_with("save."), "{}", search("save progress"));
        assert!(
            search("second level").lines().take(3).any(|line| line.starts_with("scene.load ")),
            "{}",
            search("second level")
        );
        assert!(
            search("deterministic").lines().take(3).any(|line| line.starts_with("state [state]")),
            "{}",
            search("deterministic")
        );
        let spin = crate::reference::read("Spin").expect("a built-in component reads by its name");
        assert!(
            spin.starts_with("# Spin\n\nPage: animation\n") && spin.contains("| `Spin` | `rate` |"),
            "{spin}"
        );
    }

    #[test]
    fn a_match_is_listed_with_the_one_sentence_of_what_it_is() {
        let found = search("sound");
        let lines: Vec<&str> = found.lines().collect();
        assert_eq!(lines[0], "sound [sound] Use when playing a sound on hit, adding music, setting volume, fading or positioning audio, or buzzing a phone (haptics).");
        assert!(lines.contains(&"sound.play [sound] Plays a sound once."), "{found}");
        // A call is found by its own words, not by its page's.
        assert!(!search("camera follow").contains("music.pause"));
        // A call comes before the protocol's command of the same name.
        let save = search("save");
        assert!(save.find("save.set [state]").unwrap() < save.find("protocol.save.set").unwrap(), "{save}");
        // No line is a heading, a fence or a table's bare row.
        for query in ["sound", "camera", "jump", "collide", "save", "font", "player", "the"] {
            let found = search(query);
            assert!(found.len() <= ANSWER, "{query}: {} bytes", found.len());
            for line in found.lines().filter(|line| !line.starts_with("And ")) {
                let said = line.split_once("] ").map(|(_, said)| said).unwrap_or_default();
                assert!(
                    said.len() > 8 && !said.starts_with(['#', '|']) && !said.starts_with("```"),
                    "{query}: {line}"
                );
            }
        }
        // A search with many matches says how many it left out.
        let many = search("the");
        assert!(many.lines().last().unwrap().starts_with("And ") && many.len() <= ANSWER, "{many}");
        assert_eq!(
            said_of("| `Rect` | `w` | number | 1 | How wide it is drawn. More |\n", false),
            "How wide it is drawn."
        );
        assert_eq!(said_of("### Sound\n", false), "");
        assert_eq!(
            said_of("- **Camera.** With no `Camera` the world and the frame are the same: more.\n", false),
            "Camera. With no `Camera` the world and the frame are the same: more."
        );
        assert_eq!(
            said_of("[input.keys]\n# Which keys drive which action.\njump = [\"Space\"]\n", true),
            "Which keys drive which action."
        );
    }
}
