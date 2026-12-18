//! What scripts `print`: each call's text and where it was made, and where its lines go
//! (standard error, or held back by a program that reports on many games at once).

use std::cell::RefCell;

/// One `print` of a script: what it wrote, and the file and line it was called from
/// (`None` when no script's function is near on the stack).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    /// The script or library file, as the project names it.
    pub file: Option<String>,
    /// The line of the call.
    pub line: Option<u32>,
    /// The values, as `tostring` writes them, with a tab between.
    pub text: String,
}

thread_local! {
    /// What scripts printed on this thread while their lines are held back, or `None`
    /// while they go straight to standard error.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static HELD: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Writes one line a script printed: to standard error, or held back (see [`hold_prints`]).
/// Luau's `print` and C#'s `World.Print` both write through it.
pub(crate) fn print_line(line: &str) {
    HELD.with_borrow_mut(|held| match held {
        Some(lines) => lines.push(line.to_owned()),
        None => eprintln!("{line}"),
    });
}

/// Holds back what scripts on this thread `print` from now on, in place of writing it to
/// standard error, and returns the lines held since the last call. A program that runs
/// many games and reports a line for each (`frost test`) shows a game's lines only when
/// they matter.
pub fn hold_prints() -> Vec<String> {
    HELD.with_borrow_mut(|held| held.replace(Vec::new()).unwrap_or_default())
}

/// Runs `work` with what scripts on this thread `print` held back and dropped, then
/// sends their lines where they went before: for steps that are no one's run, such as a
/// stretch a tool plays again aside.
pub fn quietly<T>(work: impl FnOnce() -> T) -> T {
    let before = HELD.with_borrow_mut(|held| held.replace(Vec::new()));
    let done = work();
    HELD.with_borrow_mut(|held| *held = before);
    done
}

/// Holds what scripts on this thread print from now on, apart from what was held before,
/// which it returns for [`give_back`]: a step that may run again (`fusion_again.rs`).
#[cfg(feature = "fusion")]
pub(crate) fn hold_aside() -> Option<Vec<String>> {
    HELD.with_borrow_mut(|held| held.replace(Vec::new()))
}

/// Lets go of what was printed since [`hold_aside`] or the last call.
#[cfg(feature = "fusion")]
pub(crate) fn drop_held() {
    HELD.with_borrow_mut(|held| {
        if let Some(lines) = held {
            lines.clear();
        }
    });
}

/// Puts back what [`hold_aside`] returned and writes the lines held since, in order, where
/// lines went before.
#[cfg(feature = "fusion")]
pub(crate) fn give_back(outer: Option<Vec<String>>) {
    let lines = HELD.with_borrow_mut(|held| std::mem::replace(held, outer)).unwrap_or_default();
    for line in lines {
        print_line(&line);
    }
}
