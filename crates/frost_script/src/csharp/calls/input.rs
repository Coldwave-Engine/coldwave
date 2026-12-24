//! A player's input as a C# step reads it: `Input.Get` and `Input.Held`, and the player and
//! the action a call names.
use super::*;

impl Calls {
    pub(super) fn action(&self, player: f64, name: &str) -> Result<(PlayerId, frost_core::ActionId), String> {
        let player = self.player(player)?;
        let action = self.map.action(name).ok_or_else(|| {
            format!("no input action is named \"{name}\". Check the spelling against the game's input map")
        })?;
        Ok((player, action))
    }

    /// The one player a sound or a buzz is for, which crosses as one more than their number:
    /// 0, a number nobody wrote, is everyone.
    pub(super) fn hearer(&self, player: f64) -> Result<Option<PlayerId>, String> {
        (player != 0.0).then(|| self.player(player - 1.0)).transpose()
    }

    /// One of the game's players, counted from 0, or the error that says how many it has.
    pub(super) fn player(&self, player: f64) -> Result<PlayerId, String> {
        let frame = self.frame.as_ref().ok_or("input is read inside a step")?;
        let players = frame.players();
        if player.fract() != 0.0 || !(0.0..f64::from(players)).contains(&player) {
            return Err(format!(
                "there is no player {player}. This game has {players}, counted from 0. The project file sets how many with `players` under `[input]`"
            ));
        }
        Ok(PlayerId(player as u8))
    }

    /// `Input.Get` (11) or `Input.Held` (12) of an action for a player.
    pub(super) fn input(&self, op: i32, player: f64, name: &str) -> Result<f64, String> {
        let (player, action) = self.action(player, name)?;
        let frame = self.frame.as_ref().ok_or("input is read inside a step")?;
        Ok(match op {
            11 => f64::from(frame.get(player, action)),
            _ => f64::from(u8::from(frame.held(player, action))),
        })
    }
}
