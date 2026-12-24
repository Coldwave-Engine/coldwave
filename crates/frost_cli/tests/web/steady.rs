//! Temporal anti-aliasing (`[render] taa`) and the screen-space reflections traced in what it
//! keeps (`[render] ssr`), held to the native picture in both web builds.

use super::*;
use std::fs;

/// `fixtures/ao` with temporal anti-aliasing (`[render] taa`) in both web builds, held to
/// the native picture within the lit bound: WebGPU's frames not shown (a pipeline not built
/// yet) keep nothing, a picture drawn again is the same frame; and without `ao` (own depth).
#[test]
fn a_room_with_temporal_anti_aliasing_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_room_with_temporal_anti_aliasing_is_the_same_picture_natively_and_in_both_web_builds")
    {
        return;
    }
    let folder = scratch("web_taa_room");
    super::bound::copy_folder(&fixture("ao"), &folder);
    let project = fs::read_to_string(fixture("ao").join("game.toml")).unwrap();
    fs::write(folder.join("game.toml"), project.replacen("\nao = {}\n", "\nao = {}\ntaa = {}\n", 1)).unwrap();
    pictures_of_game("taa-room", &folder.join("game.toml"), 60, (640, 360), &[], true);
    fs::write(folder.join("game.toml"), project.replacen("\nao = {}\n", "\ntaa = {}\n", 1)).unwrap();
    pictures_of_game("taa-room-alone", &folder.join("game.toml"), 60, (640, 360), &[], true);
}

/// Screen-space reflections (`[render] ssr`) traced in what `taa` kept, in both web builds,
/// held to the native picture within the lit bound: the room of `fixtures/ao`, and the flat
/// mirror of `fixtures/mirror`, whose floor reads the mirror and the screen from one group.
#[test]
fn screen_space_reflections_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("screen_space_reflections_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_ssr_room");
    super::bound::copy_folder(&fixture("ao"), &folder);
    let project = fs::read_to_string(fixture("ao").join("game.toml")).unwrap();
    fs::write(
        folder.join("game.toml"),
        project.replacen("\nao = {}\n", "\nao = {}\ntaa = {}\nssr = {}\n", 1),
    )
    .unwrap();
    pictures_of_game("ssr-room", &folder.join("game.toml"), 60, (640, 360), &[], true);
    let folder = scratch("web_ssr_mirror");
    super::bound::copy_folder(&fixture("mirror"), &folder);
    let project = fs::read_to_string(fixture("mirror").join("game.toml")).unwrap();
    let traced = project.replacen("\n[render]\n", "\n[render]\ntaa = {}\nssr = {}\n", 1);
    fs::write(folder.join("game.toml"), traced).unwrap();
    pictures_of_game("ssr-mirror", &folder.join("game.toml"), 90, (640, 360), &["game/roll.luau"], true);
}

/// `fixtures/swing` with `taa`, whose posed and swinging things move by themselves: the pipelines
/// that place each corner where it was are built and drawn by both web builds, held to the native
/// picture within the lit bound. A picture held is a still, so what `taa` makes of the motion is
/// `tests/draw/moved.rs`'s to say.
#[test]
fn things_that_move_by_themselves_under_taa_are_drawn_in_both_web_builds() {
    if !web_allowed("things_that_move_by_themselves_under_taa_are_drawn_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_taa_moved");
    super::bound::copy_folder(&fixture("swing"), &folder);
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    fs::write(folder.join("game.toml"), format!("{project}\n[render]\ntaa = {{}}\n")).unwrap();
    let shipped = ["game/art/imp.shape.toml.vmsh"];
    pictures_of_game("swing-taa", &folder.join("game.toml"), 74, (960, 540), &shipped, true);
}
