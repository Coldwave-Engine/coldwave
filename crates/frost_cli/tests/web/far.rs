//! What lies far off, in a browser: eight roads 0.3 m high on a plain, 1.5 to 9 km from an
//! eye 400 m up. WebGL2's clip space begins at -1 and a depth was rounded on the way there
//! (`frost_gfx`'s `clip.js`): with this lens the ground showed through all the far ones.

use super::*;

#[test]
fn far_roads_lie_on_their_plain_natively_and_in_both_web_builds() {
    let name = "far_roads_lie_on_their_plain_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    let folder = scratch("web_far");
    let mut scene = String::from(
        "[camera]\nTransform = { y = 400, turn = { x = -8 } }\nCamera = { fov = 14, near = 0.15 }\n\
         [air]\nLight = { kind = \"ambient\", color = 0xc8d0dc, energy = 0.6 }\n\
         [sun]\nTransform = { turn = { y = -35, x = -50 } }\nLight = { kind = \"sun\", energy = 1.0 }\n\
         [plain]\nTransform = { y = -5, z = -10000, sx = 20000, sy = 10, sz = 20000 }\n\
         Mesh = { file = \"box\", tint = 0x5a7a48 }\n",
    );
    for (road, far) in [1500, 2000, 2500, 3000, 4000, 5000, 7000, 9000].into_iter().enumerate() {
        scene += &format!(
            "[road{road}]\nTransform = {{ y = 0.2, z = -{far}, sx = {}, sy = 0.2, sz = {} }}\n\
             Mesh = {{ file = \"box\", tint = 0xc05030 }}\n",
            far / 3,
            far / 14
        );
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    fs::write(folder.join("still.luau"), "function step(dt) end\n").unwrap();
    let game = folder.join("game.toml");
    fs::write(
        &game,
        "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"still.luau\"]\n\
         [window]\nsize = [640, 360]\nbackground = 0x9fb4c8\n",
    )
    .unwrap();
    pictures_of_game("far", &game, 1, (640, 360), &[], true);
}
