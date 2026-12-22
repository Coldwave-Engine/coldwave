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

/// Where the lines scripts print go.
#[derive(Default)]
pub(crate) enum Lines {
    /// Straight to standard error.
    #[default]
    Out,
    /// Held back ([`hold_prints`]).
    Held(Vec<String>),
    /// Nowhere ([`quietly`]).
    Dropped,
}

thread_local! {
    /// Where what scripts print on this thread goes.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static LINES: RefCell<Lines> = const { RefCell::new(Lines::Out) };
}

/// Writes one line a script printed: to standard error, or held back (see [`hold_prints`]).
/// Luau's `print` and C#'s `World.Print` both write through it.
pub(crate) fn print_line(line: &str) {
    LINES.with_borrow_mut(|lines| match lines {
        Lines::Out => eprintln!("{line}"),
        Lines::Held(lines) => lines.push(line.to_owned()),
        Lines::Dropped => {}
    });
}

/// Holds back what scripts on this thread `print` from now on, in place of writing it to
/// standard error, and returns the lines held since the last call. A program that runs
/// many games and reports a line for each (`frost test`) shows a game's lines only when
/// they matter.
pub fn hold_prints() -> Vec<String> {
    match LINES.replace(Lines::Held(Vec::new())) {
        Lines::Held(lines) => lines,
        _ => Vec::new(),
    }
}

/// Runs `work` with what scripts on this thread `print` dropped, then sends their lines
/// where they went before, also when `work` panics: for steps that are no one's run, such
/// as a stretch a tool plays again aside.
pub fn quietly<T>(work: impl FnOnce() -> T) -> T {
    struct Back(Lines);
    impl Drop for Back {
        fn drop(&mut self) {
            LINES.set(std::mem::take(&mut self.0));
        }
    }
    let _back = Back(LINES.replace(Lines::Dropped));
    work()
}

/// Holds what scripts on this thread print from now on, apart from what was held before,
/// which it returns for [`give_back`]: a step that may run again (`fusion_again.rs`).
#[cfg(feature = "fusion")]
pub(crate) fn hold_aside() -> Lines {
    LINES.replace(Lines::Held(Vec::new()))
}

/// Lets go of what was printed since [`hold_aside`] or the last call.
#[cfg(feature = "fusion")]
pub(crate) fn drop_held() {
    LINES.with_borrow_mut(|lines| {
        if let Lines::Held(lines) = lines {
            lines.clear();
        }
    });
}

/// Puts back what [`hold_aside`] returned and writes the lines held since, in order, where
/// lines went before.
#[cfg(feature = "fusion")]
pub(crate) fn give_back(outer: Lines) {
    if let Lines::Held(lines) = LINES.replace(outer) {
        lines.iter().for_each(|line| print_line(line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_printed_quietly_is_dropped_and_lines_go_where_they_went_after_it_or_a_panic() {
        hold_prints();
        print_line("before");
        assert_eq!(quietly(|| (print_line("aside"), hold_prints()).1), Vec::<String>::new());
        let stopped = std::panic::catch_unwind(|| quietly(|| std::panic::resume_unwind(Box::new(()))));
        assert!(stopped.is_err());
        print_line("after");
        assert_eq!(hold_prints(), ["before", "after"]);
    }
}
