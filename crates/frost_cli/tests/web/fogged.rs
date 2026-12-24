//! Lamps that light the fog they stand in (`Light.fog`): the same light natively, in WebGPU
//! and in WebGL2, before a surface, a see-through one and nothing at all; and rain between them
//! that shows the light that reaches it (`Emitter.lit`).
use super::*;

/// Twenty lanterns, so some are past the view's sixteen strongest, and a spot, in even
/// fog; a crate among them, a see-through pane before some, and a floor that ends, past which
/// there is nothing; and rain through it all, a second of it.
#[test]
fn lamps_light_the_fog_alike_natively_and_in_both_web_builds() {
    if !web_allowed("lamps_light_the_fog_alike_natively_and_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_lamps_in_fog_scene");
    let game = folder.join("game.toml");
    fs::write(
        &game,
        "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [640, 360]\nbackground = 0x06080c\n",
    )
    .unwrap();
    let mut scene = String::from(
        "[camera]\nTransform = { y = 3, z = 11, turn = { x = -8 } }\nCamera = { fov = 55 }\n[mist]\nFog = { color = 0x101820, density = 0.06 }\n[floor]\nTransform = { y = -0.1, z = -3, sx = 16, sy = 0.2, sz = 16 }\nMesh = { file = \"box\", tint = 0x40444a }\n[crate]\nTransform = { x = 1, y = 1, z = 2, sx = 1.5, sy = 2, sz = 1.5 }\nMesh = { file = \"box\", tint = 0x806040 }\n[pane]\nTransform = { x = -4, y = 2, z = 5, sx = 3, sy = 3, sz = 0.1 }\nMesh = { file = \"box\", tint = 0x204060 }\nOpacity = { alpha = 0.4 }\n[beam]\nTransform = { x = 4, y = 6, z = -1, turn = { x = -80 } }\nLight = { kind = \"spot\", color = 0xbfd4ff, energy = 8, range = 7, inner = 14, outer = 24, fog = 1 }\n[dusk]\nLight = { kind = \"ambient\", color = 0x8090a0, energy = 0.1 }\n[rain]\nTransform = { y = 7, z = 2, turn = { z = 180 } }\nEmitter = { shape = \"box\", w = 14, h = 14, rate = 900, life = 0.8, speed = 9, spread = 2, face = \"velocity\", stretch = 0.03, size = 0.03, size_end = 0.03, add = 0.6, color = 0xaeb8c4, color_end = 0xaeb8c4, lit = 1 }\n",
    );
    for i in 0..20 {
        let (x, z) = ((i % 5) as f32 * 3.0 - 6.0, (i / 5) as f32 * -3.0 + 3.0);
        scene += &format!(
            "[lamp{i}]\nTransform = {{ x = {x}, y = 1.6, z = {z} }}\nLight = {{ kind = \"point\", color = 0xffa850, energy = 1.6, range = 2.8, fog = 1 }}\n"
        );
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    pictures_of_game("lamps-in-fog", &game, 60, (640, 360), &[], true);
}
