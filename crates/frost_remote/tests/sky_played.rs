//! A physical sky that does not change costs a played frame nothing: drawn as a
//! window draws it (`Session::draw_as_played`, what `frost bench --draw` and `frost
//! profile` measure), a still sky at dusk, whose stars twinkle, is not built again each
//! frame, as `profile.summary` says on a line of its own; a picture read back
//! (`Session::draw`) still works it out whole for its moment.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

fn slices() -> u32 {
    frost_profile::last_frame().spans.iter().filter(|s| s.name == "sky.slice").map(|s| s.count).sum()
}

#[test]
fn a_still_physical_sky_is_not_built_again_for_a_played_frame() {
    let test = "a_still_physical_sky_is_not_built_again_for_a_played_frame";
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sky/physical/game.toml");
    let mut session = Session::load(&game).unwrap();
    // The script sets the time for its first five steps; from then on nothing changes.
    for _ in 0..8 {
        session.step().unwrap();
    }
    match session.draw_as_played() {
        Err(error) if no_adapter(test, &json!(error.code())) => return,
        drawn => drawn.unwrap(),
    }
    frost_profile::end_frame();
    let mut played = 0;
    let first = frost_profile::frame_number();
    for _ in 0..30 {
        session.step().unwrap();
        session.draw_as_played().unwrap();
        frost_profile::end_frame();
        played += slices();
    }
    assert_eq!(played, 0, "a still sky was built again for a played frame");
    // profile.summary says the sky's cost on a line of its own, and that it was not built.
    let said = frost_remote::profiling::summary(&mut session, first, first + 29);
    assert_eq!((said["sky"]["frames"].as_u64(), said["sky"]["worked_out"].as_u64()), (Some(30), Some(0)));
    assert!(
        said["text"].as_str().unwrap().contains("its light was worked out again on 0 of 30 frames"),
        "{said}"
    );
    // A capture of the same moments is the sky worked out for each: twinkling stars move.
    let mut captured = 0;
    for _ in 0..3 {
        session.step().unwrap();
        session.draw().unwrap();
        frost_profile::end_frame();
        captured += slices();
    }
    assert!(captured > 0, "a captured dusk is worked out for its moment");
}
