//! Markup in a text in one of the game's styles: runs of another colour, size or style,
//! and icons on the line.
//!
//! `<color=ffcc00>` (or eight digits, the last two the alpha), `<size=1.5>` (times the
//! text's `size`), `<style=bold>` (another of the game's styles) and `<icon=NAME>` (a
//! picture, or `ATLAS:FRAME` an atlas's frame). `</>` closes the run opened last and `<>`
//! draws nothing, so `<<>color=...>` writes a tag's text as letters. Only these forms are
//! markup: any other `<` is a letter, so a text without them is drawn as it always was.

use frost_gfx::Color;

/// A piece of a text: letters, or one of its marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark<'a> {
    Letters(&'a str),
    Color(Color),
    Size(f32),
    Style(&'a str),
    Icon(&'a str),
    /// `</>`: the run opened last ends.
    Close,
    /// `<>`: nothing.
    Nothing,
}

/// The largest `<size=…>`, in times the text's size.
pub(crate) const LARGEST: f32 = 16.0;

/// A text's pieces, in order.
pub(crate) fn marks(text: &str) -> impl Iterator<Item = Mark<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut from = 0;
        while let Some(at) = rest[from..].find('<').map(|at| from + at) {
            if let Some((mark, length)) = mark(&rest[at..]) {
                if at > 0 {
                    let letters = &rest[..at];
                    rest = &rest[at..];
                    return Some(Mark::Letters(letters));
                }
                rest = &rest[length..];
                return Some(mark);
            }
            from = at + 1;
        }
        let letters = rest;
        rest = "";
        Some(Mark::Letters(letters))
    })
}

/// The mark `text` begins with, and how many bytes it takes; None when it does not
/// begin with one.
fn mark(text: &str) -> Option<(Mark<'_>, usize)> {
    let inside = &text[1..text.find('>')?];
    let mark = match inside.split_once('=') {
        None if inside.is_empty() => Mark::Nothing,
        None if inside == "/" => Mark::Close,
        None => return None,
        Some((_, value)) if value.is_empty() || value.contains(|c: char| c == '<' || c.is_whitespace()) => {
            return None
        }
        Some(("color", value)) => {
            let value = value.strip_prefix('#').unwrap_or(value);
            let hex = u32::from_str_radix(value, 16)
                .ok()
                .filter(|_| value.bytes().all(|b| b.is_ascii_hexdigit()))?;
            match value.len() {
                6 => Mark::Color(Color::rgb(hex)),
                8 => Mark::Color(Color { a: hex as u8, ..Color::rgb(hex >> 8) }),
                _ => return None,
            }
        }
        Some(("size", value)) => {
            let times = value.parse::<f32>().ok().filter(|times| times.is_finite() && *times > 0.0)?;
            Mark::Size(times.min(LARGEST))
        }
        Some(("style", value)) => Mark::Style(value),
        Some(("icon", value)) => Mark::Icon(value),
        Some(_) => return None,
    };
    Some((mark, inside.len() + 2))
}

/// Where the character or mark before byte `end` of `text` begins: a text cut there
/// never ends in part of a mark.
pub(crate) fn back(text: &str, end: usize) -> usize {
    let before = &text[..end];
    if before.ends_with('>') {
        let mut from = 0;
        while let Some(at) = before[from..].find('<').map(|at| from + at) {
            if mark(&before[at..]).is_some_and(|(_, length)| at + length == end) {
                return at;
            }
            from = at + 1;
        }
    }
    before.char_indices().next_back().map_or(0, |(at, _)| at)
}

#[cfg(test)]
mod tests {
    use super::{back, marks, Mark};
    use frost_gfx::Color;

    #[test]
    fn only_the_forms_of_markup_are_read_as_marks() {
        let all = |text| marks(text).collect::<Vec<_>>();
        assert_eq!(all("plain < text > as ever"), [Mark::Letters("plain < text > as ever")]);
        assert_eq!(all(""), []);
        assert_eq!(
            all("a<color=ff8000>b</>c"),
            [
                Mark::Letters("a"),
                Mark::Color(Color::rgb(0xff8000)),
                Mark::Letters("b"),
                Mark::Close,
                Mark::Letters("c")
            ]
        );
        assert_eq!(all("<color=#11223380>"), [Mark::Color(Color { r: 0x11, g: 0x22, b: 0x33, a: 0x80 })]);
        assert_eq!(all("<size=1.5><size=99>"), [Mark::Size(1.5), Mark::Size(16.0)]);
        assert_eq!(all("<style=bold><icon=items:coin>"), [Mark::Style("bold"), Mark::Icon("items:coin")]);
        assert_eq!(all("<<>color=f00>"), [Mark::Letters("<"), Mark::Nothing, Mark::Letters("color=f00>")]);
        for letters in [
            "<color=f00>",
            "<color=fffffg>",
            "<size=0>",
            "<size=-1>",
            "<size=x>",
            "<b>",
            "<icon=>",
            "<icon=a b>",
            "<style=a",
        ] {
            assert_eq!(all(letters), [Mark::Letters(letters)], "{letters}");
        }
        assert_eq!(
            all("x < 3 <color=000000>y"),
            [Mark::Letters("x < 3 "), Mark::Color(Color::rgb(0)), Mark::Letters("y")]
        );
    }

    #[test]
    fn a_text_is_cut_before_a_whole_mark_or_a_character() {
        let text = "aé<color=ffffff></>";
        assert_eq!(back(text, text.len()), text.len() - 3);
        assert_eq!(back(text, text.len() - 3), 3);
        assert_eq!(back(text, 3), 1);
        assert_eq!(back(text, 1), 0);
        assert_eq!(back("a>", 2), 1);
    }
}
