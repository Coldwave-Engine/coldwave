//! A loop over rows or arrays, written four rows at a time (docs/fusion-native.md): what of
//! it each file does is said at its top.
mod aligned;
mod alone;
mod arrays;
mod body;
pub(super) mod chunks;
pub(super) mod codes;
mod counted;
mod down;
pub(super) mod looked;
mod musl;
mod names;
pub(super) mod shape;
mod turns;
pub(super) mod write;
pub(super) use arrays::Rows;
pub(super) use musl::Turns;
pub(super) use names::{columned, held, indexed, rowed};
pub(super) use shape::{Frame, Lane, Step, Truth};
