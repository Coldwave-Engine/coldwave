//! What can be wrong with an atlas, or with a sprite's frame on one: the errors behind
//! [`super::RemoteError::Atlas`].

use std::fmt;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

/// An atlas that cannot be made, or a sprite's frame that cannot be shown.
#[derive(Clone, Debug, PartialEq)]
pub enum AtlasError {
    /// An atlas a sprite names was read but cannot be made: `code` says why (`E0530` its
    /// frames do not fit one page, `E0532` a pattern of it, `E0409` the rest).
    Cook {
        /// The atlas file.
        path: PathBuf,
        /// Its code.
        code: &'static str,
        /// What is wrong with it.
        reason: String,
    },
    /// A sprite names a frame that its picture's atlas does not have, or a frame of a
    /// picture that is no atlas (`E0531`).
    NoFrame {
        /// Its entity, as an id.
        entity: String,
        /// The name in its `image` field.
        image: String,
        /// The name in its `frame` field.
        frame: String,
        /// The atlas's frames nearest that name, at most three; empty when the picture
        /// has none.
        nearest: Vec<String>,
    },
    /// A sprite shows a frame and has a `Repeat`, which reads the whole picture, not the
    /// frame (`E0533`).
    Repeated {
        /// Its entity, as an id.
        entity: String,
        /// The atlas in its `image` field.
        image: String,
        /// The name in its `frame` field.
        frame: String,
    },
    /// A sprite with a `Repeat` runs past a side of a picture held in blocks that is no
    /// whole number of 4 pixels (`E0557`).
    RepeatedPast {
        /// Its entity, as an id.
        entity: String,
        /// The picture in its `image` field.
        image: String,
    },
}

impl AtlasError {
    /// Its code.
    pub fn code(&self) -> &'static str {
        match self {
            AtlasError::Cook { code, .. } => code,
            AtlasError::NoFrame { .. } => "E0531",
            AtlasError::Repeated { .. } => "E0533",
            AtlasError::RepeatedPast { .. } => "E0557",
        }
    }

    /// The atlas file it is about, when it is about one.
    pub fn file(&self) -> Option<&Path> {
        match self {
            AtlasError::Cook { path, .. } => Some(path),
            _ => None,
        }
    }
}

impl fmt::Display for AtlasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AtlasError::Cook { path, code, reason } => {
                write!(f, "{code}: {} cannot be made an atlas: {reason}.", slashed(path))
            }
            AtlasError::NoFrame { entity, image, frame, nearest } if nearest.is_empty() => write!(
                f,
                "E0531: the sprite of entity {entity} names the frame \"{frame}\", and its picture \"{image}\" has no frames: only an atlas (a .atlas.toml file) has. Name an atlas in `image`, or leave `frame` empty and give `src_x`, `src_y`, `src_w`, `src_h`."
            ),
            AtlasError::NoFrame { entity, image, frame, nearest } => write!(
                f,
                "E0531: the sprite of entity {entity} names the frame \"{frame}\", which the atlas \"{image}\" does not have. Nearest: {}.",
                nearest.join(", ")
            ),
            AtlasError::Repeated { entity, image, frame } => write!(
                f,
                "E0533: the sprite of entity {entity} repeats the frame \"{frame}\" of the atlas \"{image}\", and a repeat reads the whole page, not the frame: a repeating sprite needs a picture of its own. Take the frame's picture out of the atlas and name that file as the sprite's `image`, with no `frame`."
            ),
            AtlasError::RepeatedPast { entity, image } => write!(
                f,
                "E0557: the sprite of entity {entity} repeats \"{image}\" past a side of it that is no multiple of 4 pixels, and the game holds that picture in blocks of 4 by 4 (`[pictures]`), where its edge is past that side, not the picture again. Name it in `plain` under `[pictures]` (`plain = [\"{image}\"]`), or give the picture sides that are multiples of 4."
            ),
        }
    }
}
