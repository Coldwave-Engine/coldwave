//! The live clock, shared by native and web players.

use super::*;
use crate::game::STEP_HZ;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Bound the work before returning to input and presentation, on every platform.
const MAX_STEPS: usize = 4;

impl Play {
    /// A change was taken in while the game ran (a script's code swapped, `frost dev`):
    /// the time it held the frame up is not owed, as a paused game owes none, and the next
    /// frame runs one step, which has the new code, and shows it. Owing that time, a game
    /// whose steps are dear caught up four steps first: measured at 300 C# scripts, 200 to
    /// 600 ms between the reload and its picture. Every step that runs is still whole.
    pub fn took_in(&mut self) {
        self.owed = 1.0 / f64::from(STEP_HZ);
        self.last = Instant::now();
    }

    /// Stops a frame's steps between two once `flag` is raised (`frost dev`'s watch, as a
    /// saved script's compile ends: `Watcher::waiting`), so the change is taken in after the
    /// step that was running and not after the frame's last: at 300 C# scripts in a debug
    /// build a frame of four steps was 210 ms, and a compile that ended in one waited for
    /// the rest of it. The time not stepped stays owed.
    pub fn stop_when(&mut self, flag: std::sync::Arc<std::sync::atomic::AtomicBool>) {
        self.stop = Some(flag);
    }

    /// Runs the fixed steps that real time has made due since the last call, at the
    /// session's [`rate`](Session::rate): none while it is 0, at most four per frame.
    /// Excess wall time is discarded, which [`Play::tell_slow`] makes visible. Every
    /// simulated step still runs in full with the same fixed delta and step number. The
    /// window's next picture is drawn as far between the last two steps as real time has
    /// gone into the next ([`Session::draw_between`]), so motion is even whatever the
    /// display's rate; nothing of a step depends on it.
    ///
    /// A script that fails stops time: the error comes back once, as text, and no step
    /// runs until [`Play::resume`]. Where the program can catch a panic, a step that
    /// panics is stopped the same way and does not end the program.
    ///
    /// `now` is when the frame is shown: the window's `shown_at`, the display's own beat,
    /// so the steps and the picture between them move the same each frame at 60, 120 or
    /// 144 pictures a second.
    pub fn simulate(&mut self, session: &mut Session, now: Instant) -> Option<String> {
        let step = 1.0 / f64::from(STEP_HZ);
        let passed = now.saturating_duration_since(self.last).as_secs_f64() * f64::from(session.rate());
        // A paused game owes nothing: it carries on from where it was, not after a jump.
        let playing = session.rate() > 0.0 && !self.paused && !session.stopped();
        self.owed = if playing { self.owed + passed } else { 0.0 };
        let limited = self.owed >= (MAX_STEPS + 1) as f64 * step;
        if limited {
            // Keep the fractional step, but never queue whole steps of catch-up work.
            self.owed = MAX_STEPS as f64 * step + self.owed % step;
        }
        session.game.pace.lagged(now, limited && self.tells_slow, playing);
        self.last = now;
        #[cfg(feature = "net")]
        if session.net_live() {
            session.draw_between(1.0);
            return self.simulate_with_peers(session, step);
        }
        let mut cut = false;
        for _ in 0..MAX_STEPS {
            if self.owed < step {
                break;
            }
            self.owed -= step;
            // A script the debugger stopped holds its step open: no other runs.
            if self.paused || session.stopped() {
                continue;
            }
            // The frame's picture is drawn between the world before its last step and
            // after it (`session/screen/between.rs`).
            if self.owed < step {
                session.keep_moment();
            }
            let recorded = self.recorded;
            let step = || if recorded { session.step_recorded() } else { session.step() };
            let failure = match catch_unwind(AssertUnwindSafe(step)) {
                Ok(Ok(())) => {
                    self.spend_motion(session);
                    let raised = self
                        .stop
                        .as_ref()
                        .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire));
                    cut = raised && self.owed >= 1.0 / f64::from(STEP_HZ);
                    if cut {
                        break;
                    }
                    continue;
                }
                Ok(Err(error)) => error.to_string(),
                Err(_) => "the step panicked; the message is above".to_owned(),
            };
            self.paused = true;
            session.draw_between(1.0);
            return Some(failure);
        }
        // How far real time has gone into the next step; a game that stands still is drawn
        // as it is.
        // Cut short, it is drawn as it is: the moment kept for the picture is a step behind.
        let moving = playing && !self.paused && !session.stopped() && !cut;
        session.draw_between(if moving { (self.owed / step) as f32 } else { 1.0 });
        // What the game's menu asked of the network, done after the steps; once every
        // player is in, the next frame plays with them.
        #[cfg(feature = "net")]
        if session.netted() {
            if let Err(error) = session.net_answer(crate::NetHands::Held) {
                return Some(error.to_string());
            }
            if let Some(refusal) = session.net_refused_anew() {
                eprintln!("{refusal}");
            }
        }
        None
    }

    /// [`Play::simulate`] for a game played with peers: each step owed is played with
    /// them, or waits (keeping the time owed) while it would be more than the window ahead
    /// of the confirmed step. One owed step in ten goes by, or is one more, as
    /// [`Session::net_pace`] says, so the players' clocks come together.
    #[cfg(feature = "net")]
    fn simulate_with_peers(&mut self, session: &mut Session, step: f64) -> Option<String> {
        let hands = crate::NetHands::Held;
        #[cfg(not(feature = "protocol"))]
        session.net_sum_compared();
        if let Err(error) = session.net_pump(hands) {
            self.paused = true;
            return Some(error.to_string());
        }
        self.spend_given(session);
        for _ in 0..MAX_STEPS {
            if self.owed < step || self.paused {
                break;
            }
            match session.net_pace() {
                -1 => {
                    self.owed -= step;
                    continue;
                }
                1 => self.owed += step,
                _ => {}
            }
            let stepped = session.net_step(hands, u64::MAX);
            self.spend_given(session);
            match stepped {
                Ok(true) => self.owed -= step,
                Ok(false) => {
                    // Waiting for the others: the time waited is not owed again, so a
                    // peer ahead of the others falls back to them.
                    self.owed = self.owed.min(step);
                    break;
                }
                Err(error) => {
                    self.paused = true;
                    return Some(error.to_string());
                }
            }
        }
        None
    }

    /// What the hands did is one step's, whichever turn gave it: the pointer's motion, and
    /// the keys that are up again.
    #[cfg(feature = "net")]
    fn spend_given(&mut self, session: &mut Session) {
        if session.net_gave() {
            self.unstepped.1 = Devices::default();
            self.spend_motion(session);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn game() -> Session {
        Session::from_files(Path::new("game.toml"), [
            ("game.toml".into(), "scene = 'scene.toml'\nscripts = ['step.luau']\n".to_owned()),
            ("scene.toml".into(), "[thing]\nTransform = {}\n".to_owned()),
            ("step.luau".into(), "function step(dt) local e = find('thing'); set(e, 'Transform', 'x', get(e, 'Transform', 'x') + dt) end".to_owned()),
        ]).unwrap()
    }

    #[test]
    fn a_stalled_frame_runs_at_most_four_whole_steps_and_keeps_their_checksums() {
        let mut live = game();
        let mut direct = game();
        let mut play = Play::new(&live).unwrap();
        play.tell_slow();
        let start = play.last;
        for frame in 1..=12 {
            let before = live.steps();
            assert_eq!(play.simulate(&mut live, start + Duration::from_millis(frame * 250)), None);
            let steps = live.steps() - before;
            assert_eq!(steps, 4, "a slow frame still returns to input and drawing");
            for _ in 0..steps {
                direct.step().unwrap();
            }
            assert_eq!(live.checksum(), direct.checksum(), "step {}", live.steps());
            assert!(play.owed < 1.0 / 60.0, "no whole steps queued for the next frame");
            assert!(live.game.pace.running_slow(play.last));
        }
    }

    #[test]
    fn a_fraction_survives_the_cap_and_recovery_clears_the_warning() {
        let mut session = game();
        let mut play = Play::new(&session).unwrap();
        play.tell_slow();
        let start = play.last;
        play.simulate(&mut session, start + Duration::from_millis(255));
        assert_eq!(session.steps(), 4);
        assert!((play.owed - 0.005).abs() < 1e-12);
        play.simulate(&mut session, start + Duration::from_millis(267));
        assert_eq!(session.steps(), 5, "the fraction completes the next ordinary step");
        for ms in (277..=1277).step_by(10) {
            play.simulate(&mut session, start + Duration::from_millis(ms));
        }
        assert!(!session.game.pace.running_slow(play.last));
        play.simulate(&mut session, start + Duration::from_secs(3));
        assert!(session.game.pace.running_slow(play.last));
        session.set_rate(0.0);
        let before = session.steps();
        play.simulate(&mut session, start + Duration::from_secs(4));
        assert_eq!(session.steps(), before);
        assert_eq!(play.owed, 0.0);
        assert!(!session.game.pace.running_slow(play.last));
    }

    #[test]
    fn a_person_who_only_plays_is_not_told_and_the_steps_are_the_same() {
        let (mut told, mut player) = (game(), game());
        let (mut making, mut playing) = (Play::new(&told).unwrap(), Play::new(&player).unwrap());
        making.tell_slow();
        let start = making.last;
        playing.last = start;
        making.simulate(&mut told, start + Duration::from_millis(250));
        playing.simulate(&mut player, start + Duration::from_millis(250));
        assert!(told.game.pace.running_slow(making.last));
        assert!(!player.game.pace.running_slow(playing.last));
        assert_eq!((told.steps(), told.checksum()), (player.steps(), player.checksum()));
    }

    /// A window that plays the recording (`frost dev --replay`) steps in real time on the
    /// recorded input, whatever the keys say, to the checksums the recording comes to.
    #[test]
    fn a_play_on_the_recording_steps_as_the_recording_does() {
        let recorded = || {
            Session::from_files(Path::new("game.toml"), [
                ("game.toml".into(), "scene = 'scene.toml'\nscripts = ['step.luau']\n[input]\nactions = ['move']\nrecording = [{ steps = 3 }, { steps = 5, move = 1 }]\n".to_owned()),
                ("scene.toml".into(), "[thing]\nTransform = {}\n".to_owned()),
                ("step.luau".into(), "function step(dt) local e = find('thing'); set(e, 'Transform', 'x', get(e, 'Transform', 'x') + input.get('move')) end".to_owned()),
            ]).unwrap()
        };
        let (mut played, mut direct) = (recorded(), recorded());
        let mut play = Play::new(&played).unwrap();
        play.replay_recording();
        let start = play.last;
        let move_ = played.action("move").unwrap();
        for frame in 1..=8 {
            played.set_input(frost_core::PlayerId(0), move_, -1.0);
            assert_eq!(play.simulate(&mut played, start + Duration::from_micros(frame * 16_667 + 100)), None);
        }
        assert_eq!(played.steps(), 8);
        for _ in 0..8 {
            direct.step_recorded().unwrap();
        }
        assert_eq!(played.checksum(), direct.checksum(), "the recording's steps, not the live input's");
    }

    /// A game whose script asks the display for `cap` and `scale` (its tuning, which no
    /// checksum holds) at its step 300, played for 600 refreshes of a 60 Hz display by a
    /// clock the test holds: the steps it ran, the pictures that were due, its checksum.
    /// With `keeps`, the script also keeps what it reads back in its `state`.
    fn shown_keeping(
        window: &str,
        cap: u16,
        scale: f32,
        keeps: bool,
    ) -> (u64, u32, u64, frost_core::Display) {
        let project = format!(
            "scene = 'scene.toml'\nscripts = ['step.luau']\n{window}\n[tuning]\ncap = {cap}\nscale = {scale}\n"
        );
        let read = if keeps { "state.read =" } else { "local _ =" };
        let script = format!("function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 300 then frame.fps(tuning.cap) frame.scale(tuning.scale) end\n  {read} frame.fps() + frame.scale()\nend\n");
        let files = [
            ("game.toml".into(), project),
            ("scene.toml".into(), "[thing]\nTransform = {}\n".to_owned()),
            ("step.luau".into(), script),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let (start, mut pictures) = (play.last, 0);
        for frame in 1..=600 {
            let now = start + Duration::from_micros(frame * 16_667 + 100);
            assert_eq!(play.simulate(&mut session, now), None);
            // What `Session::present` asks before it draws, with no window to draw into.
            if session.game.pace.due(now) {
                session.game.pace.shown(now);
                pictures += 1;
            }
        }
        (session.steps(), pictures, session.checksum(), session.displayed())
    }

    fn shown(window: &str, cap: u16, scale: f32) -> (u64, u32, u64, frost_core::Display) {
        shown_keeping(window, cap, scale, false)
    }

    #[test]
    fn a_cap_draws_its_share_of_the_pictures_and_every_step_runs() {
        let plain = frost_core::Display::default();
        let (steps, pictures, _, display) = shown("", 0, 1.0);
        assert_eq!((steps, pictures, display), (600, 600, plain), "no cap: a picture a refresh");
        // The project file's cap: half the pictures from the first, and every step.
        let (steps, pictures, _, display) = shown("[window]\nfps = 30", 30, 1.0);
        assert_eq!((steps, pictures, display.fps), (600, 300, 30));
        // A cap of 0 is the display's, and one above the display's rate drops none.
        assert_eq!(shown("[window]\nfps = 0", 0, 1.0).1, 600);
        assert_eq!(shown("[window]\nfps = 240", 240, 1.0).1, 600);
        // Asked by the script at step 300: every picture until then, half of them after.
        let (steps, pictures, _, display) = shown("", 30, 1.0);
        assert_eq!((steps, display.fps), (600, 30));
        assert!((449..=451).contains(&pictures), "{pictures}");
        let (steps, pictures, ..) = shown("[window]\nfps = 30", 0, 1.0);
        assert!(steps == 600 && (449..=451).contains(&pictures), "a cap taken away: {pictures}");
        let (steps, pictures, ..) = shown("[window]\nvsync = false", 20, 1.0);
        assert!(steps == 600 && (399..=401).contains(&pictures), "with no vsync too: {pictures}");
    }

    #[test]
    fn the_world_is_the_same_under_any_cap_and_any_scale() {
        let (_, _, plain, _) = shown("", 0, 1.0);
        // Asked by the project file, with the script asking the same again at step 300.
        for (window, cap, scale) in [
            ("[window]\nfps = 30", 30, 1.0),
            ("[window]\nfps = 30\nvsync = false", 30, 1.0),
            ("[render]\nscale = 0.5", 0, 0.5),
            ("[window]\nfps = 120\n[render]\nscale = 0.75", 120, 0.75),
        ] {
            let (steps, _, checksum, display) = shown(window, cap, scale);
            assert_eq!(display, frost_core::Display { fps: cap, scale, tier: 0 }, "{window}");
            assert_eq!((steps, checksum), (600, plain), "{window}: no part of the world");
        }
        // Asked by the script alone, for any cap and any scale: the same world still.
        for (cap, scale) in [(30, 1.0), (1, 0.5), (240, 0.75)] {
            let (steps, _, checksum, display) = shown("", cap, scale);
            assert_eq!(display, frost_core::Display { fps: cap, scale, tier: 0 });
            assert_eq!((steps, checksum), (600, plain), "cap {cap}, scale {scale}");
        }
        // Only a script that keeps what it reads back makes its world follow, and then by
        // what the game asked, never by a screen: the same asks are the same run again.
        let (_, _, kept, _) = shown_keeping("", 30, 0.5, true);
        assert_ne!(kept, shown_keeping("", 0, 1.0, true).2);
        assert_eq!(shown_keeping("", 30, 0.5, true).2, kept);
    }

    #[test]
    fn a_moment_put_back_has_the_cap_and_scale_it_had() {
        let mut session = Session::from_files(Path::new("game.toml"), [
            ("game.toml".into(), "scene = 'scene.toml'\nscripts = ['step.luau']\n".to_owned()),
            ("scene.toml".into(), "[thing]\nTransform = {}\n".to_owned()),
            ("step.luau".into(), "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 3 then frame.fps(30) frame.scale(0.5) end\n  state.read = frame.fps()\nend\n".to_owned()),
        ]).unwrap();
        session.step().unwrap();
        let kept = session.game.keep();
        let mut sums = Vec::new();
        for _ in 0..4 {
            session.step().unwrap();
            sums.push(session.checksum());
        }
        assert_eq!(session.displayed(), frost_core::Display { fps: 30, scale: 0.5, tier: 0 });
        session.game.put_back(&kept);
        assert_eq!(session.displayed(), frost_core::Display::default(), "as it was at that moment");
        let now = Instant::now();
        session.game.pace.shown(now);
        assert!(session.game.pace.due(now), "and the presenter follows: no cap");
        let again: Vec<u64> = (0..4).map(|_| session.step().map(|()| session.checksum()).unwrap()).collect();
        assert_eq!(again, sums, "a script reads what it read the first time");
    }

    /// A change made ready while a frame's steps run stops them after the step that was
    /// running; the time not stepped stays owed, and what is drawn is the world as it is.
    #[test]
    fn a_change_made_ready_stops_the_frame_s_steps_and_keeps_the_rest_owed() {
        let mut session = game();
        let mut play = Play::new(&session).unwrap();
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        play.stop_when(std::sync::Arc::clone(&flag));
        let start = play.last;
        // Four steps due, nothing ready: all four run.
        assert_eq!(play.simulate(&mut session, start + Duration::from_millis(67)), None);
        assert_eq!(session.steps(), 4);
        // Four more due, a change ready: one runs, and three steps are still owed.
        flag.store(true, std::sync::atomic::Ordering::Release);
        assert_eq!(play.simulate(&mut session, start + Duration::from_millis(134)), None);
        assert_eq!(session.steps(), 5);
        assert!(play.owed >= 3.0 / f64::from(STEP_HZ), "{}", play.owed);
        // Taken: the owed steps run as ever.
        flag.store(false, std::sync::atomic::Ordering::Release);
        assert_eq!(play.simulate(&mut session, start + Duration::from_millis(134)), None);
        assert_eq!(session.steps(), 8);
    }
}
