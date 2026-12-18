//! `frost test --exported web`: the engine's own check that an exported page plays
//! the game `frost` plays, in both of its players. Two games stand for the rest here, and
//! any game is checked the same way by the command: `fixtures/2d`, and `fixtures/fill`,
//! which fills its window and so is live in the page's frame (1100 by 700 in the Chrome
//! the command starts) while its recording was made in the project's. And `frost export
//! web` with no Emscripten SDK, which writes nothing and says so in a coded error.

use super::browser::*;

#[test]
fn frost_test_exported_web_plays_the_exported_page_in_both_players_to_the_run_frost_plays() {
    let test = "frost_test_exported_web_plays_the_exported_page_in_both_players_to_the_run_frost_plays";
    if !web_allowed(test) {
        return;
    }
    for name in ["2d", "fill"] {
        let game = fixture(name).join("game.toml");
        let started = Instant::now();
        let tested = frost().args(["test", "--exported", "web"]).arg(&game).output().unwrap();
        let said = String::from_utf8_lossy(&tested.stdout).into_owned();
        assert!(tested.status.success(), "{name}: {said}{}", String::from_utf8_lossy(&tested.stderr));
        assert!(said.contains("game.toml: ok: exported for the desktop, "), "{name}: {said}");
        assert!(
            said.contains(" after seeks; and in a browser, in the WebGPU player and the WebGL2 one\n"),
            "{name}: {said}"
        );
        assert!(said.ends_with("tested 1 game exported: all passed\n"), "{name}: {said}");
        println!("{name}: frost test --exported web took {:.1} s", started.elapsed().as_secs_f64());
    }
}

#[test]
fn exporting_without_the_emscripten_sdk_is_a_coded_error() {
    let folder = scratch("web_no_sdk");
    let export = frost()
        .args(["export", "web"])
        .arg(fixtures().join("game.toml"))
        .arg("--out")
        .arg(folder.join("site"))
        .env("PATH", &folder)
        .output()
        .unwrap();
    assert_eq!(export.status.code(), Some(2));
    let errors = String::from_utf8(export.stderr).unwrap();
    assert!(
        errors.starts_with("frost export: E0509: the Emscripten SDK is not on PATH (no `emcc`)."),
        "{errors}"
    );
    assert!(!folder.join("site").exists(), "nothing was written");
}
