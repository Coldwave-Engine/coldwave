//! `fixtures/outline` in pictures of other sizes than its frame: an `Outline`'s width is
//! in units of the frame, so its line is the same share of any picture.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

/// How much of a picture, in parts of a hundred thousand, is the black of a line or the
/// red of the ball's.
fn lined((width, height, rgba): &(u32, u32, Vec<u8>)) -> u64 {
    let line = |[r, g, b, _]: &&[u8; 4]| (*r < 60 && *g < 60 && *b < 60) || (*r > 150 && *g < 70 && *b < 70);
    rgba.as_chunks::<4>().0.iter().filter(line).count() as u64 * 100_000 / u64::from(width * height)
}

#[test]
fn an_outline_is_the_same_share_of_a_picture_of_any_size() {
    let test = "an_outline_is_the_same_share_of_a_picture_of_any_size";
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/outline/game.toml");
    let mut session = Session::load(&game).unwrap();
    for _ in 0..90 {
        session.step().unwrap();
    }
    let own = match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => return,
        picture => lined(&picture.unwrap()),
    };
    // The frame is 960 by 540. Half as large, twice and four times: where the drum and
    // the figure stand on the ground, the ground hid the line in the larger pictures.
    for size in [(480, 270), (1920, 1080), (3840, 2160)] {
        session.draw_at(Some(size));
        let picture = session.pixels().unwrap();
        assert_eq!((picture.0, picture.1), size);
        let share = lined(&picture);
        assert!(
            share.abs_diff(own) * 25 < own,
            "{size:?}: {share} of 100,000 is line, and {own} at the frame's size"
        );
    }
    // And at its own size again the picture is the one it was.
    session.draw_at(None);
    assert_eq!(lined(&session.pixels().unwrap()), own);
}
