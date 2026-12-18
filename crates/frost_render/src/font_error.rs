//! What can be wrong with a text style.

use std::fmt;

use crate::faces::LARGEST;

/// A text style that cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// A file of the style is not a font the engine reads.
    NotAFont {
        /// The style.
        style: String,
        /// Which of its files, counting from 0.
        at: usize,
    },
    /// The style's size is outside what can be drawn.
    Size {
        /// The style.
        style: String,
        /// The size asked for.
        size: u32,
    },
    /// The style's distance field reaches further than one can.
    Field {
        /// The style.
        style: String,
        /// The reach asked for.
        field: u32,
    },
    /// The style's slant, spacing or line is outside what it may be.
    Setting {
        /// The style.
        style: String,
        /// `slant`, `spacing` or `line`.
        key: &'static str,
        /// The value asked for, written out.
        value: String,
    },
    /// The style has no font, or too many.
    Chain {
        /// The style.
        style: String,
        /// How many fonts it was given.
        fonts: usize,
    },
}

impl FontError {
    /// The error's stable code.
    pub fn code(&self) -> &'static str {
        match self {
            FontError::NotAFont { .. } => "E1201",
            FontError::Size { .. } => "E1202",
            FontError::Chain { .. } => "E1203",
            FontError::Field { .. } => "E1204",
            FontError::Setting { .. } => "E1205",
        }
    }
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontError::NotAFont { style, at } => write!(
                f,
                "E1201: font {} of the text style `{style}` is not a font the engine reads. Use a TrueType or OpenType file (.ttf or .otf); a .woff, a .woff2 and a bitmap font are not read.",
                at + 1
            ),
            FontError::Size { style, size } => write!(
                f,
                "E1202: the text style `{style}` has size {size}. Give a size from 4 to {LARGEST}, in pixels; for larger letters set the text's `size`, which multiplies it."
            ),
            FontError::Field { style, field } => write!(
                f,
                "E1204: the text style `{style}` has field {field}. A field reaches 1 to {} pixels from a letter's edge: the widest outline the style can have.",
                crate::field::REACH
            ),
            FontError::Setting { style, key, value } => write!(
                f,
                "E1205: the text style `{style}` has {key} {value}. {}",
                match *key {
                    "slant" => "A slant is from -1 to 1: how far a letter's top leans right, in parts of its height (0.2 for an italic).",
                    "spacing" => "A spacing is from -0.5 to 2: the room added between two letters, in ems.",
                    _ => "A line is from 0.5 to 4: from one baseline to the next, in times the font's own.",
                }
            ),
            FontError::Chain { style, fonts } => write!(
                f,
                "E1203: the text style `{style}` has {fonts} fonts. Give it one to eight font files, the first being the one most letters come from."
            ),
        }
    }
}

impl std::error::Error for FontError {}
