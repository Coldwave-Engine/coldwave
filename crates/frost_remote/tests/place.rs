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
fn check_warns_of_clouds_that_a_skys_picture_hides() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pictured");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(common::fixtures().join("../skypicture/art/sky.png"), folder.join("sky.png")).unwrap();
    std::fs::write(folder.join("game.toml"), "space = \"3d\"\nscene = \"s.toml\"\n").unwrap();
    let warnings = |sky: &str| -> Vec<String> {
        let scene = format!("[weather]\nSky = {{ model = \"physical\", {sky} }}\n");
        std::fs::write(folder.join("s.toml"), scene).unwrap();
        let session = Session::load(&folder.join("game.toml")).unwrap();
        let lines = session.problems().into_iter().map(|problem| problem.message);
        lines.filter(|line| line.starts_with("W0458")).collect()
    };
    let picture = "picture = \"sky.png\"";
    for coverage in ["0", "0.6", "1"] {
        let said = warnings(&format!("{picture}, cloud_coverage = {coverage}"));
        assert!(said.len() == 1 && said[0].contains("`weather`"), "{coverage}: {said:?}");
        assert!(said[0].contains("the picture hides them"), "{said:?}");
    }
    for good in [picture, "cloud_coverage = 0.6"] {
        assert!(warnings(good).is_empty(), "{good}");
    }
    assert!(warnings(&format!("{picture}, cloud_coverage = 1.5")).is_empty(), "it fades the sun");
    assert!(
        warnings(&format!("{picture}, look = \"storm\", cloud_coverage = 1")).is_empty(),
        "it keeps the sun"
    );
}

#[test]
fn check_warns_of_a_light_that_asks_to_light_fog_where_it_lights_none() {
    let warnings = |scene: &str| -> Vec<String> {
        let session = game("space = \"3d\"", scene, "").unwrap();
        let lines = session.problems().into_iter().map(|problem| problem.message);
        lines.filter(|line| line.starts_with("W0467")).collect()
    };
    let lamp = |name: &str| format!("[{name}]\nTransform = {{}}\nLight = {{ kind = \"point\", fog = 1 }}\n");
    let two = lamp("near") + &lamp("far");
    let said = warnings(&two);
    assert_eq!(said.len(), 1, "one line for them all: {said:?}");
    assert!(said[0].contains("(and 1 more)") && said[0].contains("a `Fog`, or a `Sky`"), "{said:?}");
    // Under a Sky its own fog is the one drawn, and a `Fog` is not read.
    let mist = "[mist]\nFog = { density = 0.05 }\n";
    let said = warnings(&format!("{two}{mist}[sky]\nSky = {{ time = 20 }}\n"));
    assert!(said.len() == 1 && said[0].contains("Give the Sky a `fog`"), "{said:?}");
    assert!(warnings(&format!("{two}{mist}")).is_empty());
    assert!(warnings(&format!("{two}[sky]\nSky = {{ time = 20, fog = 0.03 }}\n")).is_empty());
    assert!(warnings(&lamp("near").replace(", fog = 1", "")).is_empty());
    let said = warnings(&format!("{mist}[sun]\nLight = {{ kind = \"sun\", fog = 1 }}\n"));
    assert!(said.len() == 1 && said[0].contains("`sun`") && said[0].contains("Leave it out"), "{said:?}");
}

/// What WebGL2 has not, in a comment and in the code, of a material and of an effect.
#[test]
fn check_warns_of_a_shader_that_asks_for_what_webgl2_has_not() {
    let top = "space = \"3d\"\n[render]\nmaterials = { sea = { fragment = \"sea.wgsl\" } }\neffects = { film = { file = \"film.wgsl\" } }\ntargets = { t = {} }\npasses = [{ name = \"world\", draw = \"meshes\", into = \"t\" }, { name = \"show\", effect = \"film\", read = [\"t\"] }]\n";
    let sea = "// countOneBits\nfn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return color * f32(BITS(u32(world.x)));\n}\n";
    let film = "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\n    return one(under_one(at)) * ldexp(1.0, 2);\n}\n";
    let files = |bits: &str| {
        [
            ("game.toml", format!("scene = \"s.toml\"\n{top}")),
            ("s.toml", String::new()),
            ("sea.wgsl", sea.replace("BITS", bits)),
            ("film.wgsl", film.to_owned()),
        ]
        .map(|(name, text)| (name.to_owned(), text))
    };
    let warned = |bits: &str| -> Vec<(Option<usize>, String)> {
        let session = Session::from_files(Path::new("game.toml"), files(bits)).unwrap();
        let problems = session.problems().into_iter().filter(|problem| problem.code == "W0470");
        problems.map(|problem| (problem.line, problem.message)).collect()
    };
    let said = warned("countOneBits");
    assert_eq!(said.iter().map(|(line, _)| *line).collect::<Vec<_>>(), [Some(3), Some(2)], "{said:?}");
    assert!(
        said[0].1.contains("material `sea` asks for `countOneBits`") && said[0].1.contains("plain material")
    );
    assert!(
        said[1].1.contains("effect `film` asks for `ldexp`") && said[1].1.contains("shown without it there")
    );
    assert_eq!(warned("abs").len(), 1, "the comment asks for nothing");
}

#[test]
fn check_warns_of_a_camera_that_blurs_with_nothing_in_focus() {
    let warnings = |camera: &str| -> Vec<String> {
        let scene = format!(
            "[eye]\nTransform = {{}}\nCamera = {{ {camera} }}\n[hero]\nTransform = {{ z = -3 }}\n[mist]\nFog = {{}}\n"
        );
        let session = game("space = \"3d\"", &scene, "").unwrap();
        let lines = session.problems().into_iter().map(|problem| problem.message);
        lines.filter(|line| line.starts_with("W0468")).collect()
    };
    let said = warnings("blur = 0.01");
    assert!(
        said.len() == 1 && said[0].contains("`eye`") && said[0].contains("give it a `focus`"),
        "{said:?}"
    );
    let said = warnings("blur = 0.01, focus = 3, focus_on = \"her\"");
    assert!(said.len() == 1 && said[0].contains("`focus_on = \"her\"`"), "{said:?}");
    let said = warnings("blur = 0.01, focus_on = \"mist\"");
    assert!(said.len() == 1 && said[0].contains("has a Transform"), "a thing with no place: {said:?}");
    for good in ["blur = 0.01, focus = 3", "blur = 0.01, focus_on = \"hero\"", "focus = 3", ""] {
        assert!(warnings(good).is_empty(), "{good}");
    }
}

#[test]
fn check_warns_of_a_pass_given_numbers_it_does_not_read() {
    let top = "[render]\ntargets = { world = {}, glow = {}, haze = {} }\npasses = [\n    { name = \"scene\", draw = \"layers\", into = \"world\" },\n    { name = \"lit\", effect = \"bright\", read = [\"world\"], into = \"glow\" },\n    { name = \"soft\", effect = \"blur\", read = [\"glow\"], into = \"haze\" },\n    { name = \"out\", effect = \"add\", read = [\"world\", \"haze\"] },\n]\n";
    let scene = "[bloom]\nPass = { of = \"lit\" }\n\n[haze]\nPass = { of = \"soft\" }\n\n[words]\nPass = { of = \"scene\", strength = 0.5 }\n";
    let session = game(top, scene, "").unwrap();
    let warnings: Vec<String> = session.problems().into_iter().map(|problem| problem.message).collect();
    let numberless: Vec<&String> = warnings.iter().filter(|line| line.starts_with("W0457")).collect();
    assert_eq!(numberless.len(), 2, "{warnings:?}");
    assert!(numberless[0].contains("`haze`") && numberless[0].contains("runs `blur`"), "{numberless:?}");
    assert!(numberless[1].contains("`words`") && numberless[1].contains("draws"), "{numberless:?}");
    // One with no numbers is there to be put to rest (`on`), which a pass that draws can and an
    // effect cannot: what reads it would have nothing.
    for rest in ["", ", on = false"] {
        let still = scene.replace(", strength = 0.5", rest);
        let problems = game(top, &still, "").unwrap().problems().into_iter();
        assert_eq!(problems.filter(|problem| problem.message.starts_with("W0457")).count(), 1);
    }
    let still = scene.replace("of = \"lit\"", "of = \"lit\", on = false");
    let said = game(top, &still, "").err().unwrap().to_string();
    assert!(said.contains("E0449") && said.contains("`bloom.Pass` puts pass `lit` to rest"), "{said}");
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
    // What naga takes and a browser refuses: a picture here and a grey page there.
    let said =
        load(effect("return one(under_one(at)) * f32(u32(at.x) * 3u ^ 5u);")).err().unwrap().to_string();
    assert!(
        said.starts_with(
            "E0456: game.toml: effect `lines`: lines.wgsl line 3: WGSL gives `*` and `^` no order"
        ),
        "{said}"
    );
    assert!(said.contains("`(a * b) ^ c`"), "{said}");
}
