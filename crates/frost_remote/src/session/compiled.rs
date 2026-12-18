//! What a session's C# ran as, when it was not compiled here and now: the two ways an
//! exported game carries it.

use super::Session;

impl Session {
    /// The C# scripts that run compiled ahead of time, by name: a game exported with them.
    pub fn ahead(&self) -> Vec<&str> {
        self.game.scripts.ahead()
    }

    /// The C# scripts that run as Fusion compiled them, by name: in a player on a desktop
    /// or a phone, as machine code from the game's own library (docs/fusion-native.md).
    pub fn fused(&self) -> Vec<&str> {
        self.game.scripts.fused()
    }
}
