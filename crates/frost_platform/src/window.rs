//! What an app and its window agree on, whatever the window is: a desktop window or a
//! canvas on a web page.

use crate::keys::{Key, Keys, Motion, Pad};
use crate::Window;

/// What a host page said about time: the web player's pause, slow motion and single
/// step. A desktop program is told through the protocol instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeOrder {
    /// The rate to run the game at from now on: 0 is paused, 1 is its own speed. `None`
    /// leaves it as it is.
    pub rate: Option<f32>,
    /// How many fixed steps to run now, on top of what the clock runs.
    pub steps: u32,
}

/// What a host page asks of the running program and waits for: the web player's calls
/// for a page that reads the game or drives its clock itself ([`App::asked`]). A desktop
/// program is asked through the protocol instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Nothing but the answer: where the game stands.
    Sum,
    /// Whether the host drives the clock from now on: while it does, the program runs
    /// no step of its own, only those it is asked for.
    Drive(bool),
    /// Run this many fixed steps now, on the input the devices hold.
    Step(u32),
    /// Run this many fixed steps now, on the game's recorded input.
    Replay(u32),
    /// [`Ask::Step`] or, with `true`, [`Ask::Replay`], answered with the step alone: the
    /// checksum in the answer is 0 and was not worked out. A world's checksum reads every
    /// byte of it, which for a large world takes longer than a step does.
    Unsummed(u32, bool),
    /// Start the game again, from step 0.
    Reset,
    /// Put the game at this step of its recorded run.
    Seek(u64),
}

/// The answer to an [`Ask`]: the step the game stands at and its checksum there, or why
/// what was asked could not be done, as a line of text.
pub type Answer = Result<(u64, u64), String>;

/// Where the pointer is in the drawing area: the mouse, or the finger that touched a
/// touch screen first. Fractions of the area, so the size of the window does not matter:
/// 0, 0 is its top-left corner and 1, 1 its bottom-right. A pointer that left the area
/// is outside 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    /// From the left edge (0) to the right edge (1).
    pub x: f32,
    /// From the top edge (0) to the bottom edge (1).
    pub y: f32,
}

impl Pointer {
    /// The pointer at a position in an area `width` by `height`, both in the same units,
    /// counted from the area's top-left corner. `None` while the area has no size.
    pub fn within(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        (width > 0.0 && height > 0.0).then(|| Self { x: (x / width) as f32, y: (y / height) as f32 })
    }

    /// The same pointer as fractions of the part of the area `safe` pixels in from its
    /// left, top, right and bottom (a phone's safe area), and that part's size: the
    /// pointer and the area [`Pointer::in_frame`] then takes. No insets change nothing.
    pub fn in_safe(self, area: (u32, u32), [left, top, right, bottom]: [u32; 4]) -> (Self, (u32, u32)) {
        let inner = (area.0.saturating_sub(left + right), area.1.saturating_sub(top + bottom));
        if [left, top, right, bottom] == [0; 4] || inner.0 == 0 || inner.1 == 0 {
            return (self, area);
        }
        let x = (self.x * area.0 as f32 - left as f32) / inner.0 as f32;
        let y = (self.y * area.1 as f32 - top as f32) / inner.1 as f32;
        (Self { x, y }, inner)
    }

    /// The same pointer as fractions of a frame shown in the middle of the area at its
    /// own shape, as large as fits: the area is `area` pixels and the frame's shape is
    /// `frame`. An area of the frame's shape changes nothing; one that is wider has bars
    /// at its sides, and a pointer over a bar is outside 0 to 1.
    pub fn in_frame(self, area: (u32, u32), frame: (u32, u32)) -> Self {
        let [width, height, wide, tall] = [area.0, area.1, frame.0, frame.1].map(|side| side as f32);
        if width <= 0.0 || height <= 0.0 || wide <= 0.0 || tall <= 0.0 {
            return self;
        }
        // How many times too wide, or too tall, the area is for the frame.
        let (across, up) = ((width / height) / (wide / tall), (height / width) / (tall / wide));
        Self { x: (self.x - 0.5) * across.max(1.0) + 0.5, y: (self.y - 0.5) * up.max(1.0) + 0.5 }
    }
}

/// The most fingers on a touch screen that are followed at once. A finger past them is
/// not seen until one lifts.
pub const MOST_FINGERS: usize = 5;

/// A finger on a touch screen: the number the system gave it while it is down, and
/// where it is, as a [`Pointer`] is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    /// The system's number for this finger, the same from the moment it comes down to
    /// the moment it lifts.
    pub id: u64,
    /// Where it is in the drawing area.
    pub at: Pointer,
}

/// The fingers that are down, each in the first free place: [`Fingers::down`] and
/// [`Fingers::up`] keep it, and a game reads the places through [`Fingers::iter`]. A finger
/// that lifts before the app was handed it (`handed`) stays, where it lifted,
/// for that one handing: a tap shorter than a frame is a touch the game sees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fingers {
    places: [Option<Finger>; MOST_FINGERS],
    /// Down since the last handing.
    fresh: [bool; MOST_FINGERS],
    /// Lifted, kept for the next handing.
    lifted: [bool; MOST_FINGERS],
}

impl Fingers {
    /// No finger down.
    pub const fn new() -> Self {
        Self { places: [None; MOST_FINGERS], fresh: [false; MOST_FINGERS], lifted: [false; MOST_FINGERS] }
    }

    /// The finger `id` is down at `at`: it moves there if it was down, or takes the first
    /// free place. A finger past [`MOST_FINGERS`] is dropped.
    pub fn down(&mut self, id: u64, at: Pointer) {
        if let Some(held) = self.places.iter().position(|place| place.is_some_and(|finger| finger.id == id)) {
            self.places[held] = Some(Finger { id, at });
            self.lifted[held] = false;
        } else if let Some(free) = self.places.iter().position(Option::is_none) {
            (self.places[free], self.fresh[free], self.lifted[free]) = (Some(Finger { id, at }), true, false);
        }
    }

    /// The finger `id` lifted.
    pub fn up(&mut self, id: u64) {
        for at in 0..MOST_FINGERS {
            if self.places[at].is_some_and(|finger| finger.id == id) {
                (self.places[at], self.lifted[at]) = (None, false);
            }
        }
    }

    /// A device's finger `id` lifted: one that came down since the fingers were last
    /// handed on stays, where it lifted, for that handing (`handed`).
    pub(crate) fn lift(&mut self, id: u64) {
        for at in 0..MOST_FINGERS {
            if self.places[at].is_some_and(|finger| finger.id == id) {
                match self.fresh[at] {
                    true => self.lifted[at] = true,
                    false => self.places[at] = None,
                }
            }
        }
    }

    /// The fingers that are down, in the order they took their places.
    pub fn iter(&self) -> impl Iterator<Item = Finger> + '_ {
        self.places.iter().flatten().copied()
    }

    /// These fingers, and those of `earlier` that are not among them, each where it was
    /// last: what a reader that has not used `earlier` yet still has to see.
    pub fn with(mut self, earlier: Self) -> Self {
        for finger in earlier.iter() {
            if !self.iter().any(|now| now.id == finger.id) {
                if let Some(free) = self.places.iter().position(Option::is_none) {
                    self.places[free] = Some(finger);
                }
            }
        }
        self
    }

    /// The fingers as they are to be handed to the app for a frame, after which those that
    /// lifted before it are gone: each is down in one frame.
    pub(crate) fn handed(&mut self) -> Self {
        let now = *self;
        for at in 0..MOST_FINGERS {
            if self.lifted[at] {
                self.places[at] = None;
            }
        }
        (self.fresh, self.lifted) = ([false; MOST_FINGERS], [false; MOST_FINGERS]);
        now
    }
}

/// What the player's hands are doing this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Devices {
    /// The keys and the pointer's buttons that are down.
    pub keys: Keys,
    /// Where the pointer is, once it has been seen: a mouse that has not moved over the
    /// window yet, or a touch screen nobody has touched, is `None`. A finger that was
    /// lifted leaves the pointer where it was.
    pub pointer: Option<Pointer>,
    /// The fingers on a touch screen, every one that is down. The first of them is also
    /// the pointer, with its main button held.
    pub fingers: Fingers,
    /// The gamepads, by the number the system gave each: pad 0 is player 0's. A pad that
    /// is not there is at rest.
    pub pads: [Pad; 4],
    /// How the pointer moved since the last frame: the wheel's notches (1 a notch away
    /// from the person, and across to the right), and how far it moved right and down in
    /// pixels of the drawing area. While captured, the device's own motion; else the
    /// pointer's. Whoever reads it says what it is in the frame.
    pub motion: Motion,
    /// Whether the pointer is captured now ([`crate::Window::capture`]): hidden and held,
    /// as the app asked and the system or the browser granted.
    pub captured: bool,
}

/// What window to open. On a web page the canvas is already there and the page sizes
/// it, so only a desktop reads these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowOptions {
    /// The text in the title bar.
    pub title: String,
    /// The width of the drawing area, in the screen's own units (points, not pixels: a
    /// high-density screen gives more pixels than this).
    pub width: u32,
    /// The height of the drawing area, in the same units.
    pub height: u32,
    /// The window covers the screen it opens on, with no frame (a desktop's; a phone's
    /// window is the screen already, and a page's canvas is the page's).
    pub fullscreen: bool,
    /// The pictures a second the game asks for (`[window] fps`), or none: the display's
    /// pace. A phone is told it, and 60 when none (Android: `android.rs`, `ask_frame_rate`).
    pub fps: Option<u16>,
}

impl Devices {
    /// What the devices hold, to be handed to the app for a frame: each key and finger
    /// that came and went since the last handing is in it once ([`Keys::handed`],
    /// [`Fingers::handed`]).
    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn handed(&mut self) -> Self {
        Self { keys: self.keys.handed(), fingers: self.fingers.handed(), ..*self }
    }

    /// A finger is at `at` in an area of `area` pixels (from its top-left corner), down
    /// or lifted. Every finger is followed in `fingers`; the first one down, which
    /// `first` remembers, is also the pointer with its main button held.
    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn touch(
        &mut self,
        first: &mut Option<u64>,
        id: u64,
        at: (f64, f64),
        area: (u32, u32),
        down: bool,
    ) {
        let within = Pointer::within(at.0, at.1, f64::from(area.0), f64::from(area.1));
        match within {
            Some(at) if down => self.fingers.down(id, at),
            _ => self.fingers.lift(id),
        }
        if *first.get_or_insert(id) != id {
            return;
        }
        if let Some(pointer) = within {
            self.pointer = Some(pointer);
        }
        self.keys.press(crate::keys::Key::BUTTONS[0], down);
        if !down {
            *first = None;
        }
    }
}

/// Whether the loop goes on after a call into the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Call again next frame.
    Continue,
    /// Stop calling. On a desktop this closes the window and [`run`](crate::run) returns.
    Exit,
}

/// What [`run`](crate::run) drives. Both calls are made on the thread that called it.
pub trait App {
    /// Called once, when the window exists. This is where a graphics surface is made.
    fn start(&mut self, window: &Window) -> Flow;

    /// Called once per frame with the keys that are down now and where the pointer is.
    fn frame(&mut self, window: &Window, devices: Devices) -> Flow;

    /// How long this turn of the loop should last from its start, for an app that knows
    /// when its next picture is due (a cap on its frames): the loop then waits out the
    /// rest of that before the next frame. None, the default, leaves the pace to the
    /// display, and to a sixtieth of a second for a frame that waited for none. Asked
    /// after every frame; a browser, which calls once a display refresh, never asks.
    fn turn(&self) -> Option<std::time::Duration> {
        None
    }

    /// The pictures a second the app asks for now, or none (as many as the display
    /// shows): what a phone's system is told when it changes as the app runs, so that a
    /// game that asks for 30 (`frame.fps(30)`, a battery saver) lets the screen slow down
    /// too. Asked after every frame; none, the default, tells nothing.
    fn fps(&self) -> Option<u16> {
        None
    }

    /// Called once as the program ends, however it ends: the window closed, or the
    /// system quit it. On macOS, Cmd-Q (the menu's Quit) ends the process from inside
    /// the system's own code, with status 0 and without returning from `run` or dropping
    /// anything, so what must be finished (a save on its way to the disk) is finished
    /// here. Nothing by default.
    fn stop(&mut self) {}

    /// Focus or visibility changed: false when either is lost, true when both return.
    /// Called independently of resource suspension (`away`/`back`); by default nothing
    /// happens and the loop keeps its existing behaviour.
    fn active(&mut self, _active: bool) {}

    /// The system is short of memory and ends programs that keep too much (a phone's
    /// warning): what can be made again is let go of here. Nothing by default.
    fn low_memory(&mut self) {}

    /// Called when the program goes away with its window still there: a phone's app sent
    /// to the background (Android takes the window's surface back at once). No frame is
    /// asked for until [`App::back`]. Nothing by default.
    fn away(&mut self) {}

    /// Called when the program is back after [`App::away`]: frames follow again. Nothing
    /// by default.
    fn back(&mut self) {}

    /// Called before [`App::back`] when the window is another than the one there was:
    /// Android takes an app's window as it goes to the background and gives a new one,
    /// so what is drawn into is made again from this one. Nothing by default.
    fn moved(&mut self, _window: &Window) {}

    /// Whether the app has a use for a key the system otherwise answers itself. Asked of
    /// [`Key::BACK`] on Android as its keys are read: an app that takes it is handed
    /// Back as a key and the system does nothing more; one that does not leaves Back to
    /// the system, which finishes the activity. No key by default.
    fn takes(&self, _key: Key) -> bool {
        false
    }

    /// Called when the host asks something and waits for the answer: between two
    /// frames, never inside one. `devices` is what the devices hold at that moment.
    /// Only a web page asks. Refused by default.
    fn asked(&mut self, _window: &Window, _devices: Devices, _ask: Ask) -> Answer {
        Err("this program answers no page".to_owned())
    }

    /// Called when the host asks what the program has timed since it last asked: one line
    /// for each span and counter, as the program writes them (`frost_player` says how).
    /// Only a web page asks (`frost.frames`, `frost.timings`), and only when a person or a
    /// script asked it to; a program that is never asked keeps nothing. Nothing by default.
    fn timings(&mut self) -> String {
        String::new()
    }
}

/// What covers each edge of a window, left, top, right and bottom, in pixels: the most of
/// what the system's bars cover (`bars`) and what its display cutout keeps out
/// (`cutout`, a notch or a punched camera), each side apart, none below 0. A phone's
/// window drawn under both is told each by the system (`android.rs`'s `window_insets`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn widest(bars: [i32; 4], cutout: Option<[i32; 4]>) -> [u32; 4] {
    let cutout = cutout.unwrap_or([0; 4]);
    std::array::from_fn(|side| u32::try_from(bars[side].max(cutout[side])).unwrap_or(0))
}

/// When the display shows the frame that starts at `now`, kept on its beat: `last` (the
/// one before) moved on by a whole number of refreshes of `refresh_ns` nanoseconds, when
/// `now` is within a quarter of a refresh of one, and drawn a sixteenth of the way to
/// `now` so a display a little off its stated rate is followed. Otherwise (no rate said,
/// no vsync, a stall) `now` itself. A frame's work starts a little early or late, by
/// what the system was doing; the picture is shown on the display's beat all the same,
/// so a clock read from this moves the same each frame (`frost_remote`'s `Play`).
#[cfg(not(target_os = "emscripten"))]
pub(crate) fn on_beat(
    last: Option<std::time::Instant>,
    now: std::time::Instant,
    refresh_ns: u64,
) -> std::time::Instant {
    let Some(last) = last.filter(|_| refresh_ns > 0) else { return now };
    let refresh = refresh_ns as f64 / 1e9;
    let gone = now.saturating_duration_since(last).as_secs_f64();
    let beats = (gone / refresh).round().max(1.0);
    let beat = last + std::time::Duration::from_secs_f64(beats * refresh);
    let off = if beat > now { -(beat - now).as_secs_f64() } else { (now - beat).as_secs_f64() };
    match off.abs() <= refresh / 4.0 {
        true if off >= 0.0 => beat + std::time::Duration::from_secs_f64(off / 16.0),
        true => beat - std::time::Duration::from_secs_f64(-off / 16.0),
        false => now,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_frame_is_shown_on_the_display_s_beat() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let ms = |n: f64| start + Duration::from_secs_f64(n / 1000.0);
        let refresh = 8_333_333;
        // Frames that start 1.5 ms early or late are shown a refresh apart, and one that
        // took two refreshes two apart.
        let mut last = Some(start);
        let mut shown = Vec::new();
        for now in [8.333 + 1.5, 16.667 - 1.5, 33.333 + 1.0, 41.667] {
            let at = super::on_beat(last, ms(now), refresh);
            shown.push((at - start).as_secs_f64() * 1000.0);
            last = Some(at);
        }
        let gaps: Vec<f64> = shown.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(
            gaps.iter().zip([8.333, 16.667, 8.333]).all(|(gap, beat)| (gap - beat).abs() < 0.2),
            "{gaps:?}"
        );
        // No rate said, or a frame far off the beat: the time it started.
        assert_eq!(super::on_beat(last, ms(50.0), 0), ms(50.0));
        assert_eq!(super::on_beat(Some(ms(41.667)), ms(46.0), refresh), ms(46.0));
    }

    use super::*;

    #[test]
    fn a_window_s_insets_are_the_most_of_its_bars_and_its_cutout_on_each_side() {
        // A phone on its side, the camera's cutout at the left, the navigation bar at the
        // bottom, 1080 by 2400 turned: the cutout is 126 pixels, the bar 63.
        assert_eq!(widest([0, 0, 0, 63], Some([126, 0, 0, 0])), [126, 0, 0, 63]);
        // The same where the system also counts the cutout among its bars: one each side.
        assert_eq!(widest([126, 0, 0, 63], Some([126, 0, 0, 0])), [126, 0, 0, 63]);
        // An Android before 9 has no cutout to say; nothing is below 0.
        assert_eq!(widest([0, 24, 0, 48], None), [0, 24, 0, 48]);
        assert_eq!(widest([-5, 0, 0, 0], None), [0; 4]);
    }

    #[test]
    fn a_pointer_on_a_phone_is_found_in_the_safe_area_first() {
        let at = |x, y| Pointer { x, y };
        // No insets: the area as it is.
        assert_eq!(at(0.5, 0.5).in_safe((400, 200), [0; 4]), (at(0.5, 0.5), (400, 200)));
        // 100 pixels kept on the left of a 400 wide area: its middle is two thirds in.
        let (seen, inner) = at(0.625, 0.5).in_safe((400, 200), [100, 0, 0, 0]);
        assert_eq!((seen, inner), (at(0.5, 0.5), (300, 200)));
        // A finger on the kept part is left of the safe area, outside 0 to 1.
        assert!(at(0.1, 0.5).in_safe((400, 200), [100, 0, 0, 0]).0.x < 0.0);
    }

    #[test]
    fn a_pointer_in_a_window_is_found_in_the_frame_in_its_middle() {
        let at = |x, y| Pointer { x, y };
        assert_eq!(Pointer::within(240.0, 135.0, 960.0, 540.0), Some(at(0.25, 0.25)));
        assert_eq!(Pointer::within(1.0, 1.0, 0.0, 540.0), None, "a window with no size has no places");
        // The frame's own shape, at any size, changes nothing.
        assert_eq!(at(0.25, 0.75).in_frame((1920, 1080), (320, 180)), at(0.25, 0.75));
        // Twice too wide: the frame is the middle half, and a bar is outside 0 to 1.
        assert_eq!(at(0.375, 0.75).in_frame((640, 180), (320, 180)), at(0.25, 0.75));
        assert_eq!(at(0.125, 0.5).in_frame((640, 180), (320, 180)), at(-0.25, 0.5));
        // Twice too tall.
        assert_eq!(at(0.5, 0.75).in_frame((320, 360), (320, 180)), at(0.5, 1.0));
        assert_eq!(at(0.5, 0.5).in_frame((0, 360), (320, 180)), at(0.5, 0.5), "a minimised window");
    }

    #[test]
    fn fingers_keep_their_places_and_go_when_lifted() {
        let at = |x, y| Pointer { x, y };
        let mut fingers = Fingers::default();
        fingers.down(7, at(0.1, 0.2));
        fingers.down(9, at(0.8, 0.5));
        fingers.down(7, at(0.15, 0.25));
        assert_eq!(
            fingers.iter().map(|f| (f.id, f.at)).collect::<Vec<_>>(),
            [(7, at(0.15, 0.25)), (9, at(0.8, 0.5))]
        );
        fingers.up(7);
        fingers.down(11, at(0.5, 0.5));
        assert_eq!(
            fingers.iter().map(|f| f.id).collect::<Vec<_>>(),
            [11, 9],
            "a lifted finger's place is the next one's"
        );
        for id in 20..30 {
            fingers.down(id, at(0.5, 0.5));
        }
        assert_eq!(fingers.iter().count(), MOST_FINGERS, "fingers past the most are dropped");
    }

    #[test]
    fn a_finger_that_lifts_before_a_frame_is_handed_in_that_frame_only() {
        let at = |x, y| Pointer { x, y };
        let mut fingers = Fingers::default();
        fingers.down(7, at(0.75, 0.5));
        fingers.lift(7);
        let ids = |fingers: Fingers| fingers.iter().map(|f| (f.id, f.at)).collect::<Vec<_>>();
        assert_eq!(ids(fingers.handed()), [(7, at(0.75, 0.5))], "a tap shorter than a frame is seen");
        assert_eq!(ids(fingers.handed()), [], "and only once");
        // One seen in a frame goes when it lifts; one that comes back before is still down.
        fingers.down(8, at(0.1, 0.1));
        fingers.handed();
        fingers.lift(8);
        assert_eq!(ids(fingers), []);
        fingers.down(9, at(0.2, 0.2));
        fingers.lift(9);
        fingers.down(9, at(0.3, 0.3));
        fingers.handed();
        assert_eq!(ids(fingers), [(9, at(0.3, 0.3))]);
        // Fingers not yet read are kept beside the ones down now, each where it was last.
        let mut later = Fingers::default();
        later.down(9, at(0.4, 0.4));
        later.down(2, at(0.9, 0.9));
        let mut earlier = Fingers::default();
        earlier.down(9, at(0.3, 0.3));
        earlier.down(5, at(0.5, 0.5));
        assert_eq!(ids(later.with(earlier)), [(9, at(0.4, 0.4)), (2, at(0.9, 0.9)), (5, at(0.5, 0.5))]);
    }

    /// Each system's `Window` is a type of its own, and only the one for the machine the
    /// tests run on is compiled by them: a method a player calls that one of the others
    /// lacks stops that player's build alone (the Android player's, when `capture` came
    /// to the desktop's and the web's). The three are held to the same methods by name.
    #[test]
    fn every_system_s_window_has_the_same_methods() {
        let methods = |source: &str| {
            let from = source.find("\nimpl Window {").expect("an `impl Window`");
            let block = &source[from..from + source[from..].find("\n}\n").unwrap()];
            let mut names: Vec<String> = block
                .lines()
                .filter_map(|line| line.trim_start().strip_prefix("pub fn "))
                .map(|rest| rest.split('(').next().unwrap().to_owned())
                .collect();
            names.sort();
            names
        };
        let desktop = methods(include_str!("desktop.rs"));
        assert!(desktop.contains(&"capture".to_owned()), "{desktop:?}");
        assert_eq!(methods(include_str!("android_window.rs")), desktop, "Android's window");
        assert_eq!(methods(include_str!("web.rs")), desktop, "the web's window");
    }
}
