//! `kit.jump` on `Mover.air`: a jump that forgives a press a little late off a ledge
//! and a little early before a landing, as `docs/physics.md` gives it.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const KIT: &str = include_str!("../../../fixtures/kit.luau");

const SCENE: &str = "[block]\nTransform = { x = 100, y = 110 }\nCollider = { w = 200, h = 20 }\n\n[floor]\nTransform = { x = 400, y = 10 }\nCollider = { w = 800, h = 20 }\n\n[hero]\nTransform = { x = 150, y = 136 }\nCollider = { shape = \"capsule\", w = 16, h = 32 }\nMover = {}\n\n[mark]\nTransform = {}\nRect = {}\n";

/// The hero walks right off the block and falls to the floor. The key goes down when
/// `PRESSED` says. `mark` says what happened: `Transform.x` the step the first jump
/// started, `Transform.y` the first step in the air, `Rect.w` the step it first landed
/// (1: not yet), `Rect.h` one more than the jumps there were.
const SCRIPT: &str = r#"
local kit = library("kit.luau")
state.n, state.keys = 0, {}
function step(dt)
    state.n += 1
    local hero, mark = find("hero"), find("mark")
    local air = get(hero, "Mover", "air")
    local vy = if get(hero, "Mover", "grounded") then 0 else get(hero, "Mover", "vy") - 900 * dt
    if kit.jump(state.keys, PRESSED, air, dt, 0.1, 0.1) then
        vy = 300
        if get(mark, "Transform", "x") == 0 then set(mark, "Transform", "x", state.n) end
        set(mark, "Rect", "h", get(mark, "Rect", "h") + 1)
    end
    if air > 0 and get(mark, "Transform", "y") == 0 then set(mark, "Transform", "y", state.n) end
    if air == 0 and get(mark, "Transform", "y") > 0 and get(mark, "Rect", "w") == 1 then
        set(mark, "Rect", "w", state.n)
    end
    set(hero, "Mover", "vx", 90)
    set(hero, "Mover", "vy", vy)
end
"#;

/// The steps a jump started, the hero left the ground and it landed, for a press on `press`.
fn run(press: u32) -> (u32, u32, u32) {
    let (jumped, left, landed, _) = run_when(&format!("state.n == {press}"));
    (jumped, left, landed)
}

/// The same and how many jumps there were, for a key that goes down when `pressed`, a
/// line of the script, is true.
fn run_when(pressed: &str) -> (u32, u32, u32, u32) {
    let project = "scene = \"s.toml\"\nscripts = [\"s.luau\"]\nlibraries = [\"kit.luau\"]\n";
    let script = SCRIPT.replace("PRESSED", pressed);
    let files = [("game.toml", project), ("s.toml", SCENE), ("s.luau", &script), ("kit.luau", KIT)]
        .map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let call = |server: &mut Server, method: &str, params: Value| {
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    let stepped = call(&mut server, "game.step", json!({"steps": 120}));
    assert!(stepped["error"].is_null(), "{stepped}");
    let mark = call(&mut server, "world.get", json!({"entity": "mark"}))["result"]["components"].clone();
    let whole = |value: &Value| value.as_f64().unwrap() as u32;
    let (at, rect) = (&mark["Transform"], &mark["Rect"]);
    (whole(&at["x"]), whole(&at["y"]), whole(&rect["w"]), whole(&rect["h"]) - 1)
}

#[test]
fn a_press_a_little_late_or_a_little_early_still_jumps_and_one_in_mid_air_does_not() {
    // No press: it walks off the block and lands.
    let (jumped, left, landed) = run(0);
    assert!(jumped == 0 && left > 20 && landed > left + 20, "{jumped}, {left}, {landed}");
    // On the ground: at once.
    assert_eq!(run(10).0, 10);
    // Off the ledge by 5 steps, under the tenth of a second: it jumps on that step.
    assert_eq!(run(left + 4).0, left + 4);
    // In mid air, a tenth after the ledge and more than a tenth before the floor: never.
    assert_eq!(run(left + 10).0, 0);
    // Four steps before it lands: on the step it has landed.
    let (jumped, _, landed_then) = run(landed - 4);
    assert_eq!((jumped, landed_then), (landed, landed));
    // And one jump for each time off the ground: a second press while it rises is not one.
    assert_eq!(run_when("state.n == 10 or state.n == 13 or state.n == 16").3, 1);
}
