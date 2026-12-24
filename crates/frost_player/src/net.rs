//! A game with a `[net]` table played with other players: `--host [IP:PORT]` opens a
//! session (127.0.0.1 and a free port unless given) and prints the address to join,
//! `--join IP:PORT` joins one. In a game that names a relay (`[net] relay`), `--host` alone
//! makes a room there and prints its code, `--join CODE` takes a seat in one, and `--room
//! CODE` leaves that to the game's menu, which is told of the invitation: what a page does
//! with the code in its address. The window then plays with the peers by rollback, its
//! title saying who is waited for (`docs/multiplayer.md`). `--for SECONDS` plays with no
//! window, each player's input its recording, and prints the steps played and
//! confirmed. Built only with the player's `net` feature, which `frost export` asks for
//! for a game with a `[net]` table.
//!
//! With the `net-test` feature too, which only the engine's tests ask for
//! (`FROST_NET_TEST=1 frost export ...`) and no shipped game has, a test's flags:
//! `--keys` (the recording held as keys, step by step), `--sums FILE` (every confirmed
//! step's checksum), `--condition LATENCY_MS,JITTER_MS,LOSS` (what this peer sends made
//! late, uneven and lossy), and `--for SECONDS` with neither `--host` nor `--join`, which
//! plays the game's own menu with no window (`--menu FILE`: a recording held as this
//! player's keys there), doing what it asks of the network, then the game with the
//! peers for that long.

#[cfg(feature = "net-test")]
use std::path::PathBuf;
use std::time::Duration;

use frost_remote::{NetMet, Session};

/// What the command line asked of the network.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Asked {
    host: Option<String>,
    join: Option<String>,
    /// Play this many seconds with no window, then end.
    pub(crate) seconds: Option<f64>,
    #[cfg(feature = "net-test")]
    keys: bool,
    #[cfg(feature = "net-test")]
    sums: Option<PathBuf>,
    /// The recording the game's menu is played on, with no window.
    #[cfg(feature = "net-test")]
    menu: Option<PathBuf>,
    #[cfg(feature = "net-test")]
    condition: Option<(u64, u64, f64)>,
}

impl Asked {
    /// Whether the game is played with peers.
    pub(crate) fn any(&self) -> bool {
        self.host.is_some() || self.join.is_some()
    }
}

/// Takes the network's options out of the arguments, leaving the rest. A room this machine
/// is invited to is handed on at once: the game's first `on_scene` asks for it.
pub(crate) fn take(args: &[String]) -> Result<(Vec<String>, Asked), String> {
    let wrong = |problem: String| format!("E0801: {problem}");
    let (mut rest, mut asked) = (Vec::new(), Asked::default());
    let mut args = args.iter().peekable();
    while let Some(arg) = args.next() {
        let mut value =
            |what: &str| args.next().cloned().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--join" => asked.join = Some(value("the host's address, IP:PORT, or a room's code")?),
            #[cfg(feature = "relayed")]
            "--room" => frost_remote::invite(&value("a room's code")?),
            #[cfg(feature = "net-test")]
            "--keys" => asked.keys = true,
            #[cfg(feature = "net-test")]
            "--sums" => asked.sums = Some(PathBuf::from(value("a file name")?)),
            #[cfg(feature = "net-test")]
            "--menu" => asked.menu = Some(PathBuf::from(value("a recording file")?)),
            "--for" => {
                let text = value("a number of seconds")?;
                asked.seconds = Some(
                    text.parse::<f64>()
                        .ok()
                        .filter(|seconds| *seconds > 0.0 && *seconds <= 3600.0)
                        .ok_or_else(|| wrong(format!("`--for {text}` is not 0 to 3600 seconds.")))?,
                );
            }
            #[cfg(feature = "net-test")]
            "--condition" => {
                let text = value("LATENCY_MS,JITTER_MS,LOSS")?;
                let parts: Vec<&str> = text.split(',').collect();
                let parsed = match parts.as_slice() {
                    [latency, jitter, loss] => latency
                        .parse()
                        .ok()
                        .zip(jitter.parse().ok())
                        .zip(loss.parse::<f64>().ok().filter(|loss| (0.0..=1.0).contains(loss)))
                        .map(|((latency, jitter), loss)| (latency, jitter, loss)),
                    _ => None,
                };
                asked.condition = Some(
                    parsed.ok_or_else(|| wrong(format!("`--condition {text}` is not like 30,10,0.1.")))?,
                );
            }
            "--host" => {
                let next = args.peek().filter(|next| !next.starts_with("--") && next.contains(':'));
                asked.host = Some(next.map_or_else(String::new, |next| (*next).clone()));
                if next.is_some() {
                    args.next();
                }
            }
            _ => rest.push(arg.clone()),
        }
    }
    if asked.host.is_some() && asked.join.is_some() {
        return Err(wrong("`--host` and `--join` are two ends of one game: give one.".into()));
    }
    #[cfg(feature = "net-test")]
    {
        if !asked.any()
            && asked.seconds.is_none()
            && (asked.keys || asked.sums.is_some() || asked.condition.is_some() || asked.menu.is_some())
        {
            return Err(wrong(
                "`--keys`, `--sums`, `--condition` and `--menu` go with `--host`, `--join` or `--for`."
                    .into(),
            ));
        }
        if asked.any() && asked.menu.is_some() {
            return Err(wrong(
                "`--menu` plays the game's own menu, which `--host` and `--join` skip: give one.".into(),
            ));
        }
    }
    // A shipped player plays its menu in a window only.
    #[cfg(not(feature = "net-test"))]
    if !asked.any() && asked.seconds.is_some() {
        return Err(wrong("`--for` goes with `--host` or `--join`.".into()));
    }
    Ok((rest, asked))
}

/// Readies the game's own menu: the seat it is let into is kept, to be taken back after a
/// crash.
pub(crate) fn ready(session: &mut Session, title: &str) {
    let id = session.id().map_or_else(|| frost_remote::id_from(title), str::to_owned);
    session.net_keep_seat(frost_platform::SavePlace::user_file(&id, "net-seat.toml"));
}

/// Opens or joins the session the command line asked for.
pub(crate) fn open(session: &mut Session, asked: &Asked) -> Result<(), String> {
    // Programs read these lines: they come first and alone.
    let met = session.net_meet(asked.join.as_deref(), asked.host.as_deref(), None, Duration::from_secs(60));
    match met.map_err(|error| error.to_string())? {
        NetMet::Hosting(at) => say!("hosting at {at}"),
        NetMet::Joined(player) => say!("joined as player {}", player + 1),
        NetMet::Room(player, code) => say!("room {code}: player {}", player + 1),
    }
    #[cfg(feature = "net-test")]
    if let Some((latency, jitter, loss)) = asked.condition {
        session.net_condition(latency, jitter, loss, 7 + u64::from(asked.join.is_some()));
    }
    Ok(())
}

/// `--for` with neither `--host` nor `--join`: plays the game's own menu with no window,
/// on the `--menu` recording, until it hosts or joins and every player is in. Prints
/// `hosting at ADDRESS` once the menu hosts, and the player it plays once it begins.
#[cfg(feature = "net-test")]
pub(crate) fn menu(session: &mut Session, asked: &Asked) -> Result<(), String> {
    if let Some(file) = &asked.menu {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", frost_platform::slashed(file)))?;
        session.play_recording(file, &text).map_err(|error| error.to_string())?;
    }
    if let Some((latency, jitter, loss)) = asked.condition {
        session.net_condition(latency, jitter, loss, 7 + u64::from(std::process::id() % 2));
    }
    let mut hosting = false;
    let mut said = |state: &frost_remote::NetState| {
        // Once: a game that begins with the host alone goes from hosting to playing at once.
        if let (false, Some(0), Some(address)) = (hosting, state.player, &state.address) {
            hosting = true;
            say!("hosting at {address}");
        }
        if let (frost_remote::NetPhase::Playing, Some(player)) = (state.phase, state.player) {
            say!("joined as player {}", player + 1);
        }
    };
    session.net_menu_for(Duration::from_secs(120), &mut said).map_err(|error| error.to_string())
}

/// `--for`: plays with the peers for that long with no window and prints what was
/// played.
pub(crate) fn play_for(session: &mut Session, asked: &Asked, seconds: f64) -> Result<(), String> {
    let steps = (seconds * 60.0).round() as u64;
    #[cfg(feature = "net-test")]
    let keys = asked.keys;
    #[cfg(not(feature = "net-test"))]
    let keys = {
        let _ = asked;
        false
    };
    let took = session.net_play_for(steps, keys, &mut |_| Ok(())).map_err(|error| error.to_string())?;
    let report = session.net_report().unwrap_or_default();
    say!(
        "player {} of {}: {} steps in {took:.2} s, {} confirmed",
        report.player + 1,
        report.players,
        report.played,
        report.confirmed
    );
    #[cfg(feature = "net-test")]
    if let Some(file) = &asked.sums {
        std::fs::write(file, report.sum_lines())
            .map_err(|error| format!("cannot write {}: {error}", frost_platform::slashed(file)))?;
    }
    session.net_leave();
    Ok(())
}

/// Prints the checksum of every sixtieth confirmed step once, for a test that reads what a
/// window or a page prints.
#[cfg(feature = "net-test")]
pub(crate) fn confirmed(session: &Session) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SAID: AtomicUsize = AtomicUsize::new(0);
    let Some(report) = session.net_report() else { return };
    let from = report.from as usize;
    let step = SAID.load(Ordering::Relaxed).max(from) / 60 * 60 + 60;
    if let Some(sum) = report.sums.get(step - from - 1) {
        say!("confirmed step {step}: {sum:016x}");
        SAID.store(step, Ordering::Relaxed);
    }
}

/// The window's title with the session's words in it.
pub(crate) fn title(session: &Session, title: &str) -> Option<String> {
    let state = session.net_state();
    let mut said = match state.player {
        Some(player) => format!("{title}: player {} of {}", player + 1, state.players),
        None if session.net_words().is_some() => title.to_owned(),
        None => return None,
    };
    if let Some(words) = session.net_words() {
        said = format!("{said}: {words}");
    }
    Some(said)
}

#[cfg(all(test, feature = "net-test"))]
mod tests {
    use super::*;

    #[test]
    fn the_network_s_options_are_taken_out_and_the_rest_left() {
        let args = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let (rest, asked) = take(&args("game.toml --host --for 60 --keys")).unwrap();
        assert_eq!(rest, args("game.toml"));
        assert_eq!((asked.host.as_deref(), asked.seconds, asked.keys), (Some(""), Some(60.0), true));
        let (_, joined) = take(&args("--join 127.0.0.1:7100 game.toml --condition 30,10,0.1")).unwrap();
        assert_eq!((joined.join.as_deref(), joined.condition), (Some("127.0.0.1:7100"), Some((30, 10, 0.1))));
        assert!(take(&args("game.toml --host --join 127.0.0.1:1")).is_err());
        assert!(take(&args("game.toml --keys")).is_err(), "--keys goes with a session or --for");
        // With neither end, --for plays the game's own menu, which --menu walks.
        let (_, menu) = take(&args("game.toml --for 30 --menu host.toml")).unwrap();
        assert_eq!((menu.seconds, menu.menu), (Some(30.0), Some(PathBuf::from("host.toml"))));
        assert!(take(&args("game.toml --host --for 30 --menu host.toml")).is_err(), "--host skips the menu");
    }
}
