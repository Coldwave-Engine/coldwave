//! What of a game's haptics reaches the player's hand. What a game asks for is held in
//! `tests/haptics.rs`; here a session with no window takes itself for one with, as it is
//! on a phone.

use std::path::Path;

use frost_core::PlayerId;

use crate::session::Session;

/// A game that does `each` in every step.
fn game(each: &str) -> Session {
    let project = "scene = \"s.toml\"\nscripts = [\"buzz.luau\"]\n[input]\nplayers = 2\n";
    let script = format!("function step(dt)\n {each}\nend\n");
    let files = [("game.toml", project), ("s.toml", ""), ("buzz.luau", &script)];
    let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// A game that asks for a light haptic every tenth step.
fn buzzing() -> Session {
    game("state.n = (state.n or 0) + 1\n if state.n % 10 == 0 then haptic.play(\"light\") end")
}

fn play(session: &mut Session, steps: u64) {
    (0..steps).for_each(|_| session.step_recorded().unwrap());
}

/// The light haptics asked for since the game was loaded, and those a phone buzzed for.
fn light(session: &Session) -> (u64, u64) {
    (session.haptics_made()[0], session.haptics_felt()[0])
}

#[test]
fn a_haptic_is_felt_in_a_step_of_the_game_s_own_and_not_where_the_game_is_moved_to() {
    let mut session = buzzing();
    session.heard.wanted = true;
    play(&mut session, 30);
    assert_eq!(light(&session), (3, 3));
    let (kept, _) = session.snapshot().unwrap();
    play(&mut session, 20);
    assert_eq!(light(&session), (5, 5));
    session.restore(kept).unwrap();
    assert_eq!(light(&session), (3, 5), "put back: as many as were asked for by then, and none is felt");
    session.seek(200).unwrap();
    assert_eq!(light(&session), (20, 5), "nor on the way to a later step");
    session.seek(25).unwrap();
    assert_eq!(light(&session), (2, 5), "nor to an earlier one");
    play(&mut session, 5);
    assert_eq!(light(&session), (3, 6), "and the game plays on from there");
    session.reset().unwrap();
    assert_eq!(light(&session), (0, 6));
}

/// Android and a browser drop one buzz for the next: the pickup after a blow must not hide it.
#[test]
fn of_several_haptics_in_one_step_the_strongest_is_felt_and_each_is_written_down() {
    let mut session = game("haptic.play(\"light\") haptic.play(\"heavy\") haptic.play(\"light\")");
    session.heard.wanted = true;
    play(&mut session, 2);
    assert_eq!(session.haptics_felt(), [0, 0, 2, 0, 0, 0]);
    assert_eq!(session.haptics_made(), [4, 0, 2, 0, 0, 0]);
    assert_eq!(session.sounds_made(), 6);
}

#[test]
fn a_session_with_no_window_feels_none() {
    let mut session = buzzing();
    play(&mut session, 30);
    assert_eq!(light(&session), (3, 0));
}

/// Every machine asks for every player's: online, a hit buzzes in the hand of the one who
/// fired and in no other.
#[test]
fn a_haptic_for_another_player_is_written_down_and_not_felt() {
    let hit = "haptic.play(\"light\", { player = 0 }) haptic.play(\"heavy\", { player = 1 })";
    for (shown, felt) in [[1, 0, 0, 0, 0, 0], [0, 0, 1, 0, 0, 0]].into_iter().enumerate() {
        let mut session = game(hit);
        session.heard.wanted = true;
        session.show_player(PlayerId(shown as u8)).unwrap();
        play(&mut session, 1);
        assert_eq!(session.haptics_felt(), felt, "shown to player {shown}");
        assert_eq!(session.haptics_made(), [1, 0, 1, 0, 0, 0]);
    }
    let mut session = game("haptic.play(\"light\", { player = 1 })");
    session.heard.wanted = true;
    play(&mut session, 5);
    assert_eq!(light(&session), (5, 0));
}
