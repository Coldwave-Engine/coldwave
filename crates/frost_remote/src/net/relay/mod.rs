//! Playing through a relay (`docs/design/net-relay.md`): the two halves of it.
//!
//! The half a game has (the `relayed` feature: a player on any platform whose project names
//! a relay, and `frost`): `ask.rs` is what a session asks a relay for, `client.rs` the
//! asking and the connection it makes, `seated.rs` that connection as what carries a
//! session's datagrams, `seat.rs` how a session plays over it, `secure.rs` seals every one
//! of them and `wire.rs` is what they say.
//!
//! The half a person hosts (`frost relay`, the `relay` feature, which no player has):
//! `server.rs` is the relay, `handshake.rs` a stranger's first datagrams, `rooms.rs` who is
//! in a room and when its game begins, `clock.rs` the time it keeps for the players,
//! `moment.rs` the game's moment on its way to a late joiner, `web.rs` the door for
//! browsers, `socket.rs` the UDP socket, `words.rs` what pages say on its way to every seat,
//! `token.rs` connect tokens, `settings.rs` its settings and `cli.rs` the command.

mod afford;
mod ask;
#[cfg(all(test, feature = "relay"))]
mod attacks;
#[cfg(feature = "relay")]
mod cli;
#[cfg(all(test, feature = "relay"))]
mod clicks;
mod client;
#[cfg(feature = "relay")]
mod clock;
#[cfg(all(test, feature = "relay"))]
mod door_tests;
#[cfg(feature = "relay")]
mod handshake;
#[cfg(feature = "relay")]
mod moment;
#[cfg(all(test, feature = "relay"))]
mod played;
#[cfg(feature = "relay")]
mod rooms;
mod seat;
mod seated;
// What is said and how it is sealed has two ends, and a player is one of them.
#[cfg(all(test, feature = "relay"))]
mod page_tests;
#[cfg_attr(not(feature = "relay"), allow(dead_code))]
mod secure;
#[cfg(feature = "relay")]
mod server;
#[cfg(feature = "relay")]
mod settings;
#[cfg(all(test, feature = "relay"))]
mod shapes;
#[cfg(feature = "relay")]
mod socket;
#[cfg(all(test, feature = "relay"))]
mod tests;
#[cfg(feature = "relay")]
mod token;
#[cfg(all(test, feature = "relay"))]
mod under_way;
#[cfg(feature = "relay")]
mod web;
#[cfg_attr(not(feature = "relay"), allow(dead_code))]
pub(crate) mod wire;
#[cfg(feature = "relay")]
mod words;

pub(crate) use ask::{code, Seat};
#[cfg(feature = "relay")]
pub use cli::relay;
pub(crate) use client::{Answer, Asking, Relay};
pub(crate) use seat::AtRelay;
#[cfg(feature = "page")]
pub(crate) use secure::unhex;

/// A word a relay gave a step, as a game reads it: what the page of `player` said, or, for a
/// connect token, `{ user, owned }`. `None` for one that is none, on every machine alike.
#[cfg(feature = "page")]
fn page_word(player: u8, word: &[u8]) -> Option<frost_core::PageWord> {
    use frost_core::{Data, DataKey, PageWord};
    let (kind, word) = word.split_first()?;
    let (name, said) = match *kind {
        wire::SAID => crate::page::read(std::str::from_utf8(word).ok()?)
            .ok()
            .filter(|(name, _)| name != crate::page::TOKEN)?,
        wire::TOKEN => {
            let (n, rest) = word.split_first()?;
            let (user, owned) = rest.split_at_checked(usize::from(*n))?;
            let item = |(at, item): (usize, &[u8; 2])| {
                (DataKey::Number((at + 1) as f64), Data::Number(f64::from(u16::from_le_bytes(*item))))
            };
            let owned = Data::table(owned.as_chunks::<2>().0.iter().enumerate().map(item).collect());
            let user = Data::Text(std::str::from_utf8(user).ok()?.to_owned());
            let named = |name: &str, value: Data| (DataKey::Text(name.into()), value);
            (crate::page::TOKEN.to_owned(), Data::table(vec![named("user", user), named("owned", owned)]))
        }
        _ => return None,
    };
    Some(PageWord { player, name, said })
}

/// The most players, as many as a game has. What more would cost is in
/// `docs/multiplayer.md` ("More than eight").
const SEATS: usize = 16;
/// The most values a player's step has through a relay (`E0588` past it): one step of six
/// players fits in a datagram when every value changes, and of more in the next, sent at once.
/// A game has one fewer actions, 32, twice what any game here has: the last value says whether
/// the pointer is held.
pub(crate) const MOST_ACTIONS: usize = 33;

/// Why a game of `actions` values a step cannot be played through a relay, if it cannot:
/// what the relay answers and what its client says before it asks (`E0588`).
pub(crate) fn too_many_actions(actions: u16) -> Option<String> {
    (actions == 0 || usize::from(actions) > MOST_ACTIONS).then(|| {
        let (actions, most) = (actions.saturating_sub(1), MOST_ACTIONS - 1);
        format!(
            "the game has {actions} input actions, and a relay carries at most {most} a step: give the game {most} actions or fewer under `[input] actions`, or play it without a relay (`net.host()` and `net.join()`)."
        )
    })
}
