//! Who is in a relay's room, and when its game begins.
//!
//! A room waits until as many players as its game begins with are there, and the relay
//! says when that is: every player in it is told the same seats, and the game's first step
//! is the same everywhere. While it waits, each player asks twice a second who is in
//! (`ROOM`, which the relay also sends by itself when it changes), and one that has not
//! asked for two seconds is not there: its page is hidden, or its connection was cut. It
//! keeps its seat all the same ([`Relay::keeps`]), because the one who made a room is
//! often in another program just then, sending its link.
//!
//! A game that has begun goes on: a seat nobody has is played by the game's own bot
//! (`clock.rs`), and whoever comes takes it over, at once where the room still holds every
//! input since the first step, else once another player sent them the game's moment
//! (`moment.rs`).

use std::time::{Duration, Instant};

use super::clock::{Clock, Held, CAP};
use super::secure::Connection;
use super::server::{At, Client, Relay, NONE};
use super::settings::Log;
use super::token::Token;
use super::wire::{self, Code};
use super::words::{self, Says};
use super::SEATS;
use crate::net::transport::Room as Now;

/// How long after its last datagram a player is still there.
const THERE: Duration = Duration::from_secs(2);
/// How long a player that is not there keeps its seat before the game begins: in a room
/// joined by its code, and in one any player is put in.
const KEEPS_BY_CODE: Duration = Duration::from_secs(600);
const KEEPS_LISTED: Duration = Duration::from_secs(10);

pub(super) struct Room {
    pub(super) code: Code,
    pub(super) session: u32,
    pub(super) game: u64,
    pub(super) files: u64,
    /// The width of every player's step, said when the room was made.
    pub(super) actions: u16,
    /// Which of them are a pointer's motion, a bit each.
    pub(super) motions: u32,
    pub(super) players: u8,
    /// How many players there begin its game.
    pub(super) begin_with: u8,
    /// Whether a player who names no room may be put in it.
    pub(super) listed: bool,
    pub(super) seats: [u32; SEATS],
    /// Whether its game has begun; every seat's inputs since; and where its time stands.
    pub(super) began: bool,
    pub(super) held: [Held; SEATS],
    pub(super) clock: Clock,
    /// Checksums not yet compared: a step, each seat's, which seats sent.
    pub(super) sums: [(u64, [u64; SEATS], u32); 16],
    /// The first step at which one player's world differs, and whose.
    pub(super) differs: Option<(u64, u8)>,
}

impl Room {
    pub(super) fn seated(&self) -> u8 {
        self.seats.iter().filter(|slot| **slot != NONE).count() as u8
    }

    /// The first seat no one has.
    pub(super) fn free_seat(&self) -> Option<u8> {
        let seats = &self.seats[..usize::from(self.players)];
        seats.iter().position(|slot| *slot == NONE).map(|free| free as u8)
    }

    /// Whether a client that holds every seat's inputs up to `acked` lacks some the room no
    /// longer holds: it needs the game's moment.
    pub(super) fn late(&self, acked: &[u64; SEATS]) -> bool {
        self.held.iter().zip(acked).any(|(held, acked)| held.to > acked + CAP)
    }

    /// Whether whoever comes now has the time to play it from step 1 by its inputs.
    pub(super) fn young(&self) -> bool {
        self.held.iter().all(|held| held.to <= CAP / 2)
    }
}

/// What a room is made for.
pub(super) struct Made {
    pub(super) game: u64,
    pub(super) files: u64,
    pub(super) actions: u16,
    pub(super) motions: u32,
    pub(super) players: u8,
    pub(super) begin_with: u8,
    pub(super) late_ms: u16,
    pub(super) listed: bool,
}

impl Relay {
    pub(super) fn make_room(&mut self, made: &Made, now: Instant) -> u32 {
        let code = loop {
            self.made += 1;
            let mut n = std::hash::BuildHasher::hash_one(&self.hasher, self.made);
            let mut code = [0_u8; 6];
            for symbol in &mut code {
                *symbol = wire::SYMBOLS[(n % 31) as usize];
                n /= 31;
            }
            if !self.by_code.contains_key(&code) {
                break code;
            }
        };
        let session = loop {
            self.made += 1;
            let session = (std::hash::BuildHasher::hash_one(&self.hasher, (self.made, 1)) as u32).max(1);
            if !self.by_session.contains_key(&session) {
                break session;
            }
        };
        let room = Room {
            code,
            session,
            game: made.game,
            files: made.files,
            actions: made.actions,
            motions: made.motions,
            players: made.players,
            begin_with: made.begin_with.clamp(1, made.players),
            listed: made.listed,
            seats: [NONE; SEATS],
            began: false,
            held: Default::default(),
            clock: Clock::new(made.late_ms, now),
            sums: [(0, [0; SEATS], 0); 16],
            differs: None,
        };
        let at = match self.free_rooms.pop() {
            Some(at) => {
                self.rooms[at as usize] = room;
                at
            }
            None => {
                self.rooms.push(room);
                (self.rooms.len() - 1) as u32
            }
        };
        self.by_code.insert(code, at);
        self.by_session.insert(session, at);
        self.counts.rooms_made += 1;
        self.log(Log::Info, || {
            format!(
                "\"event\":\"room\",\"room\":\"{}\",\"players\":{}",
                String::from_utf8_lossy(&code),
                made.players
            )
        });
        at
    }

    /// Seats a client in a room, and tells it so; the others are told of it, and the game
    /// begins when it is the last one waited for.
    pub(super) fn seat(
        &mut self,
        address: At,
        (room, seat): (u32, u8),
        now: Instant,
        (connection, asked_by): (Connection, ([u8; 32], [u8; 16])),
        token: Option<&Token>,
        among_strangers: bool,
    ) {
        let client = Client {
            address,
            room,
            seat,
            heard: now,
            alive: now,
            second: now,
            datagrams: 0,
            bytes: 0,
            acked: [0; SEATS],
            sent: [0; SEATS],
            fetches: None,
            chunks: 0,
            among_strangers,
            connection,
            asked_by,
            says: Says::of(token),
        };
        let slot = match self.free_clients.pop() {
            Some(slot) => {
                self.clients[slot as usize] = client;
                slot
            }
            None => {
                self.clients.push(client);
                (self.clients.len() - 1) as u32
            }
        };
        self.by_address.insert(address, slot);
        self.count_client(address, 1);
        self.counts.clients_made += 1;
        self.counts.clients_most = self.counts.clients_most.max(self.by_address.len() as u64);
        self.rooms[room as usize].seats[usize::from(seat)] = slot;
        self.rooms[room as usize].held[usize::from(seat)].words.waits = token.map(words::of_token);
        self.answer_room(slot, now);
        if !self.begin_when_full(room, now) {
            self.tell_the_others(room, slot, now);
        }
    }

    /// The seats whose player is there now, a bit each.
    fn there(&self, room: &Room, now: Instant) -> u32 {
        room.seats
            .iter()
            .enumerate()
            .filter(|(_, slot)| **slot != NONE && now - self.clients[**slot as usize].heard < THERE)
            .fold(0, |mask, (seat, _)| mask | 1 << seat)
    }

    /// Begins a room's game once as many players as it waits for are there: true when it
    /// did. A player who has a seat and is not there then comes in late.
    pub(super) fn begin_when_full(&mut self, room_at: u32, now: Instant) -> bool {
        let there = self.there(&self.rooms[room_at as usize], now);
        let room = &mut self.rooms[room_at as usize];
        if room.began || there.count_ones() < u32::from(room.begin_with) {
            return false;
        }
        room.began = true;
        // The memory of every seat's inputs, had here and never on the way of a datagram.
        for (seat, held) in room.held.iter_mut().enumerate().take(usize::from(room.players)) {
            // What each owns is said from the start.
            let words = std::mem::take(&mut held.words);
            *held = Held::begun(room.actions, there & 1 << seat != 0, words, now);
        }
        let code = room.code;
        self.log(Log::Info, || {
            format!(
                "\"event\":\"began\",\"room\":\"{}\",\"players\":{}",
                String::from_utf8_lossy(&code),
                there.count_ones()
            )
        });
        self.tell_the_others(room_at, NONE, now);
        true
    }

    /// A seat's word of its room, over `self.out`.
    fn write_room(&mut self, slot: u32, now: Instant) {
        let client = &self.clients[slot as usize];
        let room = &self.rooms[client.room as usize];
        let said = Now {
            code: room.code,
            players: room.players,
            there: self.there(room, now),
            begun: room.began,
            late: room.late(&client.acked),
        };
        self.out.clear();
        wire::write_room(&mut self.out, room.session, client.seat, &said);
    }

    /// Tells a seated client its room, as the answer to its question: again when the
    /// question comes again (`heard_from_client`).
    pub(super) fn answer_room(&mut self, slot: u32, now: Instant) {
        self.write_room(slot, now);
        let client = &mut self.clients[slot as usize];
        client.connection.seal_answer(&self.out, &mut self.sealed);
        let to = client.address;
        self.transmit(to, true);
    }

    /// Tells a client who is in its room now.
    pub(super) fn tell_room(&mut self, slot: u32, now: Instant) {
        self.write_room(slot, now);
        self.send_to_client(slot);
    }

    /// Tells every client of a room but one (`NONE`: every one) who is in it now.
    fn tell_the_others(&mut self, room: u32, but: u32, now: Instant) {
        for slot in self.rooms[room as usize].seats {
            if slot != NONE && slot != but {
                self.tell_room(slot, now);
            }
        }
    }

    pub(super) fn remove_client(&mut self, slot: u32, now: Instant) {
        let client = &self.clients[slot as usize];
        let (address, room_at, seat) = (client.address, client.room, usize::from(client.seat));
        self.by_address.remove(&address);
        self.free_clients.push(slot);
        self.count_client(address, -1);
        let room = &mut self.rooms[room_at as usize];
        room.seats[seat] = NONE;
        room.held[seat].away = true;
        room.held[seat].words.waits = None;
        if room.seats.iter().all(|slot| *slot == NONE) {
            let (code, session) = (room.code, room.session);
            self.by_code.remove(&code);
            self.by_session.remove(&session);
            self.free_rooms.push(room_at);
            self.log(Log::Info, || {
                format!("\"event\":\"closed\",\"room\":\"{}\"", String::from_utf8_lossy(&code))
            });
        } else if !room.began {
            self.tell_the_others(room_at, NONE, now);
        }
    }

    /// How long a client that says nothing keeps its seat.
    fn keeps(&self, room: &Room) -> Duration {
        match (room.began, room.listed) {
            (true, _) => Duration::from_secs(self.settings.idle_s),
            (false, false) => KEEPS_BY_CODE,
            (false, true) => KEEPS_LISTED,
        }
    }

    /// Lets go of the clients silent for longer than they keep their seats.
    pub(super) fn drop_the_silent(&mut self, now: Instant) {
        let gone: Vec<u32> = self
            .by_address
            .values()
            .copied()
            .filter(|slot| {
                let client = &self.clients[*slot as usize];
                let room = &self.rooms[client.room as usize];
                // Among strangers a hidden page is no player to wait for, or to keep a seat for.
                let heard = if room.listed { client.heard } else { client.heard.max(client.alive) };
                now.saturating_duration_since(heard) >= self.keeps(room)
            })
            .collect();
        for slot in gone {
            self.remove_client(slot, now);
        }
    }
}
