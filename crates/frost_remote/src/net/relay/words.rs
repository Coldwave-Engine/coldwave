//! What a player's page says to the game (`frost.say`), on its way to every seat: input, so it
//! is of one step for all. A client sends its words one at a time, each again until the relay
//! says it took it (`end_runs`); the relay gives a word the next step whose input of that
//! player's own counts, and sends it with that input (`run_says`). No step is known without its
//! word, so none is certain without it.
//!
//! What is owned is the relay's word (`TOKEN`): of the connect token a seat was taken with, or
//! of a fresh one its page brought into the match (bought just now), which must be of the same
//! game and the same player and name this room or none.

use std::collections::VecDeque;
use std::time::Instant;

use super::clock::{Held, CAP};
use super::server::{hash_game, Client, Relay};
use super::token::Token;
use super::wire::{self, SAID, TOKEN};
use crate::net::wire::{self as net_wire, Message, MOST};

/// How many words of one player's are taken a second, and at once.
const EACH: (f64, f64) = (1.0, 4.0);

/// What a client's page said, and who it is by its token.
#[derive(Default)]
pub(super) struct Says {
    /// The number of the newest word taken.
    pub(super) taken: u32,
    /// How many may come now, and when that was last counted.
    may: f64,
    counted: Option<Instant>,
    /// The lasting id of the token it brought.
    user: Option<String>,
}

impl Says {
    pub(super) fn of(token: Option<&Token>) -> Self {
        Self { user: token.map(|token| token.user.clone()), ..Self::default() }
    }

    fn within(&mut self, now: Instant) -> bool {
        let since = self.counted.map_or(f64::INFINITY, |counted| (now - counted).as_secs_f64());
        self.may = (self.may + since * EACH.0).min(EACH.1);
        self.counted = Some(now);
        let within = self.may >= 1.0;
        self.may -= f64::from(u8::from(within));
        within
    }
}

/// A seat's words: those given a step, as long as the room holds that step, and the one that
/// waits for the next.
#[derive(Default)]
pub(super) struct Words {
    given: VecDeque<(u64, Vec<u8>)>,
    pub(super) waits: Option<Vec<u8>>,
}

impl Words {
    /// An input of the player's own counts at `step`: the word that waits is of that step.
    pub(super) fn at(&mut self, step: u64) {
        if let Some(word) = self.waits.take() {
            while self.given.front().is_some_and(|(old, _)| old + CAP < step) {
                self.given.pop_front();
            }
            self.given.push_back((step, word));
        }
    }
}

/// What the relay says of a player: who they are and what they own, as a token has it.
pub(super) fn of_token(token: &Token) -> Vec<u8> {
    let mut word = vec![TOKEN, token.user.len() as u8];
    word.extend_from_slice(token.user.as_bytes());
    word.extend(token.owned.iter().flat_map(|item| item.to_le_bytes()));
    word
}

/// Writes one seat's inputs after step `known`, as many as fit in `share` bytes, and its
/// words among them: a run up to each word's step, that word, and on from there. How many
/// steps, and whether a word found no room.
pub(super) fn runs(
    out: &mut Vec<u8>,
    (seat, held): (u8, &Held),
    (base, known): (u64, u64),
    width: usize,
    share: usize,
) -> (u64, bool) {
    let (from, mut sent) = (out.len(), known);
    loop {
        let share = share.saturating_sub(out.len() - from);
        let (wrote, word) = run(out, (seat, held), (base, sent), width, share);
        sent += wrote;
        if word != Some(true) || sent >= held.to {
            return (sent - known, word == Some(false));
        }
    }
}

/// One run: how many steps, and whether it ends with a word's step, with the word (`true`) or
/// before it for want of room (`false`).
fn run(
    out: &mut Vec<u8>,
    (seat, held): (u8, &Held),
    (base, known): (u64, u64),
    width: usize,
    share: usize,
) -> (u64, Option<bool>) {
    // A run ends where the ring goes round.
    let start = ((known + 1) % CAP) as usize;
    let mut n = ((held.to - known) as usize).min(CAP as usize - start);
    let word = held.words.given.iter().find(|(step, _)| *step > known);
    if let Some((step, _)) = word {
        n = n.min((step - known) as usize);
    }
    let from = out.len();
    let write = |out: &mut Vec<u8>, n: usize| {
        let values = &held.values[start * width..(start + n) * width];
        wire::run(out, seat, (base, known + 1), values, width, share)
    };
    let wrote = write(out, n);
    match word.filter(|(step, _)| known + wrote as u64 == *step) {
        Some((_, word)) if !wire::run_says(out, from, word) => {
            out.truncate(from);
            let before = if n > 1 { write(out, n - 1) } else { 0 };
            (before as u64, Some(false))
        }
        said => (wrote as u64, said.map(|_| true)),
    }
}

impl Relay {
    /// A client's page said something: taken when it is the next word, the one before has its
    /// step, and it is within its rate; else it comes again.
    pub(super) fn says(&mut self, slot: u32, bytes: &[u8], now: Instant) {
        let client = &mut self.clients[slot as usize];
        let (at, seat) = (client.room as usize, usize::from(client.seat));
        let room = &self.rooms[at];
        let Some((_, number, word)) = wire::read_word(bytes).filter(|(session, ..)| *session == room.session)
        else {
            self.counts.dropped_unread += 1;
            return;
        };
        let next = number == client.says.taken.wrapping_add(1);
        if !next || !room.began || room.held[seat].words.waits.is_some() || !client.says.within(now) {
            return;
        }
        client.says.taken = number;
        let word = match word[0] {
            SAID => word.to_vec(),
            TOKEN => match self.fresh_token(slot, &word[1..]) {
                Ok(word) => word,
                Err(problem) => {
                    let message = Message::Refuse { code: "E0585".to_owned(), problem };
                    self.out = net_wire::write(self.rooms[at].session, wire::RELAY, &message);
                    self.send_to_client(slot);
                    return;
                }
            },
            _ => return,
        };
        self.rooms[at].held[seat].words.waits = Some(word);
    }

    /// What a token brought into a match says, or why it is not taken.
    fn fresh_token(&mut self, slot: u32, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let token = self.token(bytes)?;
        let Client { room, says, .. } = &mut self.clients[slot as usize];
        let room = &self.rooms[*room as usize];
        if hash_game(&self.hasher, &token.game) != room.game {
            return Err(format!("the connect token is for {}, and another game is played here.", token.game));
        }
        if token.room.is_some_and(|code| code != room.code) {
            return Err("the connect token is for another room.".to_owned());
        }
        if says.user.as_ref().is_some_and(|user| *user != token.user) {
            return Err(
                "the connect token is another player's than the one this seat was taken with.".to_owned()
            );
        }
        says.user = Some(token.user.clone());
        Ok(of_token(&token))
    }
}

/// How much of a datagram is left for runs.
pub(super) fn left(out: &[u8]) -> usize {
    (MOST - wire::RUNS_END).saturating_sub(out.len())
}
