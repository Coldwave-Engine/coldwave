//! The relay's part in a late joiner's fetching the game's moment. The relay holds inputs
//! and plays nothing, so another player sends it: whoever comes in late asks the relay
//! (`Hello`), which asks a player who is there; what that one answers (`Seat`, and the
//! moment in `Chunk`s) goes to everyone who asks just then, once each, and what they lack
//! (`Missing`) back to it. The players' half is `seat.rs`.
//!
//! A moment's physics is read by C and C++ that trust what a hash cannot vouch for
//! (`snapshot/moment.rs`): one made to be wrong may write where it should not. In a browser
//! that is the page's own memory. A program outside one takes a moment only in a room it was
//! given the code of, as it would join a host it was given the address of; asking for any
//! room, it is put in one it can play from step 1, and never handed a moment.

use std::time::{Duration, Instant};

use super::rooms::Room;
use super::server::{At, Client, Relay, NONE};
use crate::net::wire::{self as net_wire, Message};

/// How long a player who asked for the moment, or sends it, counts as doing so.
const LATELY: Duration = Duration::from_secs(1);
/// How many bytes of a moment a player may send a second, beside its rate: what a home
/// line sends, so a megabyte comes in under a second.
const MOST_CHUNKS: u32 = 1_500_000;

impl Room {
    /// The person who can send the game's moment to a client: one heard from lately who is not
    /// fetching it, a browser to a browser and a desktop program to its like where there is
    /// one, because 2D physics is kept as a machine's pointers lie (`snapshot/moment.rs`).
    fn giver(&self, clients: &[Client], to: Option<At>, now: Instant) -> Option<u8> {
        let web = |at: At| matches!(at, At::Web(..));
        let alike = |client: &Client| to.is_none_or(|to| web(to) == web(client.address));
        self.persons(clients)
            .filter(|(_, client)| now - client.heard < LATELY && client.fetches.is_none())
            // Of those, the one furthest on, who is the nearest: the lowest of two alike.
            .max_by_key(|(seat, client)| (alike(client), self.held[*seat].newest, std::cmp::Reverse(*seat)))
            .map(|(seat, _)| seat as u8)
    }
}

impl Relay {
    /// Whether a room has someone to play with: one that waits for players, or whose game a
    /// person plays now.
    pub(super) fn plays(&self, room: &Room, now: Instant) -> bool {
        !room.began || room.giver(&self.clients, None, now).is_some()
    }

    /// Counts a chunk of the moment a player sends: whether it is within what it may.
    pub(super) fn may_supply(&mut self, slot: u32, bytes: usize) -> bool {
        let client = &mut self.clients[slot as usize];
        client.chunks = client.chunks.saturating_add(bytes as u32);
        let within = client.chunks <= MOST_CHUNKS;
        self.counts.dropped_rate += u64::from(!within);
        within
    }

    /// A late joiner asks for the moment, or for the chunks it lacks: passed on to the
    /// player who sends it, chosen now when there is none.
    pub(super) fn asks_moment(&mut self, slot: u32, bytes: &[u8], now: Instant) {
        let client = &self.clients[slot as usize];
        let (at, seat) = (client.room as usize, client.seat);
        let room = &self.rooms[at];
        if !room.began || net_wire::sender(bytes) != Some((room.session, seat)) {
            self.counts.dropped_unread += 1;
            return;
        }
        if client.among_strangers {
            let problem = "this machine fell more than eight seconds behind the others, and in a room it did not name it takes the game from nobody: join again.".to_owned();
            let message = Message::Refuse { code: "E0567".to_owned(), problem };
            self.out = net_wire::write(room.session, super::wire::RELAY, &message);
            self.send_to_client(slot);
            return;
        }
        // The one it asked before, while that one is there; itself is no one yet.
        let asked = *self.clients[slot as usize].fetches.get_or_insert((seat, now));
        let (room, client) = (&self.rooms[at], &self.clients[slot as usize]);
        let there = |giver: &u8| {
            let slot = room.seats[usize::from(*giver)];
            *giver != seat && slot != NONE && now - self.clients[slot as usize].heard < LATELY
        };
        let before = Some(asked.0).filter(there);
        let giver = before.or_else(|| room.giver(&self.clients, Some(client.address), now));
        let Some(giver) = giver else { return };
        let to = room.seats[usize::from(giver)];
        self.clients[slot as usize].fetches = Some((giver, now));
        self.out.clear();
        self.out.extend_from_slice(bytes);
        self.send_to_client(to);
    }

    /// What the player who sends the moment says: to everyone who asked for it lately.
    pub(super) fn gives_moment(&mut self, slot: u32, bytes: &[u8], now: Instant) {
        let client = &self.clients[slot as usize];
        let (at, seat) = (client.room as usize, client.seat);
        if net_wire::sender(bytes) != Some((self.rooms[at].session, seat)) {
            self.counts.dropped_unread += 1;
            return;
        }
        self.out.clear();
        self.out.extend_from_slice(bytes);
        for other in self.rooms[at].seats.into_iter().filter(|other| *other != NONE) {
            let fetches = self.clients[other as usize].fetches;
            if fetches.is_some_and(|(giver, asked)| giver == seat && now - asked < LATELY) {
                self.send_to_client(other);
            }
        }
    }
}
