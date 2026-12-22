//! Many lights on the page: two hundred lamps along a street, far more than
//! the sixteen strongest a frame's own block lights, so each frame is drawn by the
//! many-lights twin, each pixel adding the lamps of its cell (`frost_gfx`'s `grid.rs`). The
//! same lamps reach a pixel on every backend, added in the same order, so the picture is the
//! native one within the lit bound in both web builds.

use super::*;

/// A street of two hundred lamps in `to`: two rows down a ground, each lamp a point light,
/// and a camera that walks between them, with no model and no sky. `stress/avenue` itself is
/// not held to the lit bound on the page whatever lights it: measured with sixteen lamps
/// alone (`lights = 16`, the pipelines as before), its physical sky left some 50,000 pixels a
/// level or more off in both browsers, four samples a pixel some 70 to 150 more in WebGL2
/// (its resolve, `bound.rs`), and its two hundred thin lantern posts put triangle edges on
/// pixel centres, drawn to one side natively and the other in a browser. A test of the lamps
/// is of their light on what they reach: the ground.
fn street(to: &Path) -> PathBuf {
    fs::create_dir_all(to).unwrap();
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"walk.luau\"]\nmodels = [\"plane\"]\nseed = 1\n\n[window]\nsize = [960, 540]\nbackground = 0x101820\n";
    let mut scene = String::from(
        "[camera]\nTransform = { x = 0.0113, y = 4.2, z = 8, turn = { x = -18 } }\nCamera = { fov = 65, far = 300 }\n\n[air]\nLight = { kind = \"ambient\", color = 0x5a6c96, energy = 0.1 }\n\n[ground]\nTransform = { z = -100, sx = 30, sz = 240 }\nMesh = { file = \"plane\", tint = 0x8a8478 }\n",
    );
    for i in 0..200 {
        let (x, z) = (if i % 2 == 0 { -3.2 } else { 3.2 }, -(i as f32) - 2.0);
        let color = ["0xffc070", "0x80c0ff", "0xff8060"][i % 3];
        scene += &format!("\n[lamp{i}]\nTransform = {{ x = {x}, y = 1.6, z = {z} }}\nLight = {{ kind = \"point\", color = {color}, energy = 1.6, range = 5 }}\n");
    }
    let walk = "function step(dt)\n    state.n = (state.n or 0) + 1\n    local qx, qy, qz, qw = quat.turn(0, -18, 0)\n    place(find(\"camera\"), 0.0113, 4.2, 8 - state.n * 0.2, qx, qy, qz, qw)\nend\n";
    fs::write(to.join("game.toml"), project).unwrap();
    fs::write(to.join("scene.toml"), scene).unwrap();
    fs::write(to.join("walk.luau"), walk).unwrap();
    to.join("game.toml")
}

/// The street walked 60 steps by the page's own script, its frame at step 59 lit by more
/// than the strongest sixteen (the profile's `lights.used`), and the next, read in the task
/// that drew it, the native picture within the lit bound, with the native checksum, in both
/// web builds.
#[test]
fn a_street_of_two_hundred_lamps_is_the_native_picture_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_street_of_two_hundred_lamps_is_the_native_picture_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    const STEPS: u32 = 60;
    let folder = scratch("web_many_lights");
    let (out, shot) = (folder.join("site"), folder.join("native.png"));
    let game = street(&folder.join("game"));
    let step = STEPS.to_string();
    let native = frost()
        .args(["run", "--headless", "--steps", &step, "--shot"])
        .arg(&shot)
        .arg(&game)
        .output()
        .unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let (width, height, native) = rgb(&fs::read(&shot).unwrap());
    let single = bound::single_sample(&game, &folder, &step, false);
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out.clone());
    let mut past = Vec::new();
    for backend in ["gl", "gpu"] {
        let profile = folder.join(format!("chrome-{backend}"));
        let mut page = driven::Driven::open(port, backend, &format!("{width}x{height}"), profile);
        let said = page.run(&format!(
            r#"
            frost.seek(0);
            const lit = [(await frost.frames(1, {STEPS} - 1)).counters["lights.used"] || 0];
            frost.replay(1, false);
            Module.ccall("player_frame", null, [], []);
            Module.canvas.toBlob((picture) => fetch("/report", {{ method: "POST", body: picture,
                headers: {{ "X-Frost-Backend": frost.backend }} }}), "image/png");
            return {{ lit, checksum: frost.checksum() }};
            "#
        ));
        let lit: Vec<f64> = serde_json::from_value(said["lit"].clone()).unwrap();
        println!("{backend}: lights at step {}: {lit:?}", STEPS - 1);
        assert!(
            lit.iter().all(|&n| n > 16.0),
            "{backend}: a frame lit by no more than the strongest: {lit:?}"
        );
        assert_eq!(
            said["checksum"],
            serde_json::json!(checksum),
            "{backend}: the page stood at step {STEPS}"
        );
        let report = reports.recv_timeout(Duration::from_secs(60)).expect("the page never sent its picture");
        assert_eq!(report.backend, backend);
        fs::write(folder.join(format!("web-{backend}.png")), &report.png).unwrap();
        let (web_width, web_height, web) = rgb(&report.png);
        assert_eq!((web_width, web_height), (width, height), "{backend}");
        let differing =
            web.as_chunks::<3>().0.iter().zip(native.as_chunks::<3>().0).filter(|(a, b)| a != b).count();
        println!("street {backend}: {differing} of {} pixels differ from native", width * height);
        if let Err(why) = bound::held(backend, &native, &web, single.as_deref()) {
            past.push(why);
        }
        assert_eq!(page.refused(), [""; 0], "{backend}: the page's script failed");
    }
    assert!(past.is_empty(), "{}", past.join("\n"));
}
