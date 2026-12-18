//! Specks in a program built without them (the `specks` feature off): a game whose texts
//! name no `Emitter` and no `Burst` declares neither (frost_remote's `speckled`), so it has
//! no specks, and this is all such a game's player carries of them. `emit` refuses as the
//! whole module does in a game with no `Emitter`, and `age` has nothing to age.

use crate::{Entity, World};

/// The component that says what a thing's specks look like.
pub const EMITTER: &str = "Emitter";
/// The component of one emit's specks.
pub const BURST: &str = "Burst";
/// The most specks alive at once in a game.
pub const MOST_SPECKS: i64 = 16384;

/// Refuses: a game with no `Emitter` lets no speck go (`E0561`), in so many words as a
/// program with specks says it.
pub fn emit(_: &mut World, _: Entity, _: f64) -> Result<Entity, String> {
    Err("E0561: this game has no `Emitter`".to_owned())
}

/// One step: no burst to age.
pub fn age(_: &mut World, _: f32) -> Result<(), String> {
    Ok(())
}
