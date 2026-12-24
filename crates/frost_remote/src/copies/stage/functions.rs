//! A script by its functions: a Luau file's, or a C# file's types and, in each, its methods.
//!
//! It is read by how it is written, not compiled. A Luau function starts at the first column
//! of a line and ends at the `end` that stands there, as every formatter writes one; C# is
//! read by its braces. The blank lines and comments above a function are the function's, the
//! code after it up to there is the one's before it, and what comes before the first is the
//! heading, so a function put between two others leaves both as they were. Whatever is
//! written otherwise is still in one piece or another; a text with no function, or with a
//! string or a brace left open, is not read, and goes by its lines.

use std::ops::Range;

use super::super::fields::line_end;

/// A piece found in a text: its key, and where it is.
pub(super) type Found = (String, Range<usize>);

/// The functions of the script `path` (a type's of a C# file, where `text` is that type's piece
/// and `depth` is past 0), by name, each with its piece of `text`; and where the heading before
/// them ends.
pub(super) fn functions(path: &str, depth: usize, text: &str) -> Option<(usize, Vec<Found>)> {
    let csharp = path.ends_with(".cs");
    let code = code(text, csharp)?;
    let mut found = match (csharp, depth) {
        (true, 0) => members(&code, 0..code.len())?,
        (true, _) => members(&code, body(&code)?)?,
        (false, 0) => luau(&code),
        (false, _) => return None,
    };
    // The end of the last line with code on it between two functions.
    let code_end = |from: usize, to: usize| {
        let last = code[from..to].trim_end().len();
        if last == 0 {
            from
        } else {
            line_end(code.as_bytes(), from + last - 1)
        }
    };
    let head = code_end(0, found.first()?.1.start);
    let starts: Vec<usize> = found.iter().skip(1).map(|(_, range)| range.start).collect();
    let mut at = head;
    for (n, (_, range)) in found.iter_mut().enumerate() {
        let end = starts.get(n).map_or(range.end, |next| code_end(range.end, *next));
        *range = at..end;
        at = end;
    }
    Some((head, found))
}

/// Whether a string or a comment of the script `path` is left open.
pub(super) fn open(path: &str, text: &str) -> bool {
    code(text, path.ends_with(".cs")).is_none()
}

/// The text with its comments made blank and its strings made quotes, each byte where it was:
/// what else is in it is code. `None` when a string or a comment is left open.
fn code(text: &str, csharp: bool) -> Option<String> {
    let mut code = text.as_bytes().to_vec();
    let mut at = 0;
    while at < code.len() {
        let passage = if csharp { csharp_passage(text, at) } else { luau_passage(text, at) };
        let Some((end, with)) = passage else {
            at += 1;
            continue;
        };
        code.get_mut(at..end)?.iter_mut().filter(|c| **c != b'\n').for_each(|c| *c = with);
        at = end;
    }
    String::from_utf8(code).ok()
}

/// Where a passage left open ends: past every text.
const OPEN: usize = usize::MAX;

/// Past `close`, looked for from `from`.
fn past(text: &str, from: usize, close: &str) -> usize {
    text.get(from..).and_then(|rest| rest.find(close)).map_or(OPEN, |found| from + found + close.len())
}

/// The end of the line `at` is on, its line ending not in it.
fn to_line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |found| at + found)
}

/// Past the string that opens with the quote at `at`, where a backslash takes what is after it.
fn quoted(text: &str, at: usize) -> usize {
    let b = text.as_bytes();
    let mut i = at + 1;
    while let Some(c) = b.get(i) {
        match c {
            b'\\' => i += 2,
            b'\n' => break,
            c if *c == b[at] => return i + 1,
            _ => i += 1,
        }
    }
    OPEN
}

/// The comment or the string that starts at `at` in a Luau text: where it ends, and what is
/// written over it. `None` where there is code.
fn luau_passage(text: &str, at: usize) -> Option<(usize, u8)> {
    let b = text.as_bytes();
    // `[[`, `[==[`: to the bracket that closes it.
    let long = |at: usize| {
        let level = b.get(at + 1..)?.iter().take_while(|c| **c == b'=').count();
        let opens = b.get(at) == Some(&b'[') && b.get(at + 1 + level) == Some(&b'[');
        opens.then(|| past(text, at + level + 2, &format!("]{}]", "=".repeat(level))))
    };
    match b[at] {
        b'-' if b.get(at + 1) == Some(&b'-') => {
            Some((long(at + 2).unwrap_or_else(|| to_line_end(text, at)), b' '))
        }
        b'[' => long(at).map(|end| (end, b'"')),
        b'"' | b'\'' | b'`' => Some((quoted(text, at), b'"')),
        _ => None,
    }
}

/// As [`luau_passage`], of a C# text: a line for the compiler (`#if`) is a comment here.
fn csharp_passage(text: &str, at: usize) -> Option<(usize, u8)> {
    let b = text.as_bytes();
    match (b[at], b.get(at + 1)) {
        (b'/', Some(b'/')) => Some((to_line_end(text, at), b' ')),
        (b'/', Some(b'*')) => Some((past(text, at + 2, "*/"), b' ')),
        (b'#', _) if text[..at].rsplit('\n').next().is_some_and(|line| line.trim().is_empty()) => {
            Some((to_line_end(text, at), b' '))
        }
        (b'\'', _) => Some((quoted(text, at), b'"')),
        (b'"' | b'@' | b'$', _) => csharp_string(text, at).map(|end| (end, b'"')),
        _ => None,
    }
}

/// Past the C# string that starts at `at` with its signs (`$"`, `@"`, `"""`): `None` when there
/// is none.
fn csharp_string(text: &str, at: usize) -> Option<usize> {
    let b = text.as_bytes();
    let signs = b[at..].iter().take_while(|c| matches!(c, b'$' | b'@')).count();
    let (holes, as_is) = (b[at..at + signs].contains(&b'$'), b[at..at + signs].contains(&b'@'));
    let from = at + signs;
    let quotes = b[from..].iter().take_while(|c| **c == b'"').count();
    match quotes {
        0 => return None,
        3.. if !as_is => return Some(past(text, from + quotes, &"\"".repeat(quotes))),
        _ => {}
    }
    // How deep in the holes of `$"{...}"` it is: there is code there, with strings of its own.
    let mut depth = 0;
    let mut i = from + 1;
    while let Some(c) = b.get(i) {
        match c {
            b'{' if holes && depth == 0 && b.get(i + 1) == Some(&b'{') => i += 2,
            b'{' if holes => (depth, i) = (depth + 1, i + 1),
            b'}' if depth > 0 => (depth, i) = (depth - 1, i + 1),
            _ if depth > 0 => i = csharp_passage(text, i).map_or(i + 1, |(end, _)| end),
            b'"' if as_is && b.get(i + 1) == Some(&b'"') => i += 2,
            b'"' => return Some(i + 1),
            b'\\' if !as_is => i += 2,
            b'\n' if !as_is => return Some(OPEN),
            _ => i += 1,
        }
    }
    Some(OPEN)
}

/// The functions of a Luau text's code, each from the line it starts on through the line of its
/// `end`, or its first line alone where no `end` stands by itself (one written on one line).
fn luau(code: &str) -> Vec<(String, Range<usize>)> {
    let mut found: Vec<(String, Range<usize>)> = Vec::new();
    let (mut open, mut next) = (false, 0);
    for line in code.split_inclusive('\n') {
        let at = next;
        next += line.len();
        if let Some(name) = luau_name(line) {
            found.push((name, at..next));
            open = true;
        } else if open && line.split(|c: char| !c.is_alphanumeric() && c != '_').next() == Some("end") {
            if let Some((_, range)) = found.last_mut() {
                range.end = next;
            }
            open = false;
        }
    }
    found
}

/// The name of the function that starts on `line`: `function a.b:c(`, `local function a(`,
/// `a.b = function(`, `local a = function(`.
fn luau_name(line: &str) -> Option<String> {
    let line = line.strip_prefix("local ").map_or(line, str::trim_start);
    let name = match line.strip_prefix("function ") {
        Some(rest) => rest.split(['(', '<']).next()?,
        None => {
            let (name, value) = line.split_once('=')?;
            value.trim_start().strip_prefix("function")?.strip_prefix([' ', '(', '<'])?;
            // What it is said to be of (`a: T = function(`) is not its name.
            name.split(':').next()?
        }
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':');
    Some(name.trim()).filter(|name| !name.is_empty() && name.chars().all(plain)).map(str::to_owned)
}

/// The types and the methods written in `body` of a C# text's code, each on lines of its own.
fn members(code: &str, body: Range<usize>) -> Option<Vec<(String, Range<usize>)>> {
    let mut found = Vec::new();
    let mut at = body.start;
    while let Some(blank) = code[at..body.end].find(|c: char| !c.is_whitespace()) {
        let start = at + blank;
        let (head, end) = member(code, start..body.end)?;
        if let Some(name) = csharp_name(&code[start..head]) {
            let line = code[..start].rfind('\n').map_or(0, |before| before + 1);
            let after = line_end(code.as_bytes(), end);
            if !code[line..start].trim().is_empty() || !code[end..after].trim().is_empty() {
                return None;
            }
            found.push((name, line..after));
        }
        at = end;
    }
    Some(found)
}

/// The member that starts where `range` does: where its header ends (at its body, its value or
/// its `;`), and where it ends itself.
fn member(code: &str, range: Range<usize>) -> Option<(usize, usize)> {
    let b = code.as_bytes();
    let (mut depth, mut head, mut valued) = (0usize, None, false);
    for at in range.clone() {
        match b[at] {
            b'{' if depth == 0 => {
                head = head.or(Some(at));
                depth = 1;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' => depth = depth.checked_sub(1)?,
            b'}' => {
                depth = depth.checked_sub(1)?;
                // `{ get; } = 5;` and `= new() { ... };` go on to their `;`.
                let next = code[at + 1..range.end].trim_start();
                if depth == 0 && !valued && !next.starts_with(['=', ';']) {
                    return Some((head.unwrap_or(at), at + 1));
                }
            }
            b'=' if depth == 0 => {
                head = head.or(Some(at));
                valued = true;
            }
            b';' if depth == 0 => return Some((head.unwrap_or(at), at + 1)),
            _ => {}
        }
    }
    (depth == 0).then_some((head.unwrap_or(range.end), range.end))
}

/// What is in the braces of the type a C# piece is.
fn body(code: &str) -> Option<Range<usize>> {
    let start = code.find(|c: char| !c.is_whitespace())?;
    let (head, end) = member(code, start..code.len())?;
    // A method's name has its parameters.
    let of_type = csharp_name(&code[start..head]).is_some_and(|name| !name.contains('('));
    (of_type && code.as_bytes().get(head) == Some(&b'{')).then(|| Some(head + 1..code[..end].rfind('}')?))?
}

/// What a member is called by its header: a type by its name, a method by its name and its
/// parameters, which tell two of one name apart; nothing for a field, a property or an operator.
fn csharp_name(header: &str) -> Option<String> {
    const TYPES: [&str; 6] = ["class", "struct", "interface", "enum", "record", "namespace"];
    // What may stand before a `(` that is a type's (`static (int, int) Split(`).
    const WORDS: [&str; 18] = [
        "public",
        "private",
        "protected",
        "internal",
        "static",
        "readonly",
        "unsafe",
        "async",
        "virtual",
        "override",
        "sealed",
        "abstract",
        "extern",
        "partial",
        "new",
        "ref",
        "const",
        "required",
    ];
    // Its attributes are not its name.
    let mut depth = 0;
    let named = header.find(|c: char| {
        depth += match c {
            '[' => 1,
            ']' => -1,
            c => return depth == 0 && !c.is_whitespace(),
        };
        false
    })?;
    let header = &header[named..];
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '~');
    let mut words =
        header.split('(').next()?.split(|c: char| !part(c)).skip_while(|word| !TYPES.contains(word));
    if words.next().is_some() {
        return words.find(|word| !word.is_empty() && !TYPES.contains(word)).map(str::to_owned);
    }
    let mut from = 0;
    while let Some(open) = header[from..].find('(').map(|found| from + found) {
        let mut depth = 0;
        let close = header[open..].find(|c: char| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            depth == 0
        })?;
        let params = &header[open..=open + close];
        // `Get<T>(` is Get.
        let before = header[from..open].trim_end();
        let before =
            before.strip_suffix('>').and_then(|before| before.rfind('<')).map_or(before, |at| &before[..at]);
        let name = before.rsplit(|c: char| !part(c)).next().unwrap_or_default();
        if !name.is_empty() && !WORDS.contains(&name) {
            return Some(format!("{name}{}", params.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
        from = open + close + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each function of a script with its piece, the heading and the end with them.
    fn read(path: &str, depth: usize, text: &str) -> Vec<(String, String)> {
        let (head, found) = functions(path, depth, text).expect("read by its functions");
        let mut pieces = vec![("heading".to_owned(), text[..head].to_owned())];
        let mut done = head;
        for (name, range) in found {
            assert_eq!(range.start, done, "{name} starts where the one before it ends");
            done = range.end;
            pieces.push((name, text[range].to_owned()));
        }
        pieces.push(("end".to_owned(), text[done..].to_owned()));
        assert_eq!(pieces.iter().map(|(_, piece)| piece.as_str()).collect::<String>(), text);
        pieces
    }

    fn names(pieces: &[(String, String)]) -> Vec<&str> {
        pieces.iter().map(|(name, _)| name.as_str()).collect()
    }

    #[test]
    fn a_luau_script_is_its_functions_with_the_comments_above_and_the_code_after_each() {
        let text = "-- The game.\nlocal SPEED = 5\n\n-- Goes.\nlocal function go(dt)\n    if dt then\n        x = [[\nend\n]]\n    end\nend\n\nlocal JUMP = 3\n\nfunction kit.jump(\n    a,\n    b\n)\n    return a\nend\nlocal quick = function(x) return x end\nkit.last = function(x: number): number\n    return x --[[ end\nend ]]\nend\n\nreturn kit\n";
        let pieces = read("a.luau", 0, text);
        assert_eq!(names(&pieces), ["heading", "go", "kit.jump", "quick", "kit.last", "end"]);
        assert_eq!(pieces[0].1, "-- The game.\nlocal SPEED = 5\n");
        assert!(pieces[1].1.starts_with("\n-- Goes.\nlocal function go"), "{}", pieces[1].1);
        assert!(pieces[1].1.ends_with("end\n\nlocal JUMP = 3\n"), "the code after it: {}", pieces[1].1);
        assert_eq!(pieces[3].1, "local quick = function(x) return x end\n");
        assert_eq!(pieces[5].1, "\nreturn kit\n");
    }

    #[test]
    fn a_function_not_laid_out_as_one_is_still_a_piece() {
        let text =
            "function a()\nx = 1\nif x then\nend\nend\nfunction b() return 1\n  end\nfunction c()\nend\n";
        let pieces = read("a.luau", 0, text);
        assert_eq!(names(&pieces), ["heading", "a", "b", "c", "end"]);
        assert_eq!(pieces[2].1, "function b() return 1\n  end\n");
        for text in ["x = 1\n", "function a()\n    return [[ left open\nend\n"] {
            assert!(functions("a.luau", 0, text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_csharp_file_is_its_types_and_a_type_its_methods() {
        let text = "using Coldwave;\n\n// What is kept.\n[State] public struct Kept { public int Turns; }\n\npublic static class Main\n{\n    const string Brace = \"}\";\n    static readonly int[] Sizes = { 1, 2 };\n\n    // Holds it.\n    [Fast(1)]\n    static double Clamp(double value, double low) => value > low ? value : low;\n    static double Clamp(double value) { return $\"{(value > 1 ? \"}\" : \"{\")}\".Length; }\n    public int Level { get; } = 5;\n\n    static (int a, int b) Split<T>(T one)\n        where T : struct\n    {\n        char brace = '{'; /* } */\n        return (1, 2);\n    }\n    public static V operator +(V a, V b) => a;\n}\n";
        let types = read("a.cs", 0, text);
        assert_eq!(names(&types), ["heading", "Kept", "Main", "end"]);
        assert_eq!(types[1].1, "\n// What is kept.\n[State] public struct Kept { public int Turns; }\n");
        assert!(functions("a.cs", 1, &types[1].1).is_none(), "a type with no method is one piece");
        let methods = read("a.cs", 1, &types[2].1);
        assert_eq!(
            names(&methods),
            ["heading", "Clamp(double value, double low)", "Clamp(double value)", "Split(T one)", "end"]
        );
        assert!(methods[1].1.starts_with("\n    // Holds it.\n    [Fast(1)]\n"), "{}", methods[1].1);
        assert!(methods[2].1.ends_with("{ get; } = 5;\n"), "the code after it: {}", methods[2].1);
        assert!(functions("a.cs", 2, &methods[3].1).is_none(), "a method is one piece");
    }
}
