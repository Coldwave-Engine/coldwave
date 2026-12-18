//! The pointer's motion and its capture as the players' input: the wheel's notches and how
//! far the pointer moved, in the frame's pixels, given to the next step and then to none;
//! and whether the pointer is captured, as the device granted, recorded as input is.

use frost_core::PlayerId;
use frost_platform::{Devices, Motion, Pad};

use super::Play;
use crate::session::Session;

impl Play {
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
    /// (`input.capture`): what the program asks of the window each frame.
    pub fn capture_wanted(&self, session: &Session) -> bool {
        let player = self.pointer.as_ref().map_or(PlayerId(0), |(player, _, _)| *player);
        session.capture_asked(player)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use frost_core::PlayerId;
    use frost_platform::{Devices, Motion};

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
        let text = crate::project::recording_text(&session.game.history, session.game.map.names(), 1);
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
