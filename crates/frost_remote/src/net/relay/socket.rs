//! The relay's one socket: the standard library's, read and written through `quinn-udp`,
//! which takes many datagrams in one call where the system has one (`recvmmsg` on Linux,
//! 32 at a time, with GRO where the kernel offers it) and one at a time where it has not
//! (macOS without Apple's private calls, which we do not ask for). A send is one
//! `sendmsg` a datagram: every datagram goes to another client, and GSO joins only
//! datagrams to one address.
//!
//! The socket does not wait while datagrams come. When none is waiting it waits up to
//! 1 ms for the next, so the relay's timers run.

use std::io::IoSliceMut;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use quinn_udp::{RecvMeta, Transmit, UdpSocketState, BATCH_SIZE};

/// The relay's socket.
pub(super) struct Socket {
    socket: UdpSocket,
    state: UdpSocketState,
    /// Whether the socket is waiting for the next datagram now (it was found empty).
    waiting: bool,
}

/// Where datagrams are read into: kept for the relay's life, so a read allocates nothing.
pub(super) struct Reads {
    bytes: Vec<u8>,
    /// Each buffer's size: a datagram, or as many as GRO joins.
    slot: usize,
    pub(super) meta: [RecvMeta; BATCH_SIZE],
}

impl Reads {
    /// The datagrams of buffer `k` (several when GRO joined them).
    pub(super) fn datagrams(&self, k: usize) -> impl Iterator<Item = &[u8]> {
        let meta = &self.meta[k];
        let filled = &self.bytes[k * self.slot..k * self.slot + meta.len];
        filled.chunks(meta.stride.max(1))
    }
}

impl Socket {
    pub(super) fn bind(at: SocketAddr) -> std::io::Result<Self> {
        let socket = UdpSocket::bind(at)?;
        let state = UdpSocketState::new((&socket).into())?;
        socket.set_read_timeout(Some(Duration::from_millis(1)))?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, state, waiting: false })
    }

    pub(super) fn local_addr(&self) -> Option<SocketAddr> {
        self.socket.local_addr().ok()
    }

    /// The memory reads go into, made once.
    pub(super) fn reads(&self, most: usize) -> Reads {
        let slot = most.max(2048) * self.state.gro_segments().max(1);
        Reads { bytes: vec![0; slot * BATCH_SIZE], slot, meta: [RecvMeta::default(); BATCH_SIZE] }
    }

    /// Reads what is waiting, as many buffers as one call gives (none after 1 ms of
    /// nothing): how many buffers of `reads` were filled.
    pub(super) fn receive(&mut self, reads: &mut Reads) -> usize {
        let mut chunks = reads.bytes.chunks_mut(reads.slot);
        let mut slices: [IoSliceMut<'_>; BATCH_SIZE] =
            std::array::from_fn(|_| IoSliceMut::new(chunks.next().expect("BATCH_SIZE buffers")));
        let read = self.state.recv((&self.socket).into(), &mut slices, &mut reads.meta);
        // Nothing waiting (`WouldBlock`, or the timeout), or an error a datagram's sender
        // caused: none read, and the relay goes on.
        let n = read.unwrap_or(0);
        // Nothing came: the next read waits for one, up to the 1 ms timeout. Something
        // came: the next does not wait.
        let waiting = n == 0;
        if waiting != self.waiting {
            let _ = self.socket.set_nonblocking(!waiting);
            self.waiting = waiting;
        }
        n
    }

    /// Sends one datagram; whether the system took it.
    pub(super) fn send(&self, to: SocketAddr, bytes: &[u8]) -> bool {
        let transmit =
            Transmit { destination: to, ecn: None, contents: bytes, segment_size: None, src_ip: None };
        self.state.try_send((&self.socket).into(), &transmit).is_ok()
    }
}
