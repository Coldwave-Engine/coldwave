//! Players who go: dropped for silence by the peer that decides, the step their input
//! rests from agreed, and their inputs passed on to the peers that lack some; and a
//! goodbye's rest. See `peer.rs`.

use std::time::Instant;

use frost_core::PlayerId;

use super::peer::{Net, Peer, MOST_STEPS};
use super::wire::{self, Message};
use super::Rollback;

/// Lets go of a dropped player's own inputs from `rests`, the step it rests from: a
/// datagram late on the way, its link's thread answering with its last one, or its
/// goodbye. Taken, a step would be played here with an input the others rest.
pub(crate) fn let_go(rests: Option<u64>, first: u64, actions: u16, values: &mut Vec<f32>) {
    if let Some(from) = rests {
        let kept = usize::try_from(from.saturating_sub(first)).unwrap_or(usize::MAX);
        values.truncate(kept.saturating_mul(usize::from(actions)));
    }
}

/// Whether a peer still in, other than the player's own, may lack that player's input
/// of a step, by what it acknowledged: only then is it kept to be passed on.
pub(crate) fn lacked(peers: &[Peer], player: u8, step: u64) -> bool {
    peers
        .iter()
        .filter(|peer| peer.left.is_none() && peer.number != player)
        .any(|peer| peer.acks.get(usize::from(player)).copied().unwrap_or(0) < step)
}

impl Net {
    /// Drops each peer silent for longer than `drop_after`, when this peer is the one
    /// that decides: the lowest-numbered of those still in and heard from lately (the
    /// host while it answers). The step its player's input rests from is one after the
    /// newest step of its inputs any peer still in holds (ours, and the others' as their
    /// acknowledgements say): nobody can have confirmed a step past what somebody holds,
    /// so no confirmed step is played again. The decision goes to every peer with each
    /// round of inputs, and the peers pass on the dropped player's inputs another lacks.
    pub(crate) fn drop_silent(&mut self) {
        let Some(rollback) = &self.rollback else { return };
        let fresh = |peer: &Peer| peer.left.is_none() && peer.heard.elapsed() <= self.drop_after;
        let decider =
            self.peers.iter().filter(|peer| fresh(peer)).map(|peer| peer.number).chain([self.me]).min();
        if decider != Some(self.me) {
            return;
        }
        let silent: Vec<u8> = self
            .peers
            .iter()
            .filter(|peer| peer.left.is_none() && peer.heard.elapsed() > self.drop_after)
            .map(|peer| peer.number)
            .collect();
        for player in silent {
            let held = self
                .peers
                .iter()
                .filter(|peer| peer.left.is_none() && peer.number != player)
                .filter_map(|peer| peer.acks.get(usize::from(player)).copied())
                .chain([rollback.given_through(PlayerId(player))])
                .max()
                .unwrap_or(0);
            let from = held + 1;
            if let Some(gone) = self.peers.iter_mut().find(|peer| peer.number == player) {
                gone.left = Some(from);
                gone.left_at = Some(Instant::now());
            }
            self.gone.push((player, from));
        }
    }

    /// Sends what this peer decided of dropped players, and passes on each dropped
    /// player's inputs to the peers that lack some before the step it rests from.
    pub(crate) fn send_gone(&mut self) {
        let actions = self.rollback.as_ref().map_or(0, Rollback::actions) as u16;
        let played = self.rollback.as_ref().map_or(0, Rollback::played);
        let dropped: Vec<(u8, u64)> =
            self.peers.iter().filter_map(|peer| Some((peer.number, peer.left?))).collect();
        // A dropped peer that still hears is told, so it ends in words, not a stall.
        for (player, from) in &self.gone {
            if let Some(gone) = self.peers.iter().find(|peer| peer.number == *player) {
                let message = Message::Gone { player: *player, from: *from };
                self.link.send(gone.address, wire::write(self.session, self.me, &message));
            }
        }
        for peer in self.peers.iter().filter(|peer| peer.left.is_none()) {
            for (player, from) in &self.gone {
                let message = Message::Gone { player: *player, from: *from };
                self.link.send(peer.address, wire::write(self.session, self.me, &message));
            }
            for (player, from) in &dropped {
                let lacks = peer.acks.get(usize::from(*player)).copied().unwrap_or(0) + 1;
                let mut values = Vec::new();
                for step in lacks..(*from).min(lacks + MOST_STEPS) {
                    match self.kept.get(&(*player, step)) {
                        Some(given) => values.extend_from_slice(given),
                        None => break,
                    }
                }
                if values.is_empty() {
                    continue;
                }
                let message = Message::Input {
                    player: *player,
                    first: lacks,
                    actions,
                    values,
                    acks: Vec::new(),
                    played,
                };
                self.link.send(peer.address, wire::write(self.session, self.me, &message));
            }
        }
        // What every peer still in holds of a player is kept no longer.
        let peers = &self.peers;
        self.kept.retain(|(player, step), _| lacked(peers, *player, *step));
    }

    /// Gives the rollback, for each player whose peer left, its input at rest from the
    /// step its goodbye named: what every peer does alike.
    pub(crate) fn give_left(&mut self) {
        let Some(rollback) = &mut self.rollback else { return };
        let upto = rollback.played() + 1 + self.plan.window;
        let rest = vec![0.0; rollback.actions()];
        // A player's seat but the host's is the host's to rest (`join.rs`), so its player
        // may come back to it; through a relay, where no seat is open, every peer's own.
        for peer in self.peers.iter().filter(|peer| peer.number == 0 || self.relayed) {
            let Some(from) = peer.left else { continue };
            let player = PlayerId(peer.number);
            for step in from.max(rollback.given_through(player) + 1)..=upto {
                let _ = rollback.give(step, player, &rest);
            }
        }
    }
}
