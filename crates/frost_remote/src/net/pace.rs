//! When a peer sends its inputs (`Net::due`): once for each new input, which in steady
//! play is once a step. Early, every 4 ms, only while there is a reason: the link is not
//! known to be clean (`Net::careful`: a peer said a datagram of ours did not come in the
//! last 3 s, has not said yet, or the game began less than 3 s ago), or this peer gives
//! no new input (it waits at its window, has played all it was asked, or is paused) and
//! something is owed: an input a peer has not acknowledged, an acknowledgement of what
//! came since the last round, a player dropped or a seat open. With nothing owed, every
//! 50 ms, to be heard.
//!
//! Until 18 Dec 2026 inputs went on every played step and every 4 ms whatever the link:
//! 255 datagrams a second to a peer where 60 steps were played. The 4 ms were what a
//! lost datagram cost (its turn), how soon a peer that waits is acknowledged, and how a
//! peer that plays nothing stays heard; each is kept where it is needed, and
//! `tests/loss.rs` holds that inputs come as soon as they did.

use std::time::{Duration, Instant};

use frost_core::PlayerId;

use super::peer::{Net, Peer, MOST_STEPS};
use super::wire;

/// How soon inputs go again while there is a reason to send early.
pub(super) const EARLY: Duration = Duration::from_millis(4);
/// How often a peer with nothing to say says so, to be heard.
const ALIVE: Duration = Duration::from_millis(50);
/// How long after its newest input a peer still counts as giving inputs: two steps.
const STEPPING: Duration = Duration::from_millis(34);
/// How long a link that lost a datagram is sent to early, and a new one before it is
/// taken for clean.
pub(super) const HOLD: Duration = Duration::from_secs(3);
/// In a datagram's acknowledgements, under player numbers no game has (`wire::NO_PLAYER`):
/// the number of this datagram of inputs to its receiver, counted from 1; the newest
/// number of the receiver's that came; and of the 32 numbers before that one, which did
/// not come, the nearest in the lowest bit. So the sender of inputs is told of each
/// datagram whether it came, 33 times over: an acknowledgement lost on its way back
/// takes nothing with it. This is Glenn Fiedler's acknowledgement (a newest number and a
/// field of bits for those before it; "Reliability and Congestion Avoidance over UDP",
/// 2008, and his `reliable` library's packet header), written here from his description.
/// It is of datagrams, not of steps: a step is in every datagram until it is
/// acknowledged, so which steps came says nothing of what the link lost.
pub(super) const NUMBER: u8 = 254;
pub(super) const HEARD: u8 = 253;
pub(super) const MISSING: u8 = 252;

impl Net {
    /// Whether inputs go this turn: see the top of this file.
    pub(super) fn due(&self, moved: bool) -> bool {
        if self.given != self.told {
            return true;
        }
        let early = if self.told_at.elapsed() < STEPPING { self.careful() } else { self.owes() };
        let since = self.sent.elapsed();
        (early && (moved || since >= EARLY)) || since >= ALIVE
    }

    /// Whether the link to some peer is not known to be clean: it lost a datagram of ours
    /// lately, as the peer said, or the peer has not said yet.
    fn careful(&self) -> bool {
        Instant::now() < self.careful
            || self.peers.iter().any(|peer| peer.left.is_none() && peer.judged.is_none())
    }

    /// Whether a peer waits for something of this one's: see the top of this file.
    fn owes(&self) -> bool {
        self.owing
            || self.late.is_some()
            || !self.gone.is_empty()
            || !self.open.is_empty()
            || self.peers.iter().any(|peer| match peer.left {
                None => peer.acked < self.given,
                Some(_) => !self.kept.is_empty(),
            })
    }
}

impl Net {
    /// Sends each other peer our player's inputs it has not acknowledged, and what we
    /// hold of every player. A datagram allocates nothing: its values, its
    /// acknowledgements and its bytes are written into memory the session keeps, and
    /// the link's thread keeps the last one in the memory of the one before.
    pub(super) fn send_inputs(&mut self) {
        let Some(rollback) = &self.rollback else { return };
        // A late joiner acknowledges its own seat too: the host gives it at rest before
        // the joiner's step.
        let late = self.open.contains_key(&self.me);
        let (mut values, mut acks) = std::mem::take(&mut self.spare);
        acks.clear();
        acks.extend(
            (0..self.players)
                .filter(|p| *p != self.me || late)
                .map(|p| (p, rollback.given_through(PlayerId(p)))),
        );
        let actions = rollback.actions() as u16;
        let played = rollback.played();
        // What every peer holds is kept no longer.
        let held = self
            .peers
            .iter()
            .filter(|peer| peer.left.is_none())
            .map(|peer| peer.acked)
            .min()
            .unwrap_or(self.given);
        while self.own.first_key_value().is_some_and(|(step, _)| *step <= held) {
            self.own.pop_first();
        }
        for peer in self.peers.iter_mut().filter(|peer| peer.left.is_none()) {
            // From the first step it lacks that is still kept: a late joiner can lack what
            // the others held and was let go before it was heard of, which the host passes on.
            let kept = self.own.keys().next().copied().unwrap_or(self.given + 1);
            let first = (peer.acked + 1).max(kept);
            values.clear();
            for (_, given) in self.own.range(first..first + MOST_STEPS) {
                values.extend_from_slice(given);
            }
            peer.sequence += 1;
            acks.extend([(NUMBER, peer.sequence), (HEARD, peer.heard_to), (MISSING, peer.missing())]);
            let inputs =
                wire::Input { player: self.me, first, actions, values: &values, acks: &acks, played };
            wire::write_input(&mut self.bytes, self.session, self.me, &inputs);
            acks.truncate(acks.len() - 3);
            let mut answering = self.link.answering();
            match answering.last.iter_mut().find(|(at, _)| *at == peer.address) {
                Some((_, last)) => self.bytes.clone_into(last),
                None => answering.last.push((peer.address, self.bytes.clone())),
            }
            drop(answering);
            self.link.send(peer.address, &self.bytes);
        }
        self.spare = (values, acks);
        if self.given > self.told {
            self.told_at = Instant::now();
        }
        self.told = self.given;
        self.owing = false;
    }
}

impl Peer {
    /// Its datagram of inputs with this number came.
    pub(super) fn numbered(&mut self, number: u64) {
        if self.heard_to == 0 {
            // The first to come: what was before it is not counted against the link.
            self.seen = u32::MAX;
        } else if number > self.heard_to {
            let passed = number - self.heard_to;
            let kept = if passed < 32 { self.seen << passed } else { 0 };
            self.seen = kept | if passed <= 32 { 1 << (passed - 1) } else { 0 };
        } else if let Some(bit) = 1_u32.checked_shl((self.heard_to - number).wrapping_sub(1) as u32) {
            self.seen |= bit;
        }
        self.heard_to = self.heard_to.max(number);
    }

    /// The numbers before the newest of its datagrams that did not come: what it is told.
    pub(super) fn missing(&self) -> u64 {
        u64::from(!self.seen)
    }

    /// It heard our datagrams up to number `heard`, but those of `missing`. True when
    /// one is missing that was not known to be: the link lost it (or brought it late,
    /// which a careful sender is right for too).
    pub(super) fn says_heard(&mut self, heard: u64, missing: u64) -> bool {
        let judged = self.judged.unwrap_or(0);
        self.judged = Some(judged.max(heard.saturating_sub(1)));
        // Bit `i` is number `heard - 1 - i`: those above what was judged before.
        let new = heard.saturating_sub(1).saturating_sub(judged);
        let fresh = if new >= 32 { u64::from(u32::MAX) } else { (1_u64 << new) - 1 };
        missing & fresh != 0 || new > 32
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::Peer;

    /// What came and what did not is told for the 32 datagrams before the newest, in any
    /// order they come, and each loss is news once.
    #[test]
    fn a_peer_is_told_which_of_its_datagrams_came_and_each_loss_once() {
        let mut here = Peer::new(1, SocketAddr::from(([127, 0, 0, 1], 9)));
        for number in [3, 4, 6, 9, 8] {
            here.numbered(number);
        }
        assert_eq!(
            (here.heard_to, here.missing()),
            (9, 0b1010),
            "7 and 5 did not come; 1 and 2 are not counted"
        );
        here.numbered(5);
        here.numbered(5);
        assert_eq!(here.missing(), 0b10);
        here.numbered(50);
        assert_eq!(here.missing(), u64::from(u32::MAX), "none of the 32 before it");
        here.numbered(49);
        here.numbered(18);
        assert_eq!(here.missing(), u64::from(u32::MAX) ^ 1 ^ (1 << 31));

        let mut there = Peer::new(0, SocketAddr::from(([127, 0, 0, 1], 9)));
        assert!(there.judged.is_none());
        assert!(!there.says_heard(9, 0), "all came");
        assert!(there.says_heard(12, 0b10), "10 did not");
        assert!(!there.says_heard(12, 0b10), "said before");
        assert!(!there.says_heard(13, 0b100), "and again, one on");
        assert!(there.says_heard(14, 0b1001), "13 did not");
        assert!(!there.says_heard(11, 0b1), "an older word");
        assert!(there.says_heard(100, 0), "more passed than a word tells of");
    }
}
