//! `fixtures/flinthud`: Flint's interface in TSX. Nothing it writes leaves the frame or
//! lies over another word, in each of its states, with the longest strings it can show
//! (a 4-digit score, 100%, 10:00, 999 hits), at 1280x720, 960x540, 4:3 and a phone held
//! upright, by the boxes the interface lays out.

mod common;

use std::fs;
use std::path::Path;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// The fixture with no script: the test writes `Round` itself.
fn bare() -> std::path::PathBuf {
    let from = fixtures().join("../flinthud");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("flinthud_boxes");
    let _ = fs::remove_dir_all(&to);
    for dir in ["", "ui", "fonts", "art"] {
        fs::create_dir_all(to.join(dir)).unwrap();
        for entry in fs::read_dir(from.join(dir)).unwrap().flatten() {
            if entry.path().is_file() {
                fs::copy(entry.path(), to.join(dir).join(entry.file_name())).unwrap();
            }
        }
    }
    let project = fs::read_to_string(to.join("game.toml")).unwrap();
    let project =
        project.replace("scripts = [\"main.luau\"]\n", "").replace("recording = \"run.toml\"\n", "");
    fs::write(to.join("game.toml"), project).unwrap();
    to.join("game.toml")
}

#[test]
fn every_word_of_every_state_fits_the_frame_and_lies_over_no_other() {
    let game = bare();
    let states: [(&str, &[(&str, Value)]); 6] = [
        ("title", &[]),
        ("play", &[("reloading", json!(0.0)), ("held", json!(false))]),
        ("play", &[("reloading", json!(0.6)), ("between", json!(1.0)), ("wave", json!(3))]),
        ("paused", &[]),
        ("over", &[("cleared", json!(true))]),
        ("over", &[("cleared", json!(false))]),
    ];
    for (width, height) in [(1280, 720), (960, 540), (960, 720), (540, 960)] {
        for (mode, more) in states {
            let mut session = Session::load(&game).unwrap();
            session.resize(width, height).unwrap();
            let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
            let longest: [(&str, Value); 12] = [
                ("mode", json!(mode)),
                ("score", json!(9999)),
                ("shots", json!(999)),
                ("hits", json!(999)),
                ("bonus", json!(9990)),
                ("clock", json!(599.5)),
                ("wave", json!(3)),
                ("waves", json!(3)),
                ("rounds", json!(10)),
                ("marker", json!(0.1)),
                ("best", json!(9999)),
                ("last", json!(100)),
            ];
            for (field, value) in longest.iter().cloned().chain(more.iter().cloned()) {
                call(
                    &mut server,
                    "world.set",
                    json!({"entity": "round", "component": "Round", "field": field, "value": value}),
                );
            }
            call(&mut server, "game.step", json!({"steps": 3}));
            let tree = call(&mut server, "ui.tree", json!({}));
            let frame = (540.0 * f64::from(width) / f64::from(height), 540.0);
            // What is drawn at all: shown, with words, and not faded out to nothing.
            let mut seen = |node: &Value| {
                let name = node["name"].as_str().unwrap_or_default().to_owned();
                let parts = call(&mut server, "world.get", json!({"entity": name}))["components"].clone();
                let alpha = |part: &str| parts[part]["alpha"].as_f64().unwrap_or(1.0);
                alpha("Opacity") * alpha("Inherit") > 0.01
            };
            let nodes: Vec<Value> = tree["nodes"].as_array().unwrap().clone();
            let words: Vec<(String, [f64; 4])> = nodes
                .iter()
                .filter(|node| {
                    node["shown"] == true && node["text"].as_str().is_some_and(|text| !text.trim().is_empty())
                })
                .filter(|node| seen(node))
                .map(|node| {
                    let (x, y, w, h) = (
                        node["x"].as_f64().unwrap(),
                        node["y"].as_f64().unwrap(),
                        node["w"].as_f64().unwrap(),
                        node["h"].as_f64().unwrap(),
                    );
                    (
                        node["text"].as_str().unwrap().to_owned(),
                        [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0],
                    )
                })
                .collect();
            assert!(words.len() > 2, "{mode} at {width}x{height}: {tree}");
            let at = format!("{mode} {more:?} at {width}x{height}");
            for (text, [left, bottom, right, top]) in &words {
                assert!(
                    *left >= -0.5 && *bottom >= -0.5 && *right <= frame.0 + 0.5 && *top <= frame.1 + 0.5,
                    "{at}: `{text}` leaves the frame: {left} {bottom} {right} {top}"
                );
            }
            for (a, (text_a, box_a)) in words.iter().enumerate() {
                for (text_b, box_b) in &words[a + 1..] {
                    let apart = box_a[2] <= box_b[0] + 0.5
                        || box_b[2] <= box_a[0] + 0.5
                        || box_a[3] <= box_b[1] + 0.5
                        || box_b[3] <= box_a[1] + 0.5;
                    assert!(apart, "{at}: `{text_a}` {box_a:?} lies over `{text_b}` {box_b:?}");
                }
            }
        }
    }
}
