//! Where a text too wide for its `Wrap` is broken.

/// The width constraint shared by drawing and measurement. Ellipsis keeps each
/// explicit line and truncates on character boundaries, including for Unicode fonts,
/// and, in a text `marked` (in one of the game's styles), never in a mark (`runs.rs`).
/// `across(text, from)` says how wide the line of `text` that starts at its byte `from`
/// is, in the units `width` is in.
pub(crate) fn flow(
    text: &str,
    width: f32,
    ellipsis: bool,
    marked: bool,
    mut across: impl FnMut(&str, usize) -> f32,
    out: &mut String,
) {
    #[cfg(not(feature = "fonts"))]
    let _ = marked;
    if !ellipsis {
        return wrap(text, width, across, out);
    }
    out.clear();
    for (row, line) in text.split('\n').enumerate() {
        if row > 0 {
            out.push('\n');
        }
        let start = out.len();
        out.push_str(line);
        if across(out, start) <= width {
            continue;
        }
        let mut end = out.len();
        out.push_str("...");
        while across(out, start) > width && end > start {
            let cut = start + out[start..end].char_indices().next_back().expect("nonempty").0;
            #[cfg(feature = "fonts")]
            let cut = if marked { start.max(crate::runs::back(out, end)) } else { cut };
            end = cut;
            out.truncate(end);
            out.push_str("...");
        }
        while across(out, start) > width && out.len() > start {
            out.pop();
        }
    }
}

/// Writes `text` into `out`, with a line break in place of the space before each word
/// that would take its line past `width`, `across` measuring as for [`flow`]. A word
/// wider than `width` has a line to itself.
pub(crate) fn wrap(text: &str, width: f32, mut across: impl FnMut(&str, usize) -> f32, out: &mut String) {
    out.clear();
    for (row, line) in text.split('\n').enumerate() {
        if row > 0 {
            out.push('\n');
        }
        let start = out.len();
        let mut from = start;
        for word in line.split(' ') {
            let mark = out.len();
            if mark > start {
                out.push(' ');
            }
            out.push_str(word);
            if mark > from && across(out, from) > width {
                out.replace_range(mark..=mark, "\n");
                from = mark + 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ellipsis_fits_even_a_narrow_box_and_keeps_character_boundaries() {
        let mut out = String::new();
        for (text, width, expected) in [
            ("abcdef", 5.0, "ab..."),
            ("éééééé", 5.0, "éé..."),
            ("abc", 2.0, ".."),
            ("abc", 3.0, "abc"),
            ("abcdef\nx", 4.0, "a...\nx"),
        ] {
            super::flow(text, width, true, false, |s, from| s[from..].chars().count() as f32, &mut out);
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn a_line_is_broken_before_the_word_that_would_pass_the_width() {
        let wrap = |text: &str, width: f32| {
            let mut out = String::from("left over");
            super::wrap(text, width, |piece, from| piece[from..].chars().count() as f32, &mut out);
            out
        };
        assert_eq!(wrap("the quick brown fox", 9.0), "the quick\nbrown fox");
        assert_eq!(wrap("the quick brown fox", 100.0), "the quick brown fox");
        assert_eq!(wrap("a\nbb cc", 4.0), "a\nbb\ncc", "its own line breaks are kept");
        assert_eq!(wrap("extraordinary a", 5.0), "extraordinary\na", "a long word is not cut");
        assert_eq!(wrap("a  b", 2.0), "a \nb");
        assert_eq!(wrap("", 2.0), "");
    }
}
