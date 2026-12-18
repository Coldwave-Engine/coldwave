//! The screens run by the engine (UI 2) in a browser: the export's player is built with
//! `frost_remote`'s `screens` and the game carries the screens' form; the native picture
//! and both web builds must agree (exactly, or by the lit bound for a lit 3D game).
//!
//! ```text
//! FROST_WEB_TESTS=1 cargo test -p frost_cli --test web engine -- --nocapture
//! ```
//!
//! Depot Nine, which lives on another branch, is played from `UI2SPEED_FRONTEND` (its
//! folder) when that is set.

use std::path::PathBuf;

use super::browser::*;

#[test]
fn engine_screens_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "engine_screens_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    // A folder of its own: `screens_compiled_from_tsx_...` exports the same game to
    // `web_parity_ui2` at the same time, and two exports into one folder race.
    let game = fixture("ui2").join("game.toml");
    let exported = ["game/screens/screens.form", "game/walk.toml"];
    super::pictures_of_game("ui2_engine", &game, 640, (320, 180), &exported, false);
}

#[test]
fn engine_screens_of_a_shooter_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "engine_screens_of_a_shooter_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    super::lit_pictures_three_ways("flinthud", 3000, (960, 540), &["game/screens/screens.form"]);
}

#[test]
fn engine_screens_of_a_front_end_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "engine_screens_of_a_front_end_are_the_same_picture_natively_and_in_both_web_builds";
    let Some(folder) = std::env::var_os("UI2SPEED_FRONTEND") else { return };
    if !web_allowed(name) {
        return;
    }
    let game = PathBuf::from(folder).join("game.toml");
    super::pictures_of_game("frontend", &game, 1500, (1280, 720), &[], true);
}

/// What a step of the screens costs in a page, measured by the engine's own spans as the
/// page reports them (`frost.frames`): each game exported, played from step 0 on its
/// recording, a step a frame. Prints the median milliseconds of the step, the screens' own
/// span and the layout, in both builds. A measurement: it holds nothing.
#[test]
fn what_the_screens_cost_a_step_in_both_web_builds() {
    let name = "what_the_screens_cost_a_step_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    let mut games = vec![("ui2", fixture("ui2").join("game.toml"), 600, "320x180")];
    games.push(("flinthud", fixture("flinthud").join("game.toml"), 1200, "960x540"));
    if let Some(folder) = std::env::var_os("UI2SPEED_FRONTEND") {
        games.push(("frontend", PathBuf::from(folder).join("game.toml"), 1200, "1280x720"));
    }
    for (key, game, frames, size) in games {
        let folder = scratch(&format!("web_cost_{key}"));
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
        for backend in ["gl", "gpu"] {
            let mut page =
                super::page::Driven::open(port, backend, size, folder.join(format!("chrome-{backend}")));
            let script = format!("await frost.shown; frost.seek(0); return await frost.frames({frames}, 1);");
            let said = page.run(&script);
            let span = |name: &str| {
                said["spans"]
                    .as_array()
                    .and_then(|spans| spans.iter().find(|span| span["name"] == name))
                    .map_or(0.0, |span| span["ms"].as_f64().unwrap_or(0.0))
            };
            let screens = span("screens");
            println!(
                "{key} {backend}: {frames} frames, step {:.3} ms, screens {screens:.3} ms, layout {:.3} ms (medians)",
                said["steps_ms"]["median"].as_f64().unwrap_or(span("step")),
                span("layout"),
            );
            println!("{key} {backend} spans: {}", said["text"].as_str().unwrap_or_default());
        }
    }
}
