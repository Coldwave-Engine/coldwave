//! A step on input that is not the recording's: what `frost test` plays where a game over a
//! network plays a wrong guess of what a player holds, before it is put back.

use frost_core::PlayerId;

use super::Session;
use crate::error::RemoteError;
use crate::game::recorded_into;

impl Session {
    /// Runs one fixed step as [`Session::step_recorded`] does, with the same people at the
    /// same devices, but on other input: every action of every player is pressed and let go,
    /// or moved from end to end, in turns of its own. The step's number says which, so it is
    /// the same input on every machine.
    pub fn step_astray(&mut self) -> Result<(), RemoteError> {
        let step = self.steps();
        recorded_into(&self.game.recording, step, &mut self.game.input);
        let map = &self.game.map;
        let actions = map.names().iter().filter_map(|name| Some((map.action(name)?, self.is_axis(name))));
        let actions: Vec<_> = actions.collect();
        for player in 0..self.game.players {
            for (at, (action, axis)) in actions.iter().enumerate() {
                let turn = usize::from(player) * actions.len() + at;
                let value = match axis {
                    true => [1.0, -1.0, 0.0, 0.5][(step as usize / 16 + turn) % 4],
                    false => [1.0, 0.0, 0.0][(step as usize / 8 + turn) % 3],
                };
                self.game.input.set(PlayerId(player), *action, value);
            }
        }
        self.step()
    }

    /// Whether an action goes from -1 to 1, by what the project binds to it: two keys, a
    /// stick, the mouse's motion, or where the pointer or a finger is.
    fn is_axis(&self, action: &str) -> bool {
        let place = |x: &str, y: &str| x == action || y == action;
        let finger = |slot: &crate::project::FingerSlot| {
            place(slot.x.as_deref().unwrap_or_default(), slot.y.as_deref().unwrap_or_default())
        };
        self.keys().iter().any(|bound| bound.action == action && bound.is_axis())
            || self.pointer().is_some_and(|pointer| place(&pointer.x, &pointer.y))
            || self.fingers().iter().any(finger)
    }
}
