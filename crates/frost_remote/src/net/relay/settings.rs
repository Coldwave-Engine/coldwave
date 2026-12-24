//! Every setting of a relay (`docs/design/net-relay.md`, section 5): from the environment
//! (`FROST_RELAY_NAME`), or from one file of the same lines (`--config FILE`, the format
//! of `tools/relay/relay.env.example`: `NAME=value`, `#` comments), which systemd's
//! `EnvironmentFile`, Docker's `--env-file` and a shell read as they are. The environment
//! wins over the file.
//!
//! The key (section 6) is read from the file `FROST_RELAY_KEY_FILE` names, 64 hex digits,
//! and refused when missing, short, one byte repeated, the documents' example, or in a
//! file other users may read. It is never printed: its fingerprint names it. There is no
//! setting that holds a key itself: a variable's value is seen by `docker inspect`, by
//! `systemctl show` and by the process's children, where a file of mode 600 is not.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

use super::secure::{unhex, RelayKey};
use crate::error::RemoteError;

/// The key the documents show, refused as a key.
pub(crate) const EXAMPLE_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
/// The key file `relay.env.example` names, refused as a key file: make one.
pub(crate) const EXAMPLE_KEY_FILE: &str = "/path/to/relay.key";

/// How much a relay says, as JSON lines on standard output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Log {
    Error,
    Warn,
    Info,
    Debug,
}

/// The settings in force.
#[derive(Clone)]
pub(crate) struct Settings {
    pub(crate) listen: SocketAddr,
    /// Where browsers come in, by WebSocket behind the host's `https` (`web.rs`), if they do.
    pub(crate) web: Option<SocketAddr>,
    /// The header the host's proxy names a browser's address in; none is believed without.
    pub(crate) web_header: Option<String>,
    pub(crate) key: RelayKey,
    /// The key before, while games still pin its public half (section 6).
    pub(crate) key_old: Option<RelayKey>,
    /// Whether a connect token is needed to create, join or list (`TOKENS=required`).
    pub(crate) tokens: bool,
    /// `id@version` patterns; a pattern ending in `*` takes any rest. Empty: any game a
    /// token names.
    pub(crate) games: Vec<String>,
    pub(crate) max_rooms: usize,
    /// Datagrams and bytes a second one client may send.
    pub(crate) rate_client: (u32, u32),
    /// First datagrams in 10 s, rooms made a minute, and clients, of one address.
    pub(crate) rate_address: (u32, u32, u32),
    pub(crate) idle_s: u64,
    pub(crate) log: Log,
    /// Each setting, its value as printed and where it came from.
    pub(crate) from: Vec<(&'static str, String, String)>,
}

/// The names, in the order `--print-config` prints them, and their defaults.
const NAMES: [(&str, &str); 12] = [
    ("LISTEN", "0.0.0.0:7777"),
    ("WEB", ""),
    ("WEB_HEADER", ""),
    ("KEY_FILE", ""),
    ("KEY_OLD_FILE", ""),
    ("TOKENS", "required"),
    ("GAMES", ""),
    ("MAX_ROOMS", "1000"),
    ("RATE_CLIENT", "300,200000"),
    ("RATE_ADDRESS", "10,6,16"),
    ("IDLE_S", "60"),
    ("LOG", "info"),
];

fn bad(problem: String) -> RemoteError {
    super::super::refused("E0583", problem)
}

/// A settings file's lines: `NAME=value`, blank lines and `#` comments. A value is taken
/// as written, as Docker's `--env-file` takes it, so a quoted one is refused.
pub(crate) fn read_env_file(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut lines = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            return Err(format!("line {} is not NAME=value: `{line}`", at + 1));
        };
        let (name, value) = (name.trim(), value.trim());
        if value.starts_with('"') || value.starts_with('\'') {
            return Err(format!(
                "line {}: {name}'s value is in quotes, which Docker's --env-file would keep as part of it: write it bare",
                at + 1
            ));
        }
        lines.push((name.to_owned(), value.to_owned()));
    }
    Ok(lines)
}

/// A key from its 64 hex digits, refused in words when it is not one we can trust.
fn key_of(text: &str, said: &str) -> Result<RelayKey, RemoteError> {
    let new_key = "Make one with `frost relay --new-key --out FILE`.";
    let bytes = unhex(text)
        .filter(|bytes| bytes.len() >= 32)
        .ok_or_else(|| bad(format!("{said} is not a key: 64 hex digits (32 bytes) are wanted. {new_key}")))?;
    if text.trim().eq_ignore_ascii_case(EXAMPLE_KEY) {
        return Err(bad(format!(
            "{said} is the example key the documents print, which anyone can read. {new_key}"
        )));
    }
    if bytes.iter().all(|byte| *byte == bytes[0]) {
        return Err(bad(format!("{said} is one byte repeated: no secret. {new_key}")));
    }
    Ok(RelayKey::new(bytes[..32].try_into().expect("32")))
}

/// A key from a file: refused when other users may read it, or it is the example's.
pub(crate) fn read_key_file(path: &str, name: &str) -> Result<RelayKey, RemoteError> {
    if path == EXAMPLE_KEY_FILE {
        return Err(bad(format!(
            "FROST_RELAY_{name} is still the example's {EXAMPLE_KEY_FILE}: make a key with `frost relay --new-key --out FILE` and name that file."
        )));
    }
    let file = PathBuf::from(path);
    let text = std::fs::read_to_string(&file)
        .map_err(|error| bad(format!("the key file {} cannot be read: {error}.", slashed(&file))))?;
    if frost_platform::others_may_read(&file) {
        return Err(bad(format!(
            "the key file {} may be read by other users of this machine: allow only its owner (`chmod 600`).",
            slashed(&file)
        )));
    }
    key_of(&text, &format!("the key in {}", slashed(&file)))
}

impl Settings {
    /// Reads them: `lookup` is the environment (a test gives its own), `file` the
    /// settings file and its text.
    pub(crate) fn read(
        lookup: &dyn Fn(&str) -> Option<String>,
        file: Option<(&Path, &str)>,
    ) -> Result<Self, RemoteError> {
        let file_name = file.map(|(path, _)| slashed(path)).unwrap_or_default();
        let lines = match file {
            Some((_, text)) => read_env_file(text).map_err(|error| bad(format!("{file_name}: {error}.")))?,
            None => Vec::new(),
        };
        if let Some((name, _)) = lines
            .iter()
            .find(|(name, _)| !NAMES.iter().any(|(known, _)| format!("FROST_RELAY_{known}") == *name))
        {
            return Err(bad(format!(
                "`{name}` in {file_name} is no setting of the relay. The settings: {}.",
                NAMES.iter().map(|(known, _)| format!("FROST_RELAY_{known}")).collect::<Vec<_>>().join(", ")
            )));
        }
        let mut from = Vec::new();
        for (name, default) in NAMES {
            let full = format!("FROST_RELAY_{name}");
            let (value, said) = if let Some(value) = lookup(&full) {
                (value, "environment".to_owned())
            } else if let Some((_, value)) = lines.iter().find(|(known, _)| *known == full) {
                (value.clone(), file_name.clone())
            } else {
                (default.to_owned(), "default".to_owned())
            };
            from.push((name, value, said));
        }
        let get = |name: &str| {
            from.iter().find(|(n, _, _)| *n == name).map(|(_, v, _)| v.trim().to_owned()).unwrap_or_default()
        };
        let number = |name: &str| -> Result<u64, RemoteError> {
            get(name)
                .parse()
                .map_err(|_| bad(format!("FROST_RELAY_{name} is `{}`: a whole number is wanted.", get(name))))
        };
        let numbers = |name: &str, n: usize| -> Result<Vec<u32>, RemoteError> {
            let parts: Option<Vec<u32>> = get(name).split(',').map(|part| part.trim().parse().ok()).collect();
            parts.filter(|parts| parts.len() == n).ok_or_else(|| {
                bad(format!(
                    "FROST_RELAY_{name} is `{}`: {n} whole numbers are wanted, between commas.",
                    get(name)
                ))
            })
        };
        let key = match get("KEY_FILE").as_str() {
            "" => {
                return Err(bad(
                    "the relay has no key: set FROST_RELAY_KEY_FILE to a file made by `frost relay --new-key --out FILE`. \
                     It refuses to start without one."
                        .to_owned(),
                ))
            }
            path => read_key_file(path, "KEY_FILE")?,
        };
        let key_old = match get("KEY_OLD_FILE").as_str() {
            "" => None,
            path => Some(read_key_file(path, "KEY_OLD_FILE")?),
        };
        let tokens = match get("TOKENS").as_str() {
            "required" => true,
            "open" => false,
            other => return Err(bad(format!("FROST_RELAY_TOKENS is `{other}`: `required` or `open`."))),
        };
        let address = |name: &str, like: &str| -> Result<SocketAddr, RemoteError> {
            get(name).parse().map_err(|_| {
                bad(format!(
                    "FROST_RELAY_{name} is `{}`: an address and port is wanted, as {like}.",
                    get(name)
                ))
            })
        };
        let listen = address("LISTEN", "0.0.0.0:7777")?;
        let web = if get("WEB").is_empty() { None } else { Some(address("WEB", "0.0.0.0:8080")?) };
        let web_header = Some(get("WEB_HEADER")).filter(|name| !name.is_empty());
        if web_header.is_some() && web.is_none() {
            return Err(bad(
                "FROST_RELAY_WEB_HEADER names a proxy's header and FROST_RELAY_WEB is not set, so no browser comes in: set the address browsers come in at, as 0.0.0.0:8080."
                    .to_owned(),
            ));
        }
        let games: Vec<String> = get("GAMES")
            .split(',')
            .map(|game| game.trim().to_owned())
            .filter(|game| !game.is_empty())
            .collect();
        if !tokens && games.is_empty() {
            return Err(bad(
                "FROST_RELAY_TOKENS is `open` and FROST_RELAY_GAMES is empty: an open relay must name the games it \
                 serves, as `com.example.duel@1.*`, between commas, or anyone could use it for anything."
                    .to_owned(),
            ));
        }
        let rate_client = numbers("RATE_CLIENT", 2)?;
        let rate_address = numbers("RATE_ADDRESS", 3)?;
        let log = match get("LOG").as_str() {
            "error" => Log::Error,
            "warn" => Log::Warn,
            "info" => Log::Info,
            "debug" => Log::Debug,
            other => {
                return Err(bad(format!("FROST_RELAY_LOG is `{other}`: one of error, warn, info, debug.")))
            }
        };
        // What is printed: never a key, only its fingerprint.
        let mut shown = from.clone();
        for (name, value, _) in &mut shown {
            match *name {
                "KEY_FILE" if !value.is_empty() => {
                    *value = format!("{value} (fingerprint {})", key.fingerprint())
                }
                "KEY_OLD_FILE" if !value.is_empty() => {
                    *value =
                        format!("{value} (fingerprint {})", key_old.as_ref().expect("read").fingerprint())
                }
                _ => {}
            }
        }
        Ok(Self {
            listen,
            web,
            web_header,
            key,
            key_old,
            tokens,
            games,
            max_rooms: number("MAX_ROOMS")? as usize,
            rate_client: (rate_client[0], rate_client[1]),
            rate_address: (rate_address[0], rate_address[1], rate_address[2]),
            idle_s: number("IDLE_S")?.max(1),
            log,
            from: shown,
        })
    }

    /// Whether the relay serves this game (`id@version`) by its own list: any game when
    /// the list is empty (a token then names the game).
    pub(crate) fn serves(&self, game: &str) -> bool {
        self.games.is_empty()
            || self.games.iter().any(|pattern| match pattern.strip_suffix('*') {
                Some(start) => game.starts_with(start),
                None => game == pattern,
            })
    }

    /// What `frost relay --print-config` prints: each setting, its value and where it came from.
    pub(crate) fn print(&self) -> String {
        let mut out = String::new();
        for (name, value, from) in &self.from {
            let value = if value.is_empty() { "(none)" } else { value };
            out.push_str(&format!("FROST_RELAY_{name:<13} {value}   ({from})\n"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key file of a test, with its mode.
    fn key_at(name: &str, text: &str, private: bool) -> String {
        let file = frost_platform::test_folder().join(format!("relay-{name}-{}.key", std::process::id()));
        if private {
            frost_platform::write_private(&file, text.as_bytes()).unwrap();
        } else {
            std::fs::write(&file, text).unwrap();
            #[cfg(unix)]
            std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
        }
        file.to_string_lossy().into_owned()
    }

    fn read(pairs: &[(&str, &str)], file: Option<&str>) -> Result<Settings, RemoteError> {
        let pairs: Vec<(String, String)> =
            pairs.iter().map(|(k, v)| (format!("FROST_RELAY_{k}"), v.to_string())).collect();
        let lookup = move |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        Settings::read(&lookup, file.map(|text| (Path::new("relay.env"), text)))
    }

    fn refused(result: Result<Settings, RemoteError>) -> String {
        let error = result.err().expect("refused");
        assert_eq!(error.code(), "E0583");
        error.to_string()
    }

    const GOOD: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

    #[test]
    fn the_example_file_parses_and_its_placeholder_key_file_is_refused() {
        let text = include_str!("../../../../../tools/relay/relay.env.example");
        let lines = read_env_file(text).unwrap();
        assert!(lines
            .iter()
            .all(|(name, _)| NAMES.iter().any(|(known, _)| format!("FROST_RELAY_{known}") == *name)));
        assert!(refused(read(&[], Some(text))).contains("still the example's"));
        // With a real key in its place, the example is a relay that starts.
        let file = key_at("example", GOOD, true);
        let settings = read(&[("KEY_FILE", &file)], Some(text)).unwrap();
        assert!(settings.tokens);
    }

    #[test]
    fn a_key_is_refused_missing_weak_the_example_s_or_readable_by_others_and_never_printed() {
        assert!(refused(read(&[("GAMES", "a@1")], None)).contains("refuses to start without one"));
        let key = |name: &str, text: &str| key_at(name, text, true);
        assert!(refused(read(&[("KEY_FILE", &key("short", "abcd"))], None)).contains("64 hex digits"));
        assert!(
            refused(read(&[("KEY_FILE", &key("same", &"7".repeat(64)))], None)).contains("one byte repeated")
        );
        assert!(refused(read(&[("KEY_FILE", &key("example", EXAMPLE_KEY))], None)).contains("example key"));
        // Where the system keeps who may read a file.
        #[cfg(unix)]
        assert!(refused(read(&[("KEY_FILE", &key_at("open", GOOD, false))], None)).contains("other users"));
        let private = key_at("private", GOOD, true);
        let settings = read(&[("KEY_FILE", &private)], None).unwrap();
        let printed = settings.print();
        assert!(!printed.contains(GOOD) && printed.contains(&settings.key.fingerprint()), "{printed}");
        assert!(refused(read(&[("KEY_FILE", &private), ("TOKENS", "open")], None))
            .contains("must name the games"));
        let open = read(
            &[("KEY_FILE", &private), ("TOKENS", "open"), ("GAMES", "a@1.*"), ("LISTEN", "0.0.0.0:7777")],
            None,
        );
        assert!(open.is_ok(), "an open relay that names its games listens anywhere");
    }

    #[test]
    fn the_door_for_browsers_is_shut_until_it_is_named() {
        let private = key_at("web", GOOD, true);
        let with = |more: &[(&str, &str)]| read(&[&[("KEY_FILE", private.as_str())], more].concat(), None);
        assert_eq!(with(&[]).unwrap().web, None);
        let open = with(&[("WEB", "0.0.0.0:8080"), ("WEB_HEADER", "X-Forwarded-For")]).unwrap();
        assert_eq!(open.web, Some("0.0.0.0:8080".parse().unwrap()));
        assert_eq!(open.web_header.as_deref(), Some("X-Forwarded-For"));
        assert!(refused(with(&[("WEB", "8080")])).contains("as 0.0.0.0:8080"));
        assert!(refused(with(&[("WEB_HEADER", "X-Real-IP")])).contains("FROST_RELAY_WEB is not set"));
    }

    #[test]
    fn a_value_from_the_environment_beats_the_file() {
        let file = format!(
            "FROST_RELAY_KEY_FILE={}\n# rooms\nFROST_RELAY_MAX_ROOMS=9\nFROST_RELAY_GAMES=com.example.duel@1.*\n",
            key_at("file", GOOD, true)
        );
        let file = file.as_str();
        let settings = read(&[("MAX_ROOMS", "5")], Some(file)).unwrap();
        assert_eq!(settings.max_rooms, 5);
        assert!(settings.serves("com.example.duel@1.2") && !settings.serves("com.example.duel@2.0"));
        let printed = settings.print();
        assert!(printed.contains("FROST_RELAY_MAX_ROOMS     5   (environment)"), "{printed}");
        assert!(printed.contains("(relay.env)"));
        assert!(refused(read(&[], Some("FROST_RELAY_PORT=1\n"))).contains("no setting"));
        assert!(refused(read(&[], Some("FROST_RELAY_GAMES=\"a@1\"\n"))).contains("in quotes"));
    }
}
