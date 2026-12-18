//! `physics.impulse`, `physics.force`, `physics.mass` and `physics.ground` inside a
//! game: a script pushes real bodies, and the push is in the recording like any write.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROJECT: &str = r#"scene = "s.toml"
scripts = ["play.luau"]

[components]
Seen = { mass = 0.0, floor = false, cart = false, air = false, refused = false }
"#;

const SCENE: &str = r#"[floor]
Transform = { x = 240, y = 8 }
Collider = { w = 480, h = 16 }
[box]
Transform = { x = 100, y = 32 }
Collider = { w = 32, h = 32 }
Body = {}
[ball]
Transform = { x = 200, y = 150 }
Collider = { shape = "circle", w = 16 }
Body = {}
[bar]
Transform = { x = 300, y = 150 }
Collider = { w = 32, h = 8 }
Body = { gravity = 0 }
[cart]
Transform = { x = 400, y = 24 }
Collider = { w = 64, h = 16 }
Body = {}
[hero]
Transform = { x = 400, y = 60 }
Collider = { shape = "capsule", w = 10, h = 20 }
Mover = {}
[seen]
Seen = {}
"#;

const PLAY: &str = r#"function step(dt)
    state.n = (state.n or 0) + 1
    local hero, seen, ball = find("hero"), find("seen"), find("ball")
    -- A force as large as the ball's weight, kept up: gravity no longer speeds it up.
    physics.force(ball, 0, physics.mass(ball) * 980)
    if state.n == 5 then
        physics.impulse(find("box"), 0, 200)
        -- At the bar's right end: it goes up and turns.
        physics.impulse(find("bar"), 0, 10, 316, 150)
        set(seen, "Seen", "refused", physics.impulse(find("floor"), 0, 10) == false)
    end
    set(seen, "Seen", "mass", physics.mass(find("box")) or -1)
    local on = physics.ground(hero)
    if on == find("cart") then set(seen, "Seen", "cart", true) end
    if on == find("floor") then set(seen, "Seen", "floor", true) end
    if on == nil then set(seen, "Seen", "air", true) end
    set(hero, "Mover", "vy", -120)
    set(hero, "Mover", "vx", state.n > 30 and 120 or 0)
end
"#;

fn served() -> Server {
    serving(PLAY)
}

fn serving(play: &str) -> Server {
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), PROJECT.into()),
        ("s.toml".into(), SCENE.into()),
        ("play.luau".into(), play.into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn read(server: &mut Server, entity: &str, component: &str, field: &str) -> f64 {
    let reply = call(server, "world.get", json!({"entity": entity, "component": component}));
    let value = &reply["result"]["components"][component][field];
    value.as_f64().unwrap_or_else(|| panic!("{reply}"))
}

#[test]
fn a_script_pushes_bodies_by_their_mass_and_asks_what_a_mover_stands_on() {
    let mut server = served();
    call(&mut server, "game.step", json!({"steps": 4}));
    let falling = read(&mut server, "ball", "Body", "vy");
    assert!(read(&mut server, "box", "Body", "vy").abs() < 1.0, "the box lies on the floor");
    call(&mut server, "game.step", json!({}));
    // A box 32 by 32 has a mass of 1, so an impulse of 200 is 200 units a second.
    assert!((read(&mut server, "seen", "Seen", "mass") - 1.0).abs() < 1e-4);
    assert!((read(&mut server, "box", "Body", "vy") - 200.0).abs() < 1.0);
    // The bar is 32 by 8: a mass of a quarter, and it turns as a quarter of
    // (32² + 8²) / 12. Pushed by 10 at 16 from its middle: 40 upwards, 404 degrees a second.
    assert!((read(&mut server, "bar", "Body", "vy") - 40.0).abs() < 0.01);
    assert!((read(&mut server, "bar", "Body", "spin") - 404.4).abs() < 1.0);
    // Ten steps on, at 200 a second against gravity, the box is 20 up.
    call(&mut server, "game.step", json!({"steps": 10}));
    assert!((read(&mut server, "box", "Transform", "y") - 52.0).abs() < 2.0, "the box went up");
    call(&mut server, "game.step", json!({"steps": 5}));
    assert!(
        read(&mut server, "bar", "Transform", "y") > 158.0
            && read(&mut server, "bar", "Rotation", "angle").abs() > 60.0
    );
    // The ball falls as fast as it did before the force began, and no faster.
    call(&mut server, "game.step", json!({"steps": 40}));
    assert!((read(&mut server, "ball", "Body", "vy") - falling).abs() < 0.01, "{falling}");

    // The mover came down onto the cart, walked off it, and is on the floor.
    call(&mut server, "game.step", json!({"steps": 120}));
    let reply = call(&mut server, "world.get", json!({"entity": "seen", "component": "Seen"}));
    let seen = &reply["result"]["components"]["Seen"];
    for field in ["air", "cart", "floor", "refused"] {
        assert_eq!(seen[field], true, "{field}: {seen}");
    }

    // The same game again comes to the same end: a push is a write like any other.
    let end = call(&mut server, "game.seek", json!({"step": 180}))["result"]["checksum"].clone();
    call(&mut server, "game.seek", json!({"step": 3}));
    assert_eq!(call(&mut server, "game.seek", json!({"step": 180}))["result"]["checksum"], end);
}

/// Holds the simulation from its tenth step to its thirtieth and counts every step.
const PAUSING: &str = r#"function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 10 then physics.pause(true) end
    if state.n == 30 then physics.pause(false) end
    set(find("seen"), "Seen", "mass", state.n)
    set(find("seen"), "Seen", "air", physics.paused())
end
"#;

#[test]
fn a_script_holds_the_simulation_while_it_goes_on_running_itself() {
    let mut server = serving(PAUSING);
    let ball =
        |server: &mut Server| (read(server, "ball", "Transform", "y"), read(server, "ball", "Body", "vy"));
    call(&mut server, "game.step", json!({"steps": 10}));
    let held = ball(&mut server);
    assert!(held.0 < 149.0 && held.1 < -100.0, "it was falling: {held:?}");
    for step in 11..=30 {
        call(&mut server, "game.step", json!({}));
        assert_eq!(ball(&mut server), held, "step {step}: the ball holds");
        assert_eq!(read(&mut server, "seen", "Seen", "mass"), f64::from(step), "the script runs");
        let read = call(&mut server, "physics.read", json!({}));
        assert_eq!(read["result"]["paused"], step < 30, "step {step}: {}", read["result"]["paused"]);
    }
    // Let go, it falls on with the speed it had.
    call(&mut server, "game.step", json!({}));
    let on = ball(&mut server);
    assert!(on.0 < held.0 && on.1 < held.1, "{on:?} after {held:?}");
    // Played again it holds at the same step and ends on the same bits.
    let end = call(&mut server, "game.seek", json!({"step": 60}))["result"]["checksum"].clone();
    call(&mut server, "game.seek", json!({"step": 20}));
    assert_eq!(ball(&mut server), held);
    assert_eq!(call(&mut server, "game.seek", json!({"step": 60}))["result"]["checksum"], end);
}
