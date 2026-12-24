//! What a game and the web page it runs in say to each other (`page.say`, `events("page")`).
//! What the page says is input: an event of the step that reads it, about one player,
//! recorded and replayed. What the game says is output, as a sound is: in no world and no
//! checksum, handed to the page by the program that plays the game.

use crate::Data;

/// What a player's page said to the game, or a relay of that player (`"token"`).
#[derive(Clone, Debug, PartialEq)]
pub struct PageWord {
    /// Whose page, from 0.
    pub player: u8,
    /// What it is about.
    pub name: String,
    /// Plain data, as a script's `state` holds it.
    pub said: Data,
}

crate::bytes_struct!(PageWord { player, name, said });

/// What a game said to its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSaid {
    /// The one player whose page hears it, or every page.
    pub player: Option<u8>,
    /// What it is about.
    pub name: String,
    /// The value, as JSON.
    pub json: String,
}
