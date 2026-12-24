//! `frost relay`: the command (`frost help relay`).
//!
//! - `frost relay [--config FILE]` runs one, until the process is stopped.
//! - `--print-config` prints every setting in force and where it came from.
//! - `--new-key [--out FILE]` makes a key: into a file only its owner reads, or to
//!   standard output for a secrets manager. Its fingerprint goes to standard error.
//! - `--public-key` prints what a game pins: the relay's public key, and the fingerprint.
//! - `--token-key [--out FILE]` writes the key tokens are signed with, alone: what a
//!   game's server holds to mint them, without the relay's own key.
//! - `token --game ID@VERSION [--room CODE] [--user TEXT] [--own 1,7,300] [--ttl SECONDS]
//!   [--token-key FILE]` signs a connect token (`token.rs`), with the relay's key or that file.
//! - `--check HOST:PORT --game ID@VERSION` proves a relay that runs with these settings'
//!   key: one line a check.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use super::client;
use super::secure::{hex, RelayKey};
use super::server::Relay;
use super::settings::{Log, Settings};
use super::token::Token;
use crate::error::RemoteError;

fn bad(problem: String) -> RemoteError {
    crate::net::refused("E0583", problem)
}

const USAGE: &str = "frost relay [--config FILE] [--print-config | --public-key | --new-key [--out FILE] | --token-key [--out FILE] | --check HOST:PORT --game ID@VERSION | token --game ID@VERSION [--room CODE] [--user TEXT] [--own 1,7,300] [--ttl SECONDS] [--token-key FILE]]";

/// The settings, from the environment and `--config FILE`.
fn settings(config: Option<&Path>) -> Result<Settings, RemoteError> {
    let text = match config {
        Some(path) => Some(std::fs::read_to_string(path).map_err(|error| {
            bad(format!(
                "the relay's settings file {} cannot be read: {error}.",
                frost_platform::slashed(path)
            ))
        })?),
        None => None,
    };
    Settings::read(&|name| std::env::var(name).ok(), config.zip(text.as_deref()))
}

/// `frost relay ...`: see the top of this file.
pub fn relay(args: &[String]) -> Result<(), RemoteError> {
    let mut config: Option<PathBuf> = None;
    let mut rest: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < args.len() {
        if args[at] == "--config" {
            at += 1;
            let file = args.get(at).ok_or_else(|| {
                bad("--config names the relay's settings file: `--config relay.env`.".to_owned())
            })?;
            config = Some(PathBuf::from(file));
        } else {
            rest.push(&args[at]);
        }
        at += 1;
    }
    let value = |name: &str| {
        rest.iter()
            .position(|arg| *arg == name)
            .and_then(|at| rest.get(at + 1))
            .map(|value| value.to_string())
    };
    let config = config.as_deref();
    match rest.first().copied() {
        None => run(settings(config)?),
        Some("--print-config") => {
            print!("{}", settings(config)?.print());
            Ok(())
        }
        Some("--public-key") => {
            let settings = settings(config)?;
            println!("public key: {}", hex(&settings.key.public()));
            println!("fingerprint: {}", settings.key.fingerprint());
            Ok(())
        }
        Some("--new-key") => new_key(value("--out").as_deref()),
        Some("--token-key") => {
            // The key tokens are signed with, alone: what a game's server holds, so that it
            // mints tokens without the relay's own key.
            let settings = settings(config)?;
            write_secret(
                &settings.key.token_key(),
                value("--out").as_deref(),
                "the token key",
                &settings.key.fingerprint(),
            )
        }
        Some("token") => {
            let game = value("--game")
                .filter(|game| (1..=128).contains(&game.len()))
                .ok_or_else(|| bad(format!("a token names its game, in 128 bytes at most: {USAGE}")))?;
            let room = value("--room")
                .map(|code| {
                    let code = super::code(&code).ok_or_else(|| {
                        bad(format!("--room is a room's code, 6 letters and digits, not `{code}`; without it the token lets into any."))
                    })?;
                    Ok::<_, RemoteError>(code.as_bytes().try_into().expect("6"))
                })
                .transpose()?;
            let user = value("--user").unwrap_or_default();
            if user.len() > 64 {
                return Err(bad("--user is 64 bytes at most: the game's own id for the player.".to_owned()));
            }
            let own = value("--own").unwrap_or_default();
            let owned: Option<Vec<u16>> = own
                .split(',')
                .filter(|item| !item.is_empty())
                .map(|item| item.trim().parse().ok().filter(|item| *item > 0))
                .collect();
            let owned = owned.filter(|owned| owned.len() <= 128).ok_or_else(|| {
                bad("--own is at most 128 item numbers from 1 to 65535, between commas.".to_owned())
            })?;
            let ttl: u64 = value("--ttl")
                .map_or(Ok(30), |ttl| ttl.parse())
                .map_err(|_| bad("--ttl is whole seconds.".to_owned()))?;
            let key = match value("--token-key") {
                Some(file) => super::settings::read_key_file(&file, "--token-key")?.secret(),
                None => settings(config)?.key.token_key(),
            };
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
            println!("{}", Token { expires: now.saturating_add(ttl), room, game, user, owned }.mint(&key));
            Ok(())
        }
        Some("--check") => {
            let (Some(address), Some(game)) = (rest.get(1), value("--game")) else {
                return Err(bad(format!(
                    "--check is `frost relay --check HOST:PORT --game ID@VERSION`. {USAGE}"
                )));
            };
            let relay = address
                .parse()
                .map_err(|_| bad(format!("`{address}` is not an address and port, as 127.0.0.1:7777.")))?;
            client::check(relay, &game, &settings(config)?, &mut |line| println!("{line}"))
        }
        Some(other) => Err(bad(format!("`{other}` is not an option of `frost relay`: {USAGE}"))),
    }
}

fn run(settings: Settings) -> Result<(), RemoteError> {
    let fingerprint = settings.key.fingerprint();
    let tokens = if settings.tokens { "required" } else { "open" };
    let mut relay = Relay::bind(settings)?;
    let address = relay.address().map(|at| at.to_string()).unwrap_or_default();
    let web = relay.web_address().map(|at| format!("\"web\":\"{at}\",")).unwrap_or_default();
    relay.log(Log::Info, || {
        format!("\"event\":\"listening\",\"address\":\"{address}\",{web}\"key\":\"{fingerprint}\",\"tokens\":\"{tokens}\"")
    });
    relay.run(&AtomicBool::new(false));
    Ok(())
}

/// A new key: 32 random bytes as hex, into a file only its owner may read, or printed.
fn new_key(out: Option<&str>) -> Result<(), RemoteError> {
    let mut bytes = [0_u8; 32];
    frost_platform::random_bytes(&mut bytes)
        .map_err(|error| bad(format!("this machine gave no random bytes: {error}.")))?;
    write_secret(&bytes, out, "a new key", &RelayKey::new(bytes).fingerprint())
}

/// A secret as hex: into a new file only its owner may read, or to standard output for a
/// secrets manager. What names it goes to standard error.
fn write_secret(
    bytes: &[u8; 32],
    out: Option<&str>,
    what: &str,
    fingerprint: &str,
) -> Result<(), RemoteError> {
    match out {
        Some(file) => {
            let path = Path::new(file);
            if path.exists() {
                return Err(bad(format!(
                    "{file} exists: a key is never written over. Remove it first, or name another file."
                )));
            }
            frost_platform::write_private(path, format!("{}\n", hex(bytes)).as_bytes())
                .map_err(|error| bad(format!("{what} cannot be written to {file}: {error}.")))?;
            eprintln!(
                "wrote {what} to {file} (only its owner may read it); relay key fingerprint {fingerprint}"
            );
        }
        None => {
            println!("{}", hex(bytes));
            eprintln!("relay key fingerprint {fingerprint}");
        }
    }
    Ok(())
}
