//! The `[fonts]` table of a project file: the text styles a game's texts are written in.

use super::{find, Item, ProjectError, Reader};

/// One text style as the project file writes it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FontSpec {
    pub(crate) name: String,
    /// The font files, as written: each character comes from the first that has it.
    pub(crate) files: Vec<String>,
    /// The height of the em, in pixels.
    pub(crate) size: u32,
    /// How far its glyphs' distance fields reach, in pixels; 0: glyphs kept as coverage.
    pub(crate) field: u32,
    /// How far a letter's top leans right, in parts of its height; the room added
    /// between letters, in ems; from one baseline to the next, in times the font's own.
    pub(crate) slant: f32,
    pub(crate) spacing: f32,
    pub(crate) line: f32,
}

impl Reader<'_> {
    pub(super) fn fonts(&self, item: Item<'_, '_>) -> Result<Vec<FontSpec>, ProjectError> {
        let mut fonts = Vec::new();
        for (name, item) in self.table("fonts", item)? {
            let path = format!("fonts.{}", name.get_ref());
            let style = self.table(&path, item)?;
            self.only(style, &format!("{path}."), &super::keys::names(super::keys::FONT))?;
            let missing = |key: &str, problem: &str| ProjectError::BadValue {
                path: format!("{path}{key}"),
                problem: problem.to_owned(),
                line: self.line(item.span().start),
            };
            let files = match find(style, "files") {
                Some(item) => self.strings(&format!("{path}.files"), item)?,
                None => Vec::new(),
            };
            if files.is_empty() || files.len() > 8 {
                return Err(missing("", "needs `files`: one to eight font files (.ttf or .otf), as `files = [\"fonts/Inter.ttf\"]`. Each character is drawn from the first that has it."));
            }
            let size = find(style, "size").ok_or_else(|| {
                missing("", "has no `size`: the height of the font's em in pixels, as `size = 24`.")
            })?;
            let size = self.whole(&format!("{path}.size"), size, 4, 200, "a size in pixels")? as u32;
            let field = match find(style, "field") {
                Some(item) => {
                    self.whole(&format!("{path}.field"), item, 1, 16, "a field's reach in pixels")? as u32
                }
                None => 0,
            };
            // A number from `low` to `high`, or `none` when it is not written.
            let ranged = |key: &str, low: f32, high: f32, none: f32, what: &str| {
                let Some(item) = find(style, key) else { return Ok(none) };
                let number = self.number(&format!("{path}.{key}"), item)?;
                match (low..=high).contains(&number) {
                    true => Ok(number),
                    false => Err(ProjectError::BadValue {
                        path: format!("{path}.{key}"),
                        problem: format!("is {number}, but {what} is a number from {low} to {high}."),
                        line: self.line(item.span().start),
                    }),
                }
            };
            let slant = ranged(
                "slant",
                -1.0,
                1.0,
                0.0,
                "a slant (how far a letter's top leans right, in parts of its height: 0.2 for an italic)",
            )?;
            let spacing =
                ranged("spacing", -0.5, 2.0, 0.0, "a spacing (the room added between two letters, in ems)")?;
            let line = ranged(
                "line",
                0.5,
                4.0,
                1.0,
                "a line (from one baseline to the next, in times the font's own)",
            )?;
            let name = name.get_ref().to_string();
            fonts.push(FontSpec { name, files, size, field, slant, spacing, line });
        }
        Ok(fonts)
    }
}
