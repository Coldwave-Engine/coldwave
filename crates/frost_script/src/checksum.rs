//! Which scripts name the whole game's checksum (`world.checksum`, `World.Checksum`), and
//! what a read of it says when it was not kept. Luau's `world.checksum` is installed by
//! `api.rs`; C#'s is answered by `csharp/calls`.

/// Whether the script or library `name` names the checksum in its code
/// (`world.checksum`, `World.Checksum`, in any case), not in a comment: the session works
/// the checksum out at the end of each step only for a game whose scripts do, since it
/// costs a pass over the whole world (a fifth of a large 3D game's step). A name put together
/// while the game runs is not seen, and its read is refused.
pub fn names_checksum(name: &str, source: &str) -> bool {
    if name.to_ascii_lowercase().ends_with(".cs") {
        return named(&csharp_code(source));
    }
    // With no Luau there is no Luau script to read (one is refused as it loads), and no
    // Luau lexer is linked for it: the text is read as it is.
    if !cfg!(feature = "luau") {
        return named(source.as_bytes());
    }
    let (literals, names, problems) = crate::syntax::lexed(source);
    // Text the lexer cannot read whole is read as it is, comments and all.
    if !problems.is_empty() {
        return named(source.as_bytes());
    }
    names.iter().chain(&literals).any(|word| named(word.as_bytes()))
}

fn named(text: &[u8]) -> bool {
    text.windows(8).any(|word| word.eq_ignore_ascii_case(b"checksum"))
}

/// C# text with its comments left out and its strings and characters kept whole, so a
/// `//` in a string is not taken for one.
fn csharp_code(source: &str) -> Vec<u8> {
    let bytes = source.as_bytes();
    let mut code = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], bytes.get(at + 1)) {
            (b'/', Some(b'/')) => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            (b'/', Some(b'*')) => {
                at += 2;
                while at < bytes.len() && !(bytes[at] == b'*' && bytes.get(at + 1) == Some(&b'/')) {
                    at += 1;
                }
                at += 2;
                code.push(b' ');
            }
            (quote @ (b'"' | b'\''), _) => {
                // `@"..."` (or `$@"..."`) has no escapes, and a quote twice is one.
                let verbatim = bytes[..at].ends_with(b"@") || bytes[..at].ends_with(b"@$");
                code.push(quote);
                at += 1;
                while at < bytes.len() {
                    let byte = bytes[at];
                    code.push(byte);
                    at += 1;
                    if byte == b'\\' && !verbatim && at < bytes.len() {
                        code.push(bytes[at]);
                        at += 1;
                    } else if byte == quote && verbatim && bytes.get(at) == Some(&quote) {
                        code.push(quote);
                        at += 1;
                    } else if byte == quote || (byte == b'\n' && !verbatim) {
                        break;
                    }
                }
            }
            (byte, _) => {
                code.push(byte);
                at += 1;
            }
        }
    }
    code
}

/// What a read of the checksum says when the session did not keep it: only a script
/// that reaches it by a name it puts together can.
pub(crate) const UNKEPT: &str = "the world's checksum was not kept for this step: no script names it. Write `world.checksum()` (C#: `World.Checksum()`) as it is, not a name put together while the game runs.";

#[cfg(test)]
mod tests {
    use super::names_checksum;

    #[test]
    fn a_script_names_the_checksum_in_its_code_and_not_in_a_comment() {
        for (name, source, names) in [
            ("a.luau", "print(world.checksum())", true),
            ("a.luau", "local read = world.checksum\nprint(read())", true),
            ("a.luau", "print(`{world.checksum()}`)", true),
            ("a.luau", "print(world[\"checksum\"]())", true),
            ("a.luau", "-- the checksum is the world's\nprint(1)", false),
            ("a.luau", "--[[ a checksum\n here ]] print(1)", false),
            ("a.luau", "print(world[\"check\" .. \"sum\"]())", false),
            ("a.luau", "print(\"unclosed -- checksum", true),
            ("A.cs", "World.Print(World.Checksum());", true),
            ("A.cs", "var a = \"http://x\"; World.Print(World.Checksum());", true),
            ("A.cs", "var a = @\"C:\\x\"\"//\"; World.Print(World.Checksum());", true),
            ("A.cs", "var a = '\"'; World.Print(World.Checksum());", true),
            ("A.cs", "// it is in the world, the checksum or a snapshot\nWorld.Print(1);", false),
            ("A.cs", "/* the checksum\n */ World.Print(1);", false),
        ] {
            assert_eq!(names_checksum(name, source), names, "{name}: {source}");
        }
    }
}
