//! A game's own fatal card (`fatal = "fatal.toml"` in the project file): what a shipped
//! player does when a script's step fails. It says the error with the script's line, as it
//! always has, then shows that scene in place of the game's, a `Text` whose `source` is
//! `"error"` showing the error. A tap, a click, a key or a pad's button starts the game
//! again from its first scene, with the person's saves. A game that names no card is
//! paused at the error, as before. `frost run`, `frost test` and `frost dev` stop at the
//! error: they are not this program.

use frost_platform::Devices;

use super::{Player, NAME};

/// Whether a key, a pointer's button, a finger or a pad's button is down.
pub(crate) fn pressed(devices: &Devices) -> bool {
    let none = frost_platform::Keys::none();
    devices.keys != none || devices.pads.iter().any(|pad| pad.keys() != none)
}

impl Player {
    /// A script's step failed: says so, and shows the game's card when it has one. A
    /// recording measured (`--measure`) is not caught: what it measured has ended.
    pub(crate) fn failed(&mut self, failure: &str) {
        tell!("{NAME}: the game is paused at step {}.\n  {failure}", self.session.steps());
        if self.measure.is_some() {
            return;
        }
        let line: Vec<&str> = failure.lines().map(str::trim).filter(|part| !part.is_empty()).collect();
        match self.session.show_fatal(&line.join(" ")) {
            Ok(true) => {
                self.fatal = Some(false);
                say!("{NAME}: showing the game's fatal card; a press starts the game again");
            }
            Ok(false) => {}
            Err(error) => tell!("{NAME}: the game's fatal card could not be shown.\n  {error}"),
        }
    }

    /// On the card: once nothing is held (the press the error came in is not taken for
    /// one), a press starts the game again, as a reset does, with the person's saves.
    pub(crate) fn on_card(&mut self, devices: &Devices) {
        let Some(let_go) = self.fatal else { return };
        let down = pressed(devices);
        if !let_go {
            self.fatal = Some(!down);
            return;
        }
        if !down {
            return;
        }
        match self.session.reset() {
            Ok(()) => {
                self.fatal = None;
                self.play.resume();
                self.play.start();
                say!("{NAME}: started again from the fatal card");
            }
            Err(error) => tell!("{NAME}: the game could not start again.\n  {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use frost_platform::{Devices, Key, Keys};
    use frost_remote::{Play, RunSum, Session};

    use super::super::Player;

    fn player(session: Session) -> Player {
        let play = Play::new(&session).unwrap();
        Player {
            splash: None,
            settling: None,
            session,
            play,
            hold: None,
            driven: false,
            live: None,
            held: false,
            run: RunSum::new(),
            safe: None,
            title: String::new(),
            titled: String::new(),
            unseen: None,
            pictured: false,
            opened: None,
            measure: None,
            fatal: None,
            budget: crate::budget::Budget::new(0),
        }
    }

    /// A game whose script fails at step 30 shows its card in place of its scene, a press
    /// after the keys held then were let go starts it again from its first scene, and what
    /// it saved before the error is still there.
    #[test]
    fn a_failed_step_shows_the_game_s_card_and_a_press_starts_it_again_with_its_saves() {
        let folder = frost_platform::test_folder().join(format!("frost_fatal_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        write("game.toml", "scene = \"lobby.toml\"\nscripts = [\"main.luau\"]\nfatal = \"fatal.toml\"\n");
        write("lobby.toml", "[lobby]\nTransform = {}\n");
        write(
            "fatal.toml",
            "[card]\nTransform = { x = 10, y = 10 }\nText = { text = \"\", source = \"error\" }\n",
        );
        write(
            "main.luau",
            "local steps = 0\nfunction step()\n  steps += 1\n  if steps == 10 then save.set(\"seen\", { at = steps }) end\n  if steps == 30 then error(\"the line jammed\") end\nend\n",
        );
        let saves = folder.join("saves");
        let place = |_: Option<&str>, _| Some(frost_platform::SavePlace::folder(saves.clone()));
        let session = Session::load_keeping(&folder.join("game.toml"), place).unwrap();
        let start = session.checksum();
        let mut player = player(session);
        let failure = loop {
            if let Err(error) = player.session.step() {
                break error.to_string();
            }
        };
        assert!(failure.contains("the line jammed"), "{failure}");
        assert_eq!(player.session.steps(), 30, "the step that failed is the one it says it paused at");
        player.failed(&failure);
        assert_eq!(player.fatal, Some(false));
        assert_ne!(player.session.checksum(), start, "the card is shown in place of the lobby");
        player.session.settle_saves();

        let mut keys = Keys::none();
        keys.set(Key::named("Space").unwrap(), true);
        let held = Devices { keys, ..Devices::default() };
        player.on_card(&held);
        assert_eq!(player.fatal, Some(false), "the key held since the error is no press");
        player.on_card(&Devices::default());
        player.on_card(&held);
        assert_eq!(player.fatal, None);
        assert_eq!((player.session.steps(), player.session.checksum()), (0, start), "the lobby at step 0");
        let saved: Vec<String> = player.session.saves().into_iter().map(|(slot, _)| slot).collect();
        assert_eq!(saved, ["seen"]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
