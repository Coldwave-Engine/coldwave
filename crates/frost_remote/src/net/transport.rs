//! The seam between a session and the network (`docs/design/net-relay.md`, section 1):
//! what carries one datagram to an address and brings the next one back. Two kinds: a
//! UDP socket, peer to peer, every other player at an address of its own; and, in a
//! build with the `relayed` feature, a seat in a relay's room (`relay/seated.rs`), whose
//! one line is to the relay.
//!
//! A [`Link`](super::link::Link) is what a session keeps over either: the reading thread of
//! a peer to peer one, what it answers while the session does not play, and the conditions
//! a test puts on what it sends.

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

/// Where a datagram goes or came from: a peer's socket, or [`RELAY`].
pub(crate) type Address = SocketAddr;

/// The relay, to a seat behind it: the one address there.
pub(crate) const RELAY: Address = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 0);

/// A relay's room, as the relay last said it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    /// What the others join it by.
    pub(crate) code: [u8; 6],
    pub(crate) players: u8,
    /// The seats whose player is there, a bit each.
    pub(crate) there: u32,
    pub(crate) begun: bool,
    /// Whether the relay no longer holds inputs this seat lacks: it needs the game's moment
    /// from another player (`relay/seat.rs`).
    pub(crate) late: bool,
}

impl Room {
    /// Its code as text.
    pub(crate) fn code(&self) -> String {
        String::from_utf8_lossy(&self.code).into_owned()
    }
}

/// What carries a session's datagrams. Shared by the session's thread, which sends, and
/// a peer to peer link's reading thread, which reads.
pub(crate) trait Transport: Send + Sync {
    /// Sends one datagram, or drops it: one the system will not take now (false) is as good
    /// as lost, since the next carries the same inputs.
    fn send_to(&self, bytes: &[u8], to: Address) -> bool;
    /// The next datagram for the session, with who sent it; `None` when none came in a
    /// short wait (20 ms), so a reading thread can see whether to stop; a seat behind a
    /// relay, which has no such thread, does not wait at all.
    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)>;
    /// Where it is reached, when it can say.
    fn address(&self) -> Option<Address>;
    /// The relay's room this is a seat of, and for how long the relay has answered nothing.
    fn room(&self) -> Option<(Room, Duration)> {
        None
    }
}

/// Peer to peer: a socket whose reads wait at most 20 ms (`Link::bind` sets it).
impl Transport for UdpSocket {
    fn send_to(&self, bytes: &[u8], to: Address) -> bool {
        UdpSocket::send_to(self, bytes, to).is_ok()
    }
    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        UdpSocket::recv_from(self, buffer).ok()
    }
    fn address(&self) -> Option<Address> {
        self.local_addr().ok()
    }
}
