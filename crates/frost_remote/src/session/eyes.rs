//! Whose eyes the program shows the world through (`For`; `frost_core`'s `eyes.rs`): the
//! player it plays. Alone that is player 0, in a game with peers the player of this peer,
//! and a tool asks for whichever it wants to see. It is the program's and never the
//! world's: no step, no checksum and no script is told.

use frost_core::PlayerId;

#[cfg(feature = "protocol")]
use super::Frame;
use super::Session;
use crate::error::RemoteError;

impl Session {
    /// The player the world is shown to: see [`Session::show_player`].
    pub fn shown_player(&self) -> PlayerId {
        self.shown
    }

    /// Shows the world as `player` sees it from now on, in every picture and however often
    /// the game is loaded again. Refused for a player the game has not (`E0415`).
    pub fn show_player(&mut self, player: PlayerId) -> Result<(), RemoteError> {
        self.shows(self.player(u64::from(player.0))?);
        Ok(())
    }

    /// The same for a player the game is known to have.
    pub(crate) fn shows(&mut self, player: PlayerId) {
        self.heard.turn(self.shown, player);
        self.look(player);
    }

    fn look(&mut self, player: PlayerId) {
        self.shown = player;
        self.game.show_player(player);
    }

    /// What `drawn` answers while the world is shown to `player`, and shown as it was after:
    /// a look, which changes nothing of what is heard.
    #[cfg(feature = "protocol")]
    pub(crate) fn seen_by<T>(
        &mut self,
        player: PlayerId,
        drawn: impl FnOnce(&mut Self) -> Result<T, RemoteError>,
    ) -> Result<T, RemoteError> {
        let was = self.shown;
        self.look(player);
        let answer = drawn(self);
        self.look(was);
        answer
    }

    /// The picture of one of the project's `shots`, now: what its player sees, whole, with
    /// what it asks to have drawn over it.
    #[cfg(feature = "protocol")]
    pub fn capture_shot(&mut self, shot: &crate::project::Shot) -> Result<Frame, RemoteError> {
        let player = self.player(u64::from(shot.player))?;
        self.seen_by(player, |session| session.capture_with(u32::MAX, u32::MAX, shot.overlay))
    }

    /// What the one person at a machine that plays `me` over a network holds: what is held for
    /// `me`, and in a game that binds no key, pointer or finger to them, else what player 0's
    /// bindings read: that person has this keyboard, pointer and first pad to themselves. Last,
    /// whether this machine holds the pointer captured, whoever it is bound to.
    #[cfg(feature = "net")]
    pub(crate) fn held_by(&self, me: PlayerId) -> Vec<f32> {
        let mut held = self.game.input.player(me).to_vec();
        let bound = self.keys().iter().any(|key| key.player == me.0)
            || self.fingers().iter().any(|finger| finger.player == me.0)
            || self.pointer().is_some_and(|pointer| pointer.player == me.0);
        if !bound {
            for (held, first) in held.iter_mut().zip(self.game.input.player(PlayerId(0))) {
                if *held == 0.0 {
                    *held = *first;
                }
            }
        }
        held.push(f32::from(u8::from(self.game.input.marks().captured != 0)));
        held
    }

    /// Player `number` of the game; `E0415` when it has fewer.
    pub(crate) fn player(&self, number: u64) -> Result<PlayerId, RemoteError> {
        let players = self.players();
        match u8::try_from(number) {
            Ok(player) if player < players => Ok(PlayerId(player)),
            _ => Err(RemoteError::UnknownName {
                what: "player",
                name: number.to_string(),
                known: (0..players).map(|player| player.to_string()).collect(),
            }),
        }
    }
}
