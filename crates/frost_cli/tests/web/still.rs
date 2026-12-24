//! What a still lamp's shadow map costs on the page beside things that cast no shadow.

use super::*;
use std::fs;

/// A lamp over a floor and a crate, all still, while a ball a script moves goes by: with
/// `Mesh.cast = false` no square of the lamp's map is drawn again in any frame after the
/// first, in either web build; casting, some are in each (`frost_gfx`'s `kept.rs`).
#[test]
fn a_still_lamp_s_shadow_map_is_kept_beside_what_casts_none_in_both_web_builds() {
    if !web_allowed("a_still_lamp_s_shadow_map_is_kept_beside_what_casts_none_in_both_web_builds") {
        return;
    }
    const SCENE: &str = r#"
[camera]
Transform = { y = 1.5, z = 5 }
Camera = { fov = 50 }
[lamp]
Transform = { y = 3 }
Light = { kind = "point", energy = 2, range = 8, shadows = true }
[floor]
Transform = {}
Mesh = { file = "plane" }
[crate]
Transform = { x = 0.5, y = 0.5 }
Mesh = { file = "box" }
[mote]
Transform = { x = -1, y = 1, sx = 0.1, sy = 0.1, sz = 0.1 }
Mesh = { file = "sphere", cast = CASTS }
"#;
    let step = "state.n = 0\nfunction step()\n    state.n += 1\n    \
        set(find(\"mote\"), \"Transform\", \"x\", -1 + 0.2 * math.sin(state.n * 0.1))\nend\n";
    let project =
        "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[window]\nsize = [320, 180]\n";
    for casts in [false, true] {
        let folder = scratch(&format!("web_still_lamp_{casts}"));
        let (game, out) = (folder.join("game"), folder.join("site"));
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("game.toml"), project).unwrap();
        fs::write(game.join("scene.toml"), SCENE.replace("CASTS", &casts.to_string())).unwrap();
        fs::write(game.join("main.luau"), step).unwrap();
        let export = frost()
            .args(["export", "web"])
            .arg(game.join("game.toml"))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        let (port, _) = serve(out);
        for backend in ["gl", "gpu"] {
            let profile = folder.join(format!("chrome-{backend}"));
            let mut page = driven::Driven::open(port, backend, "320x180", profile);
            let said = page.run(
                "
                frost.seek(0);
                const counted = [];
                for (let n = 0; n < 20; n++) {
                    const c = (await frost.frames(1, 1)).counters;
                    counted.push([c.shadow_squares_drawn || 0, c.shadow_squares_kept || 0]);
                }
                return counted;
                ",
            );
            let counted: Vec<[u64; 2]> = serde_json::from_value(said).unwrap();
            println!("{backend}, casts {casts}: squares drawn and kept a frame: {counted:?}");
            // A pipeline a browser is still building has the first frames drawn again whole.
            let last = &counted[10..];
            assert!(last.iter().all(|[drawn, kept]| drawn + kept == 6), "{backend}: {counted:?}");
            assert!(last.iter().all(|[drawn, _]| (*drawn > 0) == casts), "{backend}: {counted:?}");
            assert_eq!(page.refused(), [""; 0], "{backend}: the page's script failed");
        }
    }
}
