//! What a module is made with, and what came of it.

use std::collections::HashMap;

use super::door;

/// How a module is written.
pub struct Options {
    /// Whether a loop over a part's rows that only does arithmetic on `float` columns is
    /// written four rows at a time.
    pub vectors: bool,
    /// The name a function is given out under, for those that are.
    pub exports: HashMap<String, String>,
    /// A game's scripts, when the module is a game's: then what it gives out is the door.
    pub door: Option<Vec<door::Script>>,
    /// Which of the optimiser's passes run: all of them, but for a test.
    pub passes: crate::fusion::passes::Passes,
}

/// What came of a module: its bytes, how many loops go four rows at a time, and for each
/// entry what it takes, in order: `value TYPE` for each number of a value, `state`,
/// `column PART FIELD TYPE`, `rows PART`.
pub struct Emitted {
    pub bytes: Vec<u8>,
    pub widened: usize,
    /// Every loop over a part's rows: the function it is in, its line there, and none
    /// when it goes four rows at a time, or the first thing in the way of that.
    pub loops: Vec<(String, u32, Option<String>)>,
    /// Every loop written by hand with .NET's vectors: the function it is in and its line.
    pub hand: Vec<(String, u32)>,
    /// Every loop whose rows were cut into chunks, each done by a function of its own: its
    /// function and line. With any, the module brings in `env.chunks` and gives out
    /// `frost_chunk` (`wide/chunks.rs`).
    pub cut: Vec<(String, u32)>,
    /// Every loop four rows at a time that looks up another part's rows: its function, its
    /// line, and that part (`wide/looked.rs`).
    pub looked: Vec<(String, u32, String)>,
    /// Every call of the engine: its function, its statement's line, its number and how it
    /// is asked (`crate::fusion::Call`).
    pub called: Vec<(String, u32, u32, &'static str)>,
    /// Each of the module's own functions as it was written: its name and its index in the module.
    pub functions: Vec<(String, u32)>,
    /// Whether the module takes from the step's arena.
    pub arena: bool,
    /// Whether the module asks the engine: it then brings in `engine.call` and `engine.math`.
    pub engine: bool,
    /// How many bytes the module's statics area is: none for a module with no static field.
    pub statics: u32,
    /// The routines of two lanes it was written without, which a loop wanted.
    pub(super) lanes: Vec<String>,
    #[cfg(test)]
    pub entries: Vec<(String, Vec<String>)>,
}
