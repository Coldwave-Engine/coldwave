//! Which saved files a session takes in before a command (`Session::take_in`), and how it
//! learns of them without asking the file system of every file of the game each time.
//!
//! THE RULE. The game's own text (its project file, scenes, scripts, libraries, screens, a
//! material's or an effect's WGSL, data read as text: what `Source::read` read) is looked at
//! before every command, exactly as before: a maker saves a script and the next command sees
//! it. Its assets (pictures, sounds, fonts, models, atlases: what the loader read as bytes, to
//! cook or to play) are looked at by a watcher on a thread of its own (`frost_platform`'s
//! `Watcher`, which `frost dev` watches with too), at any size of game. It rests after each
//! look 10 ms or nine times the look's own time, whichever is longer, so its thread works a
//! tenth of the time at most. A save of an asset is taken in by the first command after the
//! watcher has seen it settle, the file the same on two looks: by the end of the second look
//! that begins after the save, which is within about two rests and a look (some 25 ms for a
//! few files; for 10,000, whose look takes some 10 ms, about 200 ms). A command sent sooner
//! may answer as before the save. A command that asks for one asset's content or its cooked
//! form by its path (`assets.cooked`, `assets.from`, `assets.picture`) takes that file in
//! exactly first ([`Session::take_in_named`]). Before this every command asked the file
//! system of every file: with 10,000 pictures `world.revision` cost 130 M instructions.
//! The tests below hold the rule by the watcher's count of its looks; `tests/watched.rs`
//! the exact paths.
//!
//! Each command also looks whether the files read as bytes are still the ones watched
//! (`Source::bytes_set`, a number that moves when one is added, read as the other kind, or
//! when the game is loaded again). When they are not, the watcher begins again over them and
//! that command looks at every file itself, so no save falls between the two.
//!
//! What operating-system file events would buy over this (they need a file with `unsafe` or
//! a dependency, the maintainers' decision): no thread looking at all while nothing is saved
//! (this one costs up to a tenth of a core with many files), and a save known within
//! milliseconds at any size rather than within two rests; the settling rule (a file caught
//! half-written) is needed either way.

use std::path::{Path, PathBuf};

use crate::session::Session;

/// The watcher over the files a game read as bytes, and which set of them it watches.
pub(crate) struct Watching {
    /// `Source::bytes_set` when it began.
    set: u64,
    /// None for a game that read no file as bytes.
    watcher: Option<frost_platform::Watcher>,
}

impl Session {
    /// The files saved since they were read, by [the rule](self): the texts looked at now,
    /// the assets as the watcher saw them; every file looked at now when the assets read are
    /// not the ones watched, and the watch begun again over them.
    pub(crate) fn saved(&mut self) -> Vec<PathBuf> {
        let set = self.source.bytes_set();
        match &self.watching {
            Some(Watching { set: watched, watcher }) if *watched == set => {
                let seen: Vec<PathBuf> = match watcher {
                    Some(watcher) => watcher.changed().into_iter().map(|(path, ..)| path).collect(),
                    None => Vec::new(),
                };
                self.source.changed_among(Some(&seen))
            }
            _ => {
                // Begun before the look at every file: a save after that look is the watcher's.
                let files = self.source.bytes_read();
                let watcher = (!files.is_empty()).then(|| frost_platform::Watcher::start(files, |_| {}));
                self.watching = Some(Watching { set, watcher });
                self.source.changed()
            }
        }
    }

    /// Takes in `file` now when it is an asset the watcher looks at and it is not what it
    /// was when it was read: what a command that asks for that file's content or cooked
    /// form does first. Nothing when the session takes nothing in (`frost dev`, which
    /// watches the files itself) or the file is as it was.
    pub(crate) fn take_in_named(&mut self, file: &Path) {
        if self.watching.is_some() && self.source.moved(file) {
            self.take_in_files(vec![file.to_owned()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cause of every picture being read whole before every command: asking whether the
    /// game uses saves (`game.info` does) read every file of the game as text, which noted
    /// its pictures as texts. A picture stays a file read as bytes, and the watched set the
    /// same, through that question.
    #[test]
    fn asking_whether_a_game_saves_reads_its_code_alone_and_its_pictures_stay_bytes() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sprites/game.toml");
        let mut session = Session::load(&fixture).unwrap();
        session.take_in();
        let (pictures, set) = (session.source.bytes_read(), session.source.bytes_set());
        assert!(pictures.iter().any(|file| file.ends_with("walker.png")), "{pictures:?}");
        assert!(!session.uses_saves());
        assert_eq!((session.source.bytes_read(), session.source.bytes_set()), (pictures, set));
        // So the next command looks at the texts and asks the watcher of the rest.
        assert!(session.take_in().is_empty());
        assert!(
            matches!(&session.watching, Some(Watching { watcher: Some(_), set: watched }) if *watched == set)
        );
    }

    /// The watched path of the rule, at any load: a picture saved is taken in by the first
    /// command after the second look that began after the save has ended (the watcher counts
    /// its looks), and the game's own text by the next command whatever the watcher did.
    #[test]
    fn a_saved_picture_is_taken_in_by_the_first_command_after_two_looks() {
        let folder = frost_platform::test_folder().join(format!("frost_watching_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("art")).unwrap();
        let hero = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/sprites-2d/hero.png");
        let mut scene = String::new();
        for at in 0..40 {
            std::fs::copy(&hero, folder.join(format!("art/p{at}.png"))).unwrap();
            scene += &format!(
                "[p{at}]\nTransform = {{ x = {at}, y = 8 }}\nSprite = {{ image = \"art/p{at}.png\" }}\n"
            );
        }
        std::fs::write(folder.join("scene.toml"), scene).unwrap();
        std::fs::write(folder.join("move.luau"), "function step(dt)\nend\n").unwrap();
        std::fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\nscripts = [\"move.luau\"]\n")
            .unwrap();
        let mut session = Session::load(&folder.join("game.toml")).unwrap();
        assert!(session.take_in().is_empty(), "the first command looks at every file and begins the watch");
        let looks = |session: &Session| session.watching.as_ref().unwrap().watcher.as_ref().unwrap().looks();
        let append = |file: &Path| {
            let mut bytes = std::fs::read(file).unwrap();
            bytes.push(0);
            std::fs::write(file, bytes).unwrap();
        };
        for round in 0..3 {
            let picture = folder.join(format!("art/p{round}.png"));
            append(&picture);
            let before = looks(&session);
            // The script, saved after the picture, is taken in by the next command at once.
            append(&folder.join("move.luau"));
            let at_once: Vec<PathBuf> = session.take_in().into_iter().map(|(file, _)| file).collect();
            assert!(at_once.contains(&folder.join("move.luau")), "{at_once:?}");
            // A look under way at the save, then two that begin after it.
            while looks(&session) < before + 3 {
                std::thread::yield_now();
            }
            let taken: Vec<PathBuf> = session.take_in().into_iter().map(|(file, _)| file).collect();
            let all = [at_once, taken].concat();
            assert_eq!(all.iter().filter(|file| **file == picture).count(), 1, "round {round}: {all:?}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
