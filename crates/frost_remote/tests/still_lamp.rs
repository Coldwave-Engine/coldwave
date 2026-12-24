//! The maps of still lights are kept while nothing that casts into them moves (`frost_gfx`'s
//! `kept.rs`): what casts no shadow moves, sways, comes, goes and hides beside them and none
//! is drawn again; what casts, begins to or stops has those it meets drawn again.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A room whose lights are still: a sun in two cascades, a spot with a map of its own and a
/// lamp, nine squares in all, over a floor and a crate.
const ROOM: &str = r#"
[camera]
Transform = { y = 1.5, z = 5 }
Camera = { fov = 50 }
[sun]
Transform = { turn = { x = -60 } }
Light = { kind = "sun", energy = 1, range = 8, cascades = 2, shadows = true }
[spot]
Transform = { x = 2, y = 4, turn = { x = -90 } }
Light = { kind = "spot", energy = 2, range = 8, outer = 40, shadows = true }
[lamp]
Transform = { y = 3 }
Light = { kind = "point", energy = 2, range = 8, shadows = true }
[wind]
Wind = { strength = 4, gusts = 0.5 }
[floor]
Transform = {}
Mesh = { file = "plane" }
[crate]
Transform = { x = 0.5, y = 0.5 }
Mesh = { file = "box" }
"#;
const SQUARES: u64 = 9;
const STEPS: usize = 24;

/// The squares drawn again and kept in the picture of each step of the room with `more` in
/// it, `script` its script's `step`; None where the machine has no graphics adapter.
fn squares(more: &str, script: &str) -> Option<Vec<[u64; 2]>> {
    let project =
        "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"main.luau\"]\nmodels = [\"sphere\"]\n\
        [window]\nsize = [160, 90]\n[render]\nmaterials = { bent = { vertex = \"bent.wgsl\" } }\n";
    let bent = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    \
        return world + vec3<f32>(0.1 * sin(clock()), 0.0, 0.0);\n}\n";
    let stones = |cast: bool| {
        format!("kinds = [{{ model = \"box\", places = \"stones.places\", sway = 4, cast = {cast} }}]\n")
    };
    let files = [
        ("game.toml", project.to_owned()),
        ("scene.toml", format!("{ROOM}{more}")),
        ("main.luau", format!("state.n = 0\nfunction step()\n    state.n += 1\n    {script}\nend\n")),
        ("bent.wgsl", bent.to_owned()),
        ("stones.places", "-1 0.5 0\n-1.5 0.5 1\n".to_owned()),
        ("quiet.scatter.toml", stones(false)),
        ("stones.scatter.toml", stones(true)),
    ]
    .map(|(name, text)| (name.to_owned(), text));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let asks =
        [("game.step", json!({"steps": 1})), ("frame.capture", json!({})), ("profile.frame", json!({}))];
    let lines: Vec<String> = (0..STEPS)
        .flat_map(|_| &asks)
        .map(|(method, params)| {
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
        })
        .collect();
    let mut output = Vec::new();
    server.serve(lines.join("\n").as_bytes(), &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let frames = replies.chunks(asks.len()).map(|step| {
        if no_adapter("still_lamp", &step[1]["error"]["data"]["code"]) {
            return None;
        }
        assert!(step.iter().all(|reply| reply["error"].is_null()), "{more}: {step:?}");
        let counters = step[2]["result"]["counters"].as_array().unwrap();
        let count = |name: &str| {
            counters.iter().find(|c| c["name"] == name).map_or(0, |c| c["value"].as_u64().unwrap())
        };
        Some([count("shadow_squares_drawn"), count("shadow_squares_kept")])
    });
    frames.collect()
}

/// A ball that `Mesh.cast` says casts or not, with `more` in its `Mesh` and beside it.
fn mote(cast: bool, more: &str, beside: &str) -> String {
    format!(
        "[mote]\nTransform = {{ x = -1, y = 1, sx = 0.2, sy = 0.2, sz = 0.2 }}\nOpacity = {{}}\n\
         Mesh = {{ file = \"sphere\", cast = {cast}{more} }}\n{beside}\n"
    )
}

const MOVES: &str = "set(find(\"mote\"), \"Transform\", \"x\", -1 + 0.2 * math.sin(state.n * 0.1))";

#[test]
fn what_casts_no_shadow_has_no_still_light_s_map_drawn_again() {
    let hides = "set(find(\"mote\"), \"Opacity\", \"alpha\", state.n % 2)";
    let comes = "if state.n % 2 == 1 then state.e = spawn({ Transform = { y = 1 }, \
        Mesh = { file = \"sphere\", cast = false } }) else despawn(state.e) end";
    let specks = "[sparks]\nTransform = { x = -1, y = 1 }\nEmitter = { rate = 60, life = 1, speed = 1 }\n";
    let mark = "[mark]\nTransform = { x = -1, turn = { x = -90 } }\nDecal = { w = 1, h = 1, reach = 0.5 }\n";
    let turns = "set(find(\"mark\"), \"Transform\", \"x\", -1 + 0.01 * state.n)";
    let stones = "[stones]\nTransform = {}\nScatter = { file = \"quiet.scatter.toml\" }\n";
    for (what, more, script) in [
        ("a thing that moves", mote(false, "", ""), MOVES),
        ("one bent no one knows how far", mote(false, ", material = \"bent\"", ""), ""),
        ("a furred one", mote(false, "", "Fur = { length = 0.3 }"), MOVES),
        ("one that hides and shows", mote(false, "", ""), hides),
        ("one that comes and goes", String::new(), comes),
        ("a scatter's kind in the wind", stones.to_owned(), ""),
        ("specks", specks.to_owned(), ""),
        ("a mark", mark.to_owned(), turns),
    ] {
        let Some(frames) = squares(&more, script) else { return };
        // A coat grown is a mesh made, which draws every map again: by the last frames it is.
        let last = &frames[STEPS - 8..];
        assert!(last.iter().all(|frame| *frame == [0, SQUARES]), "{what}: {frames:?}");
    }
}

#[test]
fn what_casts_has_the_maps_it_meets_drawn_again_and_once_more_when_it_stops() {
    let stones = "[stones]\nTransform = {}\nScatter = { file = \"stones.scatter.toml\" }\n";
    for (what, more, script) in [
        ("a thing that moves", mote(true, "", ""), MOVES),
        ("one bent no one knows how far", mote(true, ", material = \"bent\"", ""), ""),
        ("a scatter's kind in the wind", stones.to_owned(), ""),
    ] {
        let Some(frames) = squares(&more, script) else { return };
        // A picture that first uses a pipeline is drawn twice and counts the second time.
        assert!(
            frames[STEPS - 8..].iter().all(|[drawn, kept]| *drawn > 0 && drawn + kept == SQUARES),
            "{what}: {frames:?}"
        );
    }
    // It stops at step 6, begins at 10, stops at 14 and so on. The first of them is the first use
    // of the pipeline that clears one square, so its picture too is drawn twice.
    let turns = "if state.n % 4 == 2 then set(find(\"mote\"), \"Mesh\", \"cast\", state.n % 8 == 2) end";
    let Some(frames) = squares(&mote(true, "", ""), turns) else { return };
    let again: Vec<usize> = (7..=STEPS).filter(|step| frames[step - 1][0] > 0).collect();
    assert_eq!(again, [10, 14, 18, 22], "with it as it begins, without it as it stops: {frames:?}");
}
