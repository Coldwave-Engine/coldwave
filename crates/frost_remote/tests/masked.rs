//! What a `Mask` hides is not there to a tool either: `frame.at`, `blame.pixel` and
//! `frame.in` find a thing under a mask only where the mask shows it, by the rule the
//! device cuts by (the mask's picture, times its colour, at half its alpha or more), and
//! a thing under a mask in a mask only where both show it (`fixtures/masks`).

mod common;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn server() -> Server {
    let game = common::fixtures().join("../masks/game.toml");
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// The names of what is drawn at the pixel of the 320 by 180 frame whose middle is the
/// world's point `(x, y)`, y up, the one in front first.
fn at(server: &mut Server, method: &str, (x, y): (f32, f32)) -> Vec<String> {
    let pixel = json!({"x": (x - 0.5) as u32, "y": (179.5 - y) as u32});
    let hits = ask(server, method, pixel)["hits"].clone();
    hits.as_array().unwrap().iter().map(|hit| hit["name"].as_str().unwrap_or_default().to_owned()).collect()
}

#[test]
fn a_masked_thing_is_found_only_where_its_masks_show_it() {
    let mut server = server();
    // blame.pixel names who made and placed what it finds: it keeps who writes, from a load.
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.reset", json!({}));
    for method in ["frame.at", "blame.pixel"] {
        // Above the round window, where its picture is clear: the sky it holds reaches
        // there, and is not drawn there.
        assert_eq!(at(&mut server, method, (80.5, 155.5)), Vec::<String>::new(), "{method}");
        // In the window and outside the pane, a mask in it: the sky, and not the band
        // under the pane, which reaches here too.
        let seen = at(&mut server, method, (100.5, 91.5));
        assert!(seen.contains(&"sky".to_owned()) && !seen.contains(&"band".to_owned()), "{method}: {seen:?}");
        // In both: the band, in front.
        assert_eq!(
            at(&mut server, method, (68.5, 91.5)).first().map(String::as_str),
            Some("band"),
            "{method}"
        );
    }
    // A box: what is under a mask is in it only where the mask's box is too.
    let inside = ask(&mut server, "frame.in", json!({"x": 70, "y": 0, "w": 20, "h": 10}))["hits"].clone();
    let names: Vec<&str> = inside.as_array().unwrap().iter().filter_map(|hit| hit["name"].as_str()).collect();
    assert!(!names.contains(&"sky"), "the top of the frame, above the window: {names:?}");
}
