//! A panic of the engine's in a page, in both web players: what the person playing and
//! the game's maker see. The empty game's players carry no Luau and are built with panics
//! aborting (the `ship-abort` profile); the hook the player sets (`frost_player`'s
//! `main.rs`) says the panic on the console before the program ends, under either profile,
//! and the page shows its panel. The panic is a real one, reached through a call the page
//! makes: room asked for a file larger than the program's memory can be.

use super::browser::*;
use super::page::Driven;

#[test]
fn a_panic_in_a_page_is_said_on_the_console_and_the_page_shows_its_panel_in_both_web_builds() {
    let test = "a_panic_in_a_page_is_said_on_the_console_and_the_page_shows_its_panel_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_stopped");
    let out = folder.join("site");
    let game = fixture("empty").join("scene.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "320x180", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            const out = {};
            try {
                Module.ccall("player_file_room", "number", ["number"], [4294967295]);
                out.ended = "no";
            } catch (error) {
                out.ended = String(error);
            }
            await new Promise((done) => setTimeout(done, 200));
            const panel = document.getElementById("sorry");
            out.panel = panel ? panel.textContent : "";
            return out;
            "#,
        );
        let lines = page.said();
        // The program ends at once: the call never returns (the trap is WebAssembly's `unreachable`).
        assert_ne!(said["ended"], "no", "{backend}: {said}");
        assert!(said["panel"].as_str().unwrap().contains("It stopped unexpectedly."), "{backend}: {said}");
        let panicked = lines.iter().position(|line| line.contains("panicked at"));
        let message =
            panicked.and_then(|at| lines[at..].iter().find(|line| line.contains("capacity overflow")));
        assert!(
            message.is_some(),
            "{backend}: the hook's words are not on the console:\n{}",
            lines.join("\n")
        );
    }
}
