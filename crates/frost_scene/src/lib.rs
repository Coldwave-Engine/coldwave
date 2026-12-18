//! `frost_scene` is layer 2 of Coldwave: scenes as readable, diffable text.
//!
//! A scene is a TOML file. Each top-level table is an entity, named by its key. Each key
//! inside it is a component, and its value is a table of that component's fields. Fields
//! left out keep the default from the component's schema.
//!
//! ```toml
//! [player]
//! Transform = { x = 2.0, y = 1.0 }
//! Sprite = { image = "art/player.png" }
//! ```
//!
//! A whole-number field whose values the game names (`frost_core::Field::names`: a drawn
//! `layer`, by the project's `[layers]`) may be written by a name, `layer = "actors"`:
//! the world is given the number, and a name it has not is `E0108`.
//!
//! One top-level key is not an entity: `include = ["common.toml"]` lists scenes whose
//! entities this one starts with, such as a camera and a HUD every level shares. This
//! crate reads no files: [`includes`] returns the list and the caller loads each.

mod cut;
mod error;
mod load;
#[cfg(feature = "reader")]
mod read;
mod save;
#[cfg(test)]
mod scaling;

pub use error::SceneError;
#[doc(hidden)]
pub use load::parser_only;
pub use load::{includes, lines, load, Loaded, Reading};
pub use save::save;
