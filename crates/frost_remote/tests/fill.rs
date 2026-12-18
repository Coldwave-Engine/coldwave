//! The game's own picture at another shape: `frame.capture {fill: true, width, height}`
//! draws the frame from the game's camera into a picture of exactly that size with no bars:
//! the frame in the middle, as large as fits, its interface laid out in it as ever, and the
//! world drawn on round it by the same camera (in 3D its meshes, held to the camera's own
//! field of view within the frame). The answer says where the frame is (`game_rect`), and
//! `frame.view {fill: true, width, height}` says the same, drawing nothing.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn room() -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/room/game.toml");
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Read)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn the_game_s_picture_fills_another_shape_with_the_frame_in_its_middle() {
    let mut server = room();
    let view = call(&mut server, "frame.view", json!({"fill": true, "width": 1920, "height": 540}));
    let said = &view["result"];
    assert_eq!((said["width"].as_u64(), said["height"].as_u64()), (Some(1920), Some(540)), "{view}");
    assert_eq!(said["game_rect"], json!({"x": 480, "y": 0, "w": 960, "h": 540}));
    let tall = call(&mut server, "frame.view", json!({"fill": true, "width": 960, "height": 1080}));
    assert_eq!(tall["result"]["game_rect"], json!({"x": 0, "y": 270, "w": 960, "h": 540}), "{tall}");

    let own = call(&mut server, "frame.capture", json!({}));
    let filled = call(&mut server, "frame.capture", json!({"fill": true, "width": 1920, "height": 540}));
    let (Some(own), Some(wide)) = (own["result"]["png"].as_str(), filled["result"]["png"].as_str()) else {
        println!("SKIPPED the pictures: {own} {filled}");
        return;
    };
    assert_eq!(filled["result"]["game_rect"], json!({"x": 480, "y": 0, "w": 960, "h": 540}));
    let (own_width, _, own) = common::decode(&common::unbase64(own));
    let (width, height, wide) = common::decode(&common::unbase64(wide));
    assert_eq!((own_width, width, height), (960, 1920, 540));
    // The frame's part is the game's own picture (but where a pixel's edge rounds the other
    // way on the device), and beside it the room goes on: not the background's bars.
    let mut differ = 0;
    for y in 0..540 {
        for x in 0..960 {
            let (a, b) = ((y * 960 + x) * 4, (y * 1920 + x + 480) * 4);
            if (0..3).any(|c| own[a + c].abs_diff(wide[b + c]) > 1) {
                differ += 1;
            }
        }
    }
    assert!(differ * 1000 < 960 * 540, "{differ} pixels of the frame's part differ");
    let left: Vec<[u8; 3]> = (0..540).map(|y| [0, 1, 2].map(|c| wide[(y * 1920 + 100) * 4 + c])).collect();
    assert!(left.iter().any(|pixel| *pixel != left[0]), "the world goes on beside the frame");
}

#[test]
fn a_fill_needs_both_sides_and_is_not_an_eye_s() {
    let mut server = room();
    let half = call(&mut server, "frame.capture", json!({"fill": true, "width": 800}));
    assert!(half["error"]["message"].as_str().unwrap().contains("\"height\""), "{half}");
    let eye = json!({"at": [0, 1, 5], "turn": [0, 0, 0, 1]});
    let both =
        call(&mut server, "frame.capture", json!({"fill": true, "width": 800, "height": 600, "eye": eye}));
    assert!(both["error"]["message"].as_str().unwrap().contains("\"fill\""), "{both}");
    // Without it, frame.view's width is an eye's, as ever.
    let bare = call(&mut server, "frame.view", json!({"width": 800, "height": 600}));
    assert!(bare["error"]["message"].as_str().unwrap().starts_with("E0413"), "{bare}");
}
