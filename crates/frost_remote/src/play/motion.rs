//! The pointer's motion and its capture as the players' input: the wheel's notches and how
//! far the pointer moved, in the frame's pixels, given to the next step and then to none;
//! and whether the pointer is captured, as the device granted, recorded as input is.
//!
//! Motion waits for its step only while steps are taken: what was moved while a scene loaded,
//! a room was joined or its players were waited for is the way to a button and no look. A drag
//! is one: what was moved with a button of the pointer down waits however long a frame is.

use std::time::{Duration, Instant};

use frost_core::PlayerId;
use frost_platform::{Devices, Key, Keys, Motion, Pad};

use super::Play;
use crate::session::Session;

/// How long the pointer's motion waits for a step: past it, the game was not being played.
const WAITS: Duration = Duration::from_millis(250);

/// How long no step has taken the pointer's motion.
pub(super) struct Waiting {
    since: Duration,
    /// Whether one took it since the last frame, when that was, and how long it took.
    taken: bool,
    last: Instant,
    frame: Duration,
}

impl Waiting {
    pub(super) fn new() -> Self {
        Self { since: Duration::ZERO, taken: false, last: Instant::now(), frame: Duration::ZERO }
    }
}

impl Play {
    /// Lets the pointer's motion go when no step took any for [`WAITS`], or when a session has
    /// begun and was given no input yet. On a machine whose every frame is that long, the
    /// frame before says so, and it keeps its motion; and so does a drag, by the buttons of the
    /// pointer among `keys`.
    #[cfg_attr(not(feature = "net"), allow(unused_variables))]
    pub(super) fn let_motion_go(&mut self, session: &Session, keys: Keys, now: Instant) {
        let waiting = &mut self.waiting;
        let frame = now.saturating_duration_since(waiting.last);
        let since = if std::mem::take(&mut waiting.taken) { Duration::ZERO } else { waiting.since };
        waiting.since = since + frame;
        let most = WAITS.max(waiting.frame * 2);
        (waiting.last, waiting.frame) = (now, frame);
        #[cfg(feature = "net")]
        let begins = session.net_begins();
        #[cfg(not(feature = "net"))]
        let begins = false;
        let drags = ["MouseLeft", "MouseRight", "MouseMiddle"]
            .iter()
            .any(|button| Key::named(button).is_ok_and(|button| keys.down(button)));
        if waiting.since > most && !drags || begins {
            self.motion = Motion::NONE;
        }
    }

    /// The keys and fingers given before that no step has read. A step played among peers says
    /// nothing of that: one that catches up takes no input, so there they are kept until an
    /// input is given (`spend_given`), and none that was down before the first counts.
    pub(super) fn unread(&self, session: &Session) -> Devices {
        let (at, kept) = self.unstepped;
        let read = at != session.steps();
        #[cfg(feature = "net")]
        let read = if session.net_live() { session.net_begins() } else { read };
        if read {
            return Devices::default();
        }
        kept
    }

    /// Adds the motion `devices` has since the last frame to what the next step is owed:
    /// the wheel as it is, and the pointer's way in the drawing area's pixels (`area`, less
    /// its safe insets) as the frame's pixels, up as 1. And writes whether the pointer's
    /// player has the pointer captured, when that changed.
    pub(super) fn take_motion(&mut self, session: &mut Session, devices: Devices, area: (u32, u32)) {
        let [wheel, wheel_x, right, down] = devices.motion.0;
        let [left, top, right_inset, bottom] = session.safe_area();
        let safe = (area.0.saturating_sub(left + right_inset), area.1.saturating_sub(top + bottom));
        let frame = session.frame_size();
        // The frame is shown as large as fits: this many of the area's pixels to one of its own.
        let shown = (safe.0 as f32 / frame.0.max(1) as f32).min(safe.1 as f32 / frame.1.max(1) as f32);
        let per = if shown > 0.0 { 1.0 / shown } else { 0.0 };
        let [owed_wheel, owed_x, owed_right, owed_up] = &mut self.motion.0;
        *owed_wheel += wheel;
        *owed_x += wheel_x;
        *owed_right += right * per;
        *owed_up -= down * per;
        let player = self.pointer.as_ref().map_or(PlayerId(0), |(player, _, _)| *player);
        if self.captured != Some(devices.captured) {
            self.captured = Some(devices.captured);
            session.set_input_captured(player, devices.captured);
        }
    }

    /// The step ran with the motion it was owed: the next has none until the pointer moves
    /// again, so an action bound to it goes back to 0.
    pub(super) fn spend_motion(&mut self, session: &mut Session) {
        self.waiting.taken = true;
        if std::mem::replace(&mut self.motion, Motion::NONE) == Motion::NONE {
            return;
        }
        let keys = self.previous.keys;
        for (player, bindings, held) in &mut self.players {
            let pad = self.previous.pads.get(usize::from(player.0)).copied().unwrap_or(Pad::REST);
            for (held, (action, value)) in held.iter_mut().zip(bindings.values(keys, pad, Motion::NONE)) {
                if held.1 != value {
                    held.1 = value;
                    session.set_input(*player, action, value);
                }
            }
        }
    }

    /// Whether the game asks for the pointer's player's pointer to be captured
    /// (`input.capture`): what the program asks of the window each frame. In a game with
    /// peers the pointer is the person's at this machine, whoever they play.
    pub fn capture_wanted(&self, session: &Session) -> bool {
        let player = self.pointer.as_ref().map_or(PlayerId(0), |(player, _, _)| *player);
        #[cfg(feature = "net")]
        let player = if session.net_live() { session.shown_player() } else { player };
        session.capture_asked(player)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use frost_core::PlayerId;
    use frost_platform::{Devices, Key, Keys, Motion};

    use super::super::Play;
    use crate::session::Session;

    const PROJECT: &str = "scene = \"s.toml\"\nscripts = [\"c.luau\"]\n[window]\nsize = [320, 180]\n[input]\nactions = [\"zoom\", \"turn\", \"tilt\"]\n[input.keys]\nzoom = [\"MouseWheel\", { negative = \"Q\", positive = \"E\" }]\nturn = [\"MouseDeltaX\"]\ntilt = [\"MouseDeltaY\"]\n";

    fn session(project: &str, script: &str) -> Session {
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), String::new()),
            ("c.luau".to_owned(), script.to_owned()),
        ];
        Session::from_files(Path::new("g.toml"), files).unwrap()
    }

    fn orbit(script: &str) -> (Session, Play) {
        let session = session(PROJECT, script);
        let play = Play::new(&session).unwrap();
        (session, play)
    }

    fn read(session: &Session) -> [f32; 3] {
        ["zoom", "turn", "tilt"]
            .map(|name| session.game.input.get(PlayerId(0), session.action(name).unwrap()))
    }

    #[test]
    fn the_pointer_s_motion_is_the_next_step_s_in_the_frame_s_pixels_and_then_none() {
        let (mut session, mut play) = orbit("function step(dt) end");
        // A window twice the frame's size: 40 of its pixels right are 20 of the frame's,
        // and 10 down are 5 down, -5 up. Two notches away.
        let devices = Devices { motion: Motion([2.0, 0.0, 40.0, 10.0]), ..Devices::default() };
        play.input(&mut session, devices, (640, 360));
        assert_eq!(read(&session), [2.0, 20.0, -5.0], "no end to an axis of motion");
        // No step ran this frame: the next frame's motion is added to what is owed.
        play.input(&mut session, devices, (640, 360));
        assert_eq!(read(&session), [4.0, 40.0, -10.0]);
        session.step().unwrap();
        play.spend_motion(&mut session);
        assert_eq!(read(&session), [0.0, 0.0, 0.0], "the step had it; the next has none");
        // A key on the same action is held as before once the motion is spent.
        let mut devices = Devices { motion: Motion([1.0, 0.0, 0.0, 0.0]), ..Devices::default() };
        devices.keys.set(frost_platform::Key::named("E").unwrap(), true);
        play.input(&mut session, devices, (640, 360));
        assert_eq!(read(&session)[0], 2.0);
        session.step().unwrap();
        play.spend_motion(&mut session);
        assert_eq!(read(&session)[0], 1.0, "the key alone");
    }

    /// Frames of so many milliseconds each, 10 pixels right in every one and a step after it
    /// where `steps`: how far the steps turned.
    fn turned(frames: &[(u64, u32, bool)]) -> f32 {
        turned_with(Keys::none(), frames)
    }

    fn turned_with(keys: Keys, frames: &[(u64, u32, bool)]) -> f32 {
        let (mut session, mut play) = orbit("function step(dt) end");
        let (mut now, mut way) = (play.waiting.last, 0.0);
        let devices = Devices { motion: Motion([0.0, 0.0, 10.0, 0.0]), ..Devices::default() };
        for (ms, steps) in frames.iter().flat_map(|(ms, n, steps)| (0..*n).map(move |_| (*ms, *steps))) {
            now += Duration::from_millis(ms);
            // As `Play::input` does it, at a time the test holds.
            play.take_motion(&mut session, devices, (320, 180));
            play.let_motion_go(&session, keys, now);
            if steps {
                way += play.motion.0[2];
                play.spend_motion(&mut session);
            }
        }
        way
    }

    #[test]
    fn motion_waits_for_its_step_only_while_steps_are_taken() {
        // A display twice as fast as the steps, and a hitch: nothing is lost.
        assert_eq!(turned(&[(8, 1, false), (8, 1, true), (8, 1, false), (8, 1, true)]), 40.0);
        assert_eq!(turned(&[(16, 10, true), (16, 14, false), (16, 1, true)]), 250.0);
        // No step for half a second (a room is joined, the others are waited for): what was
        // moved meanwhile is no look, and what is moved after it is, whole.
        assert_eq!(turned(&[(16, 10, true), (16, 32, false), (16, 1, true), (16, 5, true)]), 150.0);
        // One long frame (a scene loads) is the same; a machine whose every frame is long looks.
        assert_eq!(turned(&[(16, 10, true), (3_000, 1, true), (16, 5, true)]), 150.0);
        assert_eq!(turned(&[(16, 10, true), (400, 10, true)]), 190.0);
    }

    #[test]
    fn a_drag_is_a_look_however_long_the_frame_is_it_was_made_in() {
        let mut drag = Keys::none();
        drag.set(Key::named("MouseRight").unwrap(), true);
        // A page's first frame makes its pipelines, and the drag begins in it.
        assert_eq!(turned_with(drag, &[(2_300, 1, true), (16, 5, true)]), 60.0);
        assert_eq!(turned_with(drag, &[(16, 10, true), (3_000, 1, true)]), 110.0);
        // A key held is no drag.
        let mut walks = Keys::none();
        walks.set(Key::named("W").unwrap(), true);
        assert_eq!(turned_with(walks, &[(16, 10, true), (3_000, 1, true)]), 100.0);
    }

    #[test]
    fn a_capture_asked_is_world_state_and_one_granted_is_recorded_input() {
        let script = "function step(dt)\n  input.capture(0, input.get(\"zoom\") > 0)\n  state.held = input.captured(0)\nend";
        let (mut session, mut play) = orbit(script);
        let before = session.game.world.checksum();
        assert!(!play.capture_wanted(&session));
        let devices = Devices { motion: Motion([1.0, 0.0, 0.0, 0.0]), ..Devices::default() };
        play.input(&mut session, devices, (320, 180));
        session.step().unwrap();
        play.spend_motion(&mut session);
        assert!(play.capture_wanted(&session), "the script asked");
        assert!(session.game.world.captures(PlayerId(0)));
        // The device grants it: the next step reads it, and the history keeps it.
        play.input(&mut session, Devices { captured: true, ..Devices::default() }, (320, 180));
        session.step().unwrap();
        assert!(session.game.input.captured(PlayerId(0)));
        let text = crate::project::recording_text(&session.game.history, session.game.map.names(), 1, 1);
        assert!(text.contains("player = { id = 0, device = \"keys\", captured = true }"), "{text}");
        assert_ne!(session.game.world.checksum(), before);
        // Played again from its recording, the game reads the grant as it was.
        let recorded = session.game.world.checksum();
        let mut again =
            super::tests::session(&PROJECT.replace("[input]\n", &format!("[input]\n{text}")), script);
        again.seek(2).unwrap();
        assert!(again.game.played.captured(PlayerId(0)), "the grant is played back");
        assert_eq!(again.game.world.checksum(), recorded, "the recording holds the run");
    }
}
