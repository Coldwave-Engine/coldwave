//! The timings (`[export] timings`, `frost export --timings`): what a window shows of its
//! own frames over the game, so a build on a phone, a desktop or a page says what it takes
//! with no tool beside it. Its numbers are the profiler's own (`frost_profile::glance` of
//! the last finished frames: the rows and the step's span `profile.frame` and
//! `profile.frames` answer), made into lines every [`EVERY`] pictures, and drawn by
//! `frost_render`'s `timings.rs` over the window's picture alone.
//!
//! It is output only, as sound is: nothing of it is in the world, a checksum, a snapshot or
//! a recording, and no picture taken off-screen has it. The clocks it shows were read by
//! the engine around the step and the picture, as in every player; a script reads none.
//!
//! It does not change what it measures. A player (no protocol) ends a profiler frame as
//! each picture begins ([`frost_profile::end_frame_unkept`]), which keeps the frame's row
//! and its spans' totals and nothing more: no script's engine call is timed by its line,
//! and the graphics card's timestamps are not begun (so the card's time is not shown). A
//! program with the protocol (`frost dev`) ends its own frames and keeps what it keeps.
//!
//! What it says, in milliseconds: the time from one picture on the screen to the next and a
//! frame's steps' time (the `step` span), each as the latest frame's, the median and the
//! most over the last [`LOOKED`] frames; the latest frame's steps and draw calls (its own
//! one among them); and one line that names the build: how a game's C# runs, the graphics
//! interface, and the engine (`frost export` writes its version, revision and commit; a
//! project's own `true` shows the version).

use std::fmt::Write as _;

use frost_profile::{Glance, Spot};

/// The frames the median and the most are over: two seconds at 60 a second.
pub(crate) const LOOKED: usize = 120;
/// Pictures between two makings of the lines: twice a second at 60, so they can be read.
pub(crate) const EVERY: u32 = 30;

/// The timings of one game: the line the project gives, the line that names the build once
/// made, and the lines drawn now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Timings {
    given: String,
    /// Asked for by the program rather than the project (`Session::show_timings`): kept
    /// through a load of the game again, which reads the project's anew.
    pub(crate) asked: bool,
    named: Option<String>,
    lines: String,
    shown: u32,
}

impl Timings {
    /// The timings of a game whose project says `line` (empty: the engine's version). A
    /// player keeps the frames they look at and no more.
    pub(crate) fn new(line: &str) -> Self {
        if !cfg!(feature = "protocol") {
            frost_profile::set_kept(LOOKED);
        }
        Self { given: line.to_owned(), asked: false, named: None, lines: String::new(), shown: 0 }
    }
}

/// The lines to draw over the picture about to be drawn with `gfx`, of a game whose scripts
/// are `scripts`, or none (`""`) for a game with no timings: made again from the profiler
/// every [`EVERY`] pictures, into the same text, so nothing is allocated once it has grown.
/// A player ends the profiler's frame here, the one the picture before closed.
pub(crate) fn lines<'a>(
    timings: &'a mut Option<Timings>,
    gfx: &frost_gfx::Gfx,
    scripts: &[String],
) -> &'a str {
    let Some(timings) = timings else { return "" };
    if !cfg!(feature = "protocol") && !frost_profile::keeping() {
        frost_profile::end_frame_unkept();
    }
    if timings.shown % EVERY == 0 {
        let named = timings.named.get_or_insert_with(|| {
            let csharp = scripts.iter().any(|script| script.ends_with(".cs"));
            let engine = match timings.given.as_str() {
                "" => concat!("coldwave ", env!("CARGO_PKG_VERSION")),
                given => given,
            };
            [route(csharp), gfx.backend(), engine]
                .iter()
                .filter(|part| !part.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" ")
        });
        timings.lines.clear();
        write_lines(&mut timings.lines, &frost_profile::glance(LOOKED), named);
    }
    timings.shown = timings.shown.wrapping_add(1);
    &timings.lines
}

/// A project file's text with `[export] timings` saying `line`: what `frost export` ships
/// in a build with timings (`--timings`, or the project's own key), so the build names the
/// engine it was made with. The key's value is written over; a project with no such key
/// has it added to its `[export]` table, or a table added at the end. Text that is not a
/// project file, or whose `[export]` is not a table of its own, is returned as it is.
pub fn timed_project(text: &str, line: &str) -> String {
    let said = format!("{line:?}");
    let Ok(root) = toml::de::DeTable::parse(text) else { return text.to_owned() };
    let root = root.get_ref();
    let Some((key, value)) = root.iter().find(|(key, _)| key.get_ref() == "export") else {
        let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        return format!("{text}{gap}\n[export]\ntimings = {said}\n");
    };
    let Some(table) = value.get_ref().as_table() else { return text.to_owned() };
    if let Some((_, value)) = table.iter().find(|(key, _)| key.get_ref() == "timings") {
        let span = value.span();
        return format!("{}{said}{}", &text[..span.start], &text[span.end..]);
    }
    // A table's own header: the line `[export]` begins, which the key's place is on.
    let start = key.span().start;
    let header = text[..start].rfind('\n').map_or(0, |at| at + 1);
    if !text[header..start].trim_start().starts_with('[') {
        return text.to_owned();
    }
    let end = text[start..].find('\n').map_or(text.len(), |at| start + at + 1);
    let gap = if end == text.len() && !text.ends_with('\n') { "\n" } else { "" };
    format!("{}{gap}timings = {said}\n{}", &text[..end], &text[end..])
}

/// How a game in C# runs in this program; empty for a game with none.
fn route(csharp: bool) -> &'static str {
    match csharp {
        false => "",
        true if cfg!(feature = "dotnet") => "dotnet",
        true if cfg!(feature = "fusion-native") => "fusion",
        true if cfg!(feature = "csweb") => "dotnet web",
        true if cfg!(feature = "fusion") => "fusion web",
        true => "dotnet aot",
    }
}

/// Writes the timings' lines for `glance` into `out`, ending with `named`.
pub(crate) fn write_lines(out: &mut String, glance: &Glance, named: &str) {
    let _ = writeln!(out, "ms     now   med   max");
    let row = |out: &mut String, name: &str, spot: Option<Spot>| {
        let _ = match spot {
            Some(Spot { last, median, most }) => {
                writeln!(out, "{name:<5}{:>5.1} {:>5.1} {:>5.1}", ms(last), ms(median), ms(most))
            }
            None => writeln!(out, "{name:<5}    -"),
        };
    };
    row(out, "frame", glance.present);
    row(out, "step", glance.step);
    let _ = writeln!(out, "steps {}  draws {}", glance.steps, glance.draw_calls);
    out.push_str(named);
}

fn ms(ns: u64) -> f64 {
    ns as f64 / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_say_each_number_of_a_glance_and_name_the_build() {
        let glance = Glance {
            frames: 120,
            present: Some(Spot { last: 16_700_000, median: 16_650_000, most: 33_400_000 }),
            step: Some(Spot { last: 1_210_000, median: 1_180_000, most: 2_400_000 }),
            steps: 1,
            draw_calls: 41,
        };
        let mut lines = String::new();
        write_lines(&mut lines, &glance, "fusion 0.5.0 r553 9c2d1416");
        assert_eq!(
            lines,
            "ms     now   med   max\nframe 16.7  16.6  33.4\nstep   1.2   1.2   2.4\nsteps 1  draws 41\nfusion 0.5.0 r553 9c2d1416"
        );
        assert!(
            lines.chars().all(|letter| letter == '\n' || (' '..='~').contains(&letter)),
            "the built-in font's"
        );
        let mut none = String::new();
        write_lines(&mut none, &Glance::default(), "");
        assert_eq!(none, "ms     now   med   max\nframe    -\nstep     -\nsteps 0  draws 0\n");
    }

    #[test]
    fn an_export_writes_the_engine_into_the_timings_key_wherever_the_project_has_it() {
        let line = "0.5.0 r553 9c2d1416";
        let timed = |text: &str| timed_project(text, line);
        assert_eq!(
            timed("scene = \"s.toml\"\n"),
            "scene = \"s.toml\"\n\n[export]\ntimings = \"0.5.0 r553 9c2d1416\"\n"
        );
        assert_eq!(
            timed("scene = \"s.toml\"\n[export]\ntimings = true # on\nfiles = \"loose\"\n"),
            "scene = \"s.toml\"\n[export]\ntimings = \"0.5.0 r553 9c2d1416\" # on\nfiles = \"loose\"\n"
        );
        assert_eq!(
            timed("scene = \"s.toml\"\n[export]\nfiles = \"loose\"\n[window]\nfps = 30"),
            "scene = \"s.toml\"\n[export]\ntimings = \"0.5.0 r553 9c2d1416\"\nfiles = \"loose\"\n[window]\nfps = 30"
        );
        assert_eq!(timed("not = [toml"), "not = [toml");
        for text in ["scene = \"s.toml\"\n", "scene = \"s.toml\"\n[export]\nfiles = \"pack\"\n"] {
            let project = crate::project::parse(&timed(text)).unwrap().unwrap();
            assert_eq!(project.stores.timings.map(|timings| timings.given), Some(line.to_owned()));
        }
    }
}
