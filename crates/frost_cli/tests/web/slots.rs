//! The picture slots of a lit pipeline: WebGL2 gives a draw sixteen, counted over every
//! picture its groups bind, whichever stage reads it (wgpu's GLES backend numbers them in
//! order, `gfx::slots`). Baked light with what binds group 3 is the most a lit pass binds.

use super::*;
use std::fs;

/// Baked light (`[render] baked`) with a material's two pictures of its own
/// (`fixtures/seasheet`), and with a flat mirror (`fixtures/mirror`): one checksum and one
/// picture natively and in both web builds, within the lit bound.
#[test]
fn baked_light_beside_pictures_of_a_material_and_a_mirror_draws_in_both_web_builds() {
    if !web_allowed("baked_light_beside_pictures_of_a_material_and_a_mirror_draws_in_both_web_builds") {
        return;
    }
    for (name, step, exported) in [
        ("seasheet", 121, &["game/sea.wgsl", "game/scene.toml.baked"][..]),
        ("mirror", 90, &["game/roll.luau", "game/scene.toml.baked"][..]),
    ] {
        let folder = scratch(&format!("web_slots_{name}"));
        super::bound::copy_folder(&fixture(name), &folder);
        let project = fs::read_to_string(fixture(name).join("game.toml")).unwrap();
        let baked = project.replacen("\n[render]\n", "\n[render]\nbaked = { spacing = 1 }\n", 1);
        assert_ne!(baked, project, "{name} has a [render] table");
        fs::write(folder.join("game.toml"), baked).unwrap();
        pictures_of_game(
            &format!("slots-{name}"),
            &folder.join("game.toml"),
            step,
            (640, 360),
            exported,
            true,
        );
    }
}
