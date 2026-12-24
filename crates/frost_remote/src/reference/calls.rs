//! One entry per script call, made from what is declared already: the reference
//! tables' rows (held to the running script by `frost_script/tests/table.rs`), Luau's
//! types, the C# library's signatures and the parity table (`forms.rs`), and the
//! examples a test runs. Every entry has the same parts in the same order.
use super::entries::Entry;
use super::forms::{self, Signature, Typed};

/// The most an entry may be, by `tokens`: one screen. Proposed for `budgets.toml` as
/// `api.script_reference_entry_tokens`, which is the maintainers' to set; until then the test
/// below holds it. Measured when written: 89 entries, median 236, five between 400 and 500
/// (`events` and four of the physics questions, which have a 2D and a 3D form each).
#[cfg(test)]
const ENTRY_TOKENS: usize = 500;

/// What no table and no type says in a sentence: Luau's own, and what a script defines.
const SAID: &[(&str, &str)] = &[
    (
        "on_scene",
        "Defined by the script. Called with the scene's name when a scene starts, its entities in place.",
    ),
    (
        "math.pow",
        "A power the same bits on every machine: use it where the exponent is not a written 2, 3 or 0.5.",
    ),
    ("math.roundeven", "The nearest whole number, halves to the even one."),
    ("bit32.mul", "The product of two 32-bit words, wrapped as C wraps it."),
];

/// Whether `name` is a call with an entry of its own: every call has an example.
pub(super) fn is_call(name: &str) -> bool {
    super::examples().any(|(call, _)| call == name)
}

/// The name of a form: `sound.play` of `sound.play("hit.wav")`, `step` of `function step(dt)`.
fn named(form: &str) -> &str {
    form.trim_start_matches("function ").split('(').next().unwrap_or(form)
}

/// The first sentence of `text`, and what follows it.
pub(super) fn sentence(text: &str) -> (String, &str) {
    let text = text.trim();
    let mut end = text.len();
    for (at, _) in text.match_indices(". ") {
        let next = text[at + 2..].chars().next();
        // Too short to say what the call does: "Defined by the script."
        let short = text[..at].split_whitespace().count() < 4 || &text[..at] == "Defined by the script";
        if !short && next.is_some_and(|c| c.is_uppercase() || c == '`') {
            end = at + 1;
            break;
        }
    }
    let mut first = text[..end].trim_end_matches(['.', ';', ':']).to_owned();
    first.push('.');
    (first, text[end..].trim())
}

/// A call's rows of the reference tables: its forms, what the first row says, what the
/// others add, and whether a row is shared with another call.
struct Rows {
    forms: Vec<String>,
    does: Vec<String>,
    shared: bool,
    /// The pages of other tables that have rows for it: `events` in the physics table.
    elsewhere: Vec<&'static str>,
}

fn rows(name: &str, entries: &[Entry]) -> Rows {
    let mut rows = Rows { forms: Vec::new(), does: Vec::new(), shared: false, elsewhere: Vec::new() };
    let mut page = None;
    let call = |e: &&Entry| {
        e.fence.is_none()
            && e.text.starts_with("| `")
            && e.text.lines().next().is_some_and(|line| line.split('|').count() < 7)
            && e.names.iter().any(|n| n == name)
    };
    for entry in entries.iter().filter(call) {
        if *page.get_or_insert(entry.page) != entry.page {
            if !rows.elsewhere.contains(&entry.page) {
                rows.elsewhere.push(entry.page);
            }
            continue;
        }
        let line = entry.text.lines().next().unwrap_or_default().trim();
        let Some((cell, does)) = line.trim_start_matches("| ").split_once(" | ") else { continue };
        let forms: Vec<&str> = cell.split('`').skip(1).step_by(2).collect();
        rows.shared |= forms.iter().any(|form| named(form) != name);
        rows.forms.extend(forms.iter().filter(|form| named(form) == name).map(|form| (*form).to_owned()));
        rows.does.push(does.trim_end_matches('|').trim().replace("\\|", "|"));
    }
    rows
}

/// Everything an entry says, before it is written out.
struct Call {
    said: String,
    more: Vec<String>,
    forms: Vec<String>,
    typed: Typed,
    csharp: Option<&'static str>,
    signatures: Vec<Signature>,
    elsewhere: Vec<&'static str>,
}

fn call(name: &str, entries: &[Entry]) -> Call {
    let rows = rows(name, entries);
    let typed = forms::typed(name).unwrap_or_default();
    let fallback = SAID.iter().find(|(call, _)| *call == name).map(|(_, said)| *said);
    // A row shared with another call, or one that leans on the row above it, does not
    // say this call in a sentence: its type's comment does.
    let leans = |does: &&String| rows.shared || does.starts_with("The same");
    let own = rows.does.first().filter(|does| !leans(does) || typed.comment.is_empty());
    let (said, mut more) = match (own, fallback) {
        (Some(does), _) => {
            let (first, rest) = sentence(does);
            (first, vec![rest.to_owned()])
        }
        (None, _) if !typed.comment.is_empty() => {
            (sentence(&typed.comment).0, rows.does.first().cloned().into_iter().collect())
        }
        (None, said) => (said.unwrap_or_default().to_owned(), Vec::new()),
    };
    more.extend(rows.does.iter().skip(1).cloned());
    more.retain(|text| !text.is_empty());
    let csharp = forms::parity().find(|(luau, _)| *luau == name).map(|(_, csharp)| csharp);
    let mut signatures: Vec<Signature> = csharp
        .into_iter()
        .flat_map(|cell| cell.split('`').skip(1).step_by(2))
        .flat_map(forms::signatures)
        .collect();
    // A name or an order kept for one more release is shown only when it is all there is.
    if signatures.iter().any(|s| !s.obsolete) {
        signatures.retain(|s| !s.obsolete);
    }
    let forms = if rows.forms.is_empty() { vec![name.to_owned()] } else { rows.forms };
    Call { said, more, forms, typed, csharp, signatures, elsewhere: rows.elsewhere }
}

/// For a search: the one sentence of what a call does, and everything its own sources
/// say of it (its forms, its rows, its type's comment, its C# form) to match words in.
pub(super) fn summary(name: &str, entries: &[Entry]) -> (String, String) {
    let call = call(name, entries);
    let body = format!(
        "{}\n{}\n{}\n{}\n{}",
        call.said,
        call.forms.join("\n"),
        call.more.join("\n"),
        call.typed.comment,
        call.csharp.unwrap_or_default()
    );
    (call.said, body)
}

/// `` `name` 0 to 1 `` in what the sources say of a parameter: its range.
fn range(name: &str, texts: &[&str]) -> Option<String> {
    let number = |text: &str| {
        let end = text.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(text.len());
        let found = text[..end].trim_end_matches('.');
        (!found.is_empty() && found.chars().any(|c| c.is_ascii_digit())).then(|| found.to_owned())
    };
    let mark = format!("`{name}` ");
    texts.iter().find_map(|text| {
        text.match_indices(&mark).find_map(|(at, _)| {
            let rest = &text[at + mark.len()..];
            let least = number(rest)?;
            let most = number(rest[least.len()..].strip_prefix(" to ")?)?;
            Some(format!("{least} to {most}"))
        })
    })
}

/// The lines of an entry's parameters, from Luau's types, with each default the Luau
/// form or the C# signature writes and each range the sources say beside its name. An
/// `entity` and a -1 are how a form says there is none.
fn parameters(call: &Call) -> String {
    let Some((first, gives)) = call.typed.overloads.first() else { return String::new() };
    let written: Vec<(String, String)> = call
        .forms
        .iter()
        .flat_map(|form| form.split(['{', '}', ',']))
        .filter_map(|part| part.split_once(" = "))
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .collect();
    let docs: Vec<&str> = call
        .signatures
        .iter()
        .map(|s| s.doc.as_str())
        .chain(call.more.iter().map(String::as_str))
        .chain([call.typed.comment.as_str()])
        .collect();
    let default = |name: &str| {
        let csharp = call.signatures.iter().flat_map(|s| &s.defaults);
        written.iter().chain(csharp).find(|(key, _)| key == name).map(|(_, value)| value.clone())
    };
    let line = |indent: &str, name: &str, kind: &str| {
        let mut line = format!("{indent}- `{name}`: {}", kind.trim_end_matches('?'));
        if kind.ends_with('?') {
            line += ", optional";
        }
        if let Some(value) = default(name).filter(|value| value != "entity" && value != "-1") {
            line += &format!(", default {value}");
        }
        if let Some(range) = range(name, &docs) {
            line += &format!(", {range}");
        }
        line + "\n"
    };
    let mut lines: Vec<String> = Vec::new();
    for (name, kind) in first {
        match kind.strip_prefix("{ ").and_then(|k| k.trim_end_matches('?').strip_suffix(" }")) {
            Some(keys) if keys.contains(": ") => {
                let optional = if kind.ends_with('?') { ", optional" } else { "" };
                lines.push(format!("- `{name}`: table{optional}\n"));
                for (key, kind) in forms::top(keys, ',').into_iter().filter_map(|k| k.split_once(": ")) {
                    lines.push(line("  ", key, kind));
                }
            }
            _ => lines.push(line("", name, kind)),
        }
    }
    // Parameters in a row that are said alike are one line: `x`, `y`: number.
    let mut groups: Vec<(String, &str)> = Vec::new();
    for line in &lines {
        let (names, about) = line.split_once(": ").unwrap_or((line, ""));
        match groups.last_mut() {
            Some((known, same)) if *same == about && !names.starts_with(' ') && !known.starts_with(' ') => {
                *known += &format!(", {}", names.trim_start_matches("- "));
            }
            _ => groups.push((names.to_owned(), about)),
        }
    }
    let out: String = groups.iter().map(|(names, about)| format!("{names}: {about}")).collect();
    let mut text = String::new();
    if !out.is_empty() {
        text += &format!("Parameters:\n{out}");
    }
    let also: Vec<String> = call
        .typed
        .overloads
        .iter()
        .skip(1)
        .map(|(way, _)| {
            format!("`({})`", way.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", "))
        })
        .collect();
    if !also.is_empty() {
        text += &format!("Also taken: {}.\n", also.join(", "));
    }
    if !gives.is_empty() {
        text += &format!("Returns: `{gives}`.\n");
    }
    text
}

/// The error and warning codes `texts` name, in the order they come.
fn codes(texts: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for text in texts {
        for (at, _) in text.match_indices(['E', 'W']) {
            let code = text.get(at..at + 5).unwrap_or_default();
            let before = text[..at].chars().next_back().is_some_and(char::is_alphanumeric);
            let is_code = code.len() == 5 && code[1..].bytes().all(|b| b.is_ascii_digit()) && !before;
            if is_code && !found.iter().any(|known| known == code) {
                found.push(code.to_owned());
            }
        }
    }
    found
}

/// A call's entry: one sentence, its forms in Luau and in C# side by side, its
/// parameters, the errors its sources name, one example and where to read on.
pub(super) fn entry(name: &str, entries: &[Entry]) -> Option<String> {
    let (_, example, mark) = super::marked().find(|(call, _, _)| *call == name)?;
    let page = entries.iter().find(|e| e.names.iter().any(|n| n == name))?.page;
    let call = call(name, entries);
    let cell = |forms: &[String]| {
        forms.iter().map(|form| format!("`{}`", form.replace('|', "\\|"))).collect::<Vec<_>>().join("<br>")
    };
    let csharp = match call.csharp {
        Some(text) => text.to_owned(),
        None => "Luau's own: C# has `Maths` and its own operators (`frost reference csharp`)".to_owned(),
    };
    let mut out = format!("# {name}\n\n{}\n\n", call.said);
    out += &format!("| Luau | C# |\n| --- | --- |\n| {} | {csharp} |\n\n", cell(&call.forms));
    if !call.signatures.is_empty() {
        out += "```csharp\n";
        for signature in call.signatures.iter().take(3) {
            out += &format!("{}{}\n", signature.text, if signature.obsolete { " // obsolete" } else { "" });
        }
        if call.signatures.len() > 3 {
            out += &format!("// and {} more overloads\n", call.signatures.len() - 3);
        }
        out += "```\n\n";
    }
    let parameters = parameters(&call);
    if !parameters.is_empty() {
        out += &format!("{parameters}\n");
    } else if call.forms.iter().any(|form| form.contains('(') && !form.starts_with("function ")) {
        out += "Parameters: as the Luau form names them; `frost reference --types GAME.toml` types them for a game.\n\n";
    }
    for text in &call.more {
        out += &format!("{text}\n\n");
    }
    let mut texts: Vec<&str> = call.more.iter().map(String::as_str).collect();
    texts.extend([call.said.as_str(), call.typed.comment.as_str(), call.csharp.unwrap_or_default()]);
    let codes = codes(&texts);
    if !codes.is_empty() {
        out += &format!("Errors and warnings: {}.\n\n", codes.join(", "));
    }
    // A test plays every example for three steps in a fresh game that declares the names
    // it uses (a `hero`, a `jump` action, `hit.wav`); one it cannot play alone says why.
    let how = match mark {
        "" => String::new(),
        "3d" => " (a 3D game)".to_owned(),
        why => format!(" ({why})"),
    };
    out += &format!("Example{how}:\n\n```lua\n{example}\n```\n\n");
    let family = name.split_once('.').map(|(family, _)| family);
    let mut related: Vec<&str> = Vec::new();
    let mentioned = texts.iter().flat_map(|text| text.split('`').skip(1).step_by(2)).map(named);
    let siblings = super::examples()
        .map(|(call, _)| call)
        .filter(|call| family.is_some() && call.split_once('.').map(|(f, _)| f) == family);
    for other in mentioned.chain(siblings) {
        if other != name && is_call(other) && !related.contains(&other) && related.len() < 6 {
            related.push(other);
        }
    }
    out += &format!("See also: page `{page}` (`frost reference {page}`)");
    for page in &call.elsewhere {
        out += &format!(", page `{page}`");
    }
    if !related.is_empty() {
        out += &format!("; {}", related.iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", "));
    }
    out += ".\n";
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_the_first_one_and_never_a_stub() {
        assert_eq!(sentence("Plays a sound once. The table is optional").0, "Plays a sound once.");
        assert_eq!(sentence("Plays a sound once. The table is optional").1, "The table is optional");
        assert_eq!(
            sentence("Defined by the script. Called once per fixed step; `dt` is the step").0,
            "Defined by the script. Called once per fixed step; `dt` is the step."
        );
        assert_eq!(sentence("Reads one field").0, "Reads one field.");
    }

    #[test]
    fn codes_and_ranges_are_read_only_where_they_are_written() {
        assert_eq!(
            codes(&["`E0560`: over 4096; E0561, and E0560 again. NOTE0000 W0314"]),
            ["E0560", "E0561", "W0314"]
        );
        assert_eq!(
            range("pitch", &["`volume` 0 to 1, `pitch` 0.25 to 4, `vary` draws"]).unwrap(),
            "0.25 to 4"
        );
        assert_eq!(range("pan", &["`pan` is -1 to 1"]), None);
        assert_eq!(range("vary", &["`volume` 0 to 1, `pitch` 0.25 to 4, `vary` draws"]), None);
    }

    /// Every call has an entry with every part, the same parts in the same order, within
    /// the proposed budget. `cargo test -p frost_remote entries_are -- --nocapture` prints
    /// the distribution.
    #[test]
    fn entries_are_whole_uniform_and_within_the_proposed_budget() {
        let entries = crate::reference::entries();
        let mut counts: Vec<(usize, &str)> = Vec::new();
        for (name, _) in crate::reference::examples() {
            let text = entry(name, &entries).unwrap_or_else(|| panic!("{name} has no entry"));
            let parts = [
                format!("# {name}\n\n"),
                "| Luau | C# |\n".into(),
                "Example".into(),
                "```lua\n".into(),
                "See also: page `".into(),
            ];
            let mut at = 0;
            for part in &parts {
                at +=
                    text[at..].find(part.as_str()).unwrap_or_else(|| panic!("{name}: no {part:?} in order"));
            }
            let said = summary(name, &entries).0;
            assert!(said.len() > 12 && said.ends_with('.') && !said.contains('\n'), "{name}: {said:?}");
            assert!(text.lines().nth(2) == Some(said.as_str()), "{name}");
            counts.push((crate::reference::tokens(&text), name));
        }
        counts.sort();
        let total: usize = counts.iter().map(|(count, _)| count).sum();
        println!(
            "entries {}; tokens least {} median {} mean {} most {} ({})",
            counts.len(),
            counts[0].0,
            counts[counts.len() / 2].0,
            total / counts.len(),
            counts[counts.len() - 1].0,
            counts[counts.len() - 1].1
        );
        for (count, name) in &counts {
            println!("{count} {name}");
        }
        let over: Vec<_> = counts.iter().filter(|(count, _)| *count > ENTRY_TOKENS).collect();
        assert!(over.is_empty(), "over {ENTRY_TOKENS} tokens: {over:?}");
    }

    /// What is said here by hand is said nowhere else: a call with a row or a type has
    /// its sentence from there.
    #[test]
    fn nothing_is_said_by_hand_that_a_table_or_a_type_says() {
        let entries = crate::reference::entries();
        for (name, _) in SAID {
            assert!(is_call(name), "{name}");
            assert!(rows(name, &entries).does.is_empty() && forms::typed(name).is_none(), "{name}");
        }
    }

    /// Every call the parity table has is an entry, with its C# cell in it; an entry the
    /// table has no row for is Luau's own library.
    #[test]
    fn every_parity_row_is_the_csharp_side_of_an_entry() {
        let entries = crate::reference::entries();
        let mut rows = 0;
        for (luau, csharp) in forms::parity() {
            rows += 1;
            // `state` the call is read as the page of that name.
            let text =
                entry(luau, &entries).unwrap_or_else(|| panic!("{luau} has a parity row and no entry"));
            assert!(text.contains(&format!(" | {csharp} |\n")), "{luau}");
        }
        let alone: Vec<&str> = crate::reference::examples()
            .map(|(name, _)| name)
            .filter(|name| !forms::parity().any(|(luau, _)| luau == *name))
            .collect();
        assert_eq!(alone, ["math.pow"], "calls with an entry and no parity row");
        assert!(rows > 80);
    }
}
