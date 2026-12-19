//! A stranger's first datagrams (`docs/design/net-relay.md`, sections 4 and 7), after the
//! netcode standard's connection: a question padded to 1,200 bytes; a challenge back,
//! smaller, with a cookie the relay keeps nothing for (a keyed BLAKE3 of the address,
//! the time and the client's key); the question again with the cookie, and only then
//! the work of a key exchange, a token checked and a room made, joined or listed.
//! Anything malformed, or sealed to another key, gets no answer at all.

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::secure::{exchange, open_question, Connection, FRESH};
use super::token::Token;
use super::wire::{self, Ask, Asked};
use super::{hash_game, seated, too_many_actions, Client, Held, Log, Rate, Relay, Room, CAP, NONE, SEATS};
use crate::net::link::refusal;
use crate::net::wire::{self as net_wire, Message, MOST};

/// The most addresses the relay keeps a rate for: past it, a new address waits until one
/// is let go (`timers`), so forged addresses cannot grow the table without end.
pub(super) const MOST_RATES: usize = 65_536;

/// What an address is counted as: IPv4 by its address, IPv6 by its /64, the block one
/// machine or home is given, so one holder of many addresses counts once.
pub(super) fn rate_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let mut octets = v6.octets();
                octets[8..].fill(0);
                IpAddr::V6(octets.into())
            }
        },
        v4 => v4,
    }
}

impl Relay {
    /// The cookie of an address and a client's key in a window of 10 seconds.
    pub(super) fn cookie(&self, from: SocketAddr, window: u64, public: &[u8; 32]) -> u64 {
        let mut hasher = blake3::Hasher::new_keyed(&self.cookie_key);
        match from.ip() {
            IpAddr::V4(ip) => hasher.update(&ip.octets()),
            IpAddr::V6(ip) => hasher.update(&ip.octets()),
        };
        hasher.update(&from.port().to_le_bytes()).update(&window.to_le_bytes()).update(public);
        u64::from_le_bytes(hasher.finalize().as_bytes()[..8].try_into().expect("8")) | 1
    }

    /// The relay's random bytes for a connection it makes: a keyed hash of a count, so
    /// no two are alike and no one without the relay's start-up key foresees one.
    fn fresh(&mut self) -> [u8; FRESH] {
        self.made += 1;
        let mut hasher = blake3::Hasher::new_keyed(&self.cookie_key);
        hasher.update(b"fresh").update(&self.made.to_le_bytes());
        *hasher.finalize().as_bytes()
    }

    /// Sends `self.out` as the answer to a question, for a connection the relay keeps
    /// nothing of (a refusal, or the list).
    fn answer(&mut self, to: SocketAddr, connection: &mut Connection) {
        connection.seal_answer(&self.out, &mut self.sealed);
        self.transmit(to, true);
    }

    fn refuse(&mut self, to: SocketAddr, connection: &mut Connection, code: &str, problem: &str) {
        self.counts.refused += 1;
        let message = Message::Refuse { code: code.to_owned(), problem: problem.to_owned() };
        self.out = net_wire::write(0, wire::RELAY, &message);
        self.answer(to, connection);
        self.log(Log::Debug, || format!("\"refused\":\"{code}\",\"address\":\"{to}\""));
    }

    pub(super) fn heard_from_stranger(&mut self, bytes: &[u8], from: SocketAddr, now: Instant) {
        // Every answer here is shorter than the padded datagram that asked.
        if bytes.len() != MOST {
            self.counts.dropped_unread += 1;
            return;
        }
        if let Some(theirs) = net_wire::other_version(bytes) {
            self.counts.refused += 1;
            self.out = net_wire::refuse_version(theirs);
            self.transmit(from, false);
            return;
        }
        let Some(first) = wire::read_ask(bytes) else {
            self.counts.dropped_unread += 1;
            return;
        };
        // Nothing is kept before the cookie comes back: a forged address never gets it.
        let window = self.started.elapsed().as_secs() / 10;
        if first.cookie != self.cookie(from, window, &first.public)
            && first.cookie != self.cookie(from, window.wrapping_sub(1), &first.public)
        {
            let cookie = self.cookie(from, window, &first.public);
            self.out.clear();
            wire::write_challenge(&mut self.out, cookie);
            self.transmit(from, false);
            return;
        }
        let (most_firsts, most_rooms, most_clients) = self.settings.rate_address;
        let key = rate_key(from.ip());
        if !self.rates.contains_key(&key) && self.rates.len() >= MOST_RATES {
            self.counts.dropped_rate += 1;
            return;
        }
        let rate = self.rates.entry(key).or_insert(Rate {
            firsts: 0,
            firsts_since: now,
            rooms: 0,
            rooms_since: now,
            clients: 0,
        });
        if now - rate.firsts_since >= Duration::from_secs(10) {
            (rate.firsts, rate.firsts_since) = (0, now);
        }
        if now - rate.rooms_since >= Duration::from_secs(60) {
            (rate.rooms, rate.rooms_since) = (0, now);
        }
        rate.firsts += 1;
        if rate.firsts > most_firsts {
            self.counts.dropped_rate += 1;
            return;
        }
        // The question opens with the relay's key, or the one before it while games
        // still pin that (`FROST_RELAY_KEY_OLD_FILE`).
        let opened = self.exchanges.iter().find_map(|(secret, public)| {
            let made = exchange(secret, &first.public, &first.public, public)?;
            let question = open_question(&made.question, &first.covered, first.sealed)?;
            Some((made, question))
        });
        let Some((made, question)) = opened else {
            self.counts.dropped_unread += 1;
            return;
        };
        let fresh = self.fresh();
        let mut connection = made.connection(&fresh, true);
        // What a seated client's question, sent again, must match to be answered again.
        let asked_by = (first.public, wire::tag_of(first.sealed));
        self.counts.handshakes += 1;
        let Some(asked) = wire::read_asked(&question) else {
            self.counts.dropped_unread += 1;
            return;
        };
        let user = match self.token_refusal(&asked) {
            Ok(user) => user,
            Err(problem) => return self.refuse(from, &mut connection, "E0585", &problem),
        };
        if !self.settings.serves(&asked.game) {
            let problem = format!(
                "this relay does not serve {}: its FROST_RELAY_GAMES name the games it does.",
                asked.game
            );
            return self.refuse(from, &mut connection, "E0584", &problem);
        }
        let game = hash_game(&self.hasher, &asked.game);
        if !matches!(asked.ask, Ask::List) {
            if let Some(problem) = too_many_actions(asked.actions) {
                return self.refuse(from, &mut connection, "E0588", &problem);
            }
        }
        let (room, seat) = match asked.ask {
            Ask::List => {
                let listed: Vec<wire::Listed> = self
                    .by_code
                    .values()
                    .map(|room| &self.rooms[*room as usize])
                    .filter(|room| room.listed && room.game == game)
                    .map(|room| wire::Listed { code: room.code, players: room.players, seated: seated(room) })
                    .filter(|listed| listed.seated < listed.players)
                    .collect();
                self.out.clear();
                wire::write_rooms(&mut self.out, &listed, MOST - 64);
                return self.answer(from, &mut connection);
            }
            Ask::Create { players, listed } => {
                let rate = self.rates.get_mut(&key).expect("counted above");
                let problem = if !(2..=SEATS as u8).contains(&players) {
                    Some(format!("a room has 2 to {SEATS} players, and {players} were asked."))
                } else if self.by_code.len() >= self.settings.max_rooms {
                    Some(format!(
                        "this relay has its most rooms ({}): try again later, or another relay.",
                        self.settings.max_rooms
                    ))
                } else if rate.rooms >= most_rooms {
                    Some(format!("this address made {most_rooms} rooms in a minute, the most it may: try again in a minute."))
                } else if rate.clients >= most_clients {
                    Some(format!("this address has {most_clients} clients on the relay, the most it may."))
                } else {
                    None
                };
                if let Some(problem) = problem {
                    return self.refuse(from, &mut connection, "E0584", &problem);
                }
                rate.rooms += 1;
                (self.make_room(game, asked.files, asked.actions, players, listed, now), 0)
            }
            Ask::Join { code } => {
                // An open relay says the same whether a code names no room, a room of
                // another game, of other files or with no seat: a guesser learns nothing
                // of which codes are in use. With tokens, a holder may join only the room
                // its token names, and is told what is wrong.
                let hidden = !self.settings.tokens;
                let nothing = format!(
                    "no room on this relay with the code {} has a seat for this game and its files: check the code with the player who made it.",
                    String::from_utf8_lossy(&code)
                );
                let Some(&room) = self.by_code.get(&code) else {
                    return self.refuse(from, &mut connection, "E0584", &nothing);
                };
                let at = &self.rooms[room as usize];
                if at.game != game {
                    let problem = if hidden {
                        nothing
                    } else {
                        format!(
                            "the room {} plays another game, or another version of it.",
                            String::from_utf8_lossy(&code)
                        )
                    };
                    return self.refuse(from, &mut connection, "E0584", &problem);
                }
                if at.files != asked.files || at.actions != asked.actions {
                    let (code, problem) =
                        if hidden { ("E0584", nothing) } else { ("E0541", refusal::OTHER_FILES.to_owned()) };
                    return self.refuse(from, &mut connection, code, &problem);
                }
                let Some(seat) = at.seats[..usize::from(at.players)].iter().position(|slot| *slot == NONE)
                else {
                    let (code, problem) =
                        if hidden { ("E0584", nothing) } else { ("E0546", refusal::BEGUN.to_owned()) };
                    return self.refuse(from, &mut connection, code, &problem);
                };
                if self.rates.get(&key).is_some_and(|rate| rate.clients >= most_clients) {
                    let problem =
                        format!("this address has {most_clients} clients on the relay, the most it may.");
                    return self.refuse(from, &mut connection, "E0584", &problem);
                }
                (room, seat as u8)
            }
        };
        let slot = self.make_client(from, room, seat, now, connection, asked_by);
        let at = &mut self.rooms[room as usize];
        at.seats[usize::from(seat)] = slot;
        let held = &mut at.held[usize::from(seat)];
        if held.actions != at.actions {
            *held = Held {
                actions: at.actions,
                to: 0,
                values: vec![0.0; CAP as usize * usize::from(at.actions)],
            };
        }
        self.answer_room(slot);
        let code = self.rooms[room as usize].code;
        // The token's `user` is the game's own words for the player: carried, never read.
        self.log(Log::Info, || {
            format!(
                "\"event\":\"seated\",\"room\":\"{}\",\"seat\":{seat},\"user\":\"{}\"",
                String::from_utf8_lossy(&code),
                json_text(&user)
            )
        });
    }

    /// The token's `user` when the question may go on, or why not. With `TOKENS=open`
    /// no token is needed and none is read.
    fn token_refusal(&self, asked: &Asked) -> Result<String, String> {
        if !self.settings.tokens {
            return Ok(String::new());
        }
        let keys: Vec<[u8; 32]> = std::iter::once(&self.settings.key)
            .chain(self.settings.key_old.as_ref())
            .map(super::secure::RelayKey::token_key)
            .collect();
        let Some(token) = Token::read(&asked.token, &keys) else {
            return Err("this relay lets in holders of a connect token from the game's server, and this one has none, or one not signed with this relay's key.".to_owned());
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        if token.expires < now {
            return Err("the connect token has expired: ask the game's server for a new one.".to_owned());
        }
        if token.game != asked.game {
            return Err(format!("the connect token is for {}, not {}.", token.game, asked.game));
        }
        match (&asked.ask, token.room) {
            (Ask::List, _) | (Ask::Create { .. }, None) => {}
            (Ask::Join { code }, Some(room)) if *code == room => {}
            (Ask::Create { .. }, Some(_)) => {
                return Err("the connect token joins a room and may not create one.".to_owned())
            }
            (Ask::Join { .. }, _) => return Err("the connect token is for another room.".to_owned()),
        }
        Ok(token.user)
    }

    pub(super) fn make_room(
        &mut self,
        game: u64,
        files: u64,
        actions: u16,
        players: u8,
        listed: bool,
        now: Instant,
    ) -> u32 {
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
        let room = Room {
            code,
            session: (std::hash::BuildHasher::hash_one(&self.hasher, (self.made, 1)) as u32).max(1),
            game,
            files,
            actions,
            players,
            listed,
            seats: [NONE; SEATS],
            held: Default::default(),
            sums: [(0, [0; SEATS], 0); 16],
            differs: None,
            gone: 0,
            heard: now,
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
        self.counts.rooms_made += 1;
        self.log(Log::Info, || {
            format!(
                "\"event\":\"room\",\"room\":\"{}\",\"players\":{players}",
                String::from_utf8_lossy(&code)
            )
        });
        at
    }

    fn make_client(
        &mut self,
        address: SocketAddr,
        room: u32,
        seat: u8,
        now: Instant,
        connection: Connection,
        asked_by: ([u8; 32], [u8; 16]),
    ) -> u32 {
        let client = Client {
            address,
            room,
            seat,
            heard: now,
            second: now,
            datagrams: 0,
            bytes: 0,
            acked: [0; SEATS],
            news: 0,
            connection,
            asked_by,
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
        if let Some(rate) = self.rates.get_mut(&rate_key(address.ip())) {
            rate.clients += 1;
        }
        self.counts.clients_made += 1;
        self.counts.clients_most = self.counts.clients_most.max(self.by_address.len() as u64);
        slot
    }

    /// Tells a seated client its room, as the answer to its question: again when the
    /// question comes again (`heard_from_client`).
    pub(super) fn answer_room(&mut self, slot: u32) {
        let client = &mut self.clients[slot as usize];
        let room = &self.rooms[client.room as usize];
        self.out.clear();
        wire::write_room(&mut self.out, room.session, client.seat, &room.code, room.players);
        client.connection.seal_answer(&self.out, &mut self.sealed);
        let to = client.address;
        self.transmit(to, true);
    }
}

/// Text as a JSON string's inside: quotes, backslashes and control characters escaped.
fn json_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '"' => "\\\"".to_owned(),
            '\\' => "\\\\".to_owned(),
            c if c < ' ' => format!("\\u{:04x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}

#[cfg(test)]
#[test]
fn a_token_s_user_is_logged_as_json_text() {
    assert_eq!(json_text("say \"hi\"\\\n"), "say \\\"hi\\\"\\\\\\u000a");
}
