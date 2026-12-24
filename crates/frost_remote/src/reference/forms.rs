//! What a call looks like in each language, read from the declarations themselves: the
//! C# library's own signatures (`frost_script/dotnet/lib`), Luau's types
//! (`frost_script/types.d.luau`) and the table that pairs the two, which
//! `frost_script/tests/csharp_parity.rs` holds to both sides. Nothing here is written
//! a second time, so an entry cannot say a form its language does not have.

const TYPES: &str = include_str!("../../../frost_script/types.d.luau");

/// The classes of the C# script API, as the parity test lists them, and `Ground`.
const CLASSES: &[(&str, &str)] = &[
    ("World", include_str!("../../../frost_script/dotnet/lib/World.cs")),
    ("Screen", include_str!("../../../frost_script/dotnet/lib/World.cs")),
    ("Input", include_str!("../../../frost_script/dotnet/lib/Input.cs")),
    ("Events", include_str!("../../../frost_script/dotnet/lib/Events.cs")),
    ("Sound", include_str!("../../../frost_script/dotnet/lib/Sound.cs")),
    ("Haptic", include_str!("../../../frost_script/dotnet/lib/Sound.cs")),
    ("Net", include_str!("../../../frost_script/dotnet/lib/Net.cs")),
    ("Music", include_str!("../../../frost_script/dotnet/lib/Music.cs")),
    ("Scene", include_str!("../../../frost_script/dotnet/lib/Scene.cs")),
    ("Frame", include_str!("../../../frost_script/dotnet/lib/Frame.cs")),
    ("Tuning", include_str!("../../../frost_script/dotnet/lib/Tuning.cs")),
    ("Quat", include_str!("../../../frost_script/dotnet/lib/Quat.cs")),
    ("Ui", include_str!("../../../frost_script/dotnet/lib/Ui.cs")),
    ("Physics", include_str!("../../../frost_script/dotnet/lib/Physics.cs")),
    ("Save", include_str!("../../../frost_script/dotnet/lib/Save.cs")),
    ("Data", include_str!("../../../frost_script/dotnet/lib/Data.cs")),
    ("Nav", include_str!("../../../frost_script/dotnet/lib/Nav.cs")),
    ("Mesh", include_str!("../../../frost_script/dotnet/lib/Mesh.cs")),
    ("Ground", include_str!("../../../frost_script/dotnet/lib/Ground.cs")),
];

/// The parity table's rows: Luau's call, and its C# form or the reason it has none.
pub(super) fn parity() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../../../frost_script/parity.tsv").lines().filter_map(|line| line.split_once('\t'))
}

/// The whole table, as `frost reference csharp.calls` prints it.
pub(super) fn parity_table() -> String {
    let mut out = String::from(
        "# csharp.calls\n\nWhat a C# script writes for each Luau call. A call's entry \
         (`frost reference NAME`) has the signature, parameters and an example.\n\n\
         | Luau | C# |\n| --- | --- |\n",
    );
    for (luau, csharp) in parity() {
        out += &format!("| `{luau}` | {csharp} |\n");
    }
    out
}

/// `text` cut at each `mark` that is inside no bracket.
pub(super) fn top(text: &str, mark: char) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (0i32, 0, Vec::new());
    for (at, character) in text.char_indices() {
        match character {
            '(' | '{' | '[' | '<' => depth += 1,
            // The `>` of `->` and `=>` closes nothing.
            '>' if text[..at].ends_with(['-', '=']) => (),
            ')' | '}' | ']' | '>' => depth -= 1,
            _ if character == mark && depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + mark.len_utf8();
            }
            _ => (),
        }
    }
    if !text[start..].trim().is_empty() {
        parts.push(text[start..].trim());
    }
    parts
}

/// Where the bracket that opens at `open` closes.
fn close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (at, character) in text[open..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + at);
                }
            }
            _ => (),
        }
    }
    None
}

/// One overload of a C# method, as the library declares it.
pub(super) struct Signature {
    /// `void Sound.Play(string name, double volume = 1)`: what a script writes, without
    /// the parameters the compiler fills in (the caller's line).
    pub text: String,
    /// Its `///` comment, as one line.
    pub doc: String,
    /// A name or an order kept for one more release.
    pub obsolete: bool,
    /// Each parameter that has a default: its name and the default.
    pub defaults: Vec<(String, String)>,
}

/// Every overload of `Class.Method` in the C# library; empty for a word that is none.
pub(super) fn signatures(word: &str) -> Vec<Signature> {
    let Some((class, method)) = word.split_once('.') else { return Vec::new() };
    let Some((_, source)) = CLASSES.iter().find(|(name, _)| *name == class) else { return Vec::new() };
    let Some(body) = source.split(&format!("public static unsafe class {class}\n")).nth(1) else {
        return Vec::new();
    };
    let body = body.split("\n    }\n").next().unwrap_or_default();
    let lines: Vec<&str> = body.lines().map(str::trim).collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(declared) = line.strip_prefix("public static ") else { continue };
        // The name declared, not a call in a body written after `=>`.
        let head = declared.split(" => ").next().unwrap_or(declared);
        let Some(named) = head.find(&format!(" {method}(")) else { continue };
        let open = named + method.len() + 1;
        let mut whole = declared.to_owned();
        let mut next = at + 1;
        while close(&whole, open).is_none() && next < lines.len() {
            whole.push(' ');
            whole.push_str(lines[next]);
            next += 1;
        }
        let Some(end) = close(&whole, open) else { continue };
        let written: Vec<&str> =
            top(&whole[open + 1..end], ',').into_iter().filter(|part| !part.starts_with('[')).collect();
        let defaults = written
            .iter()
            .filter_map(|part| part.split_once(" = "))
            .filter(|(_, value)| !["null", "default", "\"\"", "All"].contains(value))
            .filter_map(|(left, value)| Some((left.rsplit(' ').next()?.to_owned(), (*value).to_owned())))
            .collect();
        let above = || lines[..at].iter().rev().take_while(|s| s.starts_with("///") || s.starts_with('['));
        let mut doc: Vec<&str> = above().filter_map(|s| s.strip_prefix("///")).map(str::trim).collect();
        doc.reverse();
        found.push(Signature {
            text: format!("{} {class}.{method}({})", &whole[..named], written.join(", ")),
            doc: doc.join(" "),
            obsolete: above().any(|s| s.contains("Obsolete")),
            defaults,
        });
    }
    found
}

/// A call as Luau's types declare it.
#[derive(Default)]
pub(super) struct Typed {
    /// The `---` comment above it, as one line.
    pub comment: String,
    /// Each way to call it: its parameters, as `(name, type)`, and what it gives.
    /// Empty for a value (`state`, `tuning`).
    pub overloads: Vec<(Vec<(String, String)>, String)>,
}

/// One way to call it, out of `(a: T, b: U) -> R` or `(a: T): R`.
fn overload(text: &str) -> Option<(Vec<(String, String)>, String)> {
    let text = text.trim();
    let end = close(text, 0)?;
    let parameters = top(&text[1..end], ',')
        .into_iter()
        .filter_map(|part| part.split_once(": "))
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect();
    let gives = text[end + 1..].trim().trim_start_matches("->").trim_start_matches(':').trim();
    Some((parameters, if gives == "()" { String::new() } else { gives.to_owned() }))
}

/// `name` as the types file declares it: a function, a table's member or a value.
pub(super) fn typed(name: &str) -> Option<Typed> {
    let (table, member) = match name.split_once('.') {
        Some((table, member)) => (Some(table), member),
        None => (None, name),
    };
    let mut comment: Vec<&str> = Vec::new();
    let mut inside: Option<&str> = None;
    let mut lines = TYPES.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(said) = line.trim_start().strip_prefix("--- ") {
            comment.push(said.trim());
            continue;
        }
        let said = std::mem::take(&mut comment).join(" ");
        if line == "}" {
            inside = None;
        } else if let Some(opened) = line.strip_prefix("declare ").and_then(|s| s.strip_suffix(": {")) {
            inside = Some(opened);
        } else if inside.is_some() && inside == table {
            let Some(mut declared) = line.strip_prefix("    ").and_then(|s| s.strip_prefix(member)) else {
                continue;
            };
            let Some(first) = declared.strip_prefix(": ") else { continue };
            let mut whole = first.to_owned();
            while lines.peek().is_some_and(|next| next.starts_with("        ")) {
                whole.push(' ');
                whole.push_str(lines.next().unwrap_or_default().trim());
            }
            declared = whole.trim_end_matches(',');
            let ways = if declared.starts_with("((") {
                let each = top(declared, '&').into_iter();
                each.filter_map(|way| overload(&way[1..way.len() - 1])).collect()
            } else {
                overload(declared).into_iter().collect()
            };
            return Some(Typed { comment: said, overloads: ways });
        } else if table.is_none() && inside.is_none() {
            if let Some(rest) = line.strip_prefix(&format!("declare function {name}(")) {
                return Some(Typed {
                    comment: said,
                    overloads: overload(&format!("({rest}")).into_iter().collect(),
                });
            }
            if line.starts_with(&format!("declare {name}: ")) {
                return Some(Typed { comment: said, overloads: Vec::new() });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_csharp_signature_is_the_library_s_own_without_what_the_compiler_fills_in() {
        let play = signatures("Sound.Play");
        assert_eq!(play.len(), 1);
        assert_eq!(
            play[0].text,
            "void Sound.Play(string name, double volume = 1, double pitch = 1, double vary = 0, Thing at = default, double? x = null, double? near = null, double? far = null, int player = -1)"
        );
        assert!(play[0].doc.starts_with("Plays a sound the project lists under `sounds`, once."));
        assert!(play[0].defaults.contains(&("volume".to_owned(), "1".to_owned())));
        // A signature over two lines is whole, and the caller's line is not a parameter.
        let spawn = signatures("World.Spawn");
        assert!(spawn[0].text.ends_with("string? h = null, string? name = null)"), "{}", spawn[0].text);
        let get = signatures("Input.Get");
        assert_eq!(get.iter().map(|s| s.obsolete).collect::<Vec<_>>(), [false, true]);
        assert_eq!(get[0].text, "float Input.Get(string action, int player = 0)");
        assert_eq!(signatures("Events.Count").len(), 1, "a body that calls Count declares none");
        assert_eq!(
            signatures("Screen.Project")[0].text,
            "(double X, double Y, double Depth) Screen.Project(Thing camera, double x, double y, double z)"
        );
        assert!(signatures("World.NoSuch").is_empty() && signatures("Step").is_empty());
    }

    #[test]
    fn a_luau_type_is_read_as_a_function_a_member_or_a_value() {
        let find = typed("find").unwrap();
        assert_eq!(find.overloads, [(vec![("name".to_owned(), "string".to_owned())], "Entity?".to_owned())]);
        assert!(find.comment.starts_with("The entity that has that name"));
        let play = typed("sound.play").unwrap();
        assert_eq!(play.overloads[0].0[1].0, "options");
        assert!(play.overloads[0].0[1].1.starts_with("{ volume: number?"));
        assert_eq!(play.overloads[0].1, "");
        let line = typed("physics.linecast").unwrap();
        assert_eq!(line.overloads.len(), 2);
        assert_eq!(line.overloads[1].0.len(), 8);
        assert_eq!(line.overloads[1].1, "RayHit3d?");
        assert!(typed("state").unwrap().overloads.is_empty());
        assert!(typed("get").is_none() && typed("sound.nothing").is_none());
    }

    #[test]
    fn every_csharp_call_the_parity_table_names_has_a_signature() {
        let mut rows = 0;
        for (luau, csharp) in parity() {
            rows += 1;
            assert!(!csharp.trim().is_empty(), "{luau} has no C# form and no reason");
            for word in csharp.split('`').skip(1).step_by(2) {
                let library = word.split_once('.').is_some_and(|(class, member)| {
                    CLASSES.iter().any(|(name, _)| *name == class)
                        && member.chars().all(char::is_alphanumeric)
                });
                assert!(!library || !signatures(word).is_empty(), "{luau}: no signature for {word}");
            }
        }
        assert!(rows > 80, "{rows}");
        // The table is printed whole by one name, and no longer on the C# page.
        let table = crate::reference::read("csharp.calls").unwrap();
        assert_eq!(table.lines().filter(|line| line.starts_with("| `")).count(), rows);
        assert!(
            table.contains("| `sound.play` | `Sound.Play` (its `near`, `far` and `player` too, by name) |\n")
        );
        let page = crate::reference::read("csharp").unwrap();
        assert!(!page.contains("| `sound.play` |") && page.contains("`frost reference csharp.calls`"));
    }
}
