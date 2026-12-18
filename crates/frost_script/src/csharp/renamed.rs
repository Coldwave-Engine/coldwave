//! The old name of `[FusionCompile]`: `[Fifth]`, from when the compiler was called Fifth.
//! It still marks a class the same way for one release, and a script that writes it is
//! warned (`W0314`) on each line that does. The compiler hides its own warnings from the
//! engine (`-warn:0`), so the old name is found in the text: an attribute named `Fifth` or
//! `FifthAttribute` (with or without `Ven.`) inside square brackets, outside comments.

/// The `W0314` warning for each line of `source` that marks a class with the old name.
pub(crate) fn old_marks(name: &str, source: &str) -> Vec<String> {
    lines(source, OLD)
        .into_iter()
        .map(|line| {
            format!(
                "W0314 {name}: line {line}: `[Fifth]` is now `[FusionCompile]`; the old name works until the next release"
            )
        })
        .collect()
}

/// The mark's old name, and the one it has now.
const OLD: &str = "Fifth";
#[cfg(any(feature = "dotnet", test))]
const NOW: &str = "FusionCompile";

/// Whether `source` marks a class for Fusion, by either name: what says of a script that it
/// is written for a player with no .NET under it.
#[cfg(feature = "dotnet")]
pub(crate) fn marked(source: &str) -> bool {
    !lines(source, NOW).is_empty() || !lines(source, OLD).is_empty()
}

/// The 1-based lines on which the attribute `mark` (`[Fifth]`, or `[FifthAttribute]`,
/// `[Ven.Fifth]`, one of a list of attributes) is written, each once.
fn lines(source: &str, mark: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut block = false;
    for (at, line) in source.lines().enumerate() {
        let mut code = String::new();
        let mut rest = line;
        // What is inside a comment is not code.
        loop {
            if block {
                match rest.find("*/") {
                    Some(end) => {
                        rest = &rest[end + 2..];
                        block = false;
                    }
                    None => break,
                }
            }
            let opens_block = match (rest.find("//"), rest.find("/*")) {
                (Some(l), Some(b)) => (b < l).then_some(b).ok_or(l),
                (None, Some(b)) => Ok(b),
                (Some(l), None) => Err(l),
                (None, None) => Err(rest.len()),
            };
            match opens_block {
                Ok(b) => {
                    code.push_str(&rest[..b]);
                    rest = &rest[b + 2..];
                    block = true;
                }
                Err(end) => {
                    code.push_str(&rest[..end]);
                    break;
                }
            }
        }
        if marks(&code, mark) {
            found.push(at + 1);
        }
    }
    found
}

/// Whether a line of code names `mark` as an attribute.
fn marks(code: &str, mark: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(at) = code[from..].find(mark).map(|at| at + from) {
        from = at + mark.len();
        let mut end = from;
        if code[end..].starts_with("Attribute") {
            end += "Attribute".len();
        }
        if code[..at].ends_with(word) || code[end..].starts_with(word) {
            continue;
        }
        let before = code[..at].trim_end();
        let before = before.strip_suffix("Ven.").map_or(before, str::trim_end);
        let before = before.strip_suffix("Coldwave.").map_or(before, str::trim_end);
        let before = before.strip_suffix("global::").map_or(before, str::trim_end);
        let after = code[end..].trim_start();
        let opens = before.ends_with('[') || before.ends_with(',');
        let closes = after.starts_with(']') || after.starts_with('(') || after.starts_with(',');
        // The bracket opens an attribute, not an index: nothing a value ends with is before it.
        let bracket = before.rfind('[').map(|open| code[..open].trim_end());
        let attribute = bracket.is_some_and(|ahead| !ahead.ends_with(|c: char| word(c) || c == ')'));
        if opens && closes && attribute {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{lines, NOW, OLD};

    #[test]
    fn finds_the_old_mark_and_nothing_else() {
        let source = "using Ven;\n[Fifth] public static class A { }\n[Serializable, Fifth]\n[Ven.FifthAttribute()]\n// [Fifth]\n/* [Fifth] */ [FusionCompile]\nint Fifth = 5; var x = a[Fifth];\n[FifthRow]\n[Serializable][Fifth]\n";
        assert_eq!(lines(source, OLD), vec![2, 3, 4, 9]);
        // The name it has now is found the same way, where it is written.
        assert_eq!(lines(source, NOW), vec![6]);
        assert_eq!(
            lines("[Coldwave.FusionCompile]\nint FusionCompile = 1; // [FusionCompile]\n", NOW),
            vec![1]
        );
    }
}
