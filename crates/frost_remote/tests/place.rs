//! A 3D game's one Transform: `space = "3d"`, a turn written in degrees, `place` and
//! `quat`, the warnings of `frost check`, and a 2D game that is what it always was.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A game of one scene and one script, held in memory, with `top` at the top of its
/// project file (a table in it goes last).
fn game(top: &str, scene: &str, script: &str) -> Result<Session, frost_remote::RemoteError> {
    let (keys, tables) =
        top.split_once('[').map_or((top, String::new()), |(keys, rest)| (keys, format!("[{rest}")));
    let project = format!("{keys}\nscene = \"s.toml\"\nscripts = [\"s.luau\"]\n{tables}");
    let files = [("s.toml", scene), ("s.luau", script), ("game.toml", project.as_str())]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    Session::from_files(Path::new("game.toml"), files)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn transform(server: &mut Server, entity: &str) -> Value {
    ask(server, "world.get", json!({"entity": entity, "component": "Transform"}))["components"]["Transform"]
        .clone()
}

#[test]
fn a_3d_game_s_transform_has_a_place_a_turn_and_a_scale() {
    let session = game("space = \"3d\"", "[box]\nTransform = { x = 1, z = -2 }\n", "").unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let place = transform(&mut server, "box");
    let fields = ["x", "y", "z", "qx", "qy", "qz", "qw", "sx", "sy", "sz"];
    let values: Vec<f64> = fields.iter().map(|field| place[*field].as_f64().unwrap()).collect();
    assert_eq!(values, [1.0, 0.0, -2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], "{place}");
    // The 2D parts that a 3D Transform takes the place of are not there.
    let components = ask(&mut server, "world.components", json!({}));
    let names: Vec<_> =
        components["components"].as_array().unwrap().iter().map(|c| c["name"].clone()).collect();
    assert!(!names.contains(&json!("Rotation")) && !names.contains(&json!("Scale")), "{names:?}");
}

#[test]
fn a_turn_written_in_degrees_is_the_quaternion_of_yaw_then_pitch_then_roll() {
    let scene =
        "[door]\nTransform = { turn = { y = 90 } }\n\n[ramp]\nTransform = { turn = { x = 90, y = 90 } }\n";
    let mut server =
        Server::new(game("space = \"3d\"", scene, "").unwrap(), Dialect::Protocol, Trust::Trusted);
    let door = transform(&mut server, "door");
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let quaternion =
        |place: &Value| ["qx", "qy", "qz", "qw"].map(|field| place[field].as_f64().unwrap() as f32);
    assert_eq!(quaternion(&door), [0.0, half, 0.0, half]);
    // A yaw of 90 then a pitch of 90 is the same as the library's.
    let want = frost_core::quat::fields(frost_core::quat::turn(90.0, 90.0, 0.0));
    assert_eq!(quaternion(&transform(&mut server, "ramp")), want);
    // A 2D game's Transform has no turn to write.
    let said = game("", "[door]\nTransform = { turn = { y = 90 } }\n", "").err().unwrap().to_string();
    assert!(said.contains("turn"), "{said}");
}

#[test]
fn place_writes_where_a_thing_is_and_how_it_is_turned_and_quat_makes_the_turn() {
    let script = r#"
function step(dt)
    local box = find("box")
    local qx, qy, qz, qw = quat.turn(90, 0, 0)
    place(box, 1, 2, 3, qx, qy, qz, qw)
    local x, y, z = quat.rotate(qx, qy, qz, qw, 0, 0, 1)
    set(box, "Transform", "sx", x)
end
"#;
    let mut session = game("space = \"3d\"", "[box]\nTransform = {}\n", script).unwrap();
    session.step().unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let place = transform(&mut server, "box");
    let number = |field: &str| place[field].as_f64().unwrap() as f32;
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!([number("x"), number("y"), number("z")], [1.0, 2.0, 3.0]);
    assert_eq!([number("qx"), number("qy"), number("qz"), number("qw")], [0.0, half, 0.0, half], "{place}");
    assert_eq!(place["sx"].as_f64(), Some(1.0), "a quarter turn about y takes +z to +x");
}

#[test]
fn place_in_a_2d_game_says_what_a_2d_game_has() {
    let script = "function step(dt)\n    place(find(\"box\"), 1, 2, 3, 0, 0, 0, 1)\nend\n";
    let mut session = game("", "[box]\nTransform = {}\n", script).unwrap();
    let said = session.step().unwrap_err().to_string();
    assert!(said.contains("space = \\\"3d\\\"") || said.contains("space = \"3d\""), "{said}");
}

#[test]
fn the_space_is_checked_and_a_3d_game_has_physics_by_its_table() {
    let said = game("space = \"4d\"", "[box]\nTransform = {}\n", "").err().unwrap().to_string();
    assert!(said.contains("`space`") && said.contains("\"3d\""), "{said}");
    // A 3D game's physics is Jolt's: with a `[physics]` table, or, as in 2D, with a
    // collider in a scene and no table.
    let crate_ = "[box]\nTransform = {}\nCollider = {}\n";
    for top in ["space = \"3d\"\n[physics]\n", "space = \"3d\""] {
        assert!(game(top, crate_, "").is_ok_and(|session| session.uses_3d_physics()), "{top}");
    }
}

#[test]
fn check_warns_of_a_turn_of_all_zeros_and_of_a_place_far_away() {
    let scene = "[lost]\nTransform = { qw = 0 }\n\n[far]\nTransform = { x = 9000 }\n\n[fine]\nTransform = { x = 7999 }\n";
    let session = game("space = \"3d\"", scene, "").unwrap();
    let warnings: Vec<String> = session.problems().into_iter().map(|problem| problem.message).collect();
    let mut codes: Vec<_> = warnings
        .iter()
        .filter_map(|line| line.split_whitespace().find(|word| word.starts_with("W045")))
        .collect();
    codes.sort_unstable();
    assert_eq!(codes, ["W0453", "W0454"], "{warnings:?}");
    assert!(
        warnings.iter().any(|line| line.contains("`lost`"))
            && warnings.iter().any(|line| line.contains("`far`"))
    );
}

#[test]
fn check_warns_of_a_sky_in_a_game_whose_own_graph_does_not_draw_one() {
    let without = "space = \"3d\"\n[render]\ntargets = { depth = { format = \"depth\" } }\npasses = [\n    { name = \"world\", draw = \"meshes\", depth = \"depth\" },\n]\n";
    let scene = "[sky]\nSky = { time = 18 }\n";
    let warnings = |top: &str| -> Vec<String> {
        let session = game(top, scene, "").unwrap();
        session
            .problems()
            .into_iter()
            .map(|problem| problem.message)
            .filter(|line| line.starts_with("W0458"))
            .collect()
    };
    let said = warnings(without);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("`sky`") && said[0].contains("draw = \"sky\""), "{said:?}");
    let with = without.replace("passes = [\n", "passes = [\n    { name = \"heavens\", draw = \"sky\" },\n");
    assert!(warnings(&with).is_empty(), "a graph with a sky pass draws it");
    assert!(warnings("space = \"3d\"\n").is_empty(), "the implicit graph draws it");
}

#[test]
fn check_warns_of_a_pass_given_numbers_it_does_not_read() {
    let top = "[render]\ntargets = { world = {}, glow = {}, haze = {} }\npasses = [\n    { name = \"scene\", draw = \"layers\", into = \"world\" },\n    { name = \"lit\", effect = \"bright\", read = [\"world\"], into = \"glow\" },\n    { name = \"soft\", effect = \"blur\", read = [\"glow\"], into = \"haze\" },\n    { name = \"out\", effect = \"add\", read = [\"world\", \"haze\"] },\n]\n";
    let scene = "[bloom]\nPass = { of = \"lit\" }\n\n[haze]\nPass = { of = \"soft\" }\n\n[words]\nPass = { of = \"scene\" }\n";
    let session = game(top, scene, "").unwrap();
    let warnings: Vec<String> = session.problems().into_iter().map(|problem| problem.message).collect();
    let numberless: Vec<&String> = warnings.iter().filter(|line| line.starts_with("W0457")).collect();
    assert_eq!(numberless.len(), 2, "{warnings:?}");
    assert!(numberless[0].contains("`haze`") && numberless[0].contains("runs `blur`"), "{numberless:?}");
    assert!(numberless[1].contains("`words`") && numberless[1].contains("draws"), "{numberless:?}");
}

#[test]
fn a_game_s_effect_that_does_not_compile_is_refused_when_it_loads_at_its_own_line() {
    let project = "scene = \"s.toml\"\n[render]\neffects = { lines = { file = \"lines.wgsl\" } }\ntargets = { t = {} }\npasses = [{ name = \"w\", draw = \"layers\", into = \"t\" }, { name = \"show\", effect = \"lines\", read = [\"t\"] }]\n";
    let effect = |body: &str| {
        format!("// Lines.\nfn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {{\n    {body}\n}}\n")
    };
    let load = |wgsl: String| {
        let files = [("game.toml", project.to_owned()), ("s.toml", String::new()), ("lines.wgsl", wgsl)]
            .map(|(name, text)| (name.to_owned(), text));
        Session::from_files(Path::new("game.toml"), files)
    };
    assert!(load(effect("return one(under_one(at));")).is_ok());
    let said = load(effect("return one(under_one(at)) *;")).err().unwrap().to_string();
    assert!(said.starts_with("E0456: game.toml: effect `lines`: lines.wgsl line 3: "), "{said}");
}
