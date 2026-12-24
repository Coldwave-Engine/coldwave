//! The relay keeps the time: nobody waits for a slow player, and a seat with no person in
//! it goes on.
//!
//! Every seat of a room whose game has begun has one input for each step, and the relay
//! rules which. A person's is the one that came in time. When it has not come `[net]
//! late_ms` after the others', the relay rules that the seat held what it held last, tells
//! every seat, the late one too, and that is the input: whoever played another plays the
//! step again. A pointer's motion is not held: it is ruled 0, and its player's machine gives
//! what was lost with its next input (`Rollback::guess`).
//!
//! A seat with no person (nobody took it, its person left, or nothing of theirs came in time
//! for [`SILENT`]) is away: its input is `AWAY`, which the game reads as "no person"
//! (`input.person`) and plays with a bot of its own. It is a person's again from the first
//! step whose input comes in time.
//!
//! What "the others" are at is the middle one of the persons heard from lately
//! ([`Room::head`]): of eight, four slow machines do not hold the game back and four fast
//! ones do not hurry it; of two, the one ahead. Nothing here runs by itself: each datagram
//! of inputs that comes moves the room on, so a room nobody plays in stands still.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::rooms::Room;
use super::server::{Client, NONE};
use super::words::Words;
use super::SEATS;
use crate::net::rollback::AWAY;

/// The steps of each seat's inputs a room holds, a bit over 8 s: what a player may be
/// behind and play on by the inputs alone. Further behind, or new, it fetches the game's
/// moment from another player.
pub(crate) const CAP: u64 = 512;
/// How long a person may give no input in time before the seat is away.
pub(super) const SILENT: Duration = Duration::from_secs(2);
/// How lately a person was heard to count for where the others are.
const LATELY: Duration = Duration::from_millis(150);
/// How far past what the others have given a seat may give: past it, let go.
const AHEAD: u64 = 64;
/// How many steps a second the relay rules at most, past what everyone gave, and at once: a
/// little over a game's 60, so a player who gives far ahead does not run the others' time.
const RULED: (f64, f64) = (66.0, 16.0);

/// One seat's inputs, ruled up to `to`: the last [`CAP`] steps.
#[derive(Default)]
pub(super) struct Held {
    pub(super) to: u64,
    pub(super) values: Vec<f32>,
    /// Whether no person plays it now.
    pub(super) away: bool,
    /// The step a person's input first counted from, since it was last away.
    pub(super) from: u64,
    /// The newest step its client gave, in time or not.
    pub(super) newest: u64,
    /// How many steps before it was ruled that one came; none or fewer: too late.
    pub(super) early: i64,
    /// When an input of its own last came in time.
    own: Option<Instant>,
    /// What its page said.
    pub(super) words: Words,
}

impl Held {
    pub(super) fn begun(width: u16, person: bool, words: Words, now: Instant) -> Self {
        Self {
            words,
            values: vec![0.0; CAP as usize * usize::from(width)],
            away: !person,
            from: 1,
            own: Some(now),
            ..Self::default()
        }
    }

    /// Rules every step up to `upto`: `AWAY` while no person plays it, else what it held last,
    /// and of `motions` none.
    fn fill(&mut self, upto: u64, width: usize, motions: u32) {
        while self.to < upto {
            let from = (self.to % CAP) as usize * width;
            self.to += 1;
            let at = (self.to % CAP) as usize * width;
            match self.away {
                true => self.values[at..at + width].fill(AWAY),
                false => {
                    self.values.copy_within(from..from + width, at);
                    let row = self.values[at..at + width].iter_mut().zip(0..32);
                    row.filter(|(_, action)| motions >> action & 1 == 1).for_each(|(value, _)| *value = 0.0);
                }
            }
        }
    }
}

/// Where a room's time stands.
pub(super) struct Clock {
    /// How long after the others' a person's input may come.
    late: Duration,
    /// Where the others were, and since when: the steps they gave, growing.
    heads: VecDeque<(u64, Instant)>,
    /// The newest step that is late now.
    pub(super) passed: u64,
    /// How many steps may be ruled now, and when that was last counted.
    may: f64,
    counted: Instant,
}

impl Clock {
    pub(super) fn new(late_ms: u16, now: Instant) -> Self {
        Self {
            late: Duration::from_millis(u64::from(late_ms)),
            heads: VecDeque::new(),
            passed: 0,
            may: 0.0,
            counted: now,
        }
    }

    /// The newest step whose input is late now, while the others are at `head`. They may be
    /// further back than what was ruled, once the one who was ahead is not heard: no step is
    /// late twice.
    fn due(&mut self, head: u64, now: Instant) -> u64 {
        if self.heads.back().map_or(self.passed, |(step, _)| *step) < head {
            self.heads.push_back((head, now));
        }
        let mut due = self.passed;
        while let Some((step, _)) = self.heads.front().filter(|(_, since)| now - *since >= self.late) {
            due = *step;
            self.heads.pop_front();
        }
        due
    }
}

impl Room {
    /// The clients of the persons who play now, by seat.
    pub(super) fn persons<'a>(&'a self, clients: &'a [Client]) -> impl Iterator<Item = (usize, &'a Client)> {
        let playing = |(seat, slot): (usize, &u32)| {
            (*slot != NONE && !self.held[seat].away).then(|| (seat, &clients[*slot as usize]))
        };
        self.seats.iter().enumerate().filter_map(playing)
    }

    /// The step the others are at: the middle one of the newest steps given by the persons
    /// heard from lately, the later of two.
    fn head(&self, clients: &[Client], now: Instant) -> u64 {
        let (mut given, mut n) = ([0_u64; SEATS], 0);
        for (seat, _) in self.persons(clients).filter(|(_, client)| now - client.heard < LATELY) {
            given[n] = self.held[seat].newest;
            n += 1;
        }
        given[..n].sort_unstable_by(|one, other| other.cmp(one));
        if n == 0 {
            0
        } else {
            given[n.div_ceil(2) - 1]
        }
    }

    /// A seat gives its inputs from step `first` on: those not ruled yet count, and the time
    /// moves on. How many counted.
    pub(super) fn give(
        &mut self,
        seat: usize,
        first: u64,
        rows: &[f32],
        clients: &[Client],
        now: Instant,
    ) -> u64 {
        let (width, motions) = (usize::from(self.actions), self.motions);
        let steps = (rows.len() / width) as u64;
        let mut counted = 0;
        if steps > 0 {
            let others = self.persons(clients).filter(|(other, _)| *other != seat);
            let most =
                others.map(|(other, _)| self.held[other].to).min().unwrap_or(self.held[seat].to) + AHEAD;
            let passed = self.clock.passed;
            let held = &mut self.held[seat];
            held.newest = held.newest.max(first.saturating_add(steps - 1).min(most));
            held.early = held.newest as i64 - if held.away { held.to } else { passed } as i64;
            for (step, row) in (first..).zip(rows.chunks_exact(width)) {
                if step <= held.to {
                    continue;
                }
                // Only finite numbers are an input; what says "no person" is the relay's to say.
                if step > most || row.iter().any(|value| !value.is_finite()) {
                    break;
                }
                // One who was away, or behind, has given none for the steps before.
                held.fill(step - 1, width, motions);
                if held.away {
                    (held.away, held.from) = (false, step);
                }
                held.to = step;
                held.values[(step % CAP) as usize * width..][..width].copy_from_slice(row);
                held.own = Some(now);
                held.words.at(step);
                counted += 1;
            }
        }
        self.rule(clients, now);
        counted
    }

    /// Rules what is late, and the inputs of the seats that are away as far as the others are.
    fn rule(&mut self, clients: &[Client], now: Instant) {
        let head = self.head(clients, now);
        let floor = self.persons(clients).map(|(seat, _)| self.held[seat].to).min().unwrap_or(0);
        let clock = &mut self.clock;
        let due = clock.due(head, now);
        clock.may = (clock.may + (now - clock.counted).as_secs_f64() * RULED.0).min(RULED.1);
        clock.counted = now;
        // What everyone gave is ruled already, however fast they play.
        let given = clock.passed.max(floor.min(due));
        let ruled = due.min(given + clock.may as u64);
        clock.may -= (ruled - given) as f64;
        if ruled < due {
            clock.heads.push_front((due, now - clock.late));
        }
        clock.passed = ruled;
        let width = usize::from(self.actions);
        for held in &mut self.held[..usize::from(self.players)] {
            if !held.away && held.to < ruled && held.own.is_some_and(|own| now - own > SILENT) {
                held.away = true;
            }
            held.fill(if held.away { head.max(ruled) } else { ruled }, width, self.motions);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_late_once_though_the_others_fall_back() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut clock = Clock::new(100, began);
        assert_eq!((clock.due(10, at(0)), clock.due(12, at(50))), (0, 0), "not late yet");
        assert_eq!(clock.due(12, at(100)), 10);
        assert_eq!(clock.due(12, at(150)), 12);
        clock.passed = 12;
        // The one who was at 12 is not heard for a while: the others are at 9, and then go on.
        assert_eq!((clock.due(9, at(200)), clock.due(9, at(300))), (12, 12));
        assert_eq!((clock.due(13, at(350)), clock.due(14, at(450))), (12, 13));
    }
}
