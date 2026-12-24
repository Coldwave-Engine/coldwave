//! `frost_player --timings`: the frame times shown over a game whose project asks for none.
#![cfg(feature = "timings")]

use std::path::Path;

use frost_remote::Session;

/// The timings asked at the start outlast the game loaded again, as a filling game is
/// loaded again in its screen's frame (`Session::timings_kept`).
#[test]
fn the_timings_asked_at_the_start_are_kept_through_a_reset() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fill/game.toml");
    let mut session = Session::load(&game).unwrap();
    assert!(!session.timings(), "the project asks for none");
    session.show_timings();
    session.reset().unwrap();
    let filled = session.filled(((390, 844), [0; 4]));
    session.resize(filled.0, filled.1).unwrap();
    assert!(session.timings());
}
