//! Where a scene's text is cut into what can be read apart: the root table (the keys
//! before the first `[header]`: `include`, and things written inline) and each thing
//! written under headers of its own (`[name]`, `[name.Part]`), when all of a thing's
//! headers follow one another. Found by one walk over the bytes that knows TOML's strings,
//! comments, arrays and inline tables, and builds nothing; the parser then reads each piece.
//! A text this walk is not sure of (a quoted thing's name, `[[array]]` tables, a thing's
//! headers apart from each other, a thing written both inline and under a header) is not
//! cut, and is read whole as before.

use std::ops::Range;

/// A scene's text, cut: its root table, and each thing written under headers, by name.
pub(crate) struct Cut<'a> {
    /// The root table: from the start to the first header.
    pub(crate) root: &'a str,
    /// Each thing written under headers: its name and the bytes of its headers' sections.
    pub(crate) things: Vec<(&'a str, Range<usize>)>,
}

/// Where a scene's text is cut, or none when the walk is not sure of it.
pub(crate) fn cut(text: &str) -> Option<Cut<'_>> {
    let mut things: Vec<(&str, Range<usize>)> = Vec::new();
    let mut walk = Walk { bytes: text.as_bytes(), at: 0 };
    let mut root = None;
    while let Some(start) = walk.next_header()? {
        let name = walk.header()?;
        root.get_or_insert(start);
        if things.last().is_some_and(|(last, _)| *last == name) {
            continue;
        }
        if let Some((_, range)) = things.last_mut() {
            range.end = start;
        }
        things.push((name, start..start));
    }
    if let Some((_, range)) = things.last_mut() {
        range.end = text.len();
    }
    // A thing's headers apart from each other are one thing to TOML: read whole.
    let mut names: Vec<&str> = things.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return None;
    }
    Some(Cut { root: &text[..root.unwrap_or(text.len())], things })
}

/// The root table of a scene's text: what is before its first header. None when the walk
/// is not sure where that is.
pub(crate) fn root(text: &str) -> Option<&str> {
    let mut walk = Walk { bytes: text.as_bytes(), at: 0 };
    let end = walk.next_header()?.unwrap_or(text.len());
    Some(&text[..end])
}

/// A walk over a TOML text's bytes.
struct Walk<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Walk<'a> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.bytes.get(self.at + ahead).copied()
    }

    /// Walks to the next table header that starts a line outside any value, and answers
    /// where its line's `[` is; `Some(None)` at the end of the text; None when unsure.
    fn next_header(&mut self) -> Option<Option<usize>> {
        let mut depth = 0_usize;
        let mut line_start = self.at == 0 || self.bytes[self.at - 1] == b'\n';
        while let Some(byte) = self.peek(0) {
            match byte {
                b'\n' => {
                    line_start = true;
                    self.at += 1;
                    continue;
                }
                b' ' | b'\t' | b'\r' => {
                    self.at += 1;
                    continue;
                }
                b'[' if depth == 0 && line_start => return Some(Some(self.at)),
                b'#' => self.skip_comment(),
                b'"' | b'\'' => self.skip_string()?,
                b'[' | b'{' => {
                    depth += 1;
                    self.at += 1;
                }
                b']' | b'}' => {
                    depth = depth.checked_sub(1)?;
                    self.at += 1;
                }
                // The rest of a key, a number or a word, and the blanks after it: nearly
                // all of a scene's text, passed over together.
                _ => {
                    let rest = &self.bytes[self.at..];
                    self.at += rest.iter().position(|&byte| TURNS[byte as usize]).unwrap_or(rest.len());
                }
            }
            line_start = false;
        }
        Some(None)
    }

    /// At a header's `[`: reads it to its `]` and answers its first part, a bare key. None
    /// for `[[`, a quoted first part, or anything this walk does not know.
    fn header(&mut self) -> Option<&'a str> {
        self.at += 1;
        if self.peek(0) == Some(b'[') {
            return None;
        }
        self.blanks();
        let start = self.at;
        while self.peek(0).is_some_and(bare) {
            self.at += 1;
        }
        let name = std::str::from_utf8(&self.bytes[start..self.at]).ok().filter(|name| !name.is_empty())?;
        self.blanks();
        while self.peek(0) == Some(b'.') {
            self.at += 1;
            self.blanks();
            match self.peek(0)? {
                b'"' | b'\'' => self.skip_string()?,
                byte if bare(byte) => {
                    while self.peek(0).is_some_and(bare) {
                        self.at += 1;
                    }
                }
                _ => return None,
            }
            self.blanks();
        }
        (self.peek(0)? == b']').then(|| self.at += 1)?;
        Some(name)
    }

    fn blanks(&mut self) {
        while matches!(self.peek(0), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    fn skip_comment(&mut self) {
        while self.peek(0).is_some_and(|byte| byte != b'\n') {
            self.at += 1;
        }
    }

    /// At a quote: past the string it opens, of any of TOML's four kinds. None when it
    /// does not end.
    fn skip_string(&mut self) -> Option<()> {
        let quote = self.peek(0)?;
        let escapes = quote == b'"';
        if self.peek(1) == Some(quote) && self.peek(2) == Some(quote) {
            // Multi-line: ends at three quotes, which may be followed by up to two more
            // that belong to the string.
            self.at += 3;
            loop {
                match self.peek(0)? {
                    b'\\' if escapes => self.at += 2,
                    byte if byte == quote && self.peek(1) == Some(quote) && self.peek(2) == Some(quote) => {
                        self.at += 3;
                        for _ in 0..2 {
                            if self.peek(0) == Some(quote) {
                                self.at += 1;
                            }
                        }
                        return Some(());
                    }
                    _ => self.at += 1,
                }
            }
        }
        self.at += 1;
        loop {
            match self.peek(0)? {
                b'\\' if escapes => self.at += 2,
                b'\n' => return None,
                byte if byte == quote => {
                    self.at += 1;
                    return Some(());
                }
                _ => self.at += 1,
            }
        }
    }
}

/// The bytes that mean something to the walk in the middle of a line: every other one is
/// passed over ([`Walk::next_header`]).
const TURNS: [bool; 256] = {
    let mut turns = [false; 256];
    let marks = b"\n#\"'[]{}";
    let mut at = 0;
    while at < marks.len() {
        turns[marks[at] as usize] = true;
        at += 1;
    }
    turns
};

/// A byte of a bare key.
fn bare(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names<'a>(cut: &Cut<'a>, text: &'a str) -> Vec<(&'a str, &'a str)> {
        cut.things.iter().map(|(name, range)| (*name, &text[range.clone()])).collect()
    }

    #[test]
    fn a_scene_is_cut_at_its_things_headers() {
        let text = "include = [\n  \"a.toml\",\n  [\"x\"],\n]\n# [not]\n[b]\nT = { x = 1 }\n[b.S]\nw = 2\n[ a . \"q.r\" ]\nz = \"[c]\"\n";
        let cut = cut(text).unwrap();
        assert_eq!(cut.root, "include = [\n  \"a.toml\",\n  [\"x\"],\n]\n# [not]\n");
        assert_eq!(
            names(&cut, text),
            [("b", "[b]\nT = { x = 1 }\n[b.S]\nw = 2\n"), ("a", "[ a . \"q.r\" ]\nz = \"[c]\"\n")]
        );
    }

    #[test]
    fn strings_that_look_like_headers_are_strings() {
        let text = "[a]\nt = \"\"\"\n[b]\n\"\"\"\"\"\nu = '''\n[c]'''\nv = \"\\\"[d]\"\n[e]\n";
        let cut = cut(text).unwrap();
        assert_eq!(cut.things.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["a", "e"]);
        assert_eq!(root(text), Some(""));
        assert_eq!(root("include = [\"a\"]\n"), Some("include = [\"a\"]\n"));
    }

    #[test]
    fn what_the_walk_is_not_sure_of_is_not_cut() {
        for text in ["[\"q\"]\nT = {}\n", "[[a]]\n", "[a]\n[b]\n[a.T]\n", "s = \"open\n[a]\n", "x = ]\n"] {
            assert!(cut(text).is_none(), "{text:?}");
        }
    }
}
