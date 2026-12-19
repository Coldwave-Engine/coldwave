//! `doctor`: whether this machine and this `frost` are ready to make, play and ship the
//! game served, the same checks as `frost doctor GAME.toml --json`. The checks are the
//! command line's, handed in once by the program that serves games ([`serve_doctor`]);
//! a program that carries none (a browser's page) answers so, in words, and checks
//! nothing. It reads and asks; it changes nothing, in the game or on the machine.

use std::path::Path;
use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The checks: for the game at the path given, and with a check's name, that check's
/// long explanation too. The answer is `frost doctor --json`'s, held to 4 KB.
pub type Doctor = fn(Option<&Path>, Option<&str>) -> Value;

static DOCTOR: OnceLock<Doctor> = OnceLock::new();

/// Gives the protocol's `doctor` the checks to run: the command line's, set once by the
/// program that serves games.
pub fn serve_doctor(doctor: Doctor) {
    let _ = DOCTOR.set(doctor);
}

/// `doctor`.
pub(crate) fn doctor(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let why = Some(args.text("why")).filter(|why| !why.is_empty());
    match DOCTOR.get() {
        Some(doctor) => Ok(doctor(Some(session.path()), why)),
        None => Ok(json!({
            "ready": null,
            "fixes": 0,
            "took_ms": 0,
            "frost": null,
            "checks": [],
            "parts": [],
            "why": "This program carries no doctor (a browser's page does not look at the machine). Run `frost doctor GAME.toml` in a terminal, or ask the game under `frost mcp`, `frost serve` or `frost dev`.",
        })),
    }
}
