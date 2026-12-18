//! What can be wrong with a game's interface while it runs.

use std::fmt;

/// Why a step of the interface stopped. Codes are stable: `E13xx` is this crate's range.
/// `E1303` was a hidden node with no `Opacity`; hiding needs none now, and the number is
/// retired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiError {
    /// A node's `parent` names no entity, or one that is not a node.
    NoParent {
        /// The node, as its name or its number.
        node: String,
        /// The name it gave.
        parent: String,
        /// Whether an entity has that name: it has no `Node`.
        found: bool,
    },
    /// A node is its own parent, however far up.
    Circle {
        /// The node, as its name or its number.
        node: String,
    },
    /// A `Stack.dir` is not a direction.
    NoDirection {
        /// The node, as its name or its number.
        node: String,
        /// What it gave.
        dir: String,
    },
    /// A widget names an entity for its `fill`, its `label` or its `mark` that is not there, or
    /// that lacks what the widget writes.
    NoPart {
        /// The widget, as its name or its number.
        node: String,
        /// The field that names the part: `Slider.fill`, `Slider.label`, `Bar.fill`, `Choice.label` or
        /// `Toggle.mark`.
        field: &'static str,
        /// The name it gave.
        part: String,
        /// What the part must have: `Node` or `Text`.
        needs: &'static str,
    },
    /// A tween moves the `Transform` of a node the interface places, which would undo it.
    Tweened {
        /// The node, as its name or its number.
        node: String,
        /// The field of its `Transform` the tween writes.
        field: String,
    },
}

impl UiError {
    /// The stable code.
    pub fn code(&self) -> &'static str {
        match self {
            UiError::NoParent { .. } => "E1301",
            UiError::Circle { .. } => "E1302",
            UiError::NoDirection { .. } => "E1304",
            UiError::NoPart { .. } => "E1305",
            UiError::Tweened { .. } => "E1306",
        }
    }
}

impl fmt::Display for UiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UiError::NoParent { node, parent, found: false } => write!(
                f,
                "E1301: the `Node` of {node} has the parent \"{parent}\", and no entity has that name. Name an entity that has a `Node`, or leave `parent` empty for a node that is in nothing."
            ),
            UiError::NoParent { node, parent, found: true } => write!(
                f,
                "E1301: the `Node` of {node} has the parent \"{parent}\", which has no `Node` of its own. Give \"{parent}\" a `Node`, or name another parent."
            ),
            UiError::Circle { node } => write!(
                f,
                "E1302: the `Node` of {node} is inside itself: following `parent` from it comes back to it. Change one `parent` on the way so that the chain ends at a node with none."
            ),
            UiError::NoDirection { node, dir } => write!(
                f,
                "E1304: the `Stack` of {node} has the direction \"{dir}\", which is not one. The directions: {}.",
                crate::DIRECTIONS.join(", ")
            ),
            UiError::NoPart { node, field, part, needs } => write!(
                f,
                "E1305: the `{field}` of {node} names \"{part}\", and no entity with a `{needs}` has that name. Name one that has, or leave `{field}` empty."
            ),
            UiError::Tweened { node, field } => write!(
                f,
                "E1306: a tween moves the `Transform.{field}` of {node}, and the interface puts that node where its `Anchor`, or the stack or grid it is in, says: the tween would do nothing. Tween its `Anchor.dx` or `Anchor.dy` to slide it, or its `Scale` or `Opacity`."
            ),
        }
    }
}

impl std::error::Error for UiError {}
