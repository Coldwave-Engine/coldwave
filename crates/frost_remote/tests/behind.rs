//! `frame.capture {behind}` answers the picture of the capture before, made while the game
//! stepped, and `frame.capture {unless}` no PNG for a picture the client holds; and
//! `game.step {checksum: false}` leaves the checksum out. Each changes when and whether
//! something is sent, never a pixel or the game.

mod common;

use common::{no_adapter, send, served};
use frost_remote::{Dialect, Server, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

/// `method`'s answer, which is not an error.
fn answer(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = ask(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// A server whose game can be drawn, or none on a machine with no graphics adapter.
fn drawing(test: &str) -> Option<Server> {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let first = ask(&mut server, "frame.capture", json!({}));
    let none = first.get("error").is_some() && no_adapter(test, &first["error"]["data"]["code"]);
    (!none).then_some(server)
}

#[test]
fn a_capture_behind_answers_the_picture_of_the_capture_before() {
    let Some(mut server) = drawing("a_capture_behind") else { return };
    // The pictures of four steps as a capture that waits gives them, with what it says.
    let moved =
        |step: u64| json!({"entity": "player", "component": "Transform", "field": "x", "value": 100 * step});
    let mut plain = Vec::new();
    for step in 1..=4 {
        answer(&mut server, "world.set", moved(step));
        assert_eq!(answer(&mut server, "game.step", json!({}))["step"], step);
        plain.push(answer(&mut server, "frame.capture", json!({"fast": true})));
    }
    assert_ne!(plain[0]["png"], plain[1]["png"], "the steps differ in their pictures");
    // The same four played again: each capture behind answers the one before it.
    answer(&mut server, "game.reset", json!({}));
    let mut behind = Vec::new();
    for step in 1..=4 {
        answer(&mut server, "world.set", moved(step));
        answer(&mut server, "game.step", json!({}));
        behind.push(answer(
            &mut server,
            "frame.capture",
            json!({"fast": true, "behind": true, "times": true}),
        ));
    }
    // The first has none before it and answers its own, waited for; the second answers it again.
    for (at, shows, late) in [(0, 1, false), (1, 1, true), (2, 2, true), (3, 3, true)] {
        let (got, same) = (&behind[at], &plain[shows - 1]);
        assert_eq!(got["step"], shows, "capture {at}");
        assert_eq!(got["behind"], at as u64 + 1 - shows as u64, "capture {at}");
        assert_eq!(got["late"], late, "capture {at}");
        for part in ["png", "width", "height", "view", "view_size"] {
            assert_eq!(got[part], same[part], "capture {at}: {part} is step {shows}'s");
        }
        let took = &got["took"];
        assert_eq!((&took["encode"], &took["text"]), (&json!(0.0), &json!(0.0)), "{took}");
        assert!(took["aside"]["encode"].as_f64().is_some_and(|ms| ms > 0.0), "{took}");
    }
    // A capture that waits answers the game as it stands, and lets the waiting one go:
    // the next behind answers its own.
    assert_eq!(answer(&mut server, "frame.capture", json!({"fast": true}))["png"], plain[3]["png"]);
    let own = answer(&mut server, "frame.capture", json!({"fast": true, "behind": true}));
    assert_eq!((&own["step"], &own["late"], &own["png"]), (&json!(4), &json!(false), &plain[3]["png"]));
    // A game wound back shows nothing from ahead: its own picture, of the step it is at.
    answer(&mut server, "game.reset", json!({}));
    let back = answer(&mut server, "frame.capture", json!({"fast": true, "behind": true}));
    assert_eq!((&back["step"], &back["late"]), (&json!(0), &json!(false)));
    // Made another way (shrunk), the one waiting is not this one's: its own again.
    answer(&mut server, "game.step", json!({}));
    let small = answer(&mut server, "frame.capture", json!({"fast": true, "behind": true, "width": 100}));
    assert_eq!((&small["step"], &small["late"], &small["width"]), (&json!(1), &json!(false), &json!(100)));
    // Nothing of it is the game's: the checksum is the one the same steps give without.
    let after = answer(&mut server, "game.info", json!({}))["checksum"].clone();
    let mut other = served(Dialect::Protocol, Trust::Trusted);
    assert_eq!(answer(&mut other, "game.step", json!({}))["checksum"], after);
}

#[test]
fn a_capture_behind_is_of_the_game_s_own_frame_and_nothing_else() {
    let Some(mut server) = drawing("a_capture_behind_is_of_the_frame") else { return };
    for (other, value) in [
        ("overlay", json!("physics")),
        ("view", json!({"left": 0, "bottom": 0, "right": 10, "top": 10})),
        ("target", json!("frame")),
        ("step", json!(0)),
    ] {
        let refused = ask(&mut server, "frame.capture", json!({"behind": true, other: value}));
        let said = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(said.contains("\"behind\"") && said.contains(&format!("\"{other}\"")), "{other}: {refused}");
    }
    let wrong = ask(&mut server, "frame.capture", json!({"behind": 1}));
    assert!(wrong["error"].to_string().contains("true or false"), "{wrong}");
    // And without it the answer has none of its fields.
    let plain = answer(&mut server, "frame.capture", json!({}));
    for field in ["step", "behind", "late", "id", "same"] {
        assert!(plain.get(field).is_none(), "{field} is said only when asked");
    }
}

#[test]
fn a_picture_the_client_holds_is_not_sent_again() {
    let Some(mut server) = drawing("a_picture_the_client_holds") else { return };
    let plain = answer(&mut server, "frame.capture", json!({}));
    let first = answer(&mut server, "frame.capture", json!({"unless": ""}));
    let id = first["id"].as_str().unwrap().to_owned();
    assert_eq!((id.len(), &first["same"], &first["png"]), (16, &json!(false), &plain["png"]));
    // The same picture: no PNG, and everything else as it was.
    for behind in [false, true, true] {
        let held = answer(&mut server, "frame.capture", json!({"unless": id, "behind": behind}));
        assert_eq!((&held["id"], &held["same"], &held["png"]), (&json!(id), &json!(true), &Value::Null));
        assert_eq!((&held["width"], &held["view"]), (&plain["width"], &plain["view"]));
    }
    // Another picture: its PNG and its own name; and a size is part of a name.
    let moved = json!({"entity": "player", "component": "Transform", "field": "x", "value": 800});
    answer(&mut server, "world.set", moved);
    let other = answer(&mut server, "frame.capture", json!({"unless": id}));
    assert_eq!(other["same"], false);
    assert!(other["png"].is_string() && other["id"] != json!(id), "{}", other["id"]);
    let small = answer(&mut server, "frame.capture", json!({"unless": other["id"], "width": 100}));
    assert_eq!(small["same"], false);
    let wrong = ask(&mut server, "frame.capture", json!({"unless": 7}));
    assert!(wrong["error"].to_string().contains("\\\"unless\\\" must be a string"), "{wrong}");
}

#[test]
fn a_step_may_leave_its_checksum_out() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let mut other = served(Dialect::Protocol, Trust::Trusted);
    let quiet = answer(&mut server, "game.step", json!({"steps": 3, "checksum": false}));
    assert_eq!(
        (&quiet["step"], &quiet["checksum"], &quiet["reached"]),
        (&json!(3), &Value::Null, &json!(false))
    );
    let said = answer(&mut other, "game.step", json!({"steps": 3, "checksum": true}));
    assert_eq!(said["checksum"].as_str().map(str::len), Some(16));
    // The game is the same one: the next step says the checksum it always would.
    let next = answer(&mut server, "game.step", json!({}));
    assert_eq!(next["checksum"], answer(&mut other, "game.step", json!({}))["checksum"]);
    let wrong = ask(&mut server, "game.step", json!({"checksum": "no"}));
    assert!(wrong["error"].to_string().contains("true or false"), "{wrong}");
}
