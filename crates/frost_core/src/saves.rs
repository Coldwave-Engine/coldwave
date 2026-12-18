//! Saved data, asked for without knowing who keeps it. The script host asks; whoever
//! runs the game answers, from a folder, a browser's storage or a recording. Neither
//! depends on the other: both know this trait.

use crate::data::Data;

/// A game's saves: named slots, each holding one table of plain data, that outlast the
/// run. What a slot holds when a run starts is input to that run, like a key press: it
/// is not in the world, a snapshot or the checksum, and the same game on the same
/// starting saves and the same input plays the same.
///
/// A refusal is whole sentences for the game's author: what is wrong and what to write.
pub trait Saves {
    /// What the slot holds: what the run started with, or what was last set. `None`
    /// for a slot with nothing in it.
    fn get(&self, slot: &str) -> Result<Option<Data>, String>;

    /// Makes the slot hold `data`, in place of what it held.
    fn set(&self, slot: &str, data: Data) -> Result<(), String>;

    /// Empties the slot. Emptying an empty slot is not a mistake.
    fn delete(&self, slot: &str) -> Result<(), String>;

    /// The names of the slots that hold something, in name order.
    fn slots(&self) -> Vec<String>;
}
