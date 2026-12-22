//! What `frost dev` prints about itself: a two-line mark, then facts.
//!
//! ```text
//!  ◠   coldwave 0.0.1
//! ─◡─  pong · 960×540 · 2 players
//!
//!    ready in 84 ms   protocol 127.0.0.1:52114
//!    reload pong.luau 13 ms
//! ```
//!
//! The mark is the Coldwave symbol two cells high: the heavy arc above the horizon, the
//! light arc below it, the line through. That is for a person: it is printed when
//! standard output is a terminal, in colour unless `NO_COLOR` is set. When the output
//! goes to a file or another program, every fact is a plain sentence on its own line
//! instead, and the lines programs already read (`listening on ...`, `serving ...`,
//! `reloaded ...`) are exactly what they were.

use std::io::IsTerminal;
use std::time::{Duration, Instant};

use frost_remote::Session;

/// The mark's colour: the terminal's own cyan, cold on a dark or a light theme.
const COLD: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";

/// How `frost dev` speaks: to a person at a terminal, or in plain lines.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    /// Standard output is a terminal.
    terminal: bool,
    /// And colour is wanted.
    colour: bool,
    /// When the command started.
    started: Instant,
}

impl Face {
    /// Looks at standard output and `NO_COLOR`. `started` is when the command began.
    pub(crate) fn new(started: Instant) -> Self {
        let terminal = std::io::stdout().is_terminal();
        let quiet = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
        Self { terminal, colour: terminal && !quiet, started }
    }

    fn paint(&self, style: &str, text: &str) -> String {
        match self.colour {
            true => format!("{style}{text}\x1b[0m"),
            false => text.to_owned(),
        }
    }

    /// Who is speaking and which game: the engine's name and version, then the game's
    /// name, frame and players.
    pub(crate) fn header(&self, game: &str, session: &Session) -> String {
        let (width, height) = session.frame_size();
        let players = match session.players() {
            1 => "1 player".to_owned(),
            players => format!("{players} players"),
        };
        let version = env!("CARGO_PKG_VERSION");
        if !self.terminal {
            return format!("coldwave {version}: {game}, {width}x{height}, {players}\n");
        }
        let dot = self.paint(DIM, "·");
        format!(
            "{}  {} {}\n{}  {game} {dot} {width}×{height} {dot} {players}\n\n",
            self.paint(COLD, " ◠ "),
            self.paint(BOLD, "coldwave"),
            self.paint(DIM, version),
            self.paint(COLD, "─◡─"),
        )
    }

    /// The game can be played: how long that took since the command started, and where
    /// it is served. `label` says what `address` is. Away from a terminal the address is
    /// not repeated: the caller has printed the line programs read it from.
    pub(crate) fn ready(&self, label: &str, address: &str) -> String {
        let millis = self.started.elapsed().as_millis();
        match self.terminal {
            true => format!(
                "   {} in {millis} ms   {} {address}\n",
                self.paint(GREEN, "ready"),
                self.paint(DIM, label)
            ),
            false => format!("ready in {millis} ms\n"),
        }
    }

    /// At a terminal, when the general TOML parser read some of the scene, slower than the
    /// scene reader (a form it leaves to the parser: `frost_scene`'s `read.rs`): one dim
    /// line that says how much. Nothing otherwise: away from a terminal the lines are
    /// programs' to read.
    pub(crate) fn parsed(&self, parsed: usize, runs: usize, whole: bool) -> String {
        if !self.terminal || (parsed == 0 && !whole) {
            return String::new();
        }
        let said = match whole {
            true => "scene: read whole by the general TOML parser, slower than the scene reader".to_owned(),
            false => format!("scene: {parsed} of {runs} runs of things read by the general TOML parser, slower than the scene reader"),
        };
        format!("   {}\n", self.paint(DIM, &said))
    }

    /// One thing that happened: a file saved, a haptic asked for. At a terminal: `verb`, what it
    /// happened to and a dim detail. Otherwise the `plain` sentence.
    pub(crate) fn event(&self, verb: &str, subject: &str, detail: &str, plain: &str) -> String {
        match (self.terminal, detail.is_empty()) {
            (true, true) => format!("   {} {subject}\n", self.paint(GREEN, verb)),
            (true, false) => {
                format!("   {} {subject} {}\n", self.paint(GREEN, verb), self.paint(DIM, detail))
            }
            (false, _) => format!("{plain}\n"),
        }
    }

    /// Whether the lines are for a person at a terminal.
    pub(crate) fn terminal(&self) -> bool {
        self.terminal
    }
}

/// A time as whole milliseconds, or with one decimal below ten.
pub(crate) fn millis(time: Duration) -> String {
    let millis = time.as_secs_f64() * 1000.0;
    match millis < 10.0 {
        true => format!("{millis:.1} ms"),
        false => format!("{millis:.0} ms"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(players: u8) -> Session {
        let project = format!("scene = \"s.toml\"\n[window]\nsize = [320, 180]\n[input]\nactions = [\"a\"]\nplayers = {players}\n");
        Session::from_files(
            std::path::Path::new("game.toml"),
            [("game.toml".to_owned(), project.as_str()), ("s.toml".to_owned(), "")],
        )
        .unwrap()
    }

    #[test]
    fn a_terminal_gets_the_mark_and_a_pipe_gets_plain_sentences_with_the_same_facts() {
        let started = Instant::now();
        let version = env!("CARGO_PKG_VERSION");
        let plain = Face { terminal: false, colour: false, started };
        assert_eq!(
            plain.header("pong", &session(2)),
            format!("coldwave {version}: pong, 320x180, 2 players\n")
        );
        assert_eq!(
            plain.event("reload", "pong.luau", "13 ms", "reloaded pong.luau at step 4"),
            "reloaded pong.luau at step 4\n"
        );
        let ready = plain.ready("protocol", "127.0.0.1:5");
        assert!(ready.starts_with("ready in ") && ready.ends_with(" ms\n"), "{ready}");
        // How the scene was read is said at a terminal alone, and only when the parser read some.
        assert_eq!(plain.parsed(3, 10, false), "");
        let terminal = Face { terminal: true, colour: false, started };
        assert_eq!(terminal.parsed(0, 10, false), "");
        assert_eq!(
            terminal.parsed(3, 10, false),
            "   scene: 3 of 10 runs of things read by the general TOML parser, slower than the scene reader\n"
        );
        assert!(terminal.parsed(0, 0, true).contains("read whole"));

        let bare = Face { terminal: true, colour: false, started };
        assert_eq!(
            bare.header("pong", &session(1)),
            format!(" ◠   coldwave {version}\n─◡─  pong · 320×180 · 1 player\n\n")
        );
        assert_eq!(bare.event("reload", "pong.luau", "13 ms", ""), "   reload pong.luau 13 ms\n");
        assert_eq!(bare.event("reload", "ball.png", "", ""), "   reload ball.png\n");
        let ready = bare.ready("protocol", "127.0.0.1:5");
        assert!(
            ready.starts_with("   ready in ") && ready.ends_with(" ms   protocol 127.0.0.1:5\n"),
            "{ready}"
        );
        for text in [plain.header("pong", &session(2)), bare.header("pong", &session(2)), ready] {
            assert!(!text.contains('\x1b'), "no colour was asked for: {text:?}");
        }

        let coloured = Face { terminal: true, colour: true, started };
        assert_eq!(
            coloured.header("pong", &session(2)),
            format!("\x1b[36m ◠ \x1b[0m  \x1b[1mcoldwave\x1b[0m \x1b[2m{version}\x1b[0m\n\x1b[36m─◡─\x1b[0m  pong \x1b[2m·\x1b[0m 320×180 \x1b[2m·\x1b[0m 2 players\n\n")
        );
        assert_eq!(
            coloured.event("reload", "pong.luau", "13 ms", ""),
            "   \x1b[32mreload\x1b[0m pong.luau \x1b[2m13 ms\x1b[0m\n"
        );
        // Without the colour codes it is the uncoloured text, letter for letter.
        let stripped = coloured.header("pong", &session(2)).replace("\x1b[0m", "");
        let stripped = [COLD, BOLD, DIM].iter().fold(stripped, |text, code| text.replace(code, ""));
        assert_eq!(stripped, bare.header("pong", &session(2)));
    }

    #[test]
    fn times_are_short() {
        let shown = [1_234, 13_400, 84_000, 1_250_000].map(|micros| millis(Duration::from_micros(micros)));
        assert_eq!(shown, ["1.2 ms", "13 ms", "84 ms", "1250 ms"]);
    }
}
