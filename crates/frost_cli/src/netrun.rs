//! `frost run --headless --host|--join`: a game played with peers in real time with no
//! window, 60 steps a second kept by the clock, each player's input its recording (a
//! bot). What a window would have shown is measured against what was confirmed: how
//! many frames showed a world a later correction took back, how many of their pixels
//! differ from the confirmed picture, and the longest run of such frames.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use frost_remote::Session;

use crate::run::RunError;

const USAGE: &str = "Usage: frost run --headless (--host [IP:PORT] | --join IP:PORT | --relay HOST:PORT --relay-key KEY [--token HEX] (--host | --join CODE)) --seconds S [--condition LATENCY_MS,JITTER_MS,LOSS] [--sums FILE] [--shown] [--keys] GAME.toml";

/// A frame a window would have shown: its step, its world's checksum, and its pixels
/// when they are measured.
struct Shown {
    step: u64,
    sum: u64,
    pixels: Option<Vec<u8>>,
}

struct Options {
    game: PathBuf,
    host: Option<String>,
    join: Option<String>,
    /// Through a relay: its address, its public key and the connect token; `--host`
    /// then makes a room and `--join` names one by its code.
    relay: Option<(String, String, String)>,
    seconds: f64,
    condition: Option<(u64, u64, f64)>,
    sums: Option<PathBuf>,
    shown: bool,
    /// The recording is held as keys, step by step by the clock, and read as held
    /// input, as a window reads its keyboard.
    keys: bool,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let mut options = Options {
        game: PathBuf::new(),
        host: None,
        join: None,
        relay: None,
        seconds: 10.0,
        condition: None,
        sums: None,
        shown: false,
        keys: false,
    };
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().cloned().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--headless" => {}
            "--shown" => options.shown = true,
            "--keys" => options.keys = true,
            "--join" => options.join = Some(value("the host's address, IP:PORT, or a relay's room code")?),
            "--relay" => {
                options.relay.get_or_insert_with(Default::default).0 =
                    value("the relay's address, HOST:PORT")?
            }
            "--relay-key" => {
                options.relay.get_or_insert_with(Default::default).1 =
                    value("the relay's public key, as `frost relay --public-key` prints it")?;
            }
            "--token" => {
                options.relay.get_or_insert_with(Default::default).2 =
                    value("the connect token the game's server minted")?;
            }
            "--seconds" => {
                let text = value("a number of seconds")?;
                options.seconds = text
                    .parse::<f64>()
                    .ok()
                    .filter(|seconds| *seconds > 0.0 && *seconds <= 3600.0)
                    .ok_or_else(|| wrong(format!("`--seconds {text}` is not 0 to 3600 seconds.")))?;
            }
            "--sums" => options.sums = Some(PathBuf::from(value("a file name")?)),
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
                options.condition = Some(
                    parsed.ok_or_else(|| wrong(format!("`--condition {text}` is not like 30,10,0.1.")))?,
                );
            }
            "--host" => {
                let next = rest
                    .peek()
                    .filter(|_| options.relay.is_none())
                    .filter(|next| !next.starts_with("--") && next.contains(':'));
                options.host = Some(next.map_or_else(|| "127.0.0.1:0".to_owned(), |next| (*next).clone()));
                if next.is_some() {
                    rest.next();
                }
            }
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option here."))),
            path => options.game = PathBuf::from(path),
        }
    }
    if options.game.as_os_str().is_empty() {
        return Err(wrong("which game? Add the path of a project file.".into()));
    }
    if options.host.is_some() == options.join.is_some() {
        return Err(wrong("give one of `--host` and `--join`.".into()));
    }
    if let Some((relay, key, _)) = &options.relay {
        if relay.is_empty() || key.is_empty() {
            return Err(wrong(
                "through a relay, give its address (`--relay HOST:PORT`) and its key (`--relay-key`).".into(),
            ));
        }
        // `--host` before `--relay` took the next word for its own address.
        options.host = options.host.map(|_| String::new());
    }
    Ok(options)
}

/// Makes a room on a relay, or joins the one `code` names: the player and the room's code.
#[cfg(feature = "relay")]
pub(crate) fn through_relay(
    session: &mut Session,
    relay: &str,
    key: &str,
    token: &str,
    code: Option<&str>,
) -> Result<(u8, String), RunError> {
    Ok(session.net_relay(relay, key, token, code, Duration::from_secs(60))?)
}

/// What a frost built without the relay, as every download is, says when asked for one.
#[cfg(not(feature = "relay"))]
pub(crate) const NO_RELAY: &str = "no download has the relay yet: in the engine's source, `cargo build --release -p frost_cli --features relay` makes a frost that has it.";

/// A frost built without the relay says so.
#[cfg(not(feature = "relay"))]
pub(crate) fn through_relay(
    _: &mut Session,
    _: &str,
    _: &str,
    _: &str,
    _: Option<&str>,
) -> Result<(u8, String), RunError> {
    Err(RunError::Usage(format!("`--relay`: {NO_RELAY}"), USAGE))
}

/// Plays the game with its peers for the seconds asked, kept by the clock, and prints
/// what it played and what a window would have shown wrong.
pub(crate) fn run(args: &[String]) -> Result<(), RunError> {
    let options = parse(args)?;
    let mut session = Session::load(&options.game)?;
    if let Some((relay, key, token)) = &options.relay {
        let (player, code) = through_relay(&mut session, relay, key, token, options.join.as_deref())?;
        // Programs read this line: it comes first and alone.
        println!("room {code}: player {} of the relay at {relay}", player + 1);
        let _ = std::io::stdout().flush();
    } else if let Some(address) = &options.host {
        let at = session.net_host(address)?;
        // Programs read this line: it comes first and alone.
        println!("hosting at {at}");
        let _ = std::io::stdout().flush();
    }
    if let (Some(address), None) = (&options.join, &options.relay) {
        session.net_join(address, Duration::from_secs(60))?;
    }
    if let Some((latency, jitter, loss)) = options.condition {
        session.net_condition(latency, jitter, loss, 7 + u64::from(options.join.is_some()));
    }
    session.net_keep_confirmed();
    let target = (options.seconds * 60.0).round() as u64;
    let (mut shown, mut checked) = (VecDeque::<Shown>::new(), Vec::<(bool, u64)>::new());
    // The most steps a shown frame was ahead of the confirmed one: how far back the
    // wrong part of a picture can go.
    let mut deepest = 0_u64;
    let measure_pixels = options.shown;
    let took = session.net_play_for(target, options.keys, &mut |session| {
        // A frame a window would show now: the world as played, predicted steps in it.
        let now = session.net_report().unwrap_or_default();
        deepest = deepest.max(now.played - now.confirmed);
        if now.played <= now.confirmed {
            // Nothing predicted in it: the confirmed world itself.
            checked.push((false, 0));
        } else {
            let pixels = if measure_pixels { Some(session.pixels()?.2) } else { None };
            shown.push_back(Shown { step: now.played, sum: session.net_shown_sum(), pixels });
        }
        // Each frame whose step is now confirmed is held to the confirmed world.
        for (at, world) in session.net_take_confirmed() {
            while shown.front().is_some_and(|frame| frame.step < at) {
                shown.pop_front();
            }
            while shown.front().is_some_and(|frame| frame.step == at) {
                let frame = shown.pop_front().expect("looked at");
                let wrong = frame.sum != world.checksum();
                let mut pixels = 0;
                if let (true, Some(drawn)) = (wrong, &frame.pixels) {
                    let (_, _, right) = session.net_pixels_of(&world)?;
                    pixels = drawn.chunks(4).zip(right.chunks(4)).filter(|(one, other)| one != other).count()
                        as u64;
                }
                checked.push((wrong, pixels));
            }
        }
        Ok(())
    })?;
    let report = session.net_report().unwrap_or_default();
    let counters = &report.counters;
    println!(
        "player {} of {}: {} steps in {took:.2} s, {} confirmed",
        report.player + 1,
        report.players,
        report.played,
        report.confirmed
    );
    println!(
        "rollbacks {}, steps played again {}, deepest {}, wrong predictions {}, stalls {}, slowest frame {} us",
        counters.rollbacks, counters.replayed, counters.deepest, counters.wrong, counters.stalls, counters.slowest_us
    );
    println!(
        "datagrams: {} sent, {} dropped on purpose, {} received",
        report.sent, report.dropped, report.received
    );
    let wrong = checked.iter().filter(|(wrong, _)| *wrong).count();
    let visible = checked.iter().filter(|(_, pixels)| *pixels > 0).count();
    let pixel_frames: u64 = checked.iter().map(|(_, pixels)| pixels).sum();
    let longest = checked.split(|(wrong, _)| !wrong).map(<[_]>::len).max().unwrap_or(0);
    println!(
        "frames shown {}: {wrong} showed a world later taken back, {visible} of them visibly, {pixel_frames} pixel-frames{}, longest run {longest} frames, deepest prediction shown {deepest} steps",
        checked.len(),
        if options.shown { "" } else { " (pixels not measured: --shown)" }
    );
    if let Some(file) = &options.sums {
        let text: String = report.sums.iter().map(|sum| format!("{sum:016x}\n")).collect();
        std::fs::write(file, text)
            .map_err(|error| RunError::Write { path: file.clone(), reason: error.to_string() })?;
    }
    session.net_leave();
    Ok(())
}
