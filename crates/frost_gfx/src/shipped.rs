//! The engine's own WGSL as a program carries it: each shader file's text with its
//! comments, its indentation, the spaces at the end of its lines, its empty lines and every
//! run of spaces inside a line made one space, worked out when the crate is compiled
//! ([`shipped!`]). The files keep their comments; a web player and a desktop's carry what
//! the device compiles and no more (`quad.wgsl` is 22 KB written and 10 KB carried). The
//! text is the same module to naga, token for token: the tests parse every module the
//! engine makes both ways and hold the two parses equal but for where each piece stands.
//!
//! A line keeps its words in their order and a line break stays where one was, so what a
//! device or naga says of the engine's own module quotes the line as it was written less
//! its comment and indentation, at the line it is in the carried text (not the file's: the
//! comments and empty lines above it are gone). A game's own WGSL (a material's function, an
//! effect) is never shortened, and stands first in its module, so what is said of it names
//! its own file and line as before.

/// `text` as it is carried (see the top), and how long that is. Only the first `N` bytes
/// are written into the array: [`shipped!`] asks once with none to learn the length, then
/// with exactly that many. WGSL's comments are `//` to the end of the line and `/* */`,
/// which nest.
pub(crate) const fn strip<const N: usize>(text: &str) -> ([u8; N], usize) {
    let bytes = text.as_bytes();
    let mut out = [0u8; N];
    let (mut at, mut made, mut depth) = (0, 0, 0);
    // A space is owed between two words; a line has begun once it has a word.
    let (mut owed, mut begun) = (false, false);
    while at < bytes.len() {
        let (byte, next) = (bytes[at], if at + 1 < bytes.len() { bytes[at + 1] } else { 0 });
        if depth > 0 {
            if byte == b'/' && next == b'*' {
                depth += 1;
                at += 2;
            } else if byte == b'*' && next == b'/' {
                depth -= 1;
                at += 2;
                // `a/**/b` is two words.
                owed = true;
            } else {
                at += 1;
            }
            continue;
        }
        if byte == b'/' && next == b'/' {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
        } else if byte == b'/' && next == b'*' {
            depth = 1;
            at += 2;
        } else if byte == b'\n' {
            if begun {
                made = put(&mut out, made, b'\n');
            }
            (owed, begun) = (false, false);
            at += 1;
        } else if byte == b' ' || byte == b'\t' || byte == b'\r' {
            owed = true;
            at += 1;
        } else {
            if owed && begun {
                made = put(&mut out, made, b' ');
            }
            made = put(&mut out, made, byte);
            (owed, begun) = (false, true);
            at += 1;
        }
    }
    if begun {
        made = put(&mut out, made, b'\n');
    }
    (out, made)
}

const fn put(out: &mut [u8], at: usize, byte: u8) -> usize {
    if at < out.len() {
        out[at] = byte;
    }
    at + 1
}

/// The text of the engine's own shader `text` (an `include_str!`, or a `concat!` of them)
/// as it is carried: [`strip`], when the crate is compiled.
macro_rules! shipped {
    ($text:expr) => {{
        const TEXT: &str = $text;
        const SIZE: usize = $crate::shipped::strip::<0>(TEXT).1;
        const BYTES: [u8; SIZE] = $crate::shipped::strip::<SIZE>(TEXT).0;
        const SHIPPED: &str = match core::str::from_utf8(&BYTES) {
            Ok(text) => text,
            Err(_) => panic!("a shader's text is not UTF-8"),
        };
        SHIPPED
    }};
}
pub(crate) use shipped;

#[cfg(test)]
#[path = "shipped_tests.rs"]
pub(crate) mod tests;
