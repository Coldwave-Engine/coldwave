//! A stranger's first datagrams (`docs/design/net-relay.md`, sections 4 and 7), after the
//! netcode standard's connection: a question padded to 1,200 bytes; a challenge back,
//! smaller, with a cookie the relay keeps nothing for (a keyed BLAKE3 of the address,
//! the time and the client's key); the question again with the cookie, and only then
//! the work of a key exchange, a token checked and a room made, joined or listed.
//! Anything malformed, or sealed to another key, gets no answer at all. A browser's line
//! asks the same way: its address is known without a cookie, and one way in is simpler to
//! hold to than two.

use std::net::IpAddr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::rooms::{Made, Room};
use super::secure::{exchange, open_question, Connection, FRESH};
use super::server::{hash_game, At, Rate, Relay};
use super::settings::Log;
use super::token::Token;
use super::wire::{self, Ask, Asked, Code};
use super::{too_many_actions, SEATS};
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
    pub(super) fn cookie(&self, from: At, window: u64, public: &[u8; 32]) -> u64 {
        let mut hasher = blake3::Hasher::new_keyed(&self.cookie_key);
        match from.ip() {
            IpAddr::V4(ip) => hasher.update(&ip.octets()),
            IpAddr::V6(ip) => hasher.update(&ip.octets()),
        };
        match from {
            At::Udp(address) => hasher.update(&address.port().to_le_bytes()),
            At::Web(line, _) => hasher.update(&line.to_le_bytes()),
        };
        hasher.update(&window.to_le_bytes()).update(public);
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
    fn answer(&mut self, to: At, connection: &mut Connection) {
        connection.seal_answer(&self.out, &mut self.sealed);
        self.transmit(to, true);
    }

    fn refuse(&mut self, to: At, connection: &mut Connection, code: &str, problem: &str) {
        self.counts.refused += 1;
        let message = Message::Refuse { code: code.to_owned(), problem: problem.to_owned() };
        self.out = net_wire::write(0, wire::RELAY, &message);
        self.answer(to, connection);
        self.log(Log::Debug, || format!("\"refused\":\"{code}\",\"address\":\"{to}\""));
    }

    pub(super) fn heard_from_stranger(&mut self, bytes: &[u8], from: At, now: Instant) {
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
        let (most_firsts, _, most_clients) = self.settings.rate_address;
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
        let token = match self.token_of(&asked) {
            Ok(token) => token,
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
            if self.rates.get(&key).is_some_and(|rate| rate.clients >= most_clients) {
                let problem =
                    format!("this address has {most_clients} clients on the relay, the most it may.");
                return self.refuse(from, &mut connection, "E0584", &problem);
            }
        }
        let made = |players, begin_with, late_ms, listed| Made {
            game,
            files: asked.files,
            actions: asked.actions,
            motions: asked.motions,
            players,
            begin_with,
            late_ms,
            listed,
        };
        let among_strangers = matches!((&asked.ask, from), (Ask::Any { .. }, At::Udp(_)));
        let place = match asked.ask {
            Ask::List => {
                let listed: Vec<wire::Listed> = self
                    .by_code
                    .values()
                    .map(|room| &self.rooms[*room as usize])
                    .filter(|room| room.listed && room.game == game && self.plays(room, now))
                    .filter(|room| room.free_seat().is_some())
                    .map(|room| wire::Listed {
                        code: room.code,
                        players: room.players,
                        seated: room.seated(),
                    })
                    .collect();
                self.out.clear();
                wire::write_rooms(&mut self.out, &listed, MOST - 64);
                return self.answer(from, &mut connection);
            }
            Ask::Create { players, begin_with, late_ms, listed } => {
                self.new_room(&key, &made(players, begin_with, late_ms, listed), now)
            }
            Ask::Any { players, begin_with, late_ms } => {
                let made = made(players, begin_with, late_ms, true);
                self.open_room(&made, among_strangers, now)
                    .map_or_else(|| self.new_room(&key, &made, now), Ok)
            }
            Ask::Join { code } => self.room_of(&code, game, &asked),
        };
        let place = match place {
            Ok(place) => place,
            Err((code, problem)) => return self.refuse(from, &mut connection, code, &problem),
        };
        let code = self.rooms[place.0 as usize].code;
        self.seat(from, place, now, (connection, asked_by), token.as_ref(), among_strangers);
        // The token's `user` is the game's own words for the player: carried, never read.
        let user = token.map_or_else(String::new, |token| token.user);
        self.log(Log::Info, || {
            format!(
                "\"event\":\"seated\",\"room\":\"{}\",\"seat\":{},\"user\":\"{}\"",
                String::from_utf8_lossy(&code),
                place.1,
                json_text(&user)
            )
        });
    }

    /// The first seat of a room made now, or why this address (`key`) may not make one.
    fn new_room(&mut self, key: &IpAddr, made: &Made, now: Instant) -> Result<(u32, u8), Refusal> {
        let most_rooms = self.settings.rate_address.1;
        let rate = self.rates.get_mut(key).expect("counted before");
        let problem = if !(2..=SEATS as u8).contains(&made.players) {
            format!("a room has 2 to {SEATS} players, and {} were asked.", made.players)
        } else if self.by_code.len() >= self.settings.max_rooms {
            format!(
                "this relay has its most rooms ({}): try again later, or another relay.",
                self.settings.max_rooms
            )
        } else if rate.rooms >= most_rooms {
            format!(
                "this address made {most_rooms} rooms in a minute, the most it may: try again in a minute."
            )
        } else {
            rate.rooms += 1;
            return Ok((self.make_room(made, now), 0));
        };
        Err(("E0584", problem))
    }

    /// A seat in the fullest listed room of the game: the one that begins soonest, or has the
    /// most to play with. One the asker would need the game's moment in is none for whoever
    /// may not be handed it.
    fn open_room(&self, made: &Made, among_strangers: bool, now: Instant) -> Option<(u32, u8)> {
        let same = |room: &Room| {
            room.listed && (room.game, room.files, room.actions) == (made.game, made.files, made.actions)
        };
        self.by_code
            .values()
            .map(|at| (*at, &self.rooms[*at as usize]))
            .filter(|(_, room)| same(room) && self.plays(room, now))
            .filter(|(_, room)| !among_strangers || room.young())
            .filter_map(|(at, room)| Some((room.seated(), at, room.free_seat()?)))
            .max()
            .map(|(_, at, seat)| (at, seat))
    }

    /// A seat in the room of a code, or why there is none for the one who asks.
    fn room_of(&self, code: &Code, game: u64, asked: &Asked) -> Result<(u32, u8), Refusal> {
        // An open relay says the same whether a code names no room, a room of another game,
        // of other files or with no seat: a guesser learns nothing of which codes are in
        // use. With tokens, a holder may join only the room its token names, and is told
        // what is wrong.
        let said = String::from_utf8_lossy(code);
        let because = |code: &'static str, problem: String| match self.settings.tokens {
            true => (code, problem),
            false => ("E0584", nothing_at(&said)),
        };
        let at = *self.by_code.get(code).ok_or_else(|| ("E0584", nothing_at(&said)))?;
        let room = &self.rooms[at as usize];
        if room.game != game {
            let problem = format!("the room {said} plays another game, or another version of it.");
            return Err(because("E0584", problem));
        }
        if room.files != asked.files || room.actions != asked.actions {
            return Err(because("E0541", refusal::OTHER_FILES.to_owned()));
        }
        let seat = room.free_seat().ok_or_else(|| because("E0546", refusal::BEGUN.to_owned()))?;
        Ok((at, seat))
    }

    /// The token a question brings, checked, or why the question may not go on. An `open`
    /// relay lets in who brings none (they own nothing); a token that is brought is checked
    /// there too, so that a bad or an old one is never quietly nobody's.
    fn token_of(&self, asked: &Asked) -> Result<Option<Token>, String> {
        if asked.token.is_empty() {
            return match self.settings.tokens {
                true => Err("this relay lets in holders of a connect token from the game's server, and this one has none.".to_owned()),
                false => Ok(None),
            };
        }
        let token = self.token(&asked.token)?;
        if token.game != asked.game {
            return Err(format!("the connect token is for {}, not {}.", token.game, asked.game));
        }
        match (&asked.ask, token.room) {
            (_, None) | (Ask::List, _) => Ok(Some(token)),
            (Ask::Join { code }, Some(room)) if *code == room => Ok(Some(token)),
            (Ask::Join { .. }, _) => Err("the connect token is for another room.".to_owned()),
            _ => Err("the connect token is for one room, to join it by its code: it may not make one or be put in any.".to_owned()),
        }
    }

    /// A token signed with this relay's token key, or the one before it, that has not expired.
    pub(super) fn token(&self, bytes: &[u8]) -> Result<Token, String> {
        let keys: Vec<[u8; 32]> = std::iter::once(&self.settings.key)
            .chain(self.settings.key_old.as_ref())
            .map(super::secure::RelayKey::token_key)
            .collect();
        let token = Token::read(bytes, &keys)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        match token.expires < now {
            true => Err("the connect token has expired: ask the game's server for a new one.".to_owned()),
            false => Ok(token),
        }
    }
}

/// Why a room is not joined: a code and its sentence.
type Refusal = (&'static str, String);

fn nothing_at(code: &str) -> String {
    format!(
        "no room on this relay with the code {code} has a seat for this game and its files: check the code with the player who made it, and that both play the same version of the game."
    )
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
