//! How soon a player's input reaches the other peer over a link that loses, reorders and
//! repeats datagrams: Duel between two sessions of this program, each player's input held
//! by dice, a step every 16 turns of a millisecond.
//!
//! An input's lateness is counted in steps: the turns from the one its player gave it in
//! to the one the other peer holds it in (every step before it held too), by 16. It is
//! the test's own clock, so a busy machine stretches a turn for both peers alike; what a
//! link holds back and what a peer sends again go by the real clock, so a slower machine
//! only shows inputs sooner. `MOST` is what the peers did before inputs went once a step
//! on a clean link (`pace.rs`)
//! (measured 18 Dec 2026, the worst of five runs of each): a change to what a peer sends
//! must stay within it.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::{NetRequest, PlayerId};

use crate::net::link::{Condition, OPENING};
use crate::net::NetHands;
use crate::session::Session;

/// Turns a step.
const TURNS: u64 = 16;
/// Steps played.
const STEPS: u64 = 300;
/// A step given this soon after the one before it is in time. A peer that gives none for
/// `pace.rs`'s 34 ms sends early, as it should, so the steps a busy machine is late with say
/// nothing of what a step takes.
const IN_TIME: Duration = Duration::from_millis(30);
/// How long after the two met a clean link is taken for one: `pace.rs`'s `HOLD` and a bit.
const SETTLED: Duration = Duration::from_millis(3200);

fn duel(address: &str) -> Session {
    let mut session =
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/game.toml")).unwrap();
    session.game.net_address = Some(address.to_owned());
    session
}

/// What a link did to the inputs of one run.
pub(crate) struct Late {
    /// Of 1,000 inputs, how many came within the step they were given in.
    pub(super) at_once: u64,
    /// The steps within which 99 of 100 came, and the most any took.
    pub(super) p99: u64,
    pub(super) most: u64,
    /// Steps a peer waited at its window, both peers'.
    pub(super) stalls: u64,
    /// The same in turns, of about a millisecond: half the inputs within, 99 of 100 within.
    pub(super) turns: (u64, u64),
    /// Datagrams a peer sent a step played, over the whole game; and a step given in time,
    /// once a clean link is known for one: how many steps those were, both peers'.
    pub(super) sent_a_step: f64,
    pub(super) sent_in_time: f64,
    pub(super) in_time: u64,
    /// Times a peer's game was put back, both peers'.
    pub(super) rollbacks: u64,
}

impl std::fmt::Display for Late {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} in 1,000 inputs in their step, 99 in 100 within {} steps, all within {} (in turns: half within {}, 99 in 100 within {}); {} stalls, {} rollbacks; {:.2} datagrams a step, {:.2} over {} in time",
            self.at_once, self.p99, self.most, self.turns.0, self.turns.1, self.stalls, self.rollbacks, self.sent_a_step, self.sent_in_time, self.in_time
        )
    }
}

struct Side {
    game: Session,
    dice: u64,
    hold: (f32, u64),
    /// The turn each of this side's player's steps was given in.
    gave: Vec<u64>,
    /// The turn each of the other player's steps was held in.
    held: Vec<u64>,
    owed: u64,
    met: Instant,
    /// When it gave its newest step, and what its link had sent then.
    newest: (Instant, u64),
    /// The steps given in time so far, and what its link sent for them.
    in_time: (u64, u64),
}

impl Side {
    fn roll(&mut self) -> u64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        self.dice
    }

    /// Holds the dice's input for the step given next.
    fn hold(&mut self) {
        let step = self.game.net_next_given();
        if self.hold.1 <= step {
            let value = (self.roll() % 3) as f32 - 1.0;
            self.hold = (value, step + 1 + self.roll() % 20);
        }
        self.game.net_hold(&[self.hold.0]);
    }

    /// Writes down what was given and what is held after a turn.
    fn note(&mut self, turn: u64) {
        let net = self.game.net.as_ref().unwrap();
        let Some(rollback) = &net.rollback else { return };
        let other = PlayerId(1 - net.me);
        if net.given.min(STEPS) > self.gave.len() as u64 {
            let (at, sent) = std::mem::replace(&mut self.newest, (Instant::now(), net.link.sent));
            if self.met.elapsed() > SETTLED && at.elapsed() < IN_TIME {
                self.in_time = (self.in_time.0 + 1, self.in_time.1 + net.link.sent - sent);
            }
        }
        while (self.gave.len() as u64) < net.given.min(STEPS) {
            self.gave.push(turn);
        }
        while (self.held.len() as u64) < rollback.given_through(other).min(STEPS) {
            self.held.push(turn);
        }
    }
}

/// Plays `STEPS` steps of Duel between two peers whose links are both as `condition`
/// says, and requires both to confirm every step with the same checksums.
pub(crate) fn played_over(condition: Condition) -> Late {
    played_met(condition, &mut |sides| {
        sides[0].game.net_asked.push(NetRequest::Host { address: None });
        sides[0].net_answer(NetHands::Held).unwrap();
        sides[1].game.net_asked.push(NetRequest::Join { address: None });
    })
}

/// The same, the two sessions opened by `meet` (a host and a joiner, as a game's menu
/// asks for them; or through a relay).
pub(crate) fn played_met(condition: Condition, meet: &mut dyn FnMut(&mut [&mut Session; 2])) -> Late {
    let address = format!(
        "127.0.0.1:{}",
        std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    );
    let mut sides: Vec<Side> = (0..2_u64)
        .map(|k| Side {
            game: duel(&address),
            dice: (condition.seed + k + 1) * 0x9e37_79b9,
            hold: (0.0, 0),
            gave: Vec::new(),
            held: Vec::new(),
            owed: 0,
            met: Instant::now(),
            newest: (Instant::now(), 0),
            in_time: (0, 0),
        })
        .collect();
    {
        let [one, two] = &mut sides[..] else { unreachable!("two sides") };
        meet(&mut [&mut one.game, &mut two.game]);
    }
    let begun = Instant::now();
    while !sides.iter().all(|side| side.game.net_live()) {
        for side in &mut sides {
            side.game.net_answer(NetHands::Held).unwrap();
            assert_eq!(side.game.net_state().refused, None);
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "the two never met");
        std::thread::sleep(Duration::from_millis(1));
    }
    for (k, side) in sides.iter_mut().enumerate() {
        side.game.net.as_mut().unwrap().condition(Condition { seed: condition.seed + k as u64, ..condition });
        side.met = Instant::now();
    }
    let sent_before: u64 = sides.iter().map(|side| side.game.net.as_ref().unwrap().link.sent).sum();
    let mut turn = 0_u64;
    while !sides.iter().all(|side| side.game.net_done(STEPS)) {
        for side in &mut sides {
            side.hold();
            side.game.net_pump(NetHands::Held).unwrap();
            if turn.is_multiple_of(TURNS) {
                side.owed += 1;
            }
            if side.owed > 0 && side.game.net_report().is_some_and(|report| report.played < STEPS) {
                side.hold();
                if side.game.net_step(NetHands::Held, STEPS).unwrap() {
                    side.owed -= 1;
                }
            }
            side.note(turn);
        }
        turn += 1;
        assert!(turn < STEPS * TURNS * 20, "the game never ended: {condition:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
    let reports: Vec<_> = sides.iter().map(|side| side.game.net_report().unwrap()).collect();
    assert_eq!(reports[0].sums.len() as u64, STEPS, "{condition:?}");
    assert_eq!(reports[0].sums, reports[1].sums, "the two worlds, step by step: {condition:?}");
    let mut late: Vec<u64> = Vec::new();
    for (here, there) in [(0, 1), (1, 0)] {
        assert_eq!(sides[here].held.len() as u64, STEPS, "{condition:?}");
        late.extend(
            sides[here].held.iter().zip(&sides[there].gave).map(|(held, gave)| held.saturating_sub(*gave)),
        );
    }
    late.sort_unstable();
    let turns = (late[late.len() / 2], late[(late.len() - 1) * 99 / 100]);
    late.iter_mut().for_each(|turns| *turns /= TURNS);
    let sent: u64 = sides.iter().map(|side| side.game.net.as_ref().unwrap().link.sent).sum();
    let steps: u64 = reports.iter().map(|report| report.played).sum();
    let (in_time, for_them) =
        sides.iter().fold((0, 0), |all, side| (all.0 + side.in_time.0, all.1 + side.in_time.1));
    Late {
        at_once: late.iter().filter(|steps| **steps == 0).count() as u64 * 1000 / late.len() as u64,
        p99: late[(late.len() - 1) * 99 / 100],
        most: *late.last().unwrap(),
        turns,
        stalls: reports.iter().map(|report| report.counters.stalls).sum(),
        sent_a_step: (sent - sent_before) as f64 / steps as f64,
        sent_in_time: for_them as f64 / in_time as f64,
        in_time,
        rollbacks: reports.iter().map(|report| report.counters.rollbacks).sum(),
    }
}

/// The links of the test: a share lost alone, lost and out of order (20 ms give or take
/// 15, so a datagram passes the one before it), and lost with one in five sent twice.
pub(super) fn links() -> Vec<(&'static str, Condition)> {
    let mut links = Vec::new();
    for (percent, loss) in [(5, 0.05), (20, 0.2), (50, 0.5)] {
        let lost = Condition { loss, seed: 7 + percent, ..Condition::default() };
        links.push(("lost", lost));
        links.push(("lost, out of order", Condition { latency_ms: 20, jitter_ms: 15, ..lost }));
        links.push(("lost, sent twice", Condition { duplicate: 0.2, ..lost }));
    }
    links
}

/// Every link at once, each on a thread of its own: what each did, in `links`' order.
pub(super) fn every_link() -> Vec<(&'static str, Condition, Late)> {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    std::thread::scope(|scope| {
        let runs: Vec<_> = links()
            .into_iter()
            .map(|(name, condition)| (name, condition, scope.spawn(move || played_over(condition))))
            .collect();
        runs.into_iter().map(|(name, condition, run)| (name, condition, run.join().unwrap())).collect()
    })
}

/// The steps within which 99 of 100 inputs came, and the most one took, before inputs
/// went once a step: `links`' order.
const MOST: [(u64, u64); 9] = [(0, 0), (1, 2), (0, 0), (0, 1), (1, 2), (0, 1), (1, 2), (2, 4), (1, 2)];

#[test]
fn inputs_come_as_soon_over_a_link_that_loses_reorders_and_repeats() {
    let all = every_link();
    for (name, condition, late) in &all {
        println!("{:.0}% {name}: {late}", condition.loss * 100.0);
    }
    for ((name, condition, late), (p99, most)) in all.into_iter().zip(MOST) {
        assert!(
            late.p99 <= p99 && late.most <= most,
            "{:.0}% {name}: 99 of 100 inputs within {} steps and all within {}, where {p99} and {most} were: {late}",
            condition.loss * 100.0,
            late.p99,
            late.most
        );
    }
}

/// On a link that loses nothing a peer sends its inputs once a step, once the link is
/// taken for clean (3 s), and every input still comes in the step it was given in; on
/// one that loses 5 in 100 it goes on sending early, as it always did.
#[test]
fn a_clean_link_carries_one_datagram_a_step_and_a_losing_one_more() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let clean = played_over(Condition::default());
    println!("clean: {clean}");
    // One a step, and a checksum every 30 steps.
    assert!(clean.in_time >= 20 && clean.sent_in_time <= 1.25, "{clean}");
    assert_eq!((clean.p99, clean.most, clean.stalls), (0, 0, 0), "{clean}");
    let losing = played_over(Condition { loss: 0.05, seed: 3, ..Condition::default() });
    println!("5% lost: {losing}");
    assert!(losing.in_time >= 20 && losing.sent_in_time >= 3.0, "{losing}");
}
