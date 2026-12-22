//! 2D bones in a browser.

use super::browser::*;

/// fixtures/bones2d: two skeletons of things under things, their bones turned by clips of
/// keys (one chosen by `[acts]`), each bar drawn where its bone puts it: the same bytes on
/// all three backends at rest and mid-wave.
#[test]
fn bones_moved_by_clips_of_keys_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("bones_moved_by_clips_of_keys_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [1, 75] {
        super::same_picture_three_ways("bones2d", step, (160, 96), &[]);
    }
}

/// fixtures/skin2d: a picture bent by two bones, its points weighted between them, drawn as
/// triangles by the shapes' pipeline: the same bytes on all three backends nearly straight
/// and bent.
#[test]
fn a_skin_bent_by_its_bones_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_skin_bent_by_its_bones_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [1, 60] {
        super::same_picture_three_ways("skin2d", step, (160, 96), &[]);
    }
}

/// fixtures/slots2d: a hand whose frame and layer a clip's keys swap, in front of the body
/// as the arm swings down and behind it on the way back: the same bytes on all three
/// backends.
#[test]
fn a_slot_s_picture_and_order_swapped_by_keys_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed(
        "a_slot_s_picture_and_order_swapped_by_keys_are_the_same_picture_natively_and_in_both_web_builds",
    ) {
        return;
    }
    for step in [30, 90] {
        super::same_picture_three_ways("slots2d", step, (160, 96), &[]);
    }
}

/// fixtures/reach2d: two arms turned by two-bone IK toward a ball that goes round, their
/// elbows bent opposite ways: the same bytes on all three backends.
#[test]
fn arms_that_reach_for_a_ball_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("arms_that_reach_for_a_ball_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [30, 90] {
        super::same_picture_three_ways("reach2d", step, (160, 96), &[]);
    }
}
