//! `frame.capture {fast: true}` trades the size of the PNG for the time it takes to write,
//! and nothing else: the pixels are the ones the default capture gives.

mod common;

use common::{decode, no_adapter, send, served, unbase64};
use frost_remote::{Dialect, Server, Trust};
use serde_json::{json, Value};

/// The picture `frame.capture` answers with `params`, as its PNG file.
fn png(server: &mut Server, params: Value) -> Option<Vec<u8>> {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": params});
    let reply = send(server, &request.to_string());
    if reply.get("error").is_some()
        && no_adapter("a_fast_capture_is_the_same_pixels", &reply["error"]["data"]["code"])
    {
        return None;
    }
    assert!(reply.get("error").is_none(), "{reply}");
    Some(unbase64(reply["result"]["png"].as_str().unwrap()))
}

#[test]
fn a_fast_capture_is_the_same_pixels() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    // Two frames: as the scene starts, and with the player moved and the picture shrunk.
    let moved = json!({"entity": "player", "component": "Transform", "field": "x", "value": 800});
    for (frame, shrunk) in [(0, json!({})), (1, json!({"width": 480}))] {
        if frame == 1 {
            let line = json!({"jsonrpc": "2.0", "id": 2, "method": "world.set", "params": moved});
            assert!(send(&mut server, &line.to_string()).get("error").is_none());
        }
        let Some(small) = png(&mut server, shrunk.clone()) else { return };
        let mut fast = shrunk.clone();
        fast["fast"] = json!(true);
        let quick = png(&mut server, fast).unwrap();
        assert_eq!(decode(&quick), decode(&small), "frame {frame}: the pixels are the same");
        // This game has few colours: the default writes a palette, the fast one does not.
        assert_eq!((small[25], quick[25]), (3, 6), "frame {frame}: palette, then RGBA");
        assert_eq!(png(&mut server, shrunk).unwrap(), small, "frame {frame}: the default is unchanged");
    }
    let wrong = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 3, "method": "frame.capture", "params": {"fast": "yes"}}).to_string(),
    );
    assert!(wrong["error"].to_string().contains("true or false"), "{wrong}");
}

#[test]
fn a_capture_says_what_it_took_only_when_asked() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let ask = |server: &mut Server, params: Value| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": params});
        send(server, &request.to_string())
    };
    let plain = ask(&mut server, json!({}));
    if plain.get("error").is_some()
        && no_adapter("a_capture_says_what_it_took", &plain["error"]["data"]["code"])
    {
        return;
    }
    assert!(plain["result"].get("took").is_none(), "unchanged without times: {}", plain["result"]["width"]);
    for params in [json!({"times": true}), json!({"times": true, "fast": true, "width": 480})] {
        let timed = ask(&mut server, params.clone());
        let took = &timed["result"]["took"];
        for part in ["draw", "read", "encode", "text"] {
            assert!(took[part].as_f64().is_some_and(|ms| ms >= 0.0), "{params}: {part} in {took}");
        }
        assert!(took["encode"].as_f64().unwrap() > 0.0, "{params}: {took}");
    }
    let wrong = ask(&mut server, json!({"times": 1}));
    assert!(wrong["error"].to_string().contains("true or false"), "{wrong}");
}
