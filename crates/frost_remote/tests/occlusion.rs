//! Ambient occlusion: `[render] ao` adds its passes to the graph a game runs, and the CPU
//! twin of the lit colour says that it does not follow it.
mod common;
use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use std::path::Path;

fn game(render: &str) -> Server {
    let project = format!("space = '3d'\nscene = 'scene.toml'\n[window]\nsize = [64,64]\n{render}");
    let scene = r#"
[eye]
Transform = { z = 5 }
Camera = {}
[wall]
Transform = { sx = 8, sy = 8, sz = 0.1 }
Mesh = { file = "box" }
[air]
Light = { kind = "ambient", energy = 0.5 }
"#;
    Server::new(
        Session::from_files(
            Path::new("game.toml"),
            vec![
                ("game.toml".into(), project.into_bytes()),
                ("scene.toml".into(), scene.as_bytes().to_vec()),
            ],
        )
        .unwrap(),
        Dialect::Protocol,
        Trust::Write,
    )
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let answer =
        send(server, &json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params}).to_string());
    assert!(answer["error"].is_null(), "{answer}");
    answer["result"].clone()
}

fn names(graph: &Value) -> Vec<&str> {
    graph["passes"].as_array().unwrap().iter().map(|pass| pass["name"].as_str().unwrap()).collect()
}

#[test]
fn a_game_that_asks_for_it_gains_its_passes_and_the_twin_names_it_unread() {
    for on in [false, true] {
        let mut server = game(if on { "[render]\nao = { radius = 0.75, strength = 0.5 }\n" } else { "" });
        let frame = ask(&mut server, "frame.at", json!({"x":32, "y":32}));
        let unread = frame["drawn"]["unread"].as_array().unwrap();
        let named = unread.iter().any(|said| said.as_str().unwrap().contains("ambient occlusion"));
        assert_eq!(named, on, "{frame}");
        let graph = ask(&mut server, "render.passes", json!({}));
        if !on {
            assert_eq!(names(&graph), ["meshes", "layers"]);
            continue;
        }
        assert_eq!(names(&graph), ["ao_seen", "ao_occlude", "ao_soften", "meshes", "layers"]);
        let passes = &graph["passes"];
        assert_eq!(passes[0]["draws"], "distance");
        assert_eq!(
            (&passes[1]["effect"], &passes[1]["threshold"], &passes[1]["strength"]),
            (&json!("ao"), &json!(0.75), &json!(0.5))
        );
        assert_eq!(passes[2]["effect"], "ao_blur");
        assert!(graph["pipelines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|pipeline| pipeline["draws"] == "distance"));
    }
}

#[test]
fn ambient_occlusion_goes_before_a_game_s_own_meshes_pass_with_a_bloom_or_in_float_light() {
    let mut bloomed = game("[render]\nao = {}\nbloom = {}\n");
    let graph = ask(&mut bloomed, "render.passes", json!({}));
    assert_eq!(&names(&graph)[..4], ["ao_seen", "ao_occlude", "ao_soften", "meshes"]);
    let mut float = game(
        r#"[render]
ao = {}
targets = { light = { format = "rgba16f" }, depth = { format = "depth" } }
passes = [
 { name = "world", draw = "meshes", into = "light", depth = "depth" },
 { name = "present", effect = "aces", read = ["light"] },
 { name = "ui", draw = "layers" },
]
"#,
    );
    let graph = ask(&mut float, "render.passes", json!({}));
    assert_eq!(names(&graph), ["ao_seen", "ao_occlude", "ao_soften", "world", "present", "ui"]);
}
