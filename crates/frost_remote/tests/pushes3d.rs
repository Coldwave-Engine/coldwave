//! `physics.impulse`, `physics.force` and `physics.mass` in a 3D game: 2D's tests of a
//! script pushing real bodies (`pushes.rs`), with a third side.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROJECT: &str = r#"space = "3d"
scene = "s.toml"
scripts = ["play.luau"]

[components]
Seen = { mass = 0.0, refused = false }

[physics]
"#;

const SCENE: &str = r#"[floor]
Transform = { x = 0, y = -0.5, z = 0 }
Collider = { w = 20, h = 1, d = 20 }
[box]
Transform = { x = -4, y = 0.5, z = 0 }
Collider = {}
Body = {}
[ball]
Transform = { x = 0, y = 5, z = 0 }
Collider = { shape = "sphere", w = 0.5 }
Body = {}
[cube]
Transform = { x = 4, y = 5, z = 0 }
Collider = {}
Body = { gravity = 0 }
[seen]
Seen = {}
"#;

const PLAY: &str = r#"function step(dt)
    state.n = (state.n or 0) + 1
    local seen, ball, cube = find("seen"), find("ball"), find("cube")
    -- A force as large as the ball's weight, kept up: gravity no longer speeds it up.
    physics.force(ball, 0, physics.mass(ball) * 9.81, 0)
    if state.n == 5 then
        physics.impulse(find("box"), 0, 5, 0)
        -- Up at a point half a metre right of the cube's middle: it rises and turns.
        physics.impulse(cube, 0, 1, 0, 4.5, 5, 0)
        set(seen, "Seen", "refused", physics.impulse(find("floor"), 0, 1, 0) == false)
    end
    set(seen, "Seen", "mass", physics.mass(find("box")) or -1)
end
"#;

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
fn a_script_pushes_bodies_by_their_mass_and_turns_them_by_their_inertia() {
    let mut server = serving(PLAY);
    call(&mut server, "game.step", json!({"steps": 4}));
    let falling = read(&mut server, "ball", "Body", "vy");
    call(&mut server, "game.step", json!({}));
    // A cube of a metre has a mass of 1, so an impulse of 5 is 5 metres a second.
    assert!((read(&mut server, "seen", "Seen", "mass") - 1.0).abs() < 1e-4);
    assert!((read(&mut server, "box", "Body", "vy") - 5.0).abs() < 0.05);
    // The cube pushed up by 1 half a metre right of its middle: 1 metre a second up, and
    // (its inertia a sixth) 3 radians a second, 171.9 degrees, anticlockwise about z as
    // the viewer sees it: spin_z is positive.
    assert!((read(&mut server, "cube", "Body", "vy") - 1.0).abs() < 1e-4);
    assert!((read(&mut server, "cube", "Body", "spin_z") - 171.887).abs() < 0.5);
    assert!(
        read(&mut server, "cube", "Body", "spin_x").abs() < 1e-3
            && read(&mut server, "cube", "Body", "spin_y").abs() < 1e-3
    );
    // The ball falls as fast as it did before the force began, and no faster.
    call(&mut server, "game.step", json!({"steps": 40}));
    assert!((read(&mut server, "ball", "Body", "vy") - falling).abs() < 0.01, "{falling}");
    let reply = call(&mut server, "world.get", json!({"entity": "seen", "component": "Seen"}));
    assert_eq!(reply["result"]["components"]["Seen"]["refused"], true, "{reply}");
    // The same game again comes to the same end: a push is a write like any other.
    let end = call(&mut server, "game.seek", json!({"step": 45}))["result"]["checksum"].clone();
    call(&mut server, "game.seek", json!({"step": 3}));
    assert_eq!(call(&mut server, "game.seek", json!({"step": 45}))["result"]["checksum"], end);
}

/// A force kept up for 30 steps is the same, bit for bit, as 30 impulses of it times the
/// fixed step's length, `dt`.
#[test]
fn a_force_kept_up_is_the_same_as_an_impulse_of_it_each_step() {
    let end = |line: &str| {
        let play = format!("function step(dt)\n    {line}\nend\n");
        let mut server = serving(&play);
        call(&mut server, "game.step", json!({"steps": 30}))["result"]["checksum"].clone()
    };
    let forced = end(r#"physics.force(find("ball"), 0.7, 3, -1.3, 0.1, 5.2, 0.05)"#);
    let pushed = end(r#"physics.impulse(find("ball"), 0.7 * dt, 3 * dt, -1.3 * dt, 0.1, 5.2, 0.05)"#);
    assert_eq!(forced, pushed);
}

#[test]
fn a_3d_push_given_2d_s_arguments_says_the_3d_form() {
    let mut server = serving("function step(dt)\n    physics.impulse(find(\"box\"), 0, 5)\nend\n");
    let said = call(&mut server, "game.step", json!({})).to_string();
    assert!(
        said.contains(
            "`physics.impulse` in a 3D game takes `physics.impulse(entity, x, y, z, px?, py?, pz?)`"
        ),
        "{said}"
    );
}
