//! A presentation cap is accepted by tools and cannot change a headless game.

use std::fs;
use std::path::Path;
use std::process::Command;

fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

#[test]
fn a_cap_is_in_the_schema_is_checked_and_leaves_every_headless_checksum_alone() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fps");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("scene.toml"), "[hero]\nTransform = { x = 1, y = 2 }\n").unwrap();
    let path = folder.join("game.toml");
    let path = path.to_str().unwrap();
    fs::write(folder.join("main.luau"), "state.steps = 0\nfunction step(dt) state.steps += 1 end\n").unwrap();
    let project = "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[window]\n";
    fs::write(path, project).unwrap();
    let base = frost(&["run", "--headless", "--steps", "120", path]);
    assert!(base.status.success(), "{:?}", base);
    for fps in [0, 1, 30, 240] {
        fs::write(path, format!("{project}fps = {fps}\n")).unwrap();
        let check = frost(&["check", path]);
        assert!(check.status.success(), "{:?}", check);
        let run = frost(&["run", "--headless", "--steps", "120", path]);
        assert!(run.status.success(), "{:?}", run);
        assert_eq!(run.stdout, base.stdout);
    }
    let schema = frost(&["schema", "--kind", "project", path]);
    assert!(schema.status.success(), "{:?}", schema);
    let schema: serde_json::Value = serde_json::from_slice(&schema.stdout).unwrap();
    assert_eq!(schema["properties"]["window"]["properties"]["fps"]["type"], "integer");
    for fps in ["241", "-1", "30.5", "\"30\""] {
        fs::write(path, format!("{project}fps = {fps}\n")).unwrap();
        let check = frost(&["check", path]);
        assert!(!check.status.success(), "fps {fps} was accepted");
        let said =
            format!("{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
        assert!(said.contains("window.fps"), "{said}");
        if ["241", "-1"].contains(&fps) {
            assert!(said.contains("from 0 to 240"), "{said}");
        }
    }
    // Whether a picture waits for the display, and how large a 3D scene is drawn: neither
    // is the world's either, and each is refused with a sentence when it is no such thing.
    for keys in
        ["vsync = false\n", "vsync = true\nfps = 30\n[render]\nscale = 0.5\n", "[render]\nscale = 1\n"]
    {
        fs::write(path, format!("{project}{keys}")).unwrap();
        let check = frost(&["check", path]);
        assert!(check.status.success(), "{keys}: {:?}", check);
        let run = frost(&["run", "--headless", "--steps", "120", path]);
        assert_eq!(run.stdout, base.stdout, "{keys}");
    }
    assert_eq!(schema["properties"]["window"]["properties"]["vsync"]["type"], "boolean");
    assert_eq!(schema["properties"]["render"]["properties"]["scale"]["type"], "number");
    for (keys, named) in [
        ("vsync = 1\n", "window.vsync"),
        ("[render]\nscale = 0.4\n", "render.scale"),
        ("[render]\nscale = 2\n", "render.scale"),
    ] {
        fs::write(path, format!("{project}{keys}")).unwrap();
        let check = frost(&["check", path]);
        let said =
            format!("{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
        assert!(!check.status.success() && said.contains(named), "{keys}: {said}");
    }
    fs::remove_dir_all(folder).unwrap();
}
