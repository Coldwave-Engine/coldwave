//! `[render] bloom = { threshold, strength }`: what glows is softened and added back over
//! the picture, in the graph the engine makes (2D and 3D) with nothing else written. A
//! game that writes its own passes says where its bloom goes in them, and is refused the
//! line in words.

mod common;

use std::path::Path;

use common::{decode, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn served(project: &str, scene: &str) -> Server {
    let files =
        [("game.toml", project), ("s.toml", scene)].map(|(name, text)| (name.to_owned(), text.to_owned()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn names(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|pass| pass["name"].as_str().unwrap().to_owned()).collect()
}

/// A white square on a dark frame of 64 by 36.
const SQUARE: &str = "[box]\nTransform = { x = 32, y = 18 }\nRect = { w = 8, h = 8, color = 0xffffff }\n";

fn flat(render: &str) -> String {
    format!("scene = \"s.toml\"\n\n[window]\nsize = [64, 36]\nbackground = 0x101010\n{render}")
}

/// The picture's pixel at x, y from the top left, as red, green and blue; None on a
/// machine with no graphics adapter.
fn pixel(server: &mut Server, test: &str, x: usize, y: usize) -> Option<[u8; 3]> {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let shot = send(server, &request.to_string());
    if !shot["error"].is_null() && no_adapter(test, &shot["error"]["data"]["code"]) {
        return None;
    }
    let (width, _, rgba) = decode(&unbase64(shot["result"]["png"].as_str().unwrap()));
    let at = (y * width as usize + x) * 4;
    Some([rgba[at], rgba[at + 1], rgba[at + 2]])
}

#[test]
fn one_line_adds_a_bloom_to_the_graph_the_engine_makes_in_2d() {
    let mut plain = served(&flat(""), SQUARE);
    let mut bloomed = served(&flat("\n[render]\nbloom = {}\n"), SQUARE);
    let graph = ask(&mut bloomed, "render.passes", json!({}));
    assert_eq!(names(&graph["passes"]), ["layers", "bright", "soften", "bloom"]);
    let bloom = &graph["passes"][3];
    assert_eq!((&bloom["effect"], &bloom["into"]), (&json!("add"), &json!("frame")));
    assert_eq!(names(&ask(&mut plain, "render.passes", json!({}))["passes"]), ["layers"]);
    // Two pixels right of the square's edge: dark as the frame without it, lit with it.
    let test = "one_line_adds_a_bloom_to_the_graph_the_engine_makes_in_2d";
    let (Some(before), Some(after)) = (pixel(&mut plain, test, 38, 18), pixel(&mut bloomed, test, 38, 18))
    else {
        return;
    };
    assert_eq!(before, [0x10, 0x10, 0x10], "no bloom: the frame's own colour");
    assert!(after[0] > 0x18, "the white square glows past its edge: {after:?}");
}

#[test]
fn in_3d_the_meshes_bloom_and_the_layers_over_them_do_not() {
    let project =
        "space = \"3d\"\nscene = \"s.toml\"\n\n[render]\nbloom = { threshold = 0.9, strength = 2 }\n";
    let mut server = served(project, "[eye]\nTransform = { z = 5 }\nCamera = {}\n\n[sky]\nSky = {}\n");
    let graph = ask(&mut server, "render.passes", json!({}));
    assert_eq!(names(&graph["passes"]), ["sky", "meshes", "bright", "soften", "bloom", "layers"]);
    let numbers =
        |at: usize| (graph["passes"][at]["threshold"].clone(), graph["passes"][at]["strength"].clone());
    assert!((numbers(2).0.as_f64().unwrap() - 0.9).abs() < 1e-6, "{graph}");
    assert_eq!(numbers(4).1, json!(2.0));
}

#[test]
fn a_game_s_own_passes_and_the_bloom_line_both_are_refused_in_words() {
    let project = flat("\n[render]\nbloom = {}\npasses = [{ name = \"world\", draw = \"layers\" }]\n");
    let files = [("game.toml", project.as_str()), ("s.toml", SQUARE)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let refused = Session::from_files(Path::new("game.toml"), files).err().expect("both are refused");
    let said = refused.to_string();
    assert!(said.contains("render.bloom"), "{said}");
    assert!(said.contains("own passes"), "{said}");
    let wrong = flat("\n[render]\nbloom = { threshold = 2 }\n");
    let files = [("game.toml", wrong.as_str()), ("s.toml", SQUARE)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    assert!(Session::from_files(Path::new("game.toml"), files).is_err(), "a threshold is 0 to 1");
}
