//! What a game's load has done so far, told as it goes: `frost serve --progress` prints it
//! for a program (the editor) that waits on a large game. The loader tells each file it
//! has finished, by phase; nobody is told anything unless a caller watches.

use std::cell::RefCell;

/// One file finished: its phase (`scene`, `scripts`, `pictures` or `models`, in the
/// order a game loads them), how many of that phase are done counting it, how many the
/// phase has, and the file's name as the project writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// `scene`, `scripts`, `pictures` or `models`.
    pub phase: &'static str,
    /// How many files of the phase are loaded, this one counted.
    pub done: usize,
    /// How many files the phase has.
    pub total: usize,
    /// The file's name as the project writes it.
    pub file: String,
}

type Watcher = Box<dyn FnMut(&Progress)>;

thread_local! {
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static WATCHER: RefCell<Option<Watcher>> = const { RefCell::new(None) };
}

/// Runs `load` (a game loaded on this thread) with `watcher` told of each file it
/// finishes, and returns what `load` returned. Loads after it are told to nobody.
pub fn watching<T>(watcher: impl FnMut(&Progress) + 'static, load: impl FnOnce() -> T) -> T {
    let before = WATCHER.with(|cell| cell.borrow_mut().replace(Box::new(watcher)));
    let loaded = load();
    WATCHER.with(|cell| *cell.borrow_mut() = before);
    loaded
}

/// Tells the watcher, if any, that file `done` of `total` in `phase` is loaded.
pub(crate) fn tell(phase: &'static str, done: usize, total: usize, file: &str) {
    WATCHER.with(|cell| {
        if let Some(watcher) = cell.borrow_mut().as_mut() {
            watcher(&Progress { phase, done, total, file: file.to_owned() });
        }
    });
}
