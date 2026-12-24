//! Multiplayer by rollback on recorded inputs: see `docs/multiplayer.md`.
//!
//! [`Rollback`] is the core, with no network (`rollback.rs`); `peer.rs` plays it with
//! other peers over UDP or a relay (`transport.rs`, `link.rs`, `wire.rs`), and `parts.rs` says where two worlds
//! differ. The protocol's `net.` commands are `commands.rs`.

mod at_once;
#[cfg(feature = "protocol")]
mod blame;
#[cfg(feature = "protocol")]
mod commands;
mod gone;
mod join;
mod link;
mod live;
mod menu;
mod pace;
mod parts;
mod peer;
#[cfg(feature = "relayed")]
pub mod relay;
mod rollback;
mod transport;
mod wire;

#[cfg(feature = "protocol")]
pub(crate) use commands::*;
pub use live::{NetHands, NetMet, NetReport};
#[cfg(all(feature = "relayed", feature = "page"))]
pub(crate) use menu::bring_token;
#[cfg(feature = "relayed")]
pub use menu::invite;
pub(crate) use menu::{invited, Menu};
pub use rollback::{Counters, Rollback, MOST_WINDOW};

use crate::error::RemoteError;
use crate::session::Session;
pub(crate) use peer::{files_hash, Net};

/// A refusal of multiplayer's own, `E0540` to `E0549`, `E0565` to `E0570`, and a relay's
/// `E0583` to `E0585`, `E0588`.
pub(crate) fn refused(code: &'static str, problem: String) -> RemoteError {
    RemoteError::Net { code, problem }
}

impl Session {
    /// Reads the recording the project keeps in a file of its own, when it is not read.
    pub(crate) fn read_recording(&mut self) -> Result<(), RemoteError> {
        if let Some(file) = self.game.recording_file.clone() {
            let text = self.source.read(&file)?;
            self.take_recording(&file, &text, true)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
