//! What a phone's notch, island and home bar cover of a frame that runs under them
//! (`[window] safe = "under"`): given to the game as it starts, and again when the phone
//! is turned.

use frost_remote::RemoteError;

use super::{Player, NAME};

impl Player {
    /// A game that runs under a phone's notch and home bar is told how far in they reach
    /// of its frame (`frame.safe()`): when they differ from what it has, it starts again
    /// with them, as with a frame of another shape. Nothing for a held step, which replays
    /// with the insets its recording says, or a game kept inside the safe area.
    pub(crate) fn take_insets(&mut self, area: (u32, u32), insets: [u32; 4]) -> Result<(), RemoteError> {
        if !self.session.under() || self.hold.is_some() {
            return Ok(());
        }
        let safe = self.session.insets_in_frame(area, insets);
        if safe != self.session.frame_safe() {
            self.session.set_safe(safe)?;
            let [left, right, top, bottom] = safe;
            println!(
                "{NAME}: the frame runs under the screen's edges, covered {left} in from its left, {right} from its right, {top} from its top and {bottom} from its bottom (frame.safe())"
            );
        }
        Ok(())
    }

    /// A phone turned while the game plays: its notch and home bar cover other sides of
    /// the frame. The game goes on and is told at its next step (`frame.safe()`,
    /// `events("reshaped")`, the interface laid out again). Nothing while the first insets
    /// are waited for, for a held step, or for a window with no size (mid-turn).
    pub(crate) fn turned(&mut self, area: (u32, u32), insets: [u32; 4]) {
        if self.settling.is_some()
            || !self.session.under()
            || self.hold.is_some()
            || area.0 == 0
            || area.1 == 0
        {
            return;
        }
        let [left, right, top, bottom] = self.session.insets_in_frame(area, insets);
        if self.session.turn_safe([left, right, top, bottom]) {
            println!(
                "{NAME}: the screen's edges now cover {left} in from the frame's left, {right} from its right, {top} from its top and {bottom} from its bottom; the game is told at its next step (frame.safe())"
            );
        }
    }
}
