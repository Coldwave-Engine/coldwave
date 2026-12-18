//! Where a game's saves are kept between one run and the next.
//!
//! A save is a slot: a short name and a text. This crate keeps the texts and knows
//! nothing of what is in them. On a desktop a [`SavePlace`] is a folder with one file a
//! slot, `SLOT.toml`. A game that shipped keeps its folder where the system keeps what
//! programs remember for one person ([`SavePlace::user`]):
//!
//! | System | Folder |
//! | --- | --- |
//! | macOS | `~/Library/Application Support/ID/saves` |
//! | iOS | `Library/Application Support/ID/saves` in the app's own folder |
//! | Windows | `%APPDATA%\ID\saves` |
//! | Linux and the rest | `$XDG_DATA_HOME/ID/saves`, or `~/.local/share/ID/saves` |
//!
//! Only the macOS and iOS lines have been run. The other two are written to those systems'
//! conventions and tested as paths, not on the systems. An iPhone refuses `.local` at the top
//! of the app's folder (`E0604`, operation not permitted, on an iPhone 18 Pro), which the
//! simulator allowed, so an iOS game that kept its saves there before has them moved once
//! ([`settled`]).
//!
//! A slot is written whole or not at all: the text goes to `SLOT.toml.tmp` beside the
//! file, is forced to the disk, and is then renamed over the file, which every system
//! here does in one move. A program that dies in between leaves the old save and a
//! `.tmp` file, which the next [`SavePlace::read`] removes. The writing is done by one
//! thread the place owns, in the order asked, so the thread that steps and draws the
//! game never waits for a disk, and the sound device's thread has no part in it.
//! Dropping the place writes what is still waiting.
//!
//! In a browser there is no folder: the page keeps the slots in `localStorage`, hands
//! them over before the program starts, and takes each write at once (`web.rs`). It is
//! `localStorage` and not IndexedDB because it answers at once: the slots are there
//! before the first script runs, and a write has been taken or refused when the call
//! returns. A browser gives a site about 5 MB of it, shared by every game the site
//! hosts under one address; one game's most, 32 slots of 64 KB, is about 2 MB, which
//! Chrome is tested to take. A browser that refuses (storage switched off for the
//! site, a full quota) plays the game with the saves held in memory until the page
//! closes. With no storage at all the place says so when asked where it is; a write
//! refused later (a full quota) is told of once. A private window keeps the slots until it
//! is closed, by what browsers document; that is not tested here.

#[cfg(not(target_os = "emscripten"))]
use std::fs;
#[cfg(not(target_os = "emscripten"))]
use std::io::Write as _;
#[cfg(not(target_os = "emscripten"))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(target_os = "emscripten"))]
use std::sync::mpsc::{channel, sync_channel, Sender, SyncSender};
use std::sync::{Arc, Mutex};

use crate::error::PlatformError;
#[cfg(not(target_os = "emscripten"))]
use crate::files::slashed;

/// What the writing thread is asked to do.
#[cfg(not(target_os = "emscripten"))]
enum Job {
    /// Write this text as the file, or remove the file.
    Put(PathBuf, Option<String>),
    /// Answer when everything asked before this is done.
    Settle(SyncSender<()>),
}

/// Where a game's saves are kept: a folder on a desktop, the page's `localStorage` in a
/// browser, or nowhere.
pub struct SavePlace {
    /// The folder, on a desktop. `None` keeps nothing.
    folder: Option<PathBuf>,
    #[cfg(not(target_os = "emscripten"))]
    jobs: Option<Sender<Job>>,
    #[cfg(not(target_os = "emscripten"))]
    writer: Option<std::thread::JoinHandle<()>>,
    /// What the page holds: what it handed over, and every write it took since.
    #[cfg(target_os = "emscripten")]
    held: std::cell::RefCell<Vec<(String, String)>>,
    /// The last write was refused: a run of refusals is told of once. It starts true
    /// in a browser that gives the page no storage: the place says so itself
    /// ([`SavePlace::about`]), and each write need not.
    #[cfg(target_os = "emscripten")]
    refused: std::cell::Cell<bool>,
    /// Whether the browser gives the page storage.
    #[cfg(target_os = "emscripten")]
    stored: bool,
    /// The writes that failed and nobody has been told of yet.
    failed: Arc<Mutex<Vec<PlatformError>>>,
}

impl SavePlace {
    /// A place that keeps nothing: it reads no slots and forgets every write.
    pub fn nowhere() -> Self {
        Self::at(None)
    }

    /// A folder, which need not exist yet: it is made by the first write. In a browser,
    /// where there are no folders, this is [`SavePlace::nowhere`].
    pub fn folder(folder: PathBuf) -> Self {
        Self::at(cfg!(not(target_os = "emscripten")).then_some(folder))
    }

    /// Where this system keeps what the game `id` remembers for the person using the
    /// machine: see the top of this file. `None` when the system does not say where
    /// that is (no home folder).
    pub fn user(id: &str) -> Option<Self> {
        #[cfg(target_os = "emscripten")]
        {
            // The page knows the id: it was written into it with the game.
            let _ = id;
            let held = std::cell::RefCell::new(crate::web::delivered_saves());
            let stored = crate::web::page_keeps();
            let refused = std::cell::Cell::new(!stored);
            Some(Self { folder: Some(PathBuf::new()), held, refused, stored, failed: Arc::default() })
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let folder = settled(std::env::consts::OS, variable, id)?;
            Some(Self::at(Some(folder)))
        }
    }

    /// A file of the program's own beside the saves of the game `id` (in the folder above
    /// them, not among them): where a player keeps what is its and not the game's, such as
    /// the seat it had in a game played over a network. `None` where there is no such folder
    /// (no home folder, or a browser).
    pub fn user_file(id: &str, name: &str) -> Option<PathBuf> {
        #[cfg(target_os = "emscripten")]
        {
            let _ = (id, name);
            None
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            Some(settled(std::env::consts::OS, variable, id)?.parent()?.join(name))
        }
    }

    fn at(folder: Option<PathBuf>) -> Self {
        let failed: Arc<Mutex<Vec<PlatformError>>> = Arc::default();
        #[cfg(not(target_os = "emscripten"))]
        {
            let Some(folder) = folder else { return Self { folder: None, jobs: None, writer: None, failed } };
            let (jobs, asked) = channel::<Job>();
            let told = Arc::clone(&failed);
            let writer = std::thread::spawn(move || {
                // A game may save in every step: a run of failures is told of once.
                let mut failing = false;
                for job in asked {
                    match job {
                        Job::Put(file, text) => {
                            let done = match &text {
                                Some(text) => stage(&file, text).and_then(|staged| fs::rename(staged, &file)),
                                None => fs::remove_file(&file).or_else(|error| match error.kind() {
                                    std::io::ErrorKind::NotFound => Ok(()),
                                    _ => Err(error),
                                }),
                            };
                            if let (Err(error), false) = (&done, failing) {
                                let failure =
                                    PlatformError::Save { place: slashed(&file), reason: error.to_string() };
                                told.lock().unwrap_or_else(|held| held.into_inner()).push(failure);
                            }
                            failing = done.is_err();
                        }
                        // Nobody waiting any more is no reason to stop writing.
                        Job::Settle(done) => drop(done.send(())),
                    }
                }
            });
            Self { folder: Some(folder), jobs: Some(jobs), writer: Some(writer), failed }
        }
        #[cfg(target_os = "emscripten")]
        {
            let _ = folder;
            Self { folder: None, held: Default::default(), refused: Default::default(), stored: true, failed }
        }
    }

    /// Where the slots are, in words for a message: the folder with `/` between its
    /// parts, the browser's storage, or `None` for a place that keeps nothing.
    pub fn about(&self) -> Option<String> {
        #[cfg(target_os = "emscripten")]
        return self.folder.as_ref().map(|_| match self.stored {
            true => "the browser's localStorage".to_owned(),
            false => "memory for this visit only: this browser gives the page no storage".to_owned(),
        });
        #[cfg(not(target_os = "emscripten"))]
        self.folder.as_deref().map(slashed)
    }

    /// Every slot kept here, as its name and its text, in name order. A file that is
    /// not text is left out. What a write that never finished left behind is removed.
    pub fn read(&self) -> Vec<(String, String)> {
        #[cfg(target_os = "emscripten")]
        {
            let mut slots = self.held.borrow().clone();
            slots.sort();
            slots
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let Some(folder) = &self.folder else { return Vec::new() };
            // A write still waiting would be missed, and its temporary file removed.
            self.settle();
            let mut slots = Vec::new();
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.ends_with(".toml.tmp") {
                    let _ = fs::remove_file(entry.path());
                } else if let Some(slot) = name.strip_suffix(".toml") {
                    if let Ok(text) = fs::read_to_string(entry.path()) {
                        slots.push((slot.to_owned(), text));
                    }
                }
            }
            slots.sort();
            slots
        }
    }

    /// Keeps `text` as the slot `slot`, in place of what it held, or with `None` removes
    /// the slot. On a desktop this returns at once and the writing thread does the work;
    /// a failure is found later, by [`SavePlace::failures`]. The caller has checked the
    /// name: it becomes a file name as it is.
    pub fn write(&self, slot: &str, text: Option<&str>) {
        #[cfg(target_os = "emscripten")]
        if self.folder.is_some() {
            let taken = crate::web::save_page(slot, text);
            if taken {
                let mut held = self.held.borrow_mut();
                held.retain(|(known, _)| known != slot);
                held.extend(text.map(|text| (slot.to_owned(), text.to_owned())));
            } else if !self.refused.get() {
                let failure = PlatformError::Save {
                    place: format!("the browser's localStorage (slot {slot})"),
                    reason: "the browser refused: its storage is full, or switched off for this page"
                        .to_owned(),
                };
                self.failed.lock().unwrap_or_else(|held| held.into_inner()).push(failure);
            }
            self.refused.set(!taken);
        }
        #[cfg(not(target_os = "emscripten"))]
        if let (Some(folder), Some(jobs)) = (&self.folder, &self.jobs) {
            let job = Job::Put(folder.join(format!("{slot}.toml")), text.map(str::to_owned));
            // The thread ends only when this place is dropped.
            let _ = jobs.send(job);
        }
    }

    /// Waits until every write asked for so far is on the disk, or has failed. For a
    /// program about to say where the saves are, and for tests.
    pub fn settle(&self) {
        #[cfg(not(target_os = "emscripten"))]
        if let Some(jobs) = &self.jobs {
            let (done, wait) = sync_channel(1);
            if jobs.send(Job::Settle(done)).is_ok() {
                let _ = wait.recv();
            }
        }
    }

    /// The writes that failed since the last call (`E0604`), oldest first. Of writes
    /// that fail one after another only the first is here: the next is told of after
    /// a write has worked again.
    pub fn failures(&self) -> Vec<PlatformError> {
        std::mem::take(&mut *self.failed.lock().unwrap_or_else(|held| held.into_inner()))
    }
}

#[cfg(not(target_os = "emscripten"))]
impl Drop for SavePlace {
    fn drop(&mut self) {
        // With no more jobs to come the thread writes what it has and ends.
        self.jobs = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// The first half of a write: the text, whole and forced to the disk, in a file beside
/// `file`. Returns that file; renaming it over `file` is the second half.
#[cfg(not(target_os = "emscripten"))]
fn stage(file: &Path, text: &str) -> std::io::Result<PathBuf> {
    let folder = file.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(folder)?;
    let mut name = file.as_os_str().to_owned();
    name.push(".tmp");
    let staged = PathBuf::from(name);
    let mut out = fs::File::create(&staged)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()?;
    Ok(staged)
}

/// An environment variable as a path. On Android `HOME` is the app's own folder, which
/// the system hands the program and its environment does not hold (`android.rs`).
#[cfg(not(target_os = "emscripten"))]
fn variable(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    if name == "HOME" {
        return crate::android::home();
    }
    std::env::var_os(name).map(PathBuf::from)
}

/// The folder `system` (a system's name as `std::env::consts::OS` has it) keeps the
/// saves of the game `id` in, given how to read an environment variable as a path. A variable that is empty or not a whole path is as
/// good as unset, which is what the XDG convention asks for.
#[cfg(not(target_os = "emscripten"))]
fn user_folder(system: &str, env: impl Fn(&str) -> Option<PathBuf>, id: &str) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|path| path.is_absolute());
    let base = match system {
        "macos" | "ios" => set("HOME")?.join("Library").join("Application Support"),
        "windows" => set("APPDATA").or_else(|| Some(set("USERPROFILE")?.join("AppData").join("Roaming")))?,
        _ => set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local").join("share")))?,
    };
    Some(base.join(id).join("saves"))
}

/// [`user_folder`], with what an older engine kept elsewhere moved into it first: on iOS,
/// the saves it kept under `.local/share` (which only the simulator let it write), when the
/// folder here does not exist yet. A move that fails leaves both where they were and the
/// game starts with the new, empty folder: the old saves are not lost, and the next start
/// tries again.
#[cfg(not(target_os = "emscripten"))]
fn settled(system: &str, env: impl Fn(&str) -> Option<PathBuf>, id: &str) -> Option<PathBuf> {
    let folder = user_folder(system, &env, id)?;
    if system == "ios" {
        let home = env("HOME").filter(|path| path.is_absolute())?;
        let old = home.join(".local").join("share").join(id).join("saves");
        if old.is_dir() && !folder.exists() {
            let _ =
                folder.parent().map(fs::create_dir_all).transpose().and_then(|_| fs::rename(&old, &folder));
        }
    }
    Some(folder)
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = crate::test_folder().join(format!("frost_platform_saves_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn slots_are_written_read_replaced_and_removed_in_the_order_asked() {
        let root = scratch("round");
        let folder = root.join("deep").join("saves");
        let place = SavePlace::folder(folder.clone());
        assert_eq!(place.read(), [], "a folder that is not there holds no slots");
        assert!(!folder.exists(), "and reading does not make it");
        assert_eq!(place.about(), Some(slashed(&folder)));

        place.write("profile", Some("best = 1\n"));
        place.write("options", Some("loud = true\n"));
        place.write("profile", Some("best = 2\n"));
        let slot = |name: &str, text: &str| (name.to_owned(), text.to_owned());
        assert_eq!(place.read(), [slot("options", "loud = true\n"), slot("profile", "best = 2\n")]);
        let names: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(names.len(), 2, "no temporary file is left: {names:?}");

        place.write("options", None);
        place.write("never-there", None);
        drop(place);
        // Dropping the place wrote what was waiting; another one finds it.
        let again = SavePlace::folder(folder.clone());
        assert_eq!(again.read(), [slot("profile", "best = 2\n")]);
        assert_eq!(again.failures(), []);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_write_that_died_before_its_rename_leaves_the_old_save() {
        let folder = scratch("atomic");
        let place = SavePlace::folder(folder.clone());
        place.write("profile", Some("best = 1\n"));
        place.settle();
        // The first half of the next write, and then nothing: the program was killed.
        let staged = stage(&folder.join("profile.toml"), "best = 2\nand half of").unwrap();
        assert_eq!(staged, folder.join("profile.toml.tmp"));
        assert!(staged.is_file());
        // The next run reads the old save, whole, and clears the leftover away.
        let next = SavePlace::folder(folder.clone());
        assert_eq!(next.read(), [("profile".to_owned(), "best = 1\n".to_owned())]);
        assert!(!staged.exists(), "the half-made file is gone");
        // The same for a slot that had no save yet: there is still none.
        stage(&folder.join("fresh.toml"), "x = 1\n").unwrap();
        assert_eq!(next.read().len(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_write_that_cannot_be_done_is_reported_once_and_nowhere_keeps_nothing() {
        let folder = scratch("refused");
        fs::create_dir_all(&folder).unwrap();
        // A file where the folder should be.
        fs::write(folder.join("saves"), "in the way").unwrap();
        let place = SavePlace::folder(folder.join("saves"));
        place.write("profile", Some("best = 1\n"));
        place.settle();
        let failures = place.failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].code(), "E0604");
        let said = failures[0].to_string();
        assert!(said.starts_with("E0604: the save in ") && said.contains("/saves/profile.toml"), "{said}");
        assert_eq!(place.failures(), [], "told once");
        // A game that goes on saving is not told again for every write, until one works.
        for best in 2..40 {
            place.write("profile", Some(&format!("best = {best}\n")));
        }
        place.settle();
        assert_eq!(place.failures(), [], "the same failure, forty times, is said once");
        fs::remove_file(folder.join("saves")).unwrap();
        place.write("profile", Some("best = 40\n"));
        place.settle();
        // A folder where the next slot's file should be: the rename is refused.
        fs::create_dir(folder.join("saves").join("options.toml")).unwrap();
        place.write("options", Some("loud = true\n"));
        place.settle();
        assert_eq!(place.failures().len(), 1, "a failure after a write that worked is news");
        assert_eq!(place.read(), [("profile".to_owned(), "best = 40\n".to_owned())]);
        fs::remove_dir_all(&folder).unwrap();

        let nowhere = SavePlace::nowhere();
        nowhere.write("profile", Some("best = 1\n"));
        nowhere.settle();
        assert_eq!((nowhere.read(), nowhere.about(), nowhere.failures()), (Vec::new(), None, Vec::new()));
    }

    #[test]
    fn each_system_keeps_a_game_s_saves_where_its_convention_says() {
        // An absolute path of this machine, since that is what is checked for.
        let home = crate::test_folder().join("home");
        let env = |set: Vec<(&'static str, PathBuf)>| {
            move |name: &str| set.iter().find(|(known, _)| *known == name).map(|(_, path)| path.clone())
        };
        let found = |system, set| user_folder(system, env(set), "cinder");
        let under = |parts: &[&str]| Some(parts.iter().fold(home.clone(), |path, part| path.join(part)));
        let elsewhere = home.join("elsewhere");

        let only_home = || vec![("HOME", home.clone())];
        assert_eq!(
            found("macos", only_home()),
            under(&["Library", "Application Support", "cinder", "saves"])
        );
        assert_eq!(found("linux", only_home()), under(&[".local", "share", "cinder", "saves"]));
        let xdg = vec![("HOME", elsewhere.clone()), ("XDG_DATA_HOME", home.clone())];
        assert_eq!(found("linux", xdg), under(&["cinder", "saves"]));
        // A relative XDG_DATA_HOME is to be ignored, by the convention.
        let relative = vec![("HOME", home.clone()), ("XDG_DATA_HOME", PathBuf::from("data"))];
        assert_eq!(found("linux", relative), under(&[".local", "share", "cinder", "saves"]));
        let appdata = vec![("APPDATA", home.clone()), ("USERPROFILE", elsewhere)];
        assert_eq!(found("windows", appdata), under(&["cinder", "saves"]));
        let profile = vec![("USERPROFILE", home.clone())];
        assert_eq!(found("windows", profile), under(&["AppData", "Roaming", "cinder", "saves"]));
        assert_eq!(found("ios", only_home()), under(&["Library", "Application Support", "cinder", "saves"]));
        for system in ["macos", "ios", "windows", "linux"] {
            assert_eq!(found(system, Vec::new()), None, "{system} with no home");
        }
    }

    #[test]
    fn an_ios_game_s_saves_under_local_share_are_moved_once_into_application_support() {
        let home = scratch("ios_moved");
        let env = |name: &str| (name == "HOME").then(|| home.clone());
        let old = home.join(".local/share/cinder/saves");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("best.toml"), "time = 41\n").unwrap();
        let folder = settled("ios", env, "cinder").unwrap();
        assert_eq!(folder, home.join("Library/Application Support/cinder/saves"));
        assert_eq!(fs::read_to_string(folder.join("best.toml")).unwrap(), "time = 41\n");
        assert!(!old.exists(), "moved, not copied");
        // A folder already there is the game's: an old one found later is left alone.
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("best.toml"), "time = 99\n").unwrap();
        settled("ios", env, "cinder").unwrap();
        assert_eq!(fs::read_to_string(folder.join("best.toml")).unwrap(), "time = 41\n");
        // Elsewhere nothing is moved.
        let mac = settled("macos", env, "other").unwrap();
        assert!(!mac.exists());
        let _ = fs::remove_dir_all(&home);
    }

    /// A save near the size cap, every byte of it `letter`: a torn one cannot pass for it.
    fn big(letter: char) -> String {
        format!("a = \"{}\"\n", letter.to_string().repeat(60_000))
    }

    /// The other side of the test below: this same test program, started by it with
    /// `FROST_SAVES_KILLED` set to what to do in `FROST_SAVES_FOLDER`. It says a line when
    /// it is where the test wants it, and is killed there. Run by itself it does nothing.
    #[test]
    fn the_program_the_kill_test_kills() {
        let Ok(part) = std::env::var("FROST_SAVES_KILLED") else { return };
        let folder = PathBuf::from(std::env::var_os("FROST_SAVES_FOLDER").unwrap());
        let say = |line: &str| {
            println!("{line}");
            std::io::stdout().flush().unwrap();
        };
        match part.as_str() {
            // The first half of a write and never the second.
            "staged" => {
                stage(&folder.join("profile.toml"), &big('n')).unwrap();
                say("staged");
                loop {
                    std::thread::park();
                }
            }
            // Writes without end, as a game that saves in every step.
            _ => {
                let place = SavePlace::folder(folder);
                say("writing");
                loop {
                    place.write("profile", Some(&big('x')));
                    place.write("profile", Some(&big('y')));
                    place.settle();
                }
            }
        }
    }

    /// Fifty programs killed while they save. Half are killed between the temporary
    /// file and the rename, where a write is at its most undone; half at a moment of
    /// no one's choosing in a run of writes. The file is a whole save every time: the
    /// old one or the new one.
    #[test]
    fn a_program_killed_while_it_saves_leaves_the_old_save_or_the_new_one() {
        use std::io::BufRead as _;
        use std::process::{Command, Stdio};

        let folder = scratch("killed");
        let file = folder.join("profile.toml");
        let killed = |part: &str, after: std::time::Duration| {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "saves::tests::the_program_the_kill_test_kills", "--nocapture"])
                .env("FROST_SAVES_KILLED", part)
                .env("FROST_SAVES_FOLDER", &folder)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let there = lines.any(|line| line.is_ok_and(|line| line.ends_with(part)));
            assert!(there, "the program never got to \"{part}\"");
            std::thread::sleep(after);
            child.kill().unwrap();
            child.wait().unwrap();
        };
        let whole = [big('o'), big('x'), big('y')];
        SavePlace::folder(folder.clone()).write("profile", Some(&whole[0]));

        let (mut left, mut torn) = (0, Vec::new());
        for round in 0..50u64 {
            let before = fs::read_to_string(&file).unwrap();
            if round % 2 == 0 {
                killed("staged", std::time::Duration::ZERO);
                // The temporary file is there, whole, and the save is the one before.
                assert_eq!(fs::read_to_string(folder.join("profile.toml.tmp")).unwrap(), big('n'));
                assert!(fs::read_to_string(&file).unwrap() == before, "round {round}: the old save changed");
            } else {
                // A different moment each round, from none to about three milliseconds.
                killed("writing", std::time::Duration::from_micros(round * 61));
            }
            left += usize::from(folder.join("profile.toml.tmp").exists());
            let kept = fs::read_to_string(&file).unwrap();
            if !whole.contains(&kept) {
                torn.push((round, kept.len()));
            }
            // The next run reads that save and clears the leftover away.
            let next = SavePlace::folder(folder.clone());
            assert_eq!(next.read(), [("profile".to_owned(), kept)]);
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "round {round}");
        }
        assert_eq!(torn, [], "rounds that left a save that is neither the old nor the new, and its length");
        assert!(left >= 25, "{left} rounds left a temporary file: the 25 killed before the rename do");
        fs::remove_dir_all(&folder).unwrap();
    }
}
