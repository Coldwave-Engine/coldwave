//! HDR uses the existing graph and Pass controls; CPU explanations explicitly limit scope.
mod common;
use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use std::path::Path;

fn game(hdr: bool) -> Server {
    let project = format!(
        "space = '3d'\nscene = 'scene.toml'\n[window]\nsize = [64,64]\n{}",
        if hdr {
            r#"
[render]
targets = { light = { format = "rgba16f" }, depth = { format = "depth" } }
passes = [
 { name = "world", draw = "meshes", into = "light", depth = "depth" },
 { name = "present", effect = "aces", read = ["light"], strength = 1.45 },
 { name = "ui", draw = "layers" },
]
"#
        } else {
            ""
        }
    );
    let scene = r#"
[eye]
Transform = { z = 5 }
Camera = {}
[wall]
Transform = { sx = 8, sy = 8, sz = 0.1 }
Mesh = { file = "box" }
Emission = { color = 0xff8040, strength = 4 }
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
#[test]
fn aces_is_named_unread_without_claiming_the_legacy_pixel_is_presented() {
    for hdr in [false, true] {
        let mut server = game(hdr);
        let frame = ask(&mut server, "frame.at", json!({"x":32, "y":32}));
        let unread = frame["drawn"]["unread"].as_array().unwrap();
        assert_eq!(unread.iter().any(|s| s.as_str().unwrap().contains("ACES presentation")), hdr, "{frame}");
        let graph = ask(&mut server, "render.passes", json!({}));
        assert_eq!(graph["passes"].as_array().unwrap().len(), if hdr { 3 } else { 2 });
        if hdr {
            assert_eq!(graph["passes"][1]["effect"], "aces");
        }
    }
}
