//! How a session gets its seat: asking the relay the project names (`[net] relay`), or one
//! named on a command line, for a room, a seat in one by its code, or any with a seat.

use std::sync::Arc;
use std::time::Duration;

use super::client::{Answer, Asking, Relay, Relayed};
use super::wire::{Ask, Asked, SYMBOLS};
use super::SEATS;
use crate::error::RemoteError;
use crate::net::link::Link;
use crate::net::peer::{files_hash, playable, Net};
use crate::net::refused;
use crate::session::Session;

/// What a session asks a relay for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seat<'a> {
    /// A room of its own, which the others join by its code.
    Room,
    /// A seat in the room of this code.
    In(&'a str),
    /// A seat in any room of the game that has one, else a new one's.
    Any,
}

/// The name a relay knows a game by: `ID@VERSION`, the project's `id` (else its folder's
/// name) and its `[export] version` (else 0).
fn game_name(session: &Session) -> String {
    let folder = session
        .path
        .parent()
        .and_then(|folder| folder.file_name())
        .map_or_else(|| "game".to_owned(), |name| name.to_string_lossy().into_owned());
    let id = session.game.id.clone().unwrap_or(folder);
    let text = session.source.read(&session.path).unwrap_or_default();
    let version = toml::de::DeTable::parse(&text).ok().and_then(|root| {
        let root = root.get_ref();
        let export = root.iter().find(|(key, _)| key.get_ref() == "export")?.1.get_ref().as_table()?;
        let version = export.iter().find(|(key, _)| key.get_ref() == "version")?.1.get_ref().as_str()?;
        Some(version.to_owned())
    });
    format!("{id}@{}", version.as_deref().unwrap_or("0"))
}

/// A room's code as a relay writes it, of what a person wrote: any case, spaces around.
pub(crate) fn code(given: &str) -> Option<String> {
    let code = given.trim().to_ascii_uppercase();
    (code.len() == 6 && code.bytes().all(|symbol| SYMBOLS.contains(&symbol))).then_some(code)
}

impl Session {
    /// Asks a relay for a seat: the one given (its address, its public key and the connect
    /// token the game's server signed), else the project's, with the token the page brought.
    pub(crate) fn net_ask(
        &self,
        seat: Seat,
        relay: Option<(&str, &str, &str)>,
    ) -> Result<Asking, RemoteError> {
        playable(self)?;
        let players = self.game.players;
        if usize::from(players) > SEATS {
            return Err(refused(
                "E0544",
                format!(
                    "a game played through a relay has 2 to {SEATS} players, and this one has {players}."
                ),
            ));
        }
        let given = relay.map(|(.., token)| token);
        let own = self.game.net_relay.as_ref().map(|(relay, key)| (relay.as_str(), key.as_str(), ""));
        let (relay, key, _) = relay.or(own).ok_or_else(|| {
            refused(
                "E0548",
                "the project names no relay: write `relay = \"wss://HOST\"` and `relay_key` under `[net]`."
                    .to_owned(),
            )
        })?;
        let relay = Relay::read(relay, key).map_err(|(_, problem)| refused("E0548", problem))?;
        // The one given with a relay, else the one the page brought for the project's.
        let token = given.map_or_else(|| Some(crate::net::menu::token_brought()), super::secure::unhex);
        let token = token.ok_or_else(|| {
            refused("E0548", "the connect token is hex, as the game's server signed it.".to_owned())
        })?;
        let begin_with = self.game.net_begin_with.unwrap_or(players);
        let late_ms = self.game.net.late_ms;
        let ask = match seat {
            Seat::Room => Ask::Create { players, begin_with, late_ms, listed: false },
            Seat::Any => Ask::Any { players, begin_with, late_ms },
            Seat::In(given) => {
                let code = code(given).ok_or_else(|| {
                    refused(
                        "E0548",
                        format!("\"{given}\" is not a room's code: 6 letters and digits, as the one who made the room was told them."),
                    )
                })?;
                Ask::Join { code: code.as_bytes().try_into().expect("6 symbols") }
            }
        };
        let actions = u16::try_from(self.game.map.len() + 1).unwrap_or(u16::MAX);
        let motions = crate::project::motions(self.game.map.names(), &self.game.keys);
        let motions = (0..32).zip(motions).fold(0, |all, (action, motion)| all | u32::from(motion) << action);
        let (game, files) = (game_name(self), files_hash(self));
        let asked = Asked { game, files, actions, motions, ask, token };
        Asking::relay(&relay, &asked)
    }

    /// The session of the seat a relay gave: the game begins when the relay says so.
    pub(crate) fn net_seated(&self, relayed: Relayed) -> Result<Net, RemoteError> {
        let (room, session, seat) = (relayed.room, relayed.session, relayed.seat);
        if room.players != self.game.players || seat >= room.players {
            return Err(refused(
                "E0584",
                format!(
                    "the relay's room is for {} players, and this game has {}.",
                    room.players, self.game.players
                ),
            ));
        }
        let link = Link::unread(Arc::new(relayed.seated()));
        let mut net = Net::new(link, self, self.game.net, seat == 0);
        net.session = session;
        net.me = seat;
        net.at = Some(Box::new(super::AtRelay::new()));
        net.begin_with = self.game.net_begin_with.unwrap_or(self.game.players);
        Ok(net)
    }

    /// Makes a room on a relay, or takes a seat in the one `code` names, waiting at most
    /// `wait` for the relay. `relay` is its address, its public key and a connect token
    /// (empty for an `open` relay), or none for the project's (`[net] relay`). Answers this
    /// machine's player and the room's code, which the others join by.
    pub fn net_room(
        &mut self,
        relay: Option<(&str, &str, &str)>,
        code: Option<&str>,
        wait: Duration,
    ) -> Result<(u8, String), RemoteError> {
        if self.net.is_some() {
            return Err(refused("E0544", "a session is open already.".to_owned()));
        }
        match self.net_ask(code.map_or(Seat::Room, Seat::In), relay)?.wait(wait)? {
            Answer::Room(relayed) => {
                let (seat, code) = (relayed.seat, relayed.room.code());
                self.net = Some(Box::new(self.net_seated(relayed)?));
                Ok((seat, code))
            }
            #[cfg(feature = "relay")]
            Answer::Rooms(_) => {
                Err(refused("E0584", "the relay answered a list to a room asked.".to_owned()))
            }
        }
    }
}
