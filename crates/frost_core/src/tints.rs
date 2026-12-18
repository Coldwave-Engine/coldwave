//! `Tints.list`, the colour each named material of a model is multiplied by, as text:
//! `"wax_seal = 0xff3020, #2 = 0x2050ff"`. One place reads and writes it, so the engine,
//! `frost check` and an editor that shows it as rows agree on every byte.
//!
//! An entry is a material, `=`, and a colour. The material is its name in the model's
//! file, bare (letters, digits, `_`, `-`, `.`) or in double quotes (`"Seal, wax"`, with
//! `\"` and `\\` inside), or `#` and its place among the file's materials from 0. The
//! colour is written as every colour of a scene is, `0x` and six hex digits, red, green,
//! blue: a tint has no alpha (a thing's `Opacity` is its cover), so eight digits are
//! refused. Entries are parted by commas; spaces, tabs and new lines anywhere between
//! the parts, and a comma after the last, are allowed. A material named twice is refused.

use std::fmt;

/// Which material of a model an entry tints.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TintKey {
    /// By its name in the model's file.
    Name(String),
    /// By its place among the file's materials, from 0.
    Index(u32),
}

/// Why a text is not tints: where in it (a byte offset) and what was wrong there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TintError {
    /// The byte the problem starts at.
    pub at: usize,
    /// What was wrong, as a sentence's middle: "a colour is `0x` and six hex digits".
    pub what: String,
}

impl fmt::Display for TintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "at character {}: {}", self.at + 1, self.what)
    }
}

/// The tints `text` writes, in its order. The empty text (or only spaces) is none.
pub fn parse_tints(text: &str) -> Result<Vec<(TintKey, u32)>, TintError> {
    let mut out: Vec<(TintKey, u32)> = Vec::new();
    let mut reader = Reader { text, at: 0 };
    loop {
        reader.space();
        if reader.done() {
            return Ok(out);
        }
        let start = reader.at;
        let key = reader.key()?;
        if out.iter().any(|(known, _)| *known == key) {
            return Err(TintError { at: start, what: format!("{} is tinted twice", written(&key)) });
        }
        reader.space();
        reader.expect('=', "after a material comes `=` and its colour")?;
        reader.space();
        let color = reader.color()?;
        out.push((key, color));
        reader.space();
        if reader.done() {
            return Ok(out);
        }
        reader.expect(',', "entries are parted by commas")?;
    }
}

/// `tints` as text [`parse_tints`] reads back to the same: `name = 0xrrggbb`, parted by
/// `, `, a name quoted when it is not bare, the colour's hex in lower case.
pub fn format_tints(tints: &[(TintKey, u32)]) -> String {
    let entries: Vec<String> =
        tints.iter().map(|(key, color)| format!("{} = 0x{:06x}", written(key), color & 0xff_ffff)).collect();
    entries.join(", ")
}

/// A key as it is written: bare, quoted or `#N`.
fn written(key: &TintKey) -> String {
    match key {
        TintKey::Index(at) => format!("#{at}"),
        TintKey::Name(name) if !name.is_empty() && name.chars().all(bare) => name.clone(),
        TintKey::Name(name) => format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")),
    }
}

/// A character a name may have unquoted.
fn bare(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn done(&self) -> bool {
        self.at >= self.text.len()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn space(&mut self) {
        while let Some(c) = self.peek().filter(|c| c.is_whitespace()) {
            self.at += c.len_utf8();
        }
    }

    fn wrong(&self, what: &str) -> TintError {
        TintError { at: self.at, what: what.to_owned() }
    }

    fn expect(&mut self, wanted: char, why: &str) -> Result<(), TintError> {
        match self.peek() {
            Some(c) if c == wanted => {
                self.at += 1;
                Ok(())
            }
            _ => Err(self.wrong(why)),
        }
    }

    fn key(&mut self) -> Result<TintKey, TintError> {
        match self.peek() {
            Some('#') => {
                self.at += 1;
                let digits: String = self.rest().chars().take_while(char::is_ascii_digit).collect();
                let at = digits.parse::<u32>().map_err(|_| {
                    self.wrong(
                        "`#` is followed by a material's place among the model's, a whole number from 0",
                    )
                })?;
                self.at += digits.len();
                Ok(TintKey::Index(at))
            }
            Some('"') => {
                let open = self.at;
                self.at += 1;
                let mut name = String::new();
                loop {
                    match self.peek() {
                        None => {
                            return Err(TintError {
                                at: open,
                                what: "a quoted name is never closed".to_owned(),
                            })
                        }
                        Some('"') => {
                            self.at += 1;
                            break;
                        }
                        Some('\\') => {
                            self.at += 1;
                            match self.peek() {
                                Some(c @ ('"' | '\\')) => {
                                    name.push(c);
                                    self.at += 1;
                                }
                                _ => return Err(self.wrong("in quotes, `\\` is followed by `\"` or `\\`")),
                            }
                        }
                        Some(c) => {
                            name.push(c);
                            self.at += c.len_utf8();
                        }
                    }
                }
                Ok(TintKey::Name(name))
            }
            _ => {
                let name: String = self.rest().chars().take_while(|c| bare(*c)).collect();
                if name.is_empty() {
                    return Err(self.wrong(
                        "an entry begins with a material: its name, bare or in double quotes, or `#` and its place",
                    ));
                }
                self.at += name.len();
                Ok(TintKey::Name(name))
            }
        }
    }

    fn color(&mut self) -> Result<u32, TintError> {
        let rest = self.rest();
        if !(rest.starts_with("0x") || rest.starts_with("0X")) {
            return Err(self.wrong(
                "a colour is written as every colour of a scene: `0x` and six hex digits, as 0xff3020",
            ));
        }
        let digits: String = rest[2..].chars().take_while(char::is_ascii_hexdigit).collect();
        match digits.len() {
            6 => {
                self.at += 2 + 6;
                Ok(u32::from_str_radix(&digits, 16).expect("six hex digits"))
            }
            8 => Err(self.wrong("a tint has no alpha: six hex digits, red, green and blue (a thing's `Opacity` is how much it covers)")),
            _ => Err(self.wrong("a colour is `0x` and six hex digits, red, green and blue")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> TintKey {
        TintKey::Name(text.to_owned())
    }

    #[test]
    fn entries_are_read_with_any_spacing_and_a_trailing_comma() {
        let want = vec![
            (name("wax_seal"), 0xff3020),
            (TintKey::Index(2), 0x2050ff),
            (name("Seal, \"wax\""), 0xa0b0c0),
        ];
        for text in [
            "wax_seal = 0xff3020, #2 = 0x2050ff, \"Seal, \\\"wax\\\"\" = 0xA0B0C0",
            "wax_seal=0xff3020,#2=0x2050ff,\"Seal, \\\"wax\\\"\"=0Xa0b0c0,",
            "\n  wax_seal\t= 0xff3020 ,\n  #2 = 0x2050ff ,\n  \"Seal, \\\"wax\\\"\" = 0xa0b0c0 ,\n",
        ] {
            assert_eq!(parse_tints(text), Ok(want.clone()), "{text:?}");
        }
        assert_eq!(parse_tints(""), Ok(vec![]));
        assert_eq!(parse_tints("  \n"), Ok(vec![]));
    }

    #[test]
    fn what_is_written_reads_back_the_same_and_reads_as_written() {
        let tints = vec![
            (name("wax_seal"), 0xff3020),
            (TintKey::Index(0), 0x000000),
            (name("Seal, \"wax\" \\ 1"), 0xffffff),
            (name("plain.trim-2"), 0x0a0b0c),
        ];
        let text = format_tints(&tints);
        assert_eq!(
            text,
            "wax_seal = 0xff3020, #0 = 0x000000, \"Seal, \\\"wax\\\" \\\\ 1\" = 0xffffff, plain.trim-2 = 0x0a0b0c"
        );
        assert_eq!(parse_tints(&text), Ok(tints));
        assert_eq!(format_tints(&[]), "");
        // Written by hand with other spacing, it formats to the one way.
        let read = parse_tints(" #3=0xABCDEF ,").unwrap();
        assert_eq!(format_tints(&read), "#3 = 0xabcdef");
    }

    #[test]
    fn what_is_not_tints_is_refused_where_it_goes_wrong() {
        let refused = |text: &str| parse_tints(text).unwrap_err();
        assert_eq!(refused("seal = 0xff302080").what, "a tint has no alpha: six hex digits, red, green and blue (a thing's `Opacity` is how much it covers)");
        assert_eq!(refused("seal = 0xff30").at, 7);
        assert_eq!(refused("seal = #ff3020").at, 7, "a scene's colours are 0x, not #");
        assert_eq!(refused("seal = 16724000").at, 7);
        assert_eq!(refused("seal 0xff3020").what, "after a material comes `=` and its colour");
        assert_eq!(refused("seal = 0xff3020 trim = 0x000000").what, "entries are parted by commas");
        assert_eq!(refused("seal = 0xff3020,, trim = 0x000000").at, 16);
        assert_eq!(refused("= 0xff3020").at, 0);
        assert_eq!(refused("#x = 0xff3020").at, 1);
        assert_eq!(refused("\"seal = 0xff3020").what, "a quoted name is never closed");
        assert_eq!(refused("seal = 0xff3020, seal = 0x000000").what, "seal is tinted twice");
        assert_eq!(refused("#1 = 0xff3020, #1 = 0x000000").at, 15);
        assert_eq!(refused("seal = 0xff3020x").what, "entries are parted by commas");
        assert_eq!(refused("seal = 0xff3020x").to_string(), "at character 16: entries are parted by commas");
    }
}
