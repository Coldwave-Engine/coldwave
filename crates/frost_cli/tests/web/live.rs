//! The web parity tests of live light: the bounced light traced on the card natively and in
//! WebGPU, and on the processor in WebGL2, which is held to native's traced on the processor
//! (`pictures_held`).

use super::*;

/// Live light (`[render.baked] live`): `fixtures/relight`'s lamp circles the room and its
/// door swings open, and the bounced light follows them, traced on the card natively and in
/// the WebGPU build (`relight.wgsl`) and on the processor in the WebGL2 build, which has no
/// compute, held to native's traced on the processor. One checksum, and one picture within
/// the lit bound at step 120, half way round.
/// Its reflection probes are left out: the card's are lit by the bake's grid and the
/// processor's by the live one, which the ball shows (docs/guide/guides/3d-rendering.md).
#[test]
fn live_light_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound() {
    let name = "live_light_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound";
    if !web_allowed(name) {
        return;
    }
    let folder = scratch("web_live_light").join("relight");
    let copy = |from: &Path, to: &Path| {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
            }
        }
    };
    copy(&fixture("relight"), &folder);
    copy(&fixture("relight").join("art"), &folder.join("art"));
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    let (kept, reflections) = project.split_once(", reflections = [").unwrap();
    let rest = &reflections[reflections.find("\n] }").unwrap() + 2..];
    fs::write(folder.join("game.toml"), format!("{kept}{rest}")).unwrap();
    pictures_of_game("relight", &folder.join("game.toml"), 120, (640, 360), &["game/relight.luau"], true);
}

/// Visibility (`[render.baked] visibility`): `fixtures/relight/wall.toml`'s thin wall, each
/// of the eight probes round a point weighed by what it sees in the lit pass of every
/// build and in both tracers, the card's natively and in WebGPU, the processor's in WebGL2.
#[test]
fn a_thin_wall_seen_by_its_probes_is_the_same_picture_natively_and_in_both_web_builds() {
    let name = "a_thin_wall_seen_by_its_probes_is_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    pictures_of_game(
        "relight_wall",
        &fixture("relight").join("wall.toml"),
        120,
        (640, 360),
        &["game/wall.luau"],
        true,
    );
}
