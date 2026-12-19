//! `frost changes`, and which engine a replay was written by.
//!
//! ```text
//! $ frost changes 25
//! 2 changes since revision 25 (this engine is 0.0.1 r27), newest first:
//!
//! - **...**
//! ```
//!
//! CHANGES.md has one entry for each change of the engine that a game's author
//! notices, newest first, and an entry is only ever added at the top. So how many
//! entries there are is a number that only grows, and it grows exactly when a game may
//! behave differently: the engine's **revision**. `frost test --write` writes the version
//! and the revision beside a replay's checksum (`engine = "0.0.1 r27"`), and a checksum
//! that no longer holds says how many entries were added since and how to print them.
//! A commit id is not written: it names nothing once a branch is rebased, and it moves
//! with changes that no game can see.

use crate::run::RunError;

/// A maker without the engine's source has no other copy.
const CHANGES: &str = include_str!("../../../CHANGES.md");

const USAGE: &str = "Usage: frost changes [REVISION]";

/// How an entry starts.
const ENTRY: &str = "- **";

/// How many entries CHANGES.md has.
pub(crate) fn revision() -> usize {
    CHANGES.lines().filter(|line| line.starts_with(ENTRY)).count()
}

/// This engine as a replay names it: its version and its revision.
pub(crate) fn engine() -> String {
    format!("{} r{}", env!("CARGO_PKG_VERSION"), revision())
}

/// The revision in what a replay says of its engine, when it says one.
fn revision_of(engine: &str) -> Option<usize> {
    engine.rsplit_once(" r")?.1.parse().ok()
}

/// The entries added after `revision`, newest first.
fn since(revision: usize) -> &'static str {
    added(CHANGES, revision).1
}

/// The entries of `text`, a CHANGES.md, added after `revision`, newest first, and how
/// many there are: what `frost update` prints of the release it brought.
pub(crate) fn added(text: &str, revision: usize) -> (usize, &str) {
    let newer = text.lines().filter(|line| line.starts_with(ENTRY)).count().saturating_sub(revision);
    let mut starts = text.match_indices("\n- **").map(|(at, _)| at + 1);
    let Some(first) = starts.next() else { return (0, "") };
    let end = match newer {
        0 => first,
        _ => starts.nth(newer - 1).unwrap_or(text.len()),
    };
    (newer, &text[first..end])
}

/// What to say after a checksum that no longer holds: whether the engine is the one
/// that wrote it. `ours` is [`engine`].
pub(crate) fn hint(wrote: Option<&str>, ours: &str) -> String {
    const ALL: &str = "`frost changes` prints, newest first, what each change of the engine does to a game and what to write to keep the old behaviour (the engine's CHANGES.md)";
    let Some(wrote) = wrote else {
        return format!(
            " `replay` does not say which engine wrote it; if `frost` was updated since it was written, {ALL}. `frost test --write` records the engine from then on."
        );
    };
    if wrote == ours {
        return format!(
            " `replay` was written by this engine ({ours}), so it is the game that changed, or the engine was changed with no entry in its CHANGES.md."
        );
    }
    // Both may have changed, and nothing kept here says which: the game's own change,
    // the likelier one while it is being made, is named first (an agent once followed this
    // to 42 engine changes when it had changed the recording itself).
    let unknown = " Nothing here keeps the game as it was when `replay` was written (`frost test --write` keeps it in .frost/accepted, and so does a git commit), so whether the game changed since cannot be told, nor where: if you changed it, look at the run and `frost test --write` writes it; `change.test {says, before: {folder}}` names the first step and line that differ from a folder that has the game as it was.";
    match (revision_of(wrote), revision_of(ours)) {
        (Some(then), Some(now)) if then < now => format!(
            "{unknown} The engine changed too: `replay` was written by engine {wrote} and this is {ours}. `frost changes {then}` prints the {} since, each with what it does to a game and what to write to keep the old behaviour.",
            if now - then == 1 { "1 change".to_owned() } else { format!("{} changes", now - then) }
        ),
        _ => format!("{unknown} The engine changed too: `replay` was written by engine {wrote} and this is {ours}. {ALL}."),
    }
}

/// `frost changes [REVISION]`: all of CHANGES.md, or its entries after a revision.
pub(crate) fn changes(args: &[String]) -> Result<(), RunError> {
    let Some(given) = args.first() else {
        print!("{CHANGES}");
        return Ok(());
    };
    let (Ok(asked), 1) = (given.trim_start_matches('r').parse::<usize>(), args.len()) else {
        let problem = format!(
            "`{given}` is not a revision. A revision is the number after `r` in a replay's `engine` (`engine = \"0.0.1 r27\"` is revision 27)."
        );
        return Err(RunError::Usage(problem, USAGE));
    };
    let (now, ours) = (revision(), engine());
    match now.checked_sub(asked) {
        None => println!(
            "Revision {asked} is newer than this engine ({ours}): update `frost` to play a game it wrote as it was written."
        ),
        Some(0) => println!("No changes since revision {asked}: this engine is {ours}."),
        Some(newer) => {
            let count = if newer == 1 { "1 change".to_owned() } else { format!("{newer} changes") };
            println!("{count} since revision {asked} (this engine is {ours}), newest first:\n");
            print!("{}", since(asked));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checksum_that_no_longer_holds_says_whether_the_engine_is_the_one_that_wrote_it() {
        let changed = hint(Some("0.0.1 r3"), "0.0.1 r5");
        assert!(
            changed.ends_with(
                " The engine changed too: `replay` was written by engine 0.0.1 r3 and this is 0.0.1 r5. `frost changes 3` prints the 2 changes since, each with what it does to a game and what to write to keep the old behaviour."
            ),
            "{changed}"
        );
        // The game's own change is said first: nothing kept says it did not change.
        assert!(changed.starts_with(" Nothing here keeps the game as it was"), "{changed}");
        // An engine named some other way (a commit, as replays once said) is still
        // seen to be another one.
        let named = hint(Some("0123456789ab"), "0.0.1 r5");
        assert!(named.contains(" The engine changed too: `replay` was written by engine 0123456789ab and this is 0.0.1 r5. `frost changes` prints"), "{named}");
        let ours = hint(Some("0.0.1 r5"), "0.0.1 r5");
        assert!(ours.contains("written by this engine (0.0.1 r5), so it is the game that changed"), "{ours}");
        let unsaid = hint(None, "0.0.1 r5");
        assert!(
            unsaid.contains("does not say which engine wrote it; if `frost` was updated")
                && unsaid.contains("`frost changes`"),
            "{unsaid}"
        );
        assert!(!unsaid.contains("The engine changed"), "nothing is claimed that is not known");
    }

    #[test]
    fn the_revision_counts_the_entries_and_the_newest_come_first() {
        let now = revision();
        assert!(now >= 27, "an entry is only ever added: {now}");
        assert_eq!(revision_of(&engine()), Some(now));
        assert_eq!(since(now), "");
        let newest = since(now - 1);
        assert!(newest.starts_with(ENTRY) && newest.matches("\n- **").count() == 0, "{newest}");
        let two = since(now - 2);
        assert!(two.starts_with(newest) && two.matches("\n- **").count() == 1);
        assert_eq!(since(0).matches(ENTRY).count(), now, "every entry, and nothing before the first");
        assert!(since(0).len() + CHANGES.find("\n- **").unwrap() + 1 == CHANGES.len());
    }
}
