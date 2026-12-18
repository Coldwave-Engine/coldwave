//! The system's warning that memory is low, sent to a running game.

use super::*;

/// `fixtures/tap` played live and told by the system that memory is critically low
/// while it runs (`am send-trim-memory`, what Android sends an app before it ends one):
/// the player says what it let go of, and the game plays on.
pub(super) fn a_warning_of_low_memory_is_heard_and_the_game_plays_on(tap: &Exported) {
    let package = &tap.id;
    let lines = android_launch(&tap.app, package, "");
    line_with(&lines, "first picture", 60);
    adb_says(&["shell", "am", "send-trim-memory", package, "RUNNING_CRITICAL"]);
    let said = line_with(&lines, "memory is low; let go of", 30);
    assert!(said.contains("the game is told at its next step"), "{said}");
    assert!(pid_of(package).is_some(), "the game was ended");
    android_stop(package);
    no_crash(package);
    println!("memory: {said}");
}
