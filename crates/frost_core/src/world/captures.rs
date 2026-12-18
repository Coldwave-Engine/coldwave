//! Which players' pointers the game asked to capture: hidden and held, its motion read as
//! `MouseDeltaX` and `MouseDeltaY`. What the game asked is world state (the checksum
//! covers it, a snapshot keeps it); what the device granted is recorded input
//! ([`crate::InputFrame::captured`]), since a person or a browser may refuse it.

use super::World;
use crate::input::PlayerId;

impl World {
    /// Asks for player `player`'s pointer to be captured, or let go. A player past the
    /// sixteenth is ignored.
    pub fn capture(&mut self, player: PlayerId, on: bool) {
        if player.0 < 16 {
            let bit = 1 << player.0;
            self.captures = (self.captures & !bit) | if on { bit } else { 0 };
        }
    }

    /// Whether the game asked for player `player`'s pointer to be captured.
    pub fn captures(&self, player: PlayerId) -> bool {
        player.0 < 16 && self.captures & (1 << player.0) != 0
    }

    /// Every player's ask, one bit a player: what a moment keeps.
    pub fn capture_mask(&self) -> u16 {
        self.captures
    }

    /// Puts every player's ask back, as a moment kept it.
    pub fn set_capture_mask(&mut self, mask: u16) {
        self.captures = mask;
    }
}
