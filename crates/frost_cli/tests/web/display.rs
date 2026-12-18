//! The frame cap and the render scale in a browser (`[window] fps`, `[render] scale`,
//! `frame.fps`, `frame.scale`): a 3D game capped at 30 with its scene at half the frame
//! plays to the native checksum in both web builds, with its interface the native
//! picture's pixel for pixel and its scene the same scene brought up from half the pixels.

use std::fs;
use std::time::Duration;

use super::browser::*;

const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 0, z = 6 }
Camera = { fov = 40 }

[body]
Transform = { x = -2.05, y = 0.1, z = 0, sx = 2.1, sy = 2.3, sz = 1 }
Mesh = { file = "art/crate.gltf" }

[air]
Light = { kind = "ambient", color = 0xffffff, energy = 1 }

[hud]
Transform = { x = 250.5, y = 90.5 }
Screen = {}
Rect = { w = 41, h = 21, color = 0x20c040 }
"#;

/// Keeps what it reads back, so the checksum holds that a page reads what `frost run`
/// reads; and asks for another cap part way, which the page takes while it runs.
const SCRIPT: &str = "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 20 then frame.fps(20) end\n  state.fps, state.scale = frame.fps(), frame.scale()\nend\n";

/// Writes the game into `folder` with `more` at the end of its project file, and gives
/// its project file.
fn game(folder: &std::path::Path, more: &str) -> std::path::PathBuf {
    fs::create_dir_all(folder.join("art")).unwrap();
    fs::copy(fixture("lens").join("art/crate.gltf"), folder.join("art/crate.gltf")).unwrap();
    fs::write(folder.join("s.toml"), SCENE).unwrap();
    fs::write(folder.join("main.luau"), SCRIPT).unwrap();
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"main.luau\"]\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n{more}");
    fs::write(folder.join("game.toml"), project).unwrap();
    folder.join("game.toml")
}

/// The native picture of step 40 and the run's world checksum.
fn native(game: &std::path::Path, shot: &std::path::Path) -> (String, Vec<u8>) {
    let run =
        frost().args(["run", "--headless", "--steps", "40", "--shot"]).arg(shot).arg(game).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let (width, height, picture) = rgb(&fs::read(shot).unwrap());
    assert_eq!((width, height), (320, 180), "a picture is the frame's size at any scale");
    (checksum, picture)
}

#[test]
fn a_capped_game_with_a_scaled_scene_is_the_native_game_in_both_web_builds() {
    if !web_allowed("a_capped_game_with_a_scaled_scene_is_the_native_game_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_display");
    let scaled = game(&folder.join("scaled"), "fps = 30\n\n[render]\nscale = 0.5\n");
    let plain = game(&folder.join("plain"), "fps = 30\n\n[render]\nscale = 1\n");
    let (checksum, half) = native(&scaled, &folder.join("native-scaled.png"));
    let (_, whole) = native(&plain, &folder.join("native-plain.png"));
    let apart = |a: &[u8], b: &[u8], more_than: u8| {
        let pairs = a.as_chunks::<3>().0.iter().zip(b.as_chunks::<3>().0);
        pairs.filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > more_than)).count()
    };
    assert!(
        apart(&half, &whole, 8) > 50,
        "natively, a scene at half the pixels is not the scene at all of them"
    );
    // The interface's box, x 230 to 270 and y 79 to 99, and the black round it.
    let interface = |picture: &[u8]| {
        let rows = (75..=103).flat_map(|y| (226..=274).map(move |x| (y * 320 + x) * 3));
        rows.flat_map(|at: usize| picture[at..at + 3].to_vec()).collect::<Vec<u8>>()
    };
    assert_eq!(interface(&half), interface(&whole), "natively, the interface is the same at both scales");

    let out = folder.join("site");
    let export = frost().args(["export", "web"]).arg(&scaled).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out);
    let mut past = Vec::new();
    for backend in ["gl", "gpu"] {
        let url = format!("http://127.0.0.1:{port}/?backend={backend}&size=320x180&hold=40&report=/report");
        let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        let report = reports
            .recv_timeout(Duration::from_secs(60))
            .unwrap_or_else(|_| panic!("the {backend} page never reported a picture"));
        assert_eq!(report.backend, backend);
        // The world, with what the script read of the cap and the scale in it.
        let holding = format!("frost_player: holding at step 40 checksum {checksum}");
        assert!(report.lines.lines().any(|line| line == holding), "{backend} printed:\n{}", report.lines);
        fs::write(folder.join(format!("web-{backend}.png")), &report.png).unwrap();
        let (width, height, web) = rgb(&report.png);
        assert_eq!((width, height), (320, 180), "{backend}");
        let (off, far, unscaled) = (apart(&web, &half, 0), apart(&web, &half, 2), apart(&web, &whole, 8));
        println!("display {backend}: {off} of 57600 pixels differ from the native scaled picture, {far} by more than two levels; {unscaled} are far from the unscaled one");
        if interface(&web) != interface(&half) {
            past.push(format!("the {backend} interface is not the native one pixel for pixel"));
        }
        // The scene is read between pixels on its way up, which a device may round a level
        // apart: no pixel is far from the native scaled scene, and it is that scene.
        if far > 0 {
            past.push(format!(
                "{far} pixels of the {backend} scene are more than two levels from the native scaled one"
            ));
        }
        if unscaled <= 50 {
            past.push(format!("the {backend} scene was not drawn at half the pixels"));
        }
    }
    assert!(past.is_empty(), "{}", past.join("; "));
}
