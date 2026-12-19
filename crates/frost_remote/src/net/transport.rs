//! The seam between a session and the network (`docs/design/net-relay.md`, section 1):
//! what carries one datagram to an address and brings the next one back. Two kinds: a
//! UDP socket, peer to peer, every other player at an address of its own; and, in a
//! build with the `relay` feature, a seat in a relay's room (`relay/seated.rs`), one
//! socket to the relay behind which every other player is a seat.
//!
//! A [`Link`](super::link::Link) is what a session keeps over either: its reading thread,
//! what it answers while the session does not play, and the conditions a test puts on
//! what it sends. So every session, and every test of one, runs the same code whatever
//! carries its datagrams.

use std::net::{SocketAddr, UdpSocket};

/// Where a datagram goes or came from: a peer's socket, or behind a relay a seat
/// (`relay::seated::seat_address`).
pub(crate) type Address = SocketAddr;

/// What carries a session's datagrams. Shared by the session's thread, which sends, and
/// the link's reading thread, which reads.
pub(crate) trait Transport: Send + Sync {
    /// Sends one datagram, or drops it: one the system will not take now is as good as
    /// lost, since the next carries the same inputs.
    fn send_to(&self, bytes: &[u8], to: Address);
    /// The next datagram for the session, with who sent it; `None` when none came in a
    /// short wait (20 ms), so the reading thread can see whether to stop.
    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)>;
    /// Where it is reached, when it can say.
    fn address(&self) -> Option<Address>;
}

/// Peer to peer: a socket whose reads wait at most 20 ms (`Link::bind` sets it).
impl Transport for UdpSocket {
    fn send_to(&self, bytes: &[u8], to: Address) {
        let _ = UdpSocket::send_to(self, bytes, to);
    }
    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        UdpSocket::recv_from(self, buffer).ok()
    }
    fn address(&self) -> Option<Address> {
        self.local_addr().ok()
    }
}
