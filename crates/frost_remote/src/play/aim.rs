//! The pointer as the game is told of it: a place in the frame, taken back from where the
//! interface is drawn on a window that shows more than the frame.

use frost_platform::Pointer;

use super::touch::held;
use super::Play;
use crate::session::Session;

impl Play {
    /// Tells the pointer's player where the pointer is, now at `now` of a window `area`
    /// pixels across and up, when it moved. Where the window shows more than the frame, it
    /// is told the place in the frame that is on the node it is seen on, for as long as the
    /// interface's press of it is held.
    pub(super) fn aim(&mut self, session: &mut Session, now: Pointer, area: (u32, u32)) {
        let Some((player, [x, y], last)) = &mut self.pointer else { return };
        let (now, safe) = now.in_safe(area, session.fit_insets());
        let now = now.in_frame(safe, session.frame_size());
        let mut moved = last.replace(now) != Some(now);
        if moved {
            session.set_input_device(*player, false);
        }
        let mut at = held((now.x * 2.0 - 1.0, 1.0 - now.y * 2.0));
        if self.beyond.is_some() {
            let interface = &session.game.interface;
            let pressed = interface.press().is_some_and(|press| session.input(*player, press) > 0.5);
            let holds = pressed.then_some(self.grip.0);
            let seen = (now.x * 2.0 - 1.0, 1.0 - now.y * 2.0);
            let (to, on) = interface.taken_back(&session.game.world, session.shown_player(), seen, holds);
            // What it is on may move under it.
            moved |= self.grip.1 != to;
            (at, self.grip) = (to, (if pressed { self.grip.0 } else { on }, to));
        }
        if moved {
            session.set_input(*player, *x, at.0);
            session.set_input(*player, *y, at.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use frost_core::PlayerId;
    use frost_platform::{Devices, Key};

    use super::*;

    const GAME: &str = "scene = \"s.toml\"\nscripts = [\"count.luau\"]\n[components]\nSeen = { clicks = 0.0 }\n[window]\nsize = [320, 180]\nfit = \"fill\"\n[ui]\npress = \"fire\"\n[input]\nactions = [\"aim_x\", \"aim_y\", \"fire\", \"x\", \"y\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\nfingers = [{ region = { x = -1, y = -1, w = 1.2, h = 2 }, x = \"x\", y = \"y\", stick = 0.25 }]\n[input.keys]\nfire = \"MouseLeft\"\n";
    /// A button in the frame's lower right corner, 60 by 40.
    const SCENE: &str = "[seen]\nSeen = {}\n[ok]\nTransform = {}\nRect = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 1, y = 0 }\nScreen = {}\nButton = { event = \"ok\" }\n";
    const COUNT: &str = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"clicks\", get(e, \"Seen\", \"clicks\") + #events(\"ok\"))\nend";
    /// A window twice as wide as the frame is: 160 units more of it at each side.
    const WINDOW: (u32, u32) = (640, 180);

    fn started(net: &str) -> (Session, Play) {
        let files =
            [("g.toml", format!("{GAME}{net}")), ("s.toml", SCENE.into()), ("count.luau", COUNT.into())];
        let files = files.map(|(name, text)| (name.to_owned(), text));
        let session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let play = Play::new(&session).unwrap();
        (session, play)
    }

    /// The fingers on the window, in its pixels from its left and top, the first of them the
    /// pointer with MouseLeft, as a phone gives them; and a step.
    fn frame(session: &mut Session, play: &mut Play, fingers: &[(u64, f32, f32)]) {
        let mut devices = Devices::default();
        for (id, x, y) in fingers {
            let at = Pointer { x: x / WINDOW.0 as f32, y: y / WINDOW.1 as f32 };
            devices.pointer = devices.pointer.or(Some(at));
            devices.fingers.down(*id, at);
            devices.keys.set(Key::named("MouseLeft").unwrap(), true);
        }
        play.input(session, devices, WINDOW);
        session.step().unwrap();
    }

    fn read(session: &Session, action: &str) -> f32 {
        session.input(PlayerId(0), session.action(action).unwrap())
    }

    fn clicks(session: &Session) -> frost_core::Value {
        let world = session.world();
        world.get(world.named("seen").unwrap(), world.component("Seen").unwrap(), "clicks").unwrap()
    }

    #[test]
    fn thumbs_are_at_the_window_s_edges_where_it_shows_more_than_the_frame() {
        let (mut session, mut play) = started("[net]\n");
        frame(&mut session, &mut play, &[]);
        // A thumb at the window's left edge, 140 units left of the frame, pushed a stick's
        // half reach right and its whole reach up.
        frame(&mut session, &mut play, &[(1, 20.0, 150.0)]);
        assert_eq!((read(&session, "x"), read(&session, "y")), (0.0, 0.0));
        frame(&mut session, &mut play, &[(1, 42.5, 150.0)]);
        assert!((read(&session, "x") - 0.5).abs() < 1e-4, "{}", read(&session, "x"));
        frame(&mut session, &mut play, &[(1, 20.0, 105.0)]);
        assert!((read(&session, "y") - 1.0).abs() < 1e-4, "{}", read(&session, "y"));
        // The other on the button, drawn at the window's right edge (580 to 640): it is the
        // button's, and the first stays the stick's.
        let thumbs = [(1, 20.0, 105.0), (2, 625.0, 160.0)];
        for _ in 0..3 {
            frame(&mut session, &mut play, &thumbs);
        }
        assert_eq!(clicks(&session), frost_core::Value::F32(0.0), "not before it lifts");
        for _ in 0..3 {
            frame(&mut session, &mut play, &thumbs[..1]);
        }
        assert_eq!(clicks(&session), frost_core::Value::F32(1.0));
        assert!((read(&session, "y") - 1.0).abs() < 1e-4);
        // The stick's finger that slides over the button stays the stick's.
        for x in [300.0, 610.0, 610.0] {
            frame(&mut session, &mut play, &[(1, x, 160.0)]);
        }
        assert!(read(&session, "x") > 0.9);
        frame(&mut session, &mut play, &[]);
        frame(&mut session, &mut play, &[]);
        assert_eq!((clicks(&session), read(&session, "x")), (frost_core::Value::F32(1.0), 0.0));
        // Where the button stands in the frame (420 to 480 of the window) nothing is drawn.
        for fingers in [&[(3, 450.0, 160.0)][..], &[(3, 450.0, 160.0)], &[], &[]] {
            frame(&mut session, &mut play, fingers);
        }
        assert_eq!(clicks(&session), frost_core::Value::F32(1.0));
    }

    #[test]
    fn a_game_alone_is_told_what_it_always_was() {
        let (mut session, mut play) = started("");
        assert!(session.beyond(WINDOW).is_none());
        frame(&mut session, &mut play, &[]);
        for fingers in [&[(3, 450.0, 160.0)][..], &[(3, 450.0, 160.0)], &[], &[]] {
            frame(&mut session, &mut play, fingers);
        }
        assert_eq!(clicks(&session), frost_core::Value::F32(1.0), "in the frame, where it is drawn");
        assert_eq!(read(&session, "aim_x"), (450.0 - 160.0) / 160.0 - 1.0);
    }
}
