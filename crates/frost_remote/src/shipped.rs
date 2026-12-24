//! The project file as an exported game carries it: without what only the author's
//! tools read. And what an export asks a game about itself.

use std::borrow::Cow;

use toml::de::{DeTable, DeValue};
use toml::Spanned;

use crate::session::Session;

/// What a player gives a game in place of what its recording says: a frame of the
/// screen's shape for a game that fills, and how far a phone's notch and home bar reach
/// into it ([`Session::shape`]). The default is neither: the recording's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    frame: Option<(u32, u32)>,
    safe: Option<[f32; 4]>,
}

impl Session {
    /// What the game is called: the project's `title`. A window, a browser tab and an
    /// exported program are named by it; a game that gives none is named by its folder.
    pub fn title(&self) -> Option<&str> {
        self.game.title.as_deref()
    }

    /// The picture a phone shows the app by, as the project names it (`[export] icon`, a
    /// PNG file, from the project file's folder), or none.
    pub fn icon(&self) -> Option<&str> {
        self.game.icon.as_deref()
    }

    /// The app's version a store shows, as the project names it (`[export] version`, one
    /// to three whole numbers with dots between), or none.
    pub fn version(&self) -> Option<&str> {
        self.game.stores.version.as_deref()
    }

    /// The build number a store knows an upload by (`[export] build`, 1 when left out),
    /// which each upload must raise.
    pub fn build(&self) -> u32 {
        self.game.stores.build
    }

    /// Whether a phone backs the game's saves up and brings them to a new phone
    /// (`[export] backup`, true when left out).
    pub fn backup(&self) -> bool {
        self.game.stores.backup
    }

    /// The pictures a second the game asks for as it starts (`[window] fps`), or none (left
    /// out, or 0): then the display's pace, which a phone keeps at its default (60).
    pub fn fps(&self) -> Option<u16> {
        Some(self.game.display.fps).filter(|fps| *fps > 0)
    }

    /// The colour behind an Android adaptive icon, as the project gives it (`[export]
    /// icon_background`, 0xRRGGBB), or none: then the icon's own edge colour.
    pub fn icon_background(&self) -> Option<u32> {
        self.game.stores.icon_background
    }

    /// The layered icon an iPhone shows, as the project names it (`[ios] icon`, the folder
    /// Icon Composer saves, from the project file's folder), or none.
    pub fn ios_icon(&self) -> Option<&str> {
        self.game.stores.ios_icon.as_deref()
    }

    /// The sentence an iOS app shows when it first reaches another device on the local
    /// network, as the project says it (`[ios] local_network`), or none.
    pub fn local_network(&self) -> Option<&str> {
        self.game.stores.local_network.as_deref()
    }

    /// The key a store package is signed with: `[android] keystore`, the keystore's path
    /// from the project file's folder, and `key`, its alias. Never its password.
    pub fn release_key(&self) -> Option<(&str, &str)> {
        let stores = &self.game.stores;
        stores.keystore.as_deref().zip(stores.key.as_deref())
    }

    /// Where the game is played: the project's `profile`, `desktop` when it writes none.
    pub fn profile(&self) -> crate::project::Profile {
        self.game.profile
    }

    /// Whether an exported player shows "Made with Coldwave" before the game's first step
    /// (`[window] splash`, true unless the project says false).
    pub fn splash(&self) -> bool {
        self.game.splash.0
    }

    /// Whether the picture fills the screen (`[window] fit = "fill"`), with no bars: the frame
    /// takes the screen's shape ([`Session::takes_shape`]), or, in a game played over a
    /// network, keeps its own and the world is drawn on round it.
    pub fn fills(&self) -> bool {
        self.game.fill
    }

    /// Whether a player gives the frame the shape of its screen: the frame's height is kept
    /// and its width made the screen's (a tall frame's width kept), through
    /// [`Session::resize`]. A run then writes that frame at the head of its recording, and a
    /// recording replays in the frame it says. Never a game with a `[net]` table: the frame is
    /// part of what the world comes to (what the interface stands on, `frame.size()`), and
    /// every player's machine must come to the same one.
    pub fn takes_shape(&self) -> bool {
        self.game.fill && !self.game.netted
    }

    /// The frame a filling player gives a game on `screen`: the project's frame's height
    /// kept and the width the screen's shape, or for a frame taller than it is wide its
    /// width kept. Each side 1 to 4096. The screen is its safe part, or the whole of it for
    /// a game that runs under the notch and the home bar (`[window] safe = "under"`).
    pub fn filled(&self, screen: frost_platform::Screen) -> (u32, u32) {
        filled(self.game.written_size, self.under(), screen)
    }

    /// Loads the game again, as [`Session::resize`] does, with the frame's safe part `safe`
    /// in from its left, right, top and bottom, in its units: what a phone's notch, island
    /// and home bar cover of a frame that runs under them. `frame.safe()` answers it and
    /// the interface's anchors keep clear of it. It is input, as the frame is: a run writes
    /// it at the head of its recording (`safe = [L, R, T, B]`), and a recording replays
    /// with its own. It holds for every later reset.
    pub fn set_safe(&mut self, safe: [f32; 4]) -> Result<(), crate::error::RemoteError> {
        let before = self.safe_override.replace(safe);
        if let Err(error) = self.reset() {
            self.safe_override = before;
            return Err(error);
        }
        Ok(())
    }

    /// The frame and the insets a player gave the game in place of its recording's
    /// ([`Session::resize`], [`Session::set_safe`]): each holds for every load until
    /// [`Session::reset_in`] says another. None of either is the recording's own: the
    /// frame it was made in, or the project's, and the insets it had, or none.
    pub fn shape(&self) -> Shape {
        Shape { frame: self.size, safe: self.safe_override }
    }

    /// Loads the game again, as [`Session::reset`] does, in `shape`. With
    /// `Shape::default()` it is the game its recording was made in, whatever screen a
    /// player filled: the frame is input, so a recording played in another frame is
    /// another game (interface anchored to its edges, `frame.size()`). If the game does
    /// not load, the session keeps running as it was, in the shape it had.
    pub fn reset_in(&mut self, shape: Shape) -> Result<(), crate::error::RemoteError> {
        let before = self.shape();
        (self.size, self.safe_override) = (shape.frame, shape.safe);
        if let Err(error) = self.reset() {
            (self.size, self.safe_override) = (before.frame, before.safe);
            return Err(error);
        }
        self.retarget();
        Ok(())
    }

    /// The frame's safe insets now, left, right, top and bottom, in its units: those the
    /// game started with, or what a turn has given since ([`Session::turn_safe`]).
    pub fn frame_safe(&self) -> [f32; 4] {
        self.game.safe_now()
    }

    /// Whether the frame is the whole screen, under a phone's notch and home bar
    /// (`[window] safe = "under"`, the phone profile's): it is fitted to the whole window,
    /// not its safe part, and pointers are found in it so. Never a game with a `[net]` table,
    /// whose every machine has the same `frame.safe()`: none.
    pub fn under(&self) -> bool {
        self.game.under && !self.game.netted
    }

    /// Whether the picture is drawn under a phone's notch and home bar too: a frame that runs
    /// under them, or the world round one that keeps its shape.
    pub fn covers(&self) -> bool {
        self.under() || self.game.fill && self.game.netted
    }

    /// The insets a window's frame is fitted inside, in pixels: the safe area's, or none
    /// for a frame that runs under it.
    pub fn fit_insets(&self) -> [u32; 4] {
        if self.under() {
            [0; 4]
        } else {
            self.safe_area()
        }
    }

    /// How far a window `area` pixels across and up reaches past the frame in its middle, for
    /// a game over a network whose picture fills it: its interface and touch controls go to
    /// the window's own edges. None for a window of the frame's shape, and for every other
    /// game, whose frame is the window or stands between bars.
    pub(crate) fn beyond(&self, area: (u32, u32)) -> Option<crate::parts::Beyond> {
        if !(self.game.fill && self.game.netted) {
            return None;
        }
        let [left, top, right, bottom] = self.safe_area();
        let safe = (area.0.saturating_sub(left + right), area.1.saturating_sub(top + bottom));
        let (width, height) = (safe.0 as f32, safe.1 as f32);
        let (wide, tall) = (self.game.size.0 as f32, self.game.size.1 as f32);
        let scale = (width / wide).min(height / tall);
        if scale <= 0.0 || !scale.is_finite() {
            return None;
        }
        let (across, up) = ((width / scale - wide) / 2.0, (height / scale - tall) / 2.0);
        let past = |beside: f32, inset: u32| beside + inset as f32 / scale;
        let beyond = crate::parts::Beyond {
            safe: [across, across, up, up],
            whole: [past(across, left), past(across, right), past(up, top), past(up, bottom)],
        };
        // A window of the frame's shape to within a hundredth of a unit is one.
        beyond.whole.iter().any(|side| *side > 0.01).then_some(beyond)
    }

    /// Lays the interface out for a window `area` pixels across and up ([`Session::beyond`],
    /// which it answers): after a step, before what asks where its nodes are shown.
    pub(crate) fn widen(
        &mut self,
        area: (u32, u32),
    ) -> Result<Option<crate::parts::Beyond>, crate::error::RemoteError> {
        let beyond = self.beyond(area);
        let game = &mut self.game;
        game.interface.widen(&game.world, &mut game.painter, beyond)?;
        Ok(beyond)
    }

    /// The head of a recording of this run: the frame it was made in when that is not the
    /// one the project writes, and its safe insets when it had any (input, as the frame is).
    pub(crate) fn recorded_shape(&self) -> String {
        let frame = match self.game.size {
            size if size == self.game.written_size => String::new(),
            (width, height) => format!("frame = [{width}, {height}]\n"),
        };
        let safe = match self.game.safe {
            [0.0, 0.0, 0.0, 0.0] => String::new(),
            [left, right, top, bottom] => format!("safe = [{left}, {right}, {top}, {bottom}]\n"),
        };
        frame + &safe
    }

    /// What a window `area` pixels across and up, with `insets` pixels kept in from its
    /// left, top, right and bottom (a phone's notch, island, home bar), covers of the frame
    /// fitted to the whole of it: the frame's safe insets, left, right, top and bottom, in
    /// its units. What a player gives [`Session::set_safe`] for a frame that runs under them.
    pub fn insets_in_frame(
        &self,
        (width, height): (u32, u32),
        [left, top, right, bottom]: [u32; 4],
    ) -> [f32; 4] {
        let (frame_w, frame_h) = (self.game.size.0 as f32, self.game.size.1 as f32);
        let (width, height) = (width as f32, height as f32);
        if width <= 0.0 || height <= 0.0 || frame_w <= 0.0 || frame_h <= 0.0 {
            return [0.0; 4];
        }
        let scale = (width / frame_w).min(height / frame_h);
        // The bars beside a frame that does not fill the window take their share first.
        let (beside, above) = ((width - frame_w * scale) / 2.0, (height - frame_h * scale) / 2.0);
        let into = |inset: u32, bar: f32| ((inset as f32 - bar).max(0.0) / scale * 100.0).round() / 100.0;
        [into(left, beside), into(right, beside), into(top, above), into(bottom, above)]
    }

    /// Whether a phone holds the game on its side: `[window] orientation` ("landscape" or
    /// "portrait"), or else whether the frame is wider than it is tall.
    pub fn landscape(&self) -> bool {
        // The frame the project writes: not one a recording or a filled screen gave it.
        let (width, height) = self.game.written_size;
        self.game.landscape.unwrap_or(width >= height)
    }

    /// Which way up a phone holds the game: `Some(true)` on its side, `Some(false)` upright
    /// ([`Session::landscape`]), `None` whichever way it is turned (`orientation = "any"`).
    pub fn orientation(&self) -> Option<bool> {
        (!self.game.any_way).then(|| self.landscape())
    }

    /// Whether the game needs the Luau script host to load: it names a script in Luau, or
    /// a library in it (which loads with no script to take it in). `frost export` builds
    /// the player of a game this is false for without the host: a game with no scripts,
    /// and one whose scripts are all C#, which the C# host runs alone. A game's screens are
    /// no script of Luau: the engine runs them.
    pub fn scripted(&self) -> bool {
        let luau = |name: &&String| !name.ends_with(".cs") && name.as_str() != crate::SCREENS_SCRIPT;
        self.game.script_names.iter().chain(&self.game.libraries).any(|name| luau(&name))
    }
}

/// A project file's text without its `[playtest]`, its `shots`, its `replay`, `checkpoints`
/// and `work`, and a `recording` that names a file: an export leaves the pilot, the pictures
/// and the recording behind, and a project that still named them would not pass
/// `frost check`. One that is `recorded` ships its recording, and loses the `[playtest]`
/// alone. Each key goes with the comment lines right above it. A recording written in the
/// project file stays; text that is not a project file is returned as it is.
pub fn shipped_project(text: &str, recorded: bool) -> String {
    let Ok(root) = DeTable::parse(text) else { return text.to_owned() };
    let root = root.get_ref();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    for (key, value) in root.iter() {
        match key.get_ref().as_ref() {
            "playtest" => written(key, value, &mut cuts),
            _ if recorded => {}
            "shots" | "replay" | "checkpoints" | "work" => written(key, value, &mut cuts),
            "input" => {
                let recording = value.get_ref().as_table().into_iter().flat_map(|input| input.iter());
                let named =
                    recording.filter(|(key, value)| key.get_ref() == "recording" && value.get_ref().is_str());
                named.for_each(|(key, value)| written(key, value, &mut cuts));
            }
            _ => {}
        }
    }
    without(text, cuts)
}

/// Adds to `cuts` every place `key` and what it holds are written at: a table under a
/// `[header]` of its own is the header's line, and each key below it.
fn written(key: &Spanned<Cow<str>>, value: &Spanned<DeValue>, cuts: &mut Vec<(usize, usize)>) {
    cuts.push((key.span().start, key.span().end.max(value.span().end)));
    under(value, cuts);
}

fn under(value: &Spanned<DeValue>, cuts: &mut Vec<(usize, usize)>) {
    match value.get_ref() {
        DeValue::Table(table) => table.iter().for_each(|(key, value)| written(key, value, cuts)),
        DeValue::Array(items) => {
            for item in items.iter() {
                cuts.push((item.span().start, item.span().end));
                under(item, cuts);
            }
        }
        _ => {}
    }
}

/// A project file's text with the clips an Aseprite file's tags make written into its
/// `[clips]` (a table added at its end where it has none), so a player, which cooks
/// nothing, has them as any: `"hero/walk" = { image = "art/hero.aseprite", frames = [...],
/// fps = 20 }`, each frame listed once a unit of its time. `tagged` is each Aseprite file
/// by its name in the game, with its tags as the cook made them clips. A `clips` written
/// otherwise than as a `[clips]` table is refused, as the end of a sentence about the file.
#[cfg(feature = "protocol")]
pub fn with_tag_clips(
    text: &str,
    tagged: &[(String, Vec<frost_assets::aseprite::TagClip>)],
) -> Result<String, String> {
    let mut entries = String::new();
    for (image, clips) in tagged {
        if !clips.is_empty() {
            entries.push_str(&format!("# The tags of {image}, made clips by frost export.\n"));
        }
        for clip in clips {
            let frames: Vec<String> = clip.frames.iter().map(|frame| format!("\"{frame}\"")).collect();
            let once = if clip.looped { "" } else { ", loop = false" };
            entries.push_str(&format!(
                "\"{}\" = {{ image = \"{image}\", frames = [{}], fps = {}{once} }}\n",
                crate::parts::tag_clip_name(image, &clip.name),
                frames.join(", "),
                clip.fps()
            ));
        }
    }
    if entries.is_empty() {
        return Ok(text.to_owned());
    }
    let header = text.lines().scan(0, |at, line| {
        let start = *at;
        *at += line.len() + 1;
        Some((start, line))
    });
    let header = header
        .filter(|(_, line)| line.split('#').next().unwrap_or("").trim() == "[clips]")
        .map(|(at, line)| at + line.len() + 1)
        .next();
    match header {
        Some(after) => {
            let after = after.min(text.len());
            Ok(format!("{}{}{entries}{}", &text[..after], if text[..after].ends_with('\n') { "" } else { "\n" }, &text[after..]))
        }
        None if DeTable::parse(text).is_ok_and(|root| root.get_ref().iter().any(|(key, _)| key.get_ref() == "clips")) => {
            Err("its `clips` is not written as a `[clips]` table, which an export adds an Aseprite file's tags to: write it as one".to_owned())
        }
        None => {
            let gap = if text.ends_with('\n') || text.is_empty() { "\n" } else { "\n\n" };
            Ok(format!("{text}{gap}[clips]\n{entries}"))
        }
    }
}

/// `text` without the entries at `cuts` (each from the start of a key to the end of its
/// value), each going with its whole lines and the comment lines right above it.
pub(crate) fn without(text: &str, mut cuts: Vec<(usize, usize)>) -> String {
    cuts.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for (start, end) in cuts {
        // From the start of the key's line, and of the comment lines right above it, to
        // the end of the value's line.
        let mut from = text[..start].rfind('\n').map_or(0, |at| at + 1);
        while let Some(above) = text[..from].strip_suffix('\n') {
            let line = above.rfind('\n').map_or(0, |at| at + 1);
            if !above[line..].trim_start().starts_with('#') {
                break;
            }
            from = line;
        }
        let to = text[end..].find('\n').map_or(text.len(), |at| end + at + 1);
        out.push_str(&text[kept.min(from)..from]);
        kept = to.max(kept);
    }
    out.push_str(&text[kept..]);
    out
}

// After every line a player is built from, so one without the timings keeps them where they were.
#[cfg(feature = "timings")]
impl Session {
    /// Whether a window shows the game's frame times over it (`[export] timings`).
    pub fn timings(&self) -> bool {
        self.game.stores.timings.is_some()
    }

    /// Shows the game's frame times over its window from now on, as `[export] timings = true`
    /// would (`frost export --timings`).
    pub fn show_timings(&mut self) {
        self.game.stores.timings.get_or_insert_with(|| crate::timings::Timings::new("")).asked = true;
    }

    /// `game`, about to replace this session's game, with the timings this one was asked to
    /// show ([`Session::show_timings`], a player's `--timings`): kept through a reset, such
    /// as the one that gives a filling game its screen's frame. Those the project asks for
    /// are the new game's own, read anew from its file.
    pub(crate) fn timings_kept(&mut self, mut game: crate::game::Game) -> crate::game::Game {
        if game.stores.timings.is_none() && self.game.stores.timings.as_ref().is_some_and(|t| t.asked) {
            game.stores.timings = self.game.stores.timings.take();
        }
        game
    }
}

/// [`Session::filled`] of a frame `written` in the project, before there is a game.
pub(crate) fn filled(
    written: (u32, u32),
    under: bool,
    ((width, height), insets): frost_platform::Screen,
) -> (u32, u32) {
    let [left, top, right, bottom] = if under { [0; 4] } else { insets };
    let (width, height) = (width.saturating_sub(left + right), height.saturating_sub(top + bottom));
    let (wide, tall) = written;
    if width == 0 || height == 0 {
        return written;
    }
    let side = |value: f64| (value.round() as u32).clamp(1, 4096);
    match wide >= tall {
        true => (side(f64::from(tall) * f64::from(width) / f64::from(height)), tall),
        false => (wide, side(f64::from(wide) * f64::from(height) / f64::from(width))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project as an export that leaves the recording behind ships it.
    fn exported(text: &str) -> String {
        shipped_project(text, false)
    }

    #[test]
    fn a_game_says_its_title_and_whether_it_needs_the_script_host() {
        let game = |project: &str| {
            let files = [
                ("game.toml".to_owned(), project.to_owned()),
                ("s.toml".to_owned(), String::new()),
                ("kit.luau".to_owned(), "return {}\n".to_owned()),
            ];
            Session::from_files(std::path::Path::new("game.toml"), files).unwrap()
        };
        let plain = game("scene = \"s.toml\"\n");
        assert_eq!((plain.title(), plain.scripted()), (None, false));
        // A library with no script to take it in loads, in a program with the host.
        let shared = game("scene = \"s.toml\"\ntitle = \"Night Signal\"\nlibraries = [\"kit.luau\"]\n");
        assert_eq!((shared.title(), shared.scripted()), (Some("Night Signal"), true));
        assert!(shared.problems().iter().all(|problem| !problem.error), "and a check agrees");
        // The title goes with an exported game: its player names its window by it.
        assert!(
            exported("scene = \"s.toml\"\ntitle = \"Night Signal\"\n").contains("title = \"Night Signal\"")
        );
    }

    #[test]
    fn shots_replay_and_a_recording_in_a_file_go_with_their_comments() {
        let text = "# A game.\nscene = \"s.toml\"\n# The frames it is judged by,\n# kept in shots/.\nshots = [\n    { name = \"a\", step = 0 },\n]\n# What it comes to.\nreplay = { steps = 5, checksum = \"0000000000000001\" }\n# On the way.\ncheckpoints = [\n    [2, \"0000000000000002\"],\n]\n\n[window]\nsize = [320, 180]\n\n[input]\nactions = [\"move\"]\n# A whole match.\nrecording = \"run.toml\"\n\n[input.keys]\nmove = \"A\"\n";
        let shipped = exported(text);
        assert_eq!(
            shipped,
            "# A game.\nscene = \"s.toml\"\n\n[window]\nsize = [320, 180]\n\n[input]\nactions = [\"move\"]\n\n[input.keys]\nmove = \"A\"\n"
        );
        assert_eq!(exported(&shipped), shipped, "nothing more to take");
    }

    /// However it is written: what is left is the rest of the file, to the letter.
    #[test]
    fn the_playtest_goes_whole() {
        let (before, after) = ("scene = \"s.toml\"\n\n", "[input]\nactions = [\"move\"]\n");
        for table in [
            "# Can it be won?\n[playtest]\npilot = \"pilot.luau\"\n# By the door.\nwin = { state = \"won\", value = true }\nprogress = [\n    { state = \"room\" },\n]\n",
            "[playtest]\npilot = \"pilot.luau\"\n[playtest.win]\nstate = \"won\"\nvalue = true\n",
            "[playtest.win]\nstate = \"won\"\nvalue = true\n[[playtest.progress]]\nstate = \"room\"\n[[playtest.progress]]\nstate = \"gold\"\n",
        ] {
            assert_eq!(exported(&format!("{before}{table}{after}")), format!("{before}{after}"));
            assert_eq!(exported(&format!("{before}{after}{table}")), format!("{before}{after}"), "last");
        }
        let line = "playtest = { win = { state = \"won\", value = true } }\n";
        assert_eq!(exported(&format!("{line}{before}{after}")), format!("{before}{after}"));
        // Alone, out of a project that ships with its recording.
        let run = "replay = { steps = 1, checksum = \"0000000000000001\" }\n";
        assert_eq!(
            shipped_project(&format!("{run}{line}{before}{after}"), true),
            format!("{run}{before}{after}")
        );
    }

    #[test]
    fn a_recording_written_in_the_file_and_text_that_is_no_project_stay() {
        let text =
            "scene = \"s.toml\"\n[input]\nactions = [\"move\"]\nrecording = [{ steps = 3, move = 1 }]\n";
        assert_eq!(exported(text), text);
        assert_eq!(exported("scene = [unclosed"), "scene = [unclosed");
        // The last line with no newline after it.
        assert_eq!(
            exported("scene = \"a\"\nreplay = { steps = 1, checksum = \"0000000000000001\" }"),
            "scene = \"a\"\n"
        );
    }
}
