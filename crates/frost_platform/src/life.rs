//! An Android activity's life as the program's loop hears it, the part that asks nothing
//! of the system (`android_window.rs` asks): what the app is told, and when, for each
//! thing the system says. Kept apart so that every order of events is tested on any
//! machine, the ones an emulator cannot be made to produce among them.

use crate::keys::Key;

/// What the system said of the activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// There is a window to draw into: the first, or another after one was taken.
    Window,
    /// The window is being taken: nothing may be drawn into it once this is answered.
    NoWindow,
    /// The activity is paused (`Pause`): it is going to the background.
    Paused,
    /// Resumed (`Resume`).
    Resumed,
    /// The activity is being destroyed: the loop ends, so that the system, which waits
    /// for it, can go on.
    Destroyed,
    /// The app asked to end (`Flow::Exit`).
    Exit,
}

/// What the app is told, in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tell {
    /// `App::start`, with the window.
    Start,
    /// `App::away`: let go of the window's surface, hold the sound.
    Away,
    /// `App::back`, with the window there is now.
    Back,
    /// `App::stop`: the program ends; finish what must be finished (a save).
    Stop,
}

/// How long a first window waits for the system to say where its content is, before the
/// app is started in it all the same.
pub(crate) const CONTENT_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether the app is given its first window now: the system has said where the window's
/// content is (`known`), or the window has `waited` long enough for it. Android makes the
/// window first and says where its content is a moment later; an app started in between
/// read an empty safe area, and a game that fills (`[window] fit = "fill"`) kept its own
/// frame's shape on every phone.
pub(crate) fn first_window_given(known: bool, waited: std::time::Duration) -> bool {
    known || waited >= CONTENT_WAIT
}

/// Where the activity's life is.
#[derive(Debug, Default)]
pub(crate) struct Life {
    started: bool,
    window: bool,
    paused: bool,
    away: bool,
    over: bool,
}

impl Life {
    /// Frames are asked for: started, with a window, shown, and not ended.
    pub(crate) fn plays(&self) -> bool {
        self.started && !self.away && !self.over
    }

    /// The loop ends: the activity was destroyed or the app asked to end.
    pub(crate) fn over(&self) -> bool {
        self.over
    }

    /// What the app is told for what the system said. Each change is told once: a
    /// window taken twice is one `Away`, the end is one `Stop`, and nothing follows it.
    /// An app that never started is told nothing but the end. A window given in place
    /// of one that was not taken first is an `Away` and a `Back`, so that what was
    /// drawn into the old one is let go of.
    ///
    /// The app is away from the moment the activity is paused, not only once the system
    /// takes the window: the system waits for an app going to the background to read
    /// its input (the focus leaving it, which comes after the pause), and one still
    /// drawing then, into a window no one shows, can keep it waiting past the five
    /// seconds after which the app is "not responding" and killed (seen: Embers on a
    /// busy emulator). It is back when it has a window and is resumed. The focus is not
    /// waited for: on a busy emulator it came 17 s after the first frame, and a game
    /// that waited for it showed nothing.
    pub(crate) fn hear(&mut self, said: Said) -> Vec<Tell> {
        let mut tell = Vec::new();
        if self.over {
            return tell;
        }
        let mut replaced = false;
        let mut ending = false;
        match said {
            Said::Window => (replaced, self.window) = (self.window, true),
            Said::NoWindow => self.window = false,
            Said::Paused | Said::Resumed => self.paused = said == Said::Paused,
            Said::Destroyed | Said::Exit => ending = true,
        }
        let shown = self.window && !self.paused && !ending;
        if !self.started {
            if self.window && !ending {
                self.started = true;
                tell.push(Tell::Start);
                if !shown {
                    self.away = true;
                    tell.push(Tell::Away);
                }
            }
        } else {
            if replaced && !self.away {
                self.away = true;
                tell.push(Tell::Away);
            }
            if self.away && shown {
                self.away = false;
                tell.push(Tell::Back);
            } else if !self.away && !shown {
                self.away = true;
                tell.push(Tell::Away);
            }
        }
        if ending {
            self.over = true;
            tell.push(Tell::Stop);
        }
        tell
    }
}

/// Android's key code for Back (`KEYCODE_BACK`): the button, or a swipe in from the
/// screen's edge, which the system turns into the same key.
const BACK: u32 = 4;

/// The key an Android key code is (`android.view.KeyEvent`'s `KEYCODE_` numbers), when
/// it is one this crate names: the letters, the digits, and Space, Enter, Tab, Escape
/// and the four arrows (a keyboard's, or a pad's cross). Back is [`Key::BACK`] when the
/// app takes it (`back`: the game binds it, [`crate::App::takes`]) and the system's when
/// not, as every other key is: the system answers its own Back by finishing the
/// activity (`Said::Destroyed` follows); the volume.
pub(crate) fn key_of(code: u32, back: bool) -> Option<Key> {
    // In the order of `keys::NAMED`: Space, Enter, Tab, Escape, Left, Right, Up, Down.
    const NAMED: [u32; 8] = [62, 66, 61, 111, 21, 22, 19, 20];
    let index = match code {
        BACK => return back.then_some(Key::BACK),
        29..=54 => code - 29,
        7..=16 => 26 + code - 7,
        _ => 36 + NAMED.iter().position(|named| *named == code)? as u32,
    };
    Key::at(index as u8)
}

/// The line the player prints of the screen's rate and the game's: what the
/// display shows (`None` when Android did not say), what the game asked for, and whether
/// the system was told (Android 11 and later).
pub(crate) fn rate_said(shows: Option<f32>, asked: f32, told: bool) -> String {
    let shows = shows.map_or("a rate it did not say".to_owned(), |hz| format!("{} a second", hz.round()));
    let told = match told {
        true => "the system was told",
        false => "this Android cannot be told, so the system chooses",
    };
    format!("frost_player: the screen shows {shows}; the game asked for {}, and {told}", asked.round())
}

#[cfg(test)]
mod tests {
    use super::Said::{Destroyed, Exit, NoWindow, Paused, Resumed, Window};
    use super::Tell::{Away, Back, Start, Stop};
    use super::*;

    #[test]
    fn the_player_says_the_screens_rate_and_the_games() {
        assert_eq!(
            rate_said(Some(120.0), 60.0, true),
            "frost_player: the screen shows 120 a second; the game asked for 60, and the system was told"
        );
        assert_eq!(
            rate_said(None, 120.0, false),
            "frost_player: the screen shows a rate it did not say; the game asked for 120, and this Android cannot be told, so the system chooses"
        );
    }

    #[test]
    fn a_first_window_waits_for_where_its_content_is_but_not_for_ever() {
        use std::time::Duration;
        assert!(first_window_given(true, Duration::ZERO), "known: at once");
        assert!(!first_window_given(false, Duration::ZERO), "not known yet: it waits");
        assert!(!first_window_given(false, CONTENT_WAIT - Duration::from_millis(1)));
        assert!(first_window_given(false, CONTENT_WAIT), "never said: started all the same");
    }

    /// What the app is told for a run of things said, and whether frames are asked for
    /// after it.
    fn told(said: &[Said]) -> (Vec<Tell>, bool, bool) {
        let mut life = Life::default();
        let told = said.iter().flat_map(|said| life.hear(*said)).collect();
        (told, life.plays(), life.over())
    }

    #[test]
    fn an_app_is_told_each_change_of_its_activity_once_and_in_order() {
        // Nothing is played before there is a window.
        assert_eq!(told(&[]), (vec![], false, false));
        assert_eq!(told(&[Window]), (vec![Start], true, false));
        // Sent to the background and brought back: the system takes the window and
        // gives another.
        assert_eq!(told(&[Window, NoWindow]), (vec![Start, Away], false, false));
        assert_eq!(told(&[Window, NoWindow, Window]), (vec![Start, Away, Back], true, false));
        // Either said twice is told once.
        assert_eq!(told(&[Window, NoWindow, NoWindow, Window]), (vec![Start, Away, Back], true, false));
        // A window in place of one not taken first: the old one is let go of.
        assert_eq!(told(&[Window, Window]), (vec![Start, Away, Back], true, false));
        // The window is taken before any was given: nothing to let go of, and the first
        // window still starts the app.
        assert_eq!(told(&[NoWindow, Window]), (vec![Start], true, false));
    }

    #[test]
    fn a_destroyed_activity_ends_the_loop_with_the_app_stopped_once() {
        // The developer option that keeps no activities: the window is taken, then the
        // activity destroyed. The app is stopped, where it finishes its save.
        assert_eq!(told(&[Window, NoWindow, Destroyed]), (vec![Start, Away, Stop], false, true));
        // Destroyed with the window still there: let go of first.
        assert_eq!(told(&[Window, Destroyed]), (vec![Start, Away, Stop], false, true));
        // Destroyed before any window: an app that never started is only stopped.
        assert_eq!(told(&[Destroyed]), (vec![Stop], false, true));
        // Nothing follows the end: not a window the system still gives, not a second
        // end, not the app's own.
        assert_eq!(
            told(&[Window, NoWindow, Destroyed, Window, NoWindow, Destroyed, Exit]),
            (vec![Start, Away, Stop], false, true)
        );
        // The app's own end is the same end.
        assert_eq!(told(&[Window, Exit, Destroyed]), (vec![Start, Away, Stop], false, true));
        assert_eq!(told(&[Window, NoWindow, Exit]), (vec![Start, Away, Stop], false, true));
    }

    #[test]
    fn an_app_is_away_as_soon_as_its_activity_is_paused() {
        // Sent home: paused before the window is taken. The app is away at the pause,
        // so nothing is drawn while the system waits for it.
        assert_eq!(told(&[Window, Paused]), (vec![Start, Away], false, false));
        let home = [Window, Paused, NoWindow];
        assert_eq!(told(&home), (vec![Start, Away], false, false));
        // Back: resumed and a window, in either order.
        let resumed = [&home[..], &[Resumed]].concat();
        assert_eq!(told(&resumed), (vec![Start, Away], false, false), "no window yet");
        let back = [&resumed[..], &[Window]].concat();
        assert_eq!(told(&back), (vec![Start, Away, Back], true, false));
        let window_first = [&home[..], &[Window, Resumed]].concat();
        assert_eq!(told(&window_first), (vec![Start, Away, Back], true, false));
        // Paused and resumed with the window kept (something over the game for a
        // moment): away and back with the same window.
        assert_eq!(told(&[Window, Paused, Resumed]), (vec![Start, Away, Back], true, false));
        // A first start is resumed with nothing paused first: no change.
        assert_eq!(told(&[Resumed, Window]), (vec![Start], true, false));
        // A window given while paused starts the app, which is away at once.
        assert_eq!(told(&[Paused, Window]), (vec![Start, Away], false, false));
        assert_eq!(told(&[Paused, Window, Resumed]), (vec![Start, Away, Back], true, false));
        // Destroyed while away: the app is stopped, not told away twice.
        assert_eq!(told(&[Window, Paused, NoWindow, Destroyed]), (vec![Start, Away, Stop], false, true));
    }

    #[test]
    fn android_s_key_codes_are_the_keys_with_the_same_names() {
        let named = |code: u32| key_of(code, false).map(|key| key.name());
        for (code, name) in [
            (29, "A"),
            (32, "D"),
            (54, "Z"),
            (7, "0"),
            (16, "9"),
            (62, "Space"),
            (66, "Enter"),
            (61, "Tab"),
            (111, "Escape"),
            (21, "Left"),
            (22, "Right"),
            (19, "Up"),
            (20, "Down"),
        ] {
            assert_eq!(named(code).as_deref(), Some(name), "key code {code}");
        }
        // Back, Home, the volume, a pad's A, and no key at all: the system's.
        for code in [4, 3, 24, 25, 96, 0, 6, 17, 28, 55, 300] {
            assert_eq!(key_of(code, false), None, "key code {code}");
        }
    }

    #[test]
    fn back_is_the_game_s_key_when_it_binds_it_and_the_system_s_when_not() {
        // Bound: key code 4 is the key named Back, which the loop then answers itself.
        assert_eq!(key_of(4, true), Some(Key::BACK));
        assert_eq!(Key::BACK.name(), "Back");
        assert_eq!(Key::named("Back"), Ok(Key::BACK));
        // Unbound: left to the system, which sends the game away.
        assert_eq!(key_of(4, false), None);
        // Taking Back takes no other of the system's keys, and changes no key of the game's.
        for code in [3, 24, 25, 96, 0, 300] {
            assert_eq!(key_of(code, true), None, "key code {code}");
        }
        for code in [29, 54, 7, 62, 111, 20] {
            assert_eq!(key_of(code, true), key_of(code, false), "key code {code}");
        }
    }
}
