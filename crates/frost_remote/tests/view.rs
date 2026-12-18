//! A picture of more of the world than the game's camera shows (`frame.capture {view}`),
//! and picking in it.

mod common;

use common::{decode, no_adapter, send, served, unbase64};
use frost_remote::{Dialect, Server, Trust};
use serde_json::{json, Value};

fn game() -> Server {
    served(Dialect::Protocol, Trust::Trusted)
}

/// Calls a command and returns its result, failing the test on an error reply.
fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn a_view_draws_more_of_the_world_than_the_camera_with_the_interface_on_the_camera_s_rectangle() {
    let mut server = game();
    // A camera that looks closer, at twice the size, than the frame: it sees the world
    // from 240 to 720 across and 135 to 405 up.
    let spawn = |components: Value| json!({"components": components});
    call(
        &mut server,
        "world.spawn",
        spawn(json!({"Transform": {"x": 480, "y": 270}, "Camera": {"zoom": 2}})),
    );
    // A thing in the world the camera does not see, and one on the screen.
    let rect = |color: u32| json!({"w": 10, "h": 10, "color": color, "layer": 9});
    call(
        &mut server,
        "world.spawn",
        spawn(json!({"Transform": {"x": 100, "y": 100}, "Rect": rect(0x00ff00)})),
    );
    call(
        &mut server,
        "world.spawn",
        spawn(json!({"Transform": {"x": 100, "y": 100}, "Rect": rect(0x0000ff), "Screen": {}})),
    );
    // And one the camera draws, at the world's 300, 300.
    call(
        &mut server,
        "world.spawn",
        spawn(json!({"Transform": {"x": 300, "y": 300}, "Rect": rect(0xff0000)})),
    );
    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    let reply = send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture"}).to_string());
    if reply.get("error").is_some()
        && no_adapter("a_view_draws_more_of_the_world", &reply["error"]["data"]["code"])
    {
        return;
    }
    let camera = reply["result"].clone();
    assert_eq!(camera["view"], json!({"left": 240.0, "bottom": 135.0, "right": 720.0, "top": 405.0}));
    let (_, _, seen) = decode(&unbase64(camera["png"].as_str().unwrap()));
    let green = |rgba: &[u8]| rgba.chunks(4).any(|pixel| pixel == [0, 0xff, 0, 255]);
    assert!(!green(&seen), "the camera does not see the thing at 100, 100");

    // The world from 0 to 960 and 0 to 540: four times the camera's, at its 2 pixels a unit.
    let view = json!({"left": 0, "bottom": 0, "right": 960, "top": 540});
    let wide = call(&mut server, "frame.capture", json!({"view": view}));
    assert_eq!((&wide["width"], &wide["height"]), (&json!(1920), &json!(1080)), "{}", wide["view"]);
    assert_eq!(wide["view"], json!({"left": 0.0, "bottom": 0.0, "right": 960.0, "top": 540.0}));
    assert_eq!(
        (&wide["view_size"], &camera["view_size"]),
        (&json!({"width": 1920, "height": 1080}), &Value::Null)
    );
    let (width, height, rgba) = decode(&unbase64(wide["png"].as_str().unwrap()));
    assert_eq!((width, height), (1920, 1080));
    // Rows from the top, as frame.at counts them.
    let pixel = |x: usize, y: usize| rgba[(y * 1920 + x) * 4..][..4].to_vec();
    // The world's thing at 100, 100 is 10 units, 20 pixels, wide: its middle at 200, 880.
    assert_eq!(pixel(200, 880), [0, 0xff, 0, 255], "the view shows what the camera does not");
    assert_eq!(pixel(208, 880), [0, 0xff, 0, 255], "at the camera's zoom");
    // The interface is on the camera's rectangle, which starts at 480, 270 from the top:
    // its thing at the frame's 100, 100 is at 580, 710, as wide as in the frame.
    assert_eq!(pixel(580, 709), [0, 0, 0xff, 255], "on the camera's rectangle");
    assert_ne!(pixel(588, 709), [0, 0, 0xff, 255], "never stretched over the view");
    // Picking counts the same picture's pixels.
    let hits = call(&mut server, "frame.at", json!({"x": 200, "y": 880, "view": view}))["hits"].clone();
    assert_eq!(hits[0]["box"], json!({"x": 190.0, "y": 870.0, "w": 20.0, "h": 20.0}), "{hits}");
    let boxed = call(&mut server, "frame.in", json!({"x": 180, "y": 860, "w": 40, "h": 40, "view": view}));
    assert_eq!(boxed["hits"][0]["entity"], hits[0]["entity"], "{boxed}");

    // Narrower than the camera, zoomed in: the thing at the world's 300, 300.
    let near = json!({"left": 290, "bottom": 290, "right": 310, "top": 310});
    let close = call(&mut server, "frame.capture", json!({"view": near}));
    assert_eq!(close["view_size"], json!({"width": 40, "height": 40}), "20 units at 2 pixels each");
    let (_, _, rgba) = decode(&unbase64(close["png"].as_str().unwrap()));
    let red = [0xff, 0, 0, 255];
    let at = |x: usize, y: usize| rgba[(y * 40 + x) * 4..][..4].to_vec();
    // The thing is 10 units, 20 pixels, wide in the middle of the 40: from 10 to 30.
    assert_eq!((at(10, 10), at(29, 29), at(20, 20)), (red.to_vec(), red.to_vec(), red.to_vec()));
    assert!(
        at(9, 20) != red && at(30, 20) != red && at(20, 9) != red && at(20, 30) != red,
        "exact at its edges"
    );
    let picked = call(&mut server, "frame.at", json!({"x": 20, "y": 20, "view": near}))["hits"].clone();
    assert_eq!(picked[0]["box"], json!({"x": 10.0, "y": 10.0, "w": 20.0, "h": 20.0}), "{picked}");
    // A view far past 4096 pixels is drawn smaller, the same each way, and says so.
    let far = json!({"left": -10000, "bottom": -5000, "right": 10000, "top": 5000});
    let small = call(&mut server, "frame.capture", json!({"view": far, "width": 64}));
    assert_eq!(small["view_size"], json!({"width": 4096, "height": 2048}));
    assert_eq!((&small["width"], &small["height"]), (&json!(64), &json!(32)));

    // Nothing in the game changed, and the camera's picture is as it was, to the byte.
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before);
    assert_eq!(call(&mut server, "frame.capture", json!({}))["png"], camera["png"]);

    // What a view cannot be.
    let mut refused = |params: Value| {
        let reply = send(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": params}).to_string(),
        );
        (
            reply["error"]["data"]["code"].clone(),
            reply["error"]["message"].as_str().unwrap_or_default().to_owned(),
        )
    };
    let (code, said) = refused(json!({"view": {"left": 5, "bottom": 0, "right": 5, "top": 1}}));
    assert!(code == "E0413" && said.contains("\"view\" has no room"), "{said}");
    let (code, said) = refused(json!({"view": {"eye": [0, 0, 5], "target": [0, 0, 0], "fov": 60}}));
    assert!(code == "E0449" && said.contains("is not drawn from a view"), "{said}");
    let (code, _) = refused(json!({"view": view, "overlay": "physics"}));
    assert_eq!(code, "E0413");
}
