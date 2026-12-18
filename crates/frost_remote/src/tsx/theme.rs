//! A screen's theme: one `@theme` block of CSS variables, `--color-NAME: #rrggbb`,
//! `--font-NAME: style` and `--spacing: N`. Anything else is an error (`E0496`).

use super::Fault;

#[derive(Clone, Debug)]
pub(crate) struct Theme {
    pub(crate) colours: Vec<(String, i32)>,
    pub(crate) fonts: Vec<(String, std::rc::Rc<str>)>,
    pub(crate) spacing: f64,
    /// Which theme of the program it is, from 1 (`kept`), by which what is worked out from
    /// it is kept (`classes::kept`); 0 for one made otherwise, whose nothing is kept.
    pub(crate) id: u64,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            colours: vec![("white".into(), 0xff_ffff), ("black".into(), 0)],
            fonts: Vec::new(),
            spacing: 1.0,
            id: 0,
        }
    }
}

fn wrong(at: usize, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0496", said)
}

/// The text without its comments, each comment's bytes made spaces so places stay.
fn uncommented(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let end = rest[start..].find("*/").map_or(rest.len(), |end| start + end + 2);
        out.extend(
            rest[start..end]
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' })
                .flat_map(|c| std::iter::repeat_n(c, if c == '\n' { 1 } else { c.len_utf8() })),
        );
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

pub(crate) fn read(text: &str) -> Result<Theme, Fault> {
    let clean = uncommented(text);
    let mut theme = Theme::default();
    let mut at = 0;
    let mut seen_theme = false;
    let skip = |at: &mut usize| {
        *at += clean[*at..].len() - clean[*at..].trim_start().len();
    };
    loop {
        skip(&mut at);
        let rest = &clean[at..];
        if rest.is_empty() {
            break;
        }
        // Tailwind's own line, which a theme file in a browser starts with: nothing here.
        if let Some(after) =
            rest.strip_prefix("@import \"tailwindcss\";").or(rest.strip_prefix("@import 'tailwindcss';"))
        {
            at = clean.len() - after.len();
            continue;
        }
        let Some(after) = rest.strip_prefix("@theme") else {
            return Err(wrong(at, "a theme file has one `@theme { ... }` block of variables and nothing else: no selectors, no rules"));
        };
        if seen_theme {
            return Err(wrong(at, "a theme file has one `@theme` block: put every variable in it"));
        }
        seen_theme = true;
        at = clean.len() - after.len();
        skip(&mut at);
        if !clean[at..].starts_with('{') {
            return Err(wrong(at, "expected `{` after `@theme`"));
        }
        at += 1;
        loop {
            skip(&mut at);
            let rest = &clean[at..];
            if let Some(after) = rest.strip_prefix('}') {
                at = clean.len() - after.len();
                break;
            }
            if rest.is_empty() {
                return Err(wrong(at, "the `@theme` block has no closing `}`"));
            }
            let end = rest.find(';').ok_or_else(|| wrong(at, "each variable ends with `;`"))?;
            let line = &rest[..end];
            let (name, value) = line
                .split_once(':')
                .ok_or_else(|| wrong(at, "a variable is written `--color-ink: #15171c;`"))?;
            variable(&mut theme, name.trim(), value.trim(), at)?;
            at += end + 1;
        }
    }
    Ok(theme)
}

fn variable(theme: &mut Theme, name: &str, value: &str, at: usize) -> Result<(), Fault> {
    if let Some(colour) = name.strip_prefix("--color-") {
        let hex = value.strip_prefix('#').filter(|hex| hex.len() == 6 || hex.len() == 3);
        let parsed = hex.and_then(|hex| {
            let full: String =
                if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.to_owned() };
            i32::from_str_radix(&full, 16).ok()
        });
        let value = parsed.ok_or_else(|| {
            wrong(at, format!("`{name}` is `{value}`: a colour here is `#rrggbb`, like `#15171c` (no `rgb()`, `oklch()` or alpha yet)"))
        })?;
        theme.colours.retain(|(known, _)| known != colour);
        theme.colours.push((colour.to_owned(), value));
        return Ok(());
    }
    if let Some(font) = name.strip_prefix("--font-") {
        let style = value.trim_matches(|c| c == '"' || c == '\'');
        if style.contains(',') || style.contains('.') {
            return Err(wrong(at, format!("`{name}` names `{value}`: a theme names a text style under `[fonts]` in game.toml (`--font-title: title;`), never a font file or a family list")));
        }
        theme.fonts.push((font.to_owned(), style.into()));
        return Ok(());
    }
    if name == "--spacing" {
        let number = value.trim_end_matches("px").parse::<f64>().ok().filter(|n| *n > 0.0);
        theme.spacing = number.ok_or_else(|| {
            wrong(at, format!("`--spacing` is `{value}`: a number of design units, like `1`"))
        })?;
        return Ok(());
    }
    let known = ["--color-", "--font-", "--spacing"];
    Err(wrong(
        at,
        format!(
            "`{name}` is not a variable a theme takes: `--color-NAME`, `--font-NAME` and `--spacing`.{}",
            super::did_you_mean(name, known)
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_with_comments_reads() {
        let theme = read("/* night */\n@import \"tailwindcss\";\n@theme {\n  --color-ink: #15171c; /* road */\n  --font-title: title;\n  --spacing: 2;\n}\n").unwrap();
        assert!(theme.colours.contains(&("ink".into(), 0x15171c)));
        assert_eq!(theme.fonts, vec![("title".into(), "title".into())]);
        assert_eq!(theme.spacing, 2.0);
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(read(".button { color: red; }").unwrap_err().said.contains("one `@theme"));
        assert!(read("@theme { --radius-lg: 4px; }").unwrap_err().said.contains("not a variable"));
        assert!(read("@theme { --color-ink: oklch(0.2 0 0); }").unwrap_err().said.contains("#rrggbb"));
    }
}

thread_local! {
    /// Each theme read, by its text (the empty text the theme of a screen with none).
    static KEPT: std::cell::RefCell<(u64, std::collections::HashMap<String, std::rc::Rc<Theme>>)> =
        Default::default();
}

/// The theme of `text` (`read`; the empty text a screen's with none), read once in the
/// program and numbered (`Theme::id`).
pub(crate) fn kept(text: &str) -> Result<std::rc::Rc<Theme>, Fault> {
    if let Some(theme) = KEPT.with_borrow(|kept| kept.1.get(text).cloned()) {
        return Ok(theme);
    }
    let mut theme = if text.is_empty() { Theme::default() } else { read(text)? };
    KEPT.with_borrow_mut(|(count, kept)| {
        if kept.len() >= 64 {
            kept.clear();
        }
        *count += 1;
        theme.id = *count;
        let theme = std::rc::Rc::new(theme);
        kept.insert(text.to_owned(), std::rc::Rc::clone(&theme));
        Ok(theme)
    })
}
