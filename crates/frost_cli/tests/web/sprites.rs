//! How many sprites a page draws at 60 frames a second (benches/sprites/README.md): each
//! project of the folder `SPRITES_PROJECTS` names, as `demos/tools/measure.py --projects`
//! writes them (Bunnymark at a count, its recording as long as `frost bench` plays),
//! exported and measured in both web players by the engine's own spans (`frost.frames`).
//! A measurement: it holds nothing, and runs only when asked.

use super::*;

/// The frames `frost bench` measures after its warm ones (`--steps 360 --warm 30`).
const WARM: u32 = 30;
const MEASURED: u32 = 330;

#[test]
#[ignore = "a measurement: prints the table; SPRITES_PROJECTS names the projects"]
fn what_sprites_cost_a_frame_in_both_web_builds() {
    let name = "what_sprites_cost_a_frame_in_both_web_builds";
    let Some(projects) = std::env::var_os("SPRITES_PROJECTS") else { return };
    if !web_allowed(name) {
        return;
    }
    let mut games: Vec<PathBuf> = fs::read_dir(&projects)
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("game.toml"))
        .filter(|game| game.is_file())
        .collect();
    games.sort();
    println!("| project | player | frame's work, median / p99 (ms) | a frame until the card is done (ms) | draw calls |");
    println!("| --- | --- | --- | --- | ---: |");
    for game in games {
        let key = game.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        let folder = scratch(&format!("web_sprites_{key}"));
        let out = folder.join("site");
        let export = frost()
            .args(["export", "web", "--recording"])
            .arg(&game)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        let (port, _reports) = serve(out.clone());
        for backend in ["gpu", "gl"] {
            let mut page =
                super::page::Driven::open(port, backend, "960x540", folder.join(format!("chrome-{backend}")));
            let script = format!(
                "await frost.shown; frost.seek(0); await frost.frames({WARM}, 1); return await frost.frames({MEASURED}, 1);"
            );
            let said = page.run(&script);
            assert!(said.get("threw").is_none(), "{key} {backend}: {said}");
            let ms = |of: &str| said["ms"][of].as_f64().unwrap_or(f64::NAN);
            println!(
                "| {key} | {} | {:.2} / {:.2} | {:.2} | {} |",
                if backend == "gpu" { "WebGPU" } else { "WebGL2" },
                ms("median"),
                ms("p99"),
                said["through_ms"].as_f64().unwrap_or(f64::NAN),
                said["counters"]["draw_calls"],
            );
        }
    }
}
