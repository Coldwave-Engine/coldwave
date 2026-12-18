//! Import diagnostics through the commands an author runs, including a warm cache.
use serde_json::json;
use std::{fs, path::Path, process::Command};

#[test]
fn check_and_cook_report_import_losses_and_refuse_jpeg() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("edges-diagnostics");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("game.toml"), "space = \"3d\"\nscene = \"scene.toml\"\n").unwrap();
    fs::write(root.join("scene.toml"), "[thing]\nTransform = {}\nMesh = { file = \"thing.gltf\" }\n")
        .unwrap();
    let file = root.join("thing.gltf");
    let mut model = json!({"asset":{"version":"2.0"},"materials":[{"name":"velvet", "extensions":{
        "KHR_materials_transmission":{},"KHR_materials_sheen":{},"KHR_materials_clearcoat":{},"KHR_materials_volume":{}}}],
        "cameras":[{"name":"view"}],"extensions":{"KHR_lights_punctual":{"lights":[{"name":"lamp"}]}}});
    fs::write(&file, model.to_string()).unwrap();
    let run = |args: &[&str], path: &Path| {
        Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(args)
            .arg(path)
            .env("FROST_CACHE", root.join("cache"))
            .output()
            .unwrap()
    };
    for _ in 0..2 {
        for (args, path) in [
            (&["check"][..], root.join("game.toml")),
            (&["cook"][..], file.clone()),
            (&["cook"][..], root.join("game.toml")),
        ] {
            let output = run(args, &path);
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.status.success(), "{text}");
            for expected in [
                "W0460",
                "velvet",
                "transmission",
                "sheen",
                "clearcoat",
                "volume",
                "camera 0 (view)",
                "light 0 (lamp)",
            ] {
                assert!(text.contains(expected), "{args:?} missing {expected}: {text}");
            }
        }
    }
    model["images"] = json!([{"name":"Chessboard", "uri":"data:image/jpeg;base64,/9j/2Q=="}]);
    fs::write(&file, model.to_string()).unwrap();
    for (args, path, code) in
        [(&["check"][..], root.join("game.toml"), "E0534"), (&["cook"][..], file, "E0534")]
    {
        let output = run(args, &path);
        let text =
            format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(!output.status.success(), "{text}");
        // A JPEG is read now; this one is two markers and no picture.
        for expected in [code, "its picture 0 inside it is a JPEG file that ends inside its header"] {
            assert!(text.contains(expected), "{text}");
        }
        assert!(!text.contains("Export it again as a .glb"));
    }
}
