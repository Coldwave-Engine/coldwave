//! What can be wrong with an animation while a game runs.

use std::fmt;

/// Why a step of animation stopped. Codes are stable: `E10xx` is this crate's range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnimError {
    /// An entity's `Clip.name` is not a clip of the game.
    NoClip {
        /// The entity, as its name or its number.
        entity: String,
        /// The name it asked for.
        clip: String,
        /// The clips the game has.
        known: Vec<String>,
    },
    /// A `Tween.ease` is not an easing.
    NoEase {
        /// The name it asked for.
        ease: String,
    },
    /// A tween names a component or a field that is not there, or that is not a number.
    NoField {
        /// The component the tween names.
        component: String,
        /// The field the tween names.
        field: String,
        /// What is wrong with it, as the end of a sentence.
        problem: &'static str,
    },
    /// A clip of keys names a bone the thing playing it has not, or one without the
    /// component its key moves.
    NoBone {
        /// The thing playing the clip, as its name or its number.
        entity: String,
        /// The clip.
        clip: String,
        /// The bone, as the key names it.
        bone: String,
        /// What is wrong, as the end of a sentence.
        problem: &'static str,
    },
    /// A `Reach` that is not at the end of two bones, or whose target no thing is.
    NoReach {
        /// The thing with the `Reach`, as its name or its number.
        entity: String,
        /// What is wrong, as the end of a sentence.
        problem: String,
    },
    /// A `Tween` whose `component` or `field` is empty: it names nothing to change.
    Aimless {
        /// The tween's entity, as its name or its number.
        entity: String,
        /// Which is empty, as the end of a sentence.
        empty: &'static str,
    },
}

impl AnimError {
    /// The stable code.
    pub fn code(&self) -> &'static str {
        match self {
            AnimError::NoClip { .. } => "E1001",
            AnimError::NoEase { .. } => "E1002",
            AnimError::NoField { .. } => "E1003",
            AnimError::Aimless { .. } => "E1004",
            AnimError::NoBone { .. } => "E1005",
            AnimError::NoReach { .. } => "E1006",
        }
    }
}

impl fmt::Display for AnimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnimError::NoClip { entity, clip, known } if known.is_empty() => write!(
                f,
                "E1001: {entity} plays the clip \"{clip}\", and the game has no clips. Declare it under `[clips]` in the project file."
            ),
            AnimError::NoClip { entity, clip, known } => write!(
                f,
                "E1001: {entity} plays the clip \"{clip}\", which is not a clip of this game. Its clips: {}. Use one of those, or declare \"{clip}\" under `[clips]` in the project file.",
                known.join(", ")
            ),
            AnimError::NoEase { ease } => write!(
                f,
                "E1002: a tween asks for the easing \"{ease}\", which is not one. The easings: {}.",
                crate::EASES.join(", ")
            ),
            AnimError::NoField { component, field, problem } => write!(
                f,
                "E1003: a tween changes `{component}.{field}`, {problem}. A tween, and a clip's key, changes a field that holds a number or a whole number; a clip's keys of text, a text field."
            ),
            AnimError::NoBone { entity, clip, bone, problem } => write!(
                f,
                "E1005: {entity} plays the clip \"{clip}\", which moves the bone \"{bone}\", {problem}. A bone is a thing named after the one playing the clip and a slash (`hero/{bone}`), or named \"{bone}\", with the component the key moves."
            ),
            AnimError::NoReach { entity, problem } => write!(
                f,
                "E1006: {entity} has a `Reach`, {problem}. A `Reach` is on the end of an arm: a thing under the lower bone, under the upper bone, each bone with a `Transform` and a `Rotation`, and its `target` the name of a thing with a `Transform`."
            ),
            AnimError::Aimless { entity, empty } => write!(
                f,
                "E1004: the `Tween` of {entity} names no field to change: {empty}. A tween takes one number field (`component` and `field`, such as \"Transform\" and \"x\") of the entity its `slot` and `generation` name to `to` over `seconds`. A script makes one whole with `tween(entity, \"Transform\", \"x\", 200, 0.5)`; a scene file or an editor gives all four."
            ),
        }
    }
}

impl std::error::Error for AnimError {}
