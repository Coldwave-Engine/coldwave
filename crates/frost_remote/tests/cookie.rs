//! Cookie loading, live changes and partial pixel explanations; GPU tests never keep shots.
mod common;
use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use std::path::Path;

fn files(cookie: &str, pixels: &[u8]) -> Vec<(String, Vec<u8>)> {
    let scene = format!(
        r#"
[eye]
Transform = {{ z = 5 }}
Camera = {{}}
[wall]
Transform = {{ sx = 8, sy = 8, sz = 0.1 }}
Mesh = {{ file = "box" }}
[torch]
Transform = {{ z = 3 }}
Light = {{ kind = "spot", shadows = true, range = 20, energy = 1, cookie = "{cookie}" }}
"#
    );
    vec![
        (
            "game.toml".into(),
            b"space = '3d'\nscene = 'scene.toml'\n[window]\nsize = [64,64]\nbackground = 0\n".to_vec(),
        ),
        ("scene.toml".into(), scene.into_bytes()),
        ("cookie.png".into(), frost_assets::image::encode(2, 2, pixels)),
    ]
}
fn game(cookie: &str, pixels: &[u8]) -> Server {
    Server::new(
        Session::from_files(Path::new("game.toml"), files(cookie, pixels)).unwrap(),
        Dialect::Protocol,
        Trust::Read,
    )
}
fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc":"2.0", "id":1, "method":method, "params":params}).to_string())
}
#[test]
fn a_scene_cookie_loads_as_a_picture_and_is_named_unread() {
    let mut server = game("cookie.png", &[255; 16]);
    let answer = ask(&mut server, "frame.at", json!({"x":32,"y":32}));
    let unread = answer["result"]["drawn"]["unread"].as_array().unwrap_or_else(|| panic!("{answer}"));
    assert!(unread.iter().any(|s| s.as_str().unwrap().contains("spot cookie")), "{answer}");
    let bad = Session::from_files(Path::new("game.toml"), files("missing.png", &[255; 16]))
        .err()
        .expect("missing cookie is refused");
    assert!(bad.to_string().contains("E0401"), "{bad}");
}
#[test]
fn white_cookie_preserves_pixels_and_black_or_transparent_cookie_blocks_only_the_spot() {
    let capture = |server: &mut Server| {
        let answer = ask(server, "frame.capture", json!({}));
        if answer["error"]["message"].as_str().is_some_and(|s| s.starts_with("E0201")) {
            return None;
        }
        Some(decode(&unbase64(answer["result"]["png"].as_str().unwrap_or_else(|| panic!("{answer}")))).2)
    };
    let Some(off) = capture(&mut game("", &[255; 16])) else {
        println!("SKIPPED: no graphics adapter");
        return;
    };
    let white = capture(&mut game("cookie.png", &[255; 16])).unwrap();
    assert_eq!(off, white);
    assert!(white.as_chunks::<4>().0.iter().any(|p| p[0] > 10));
    let quadrants = [[255, 64, 0, 255], [0, 64, 255, 255], [0, 64, 255, 255], [0, 64, 255, 255]].concat();
    let patterned = capture(&mut game("cookie.png", &quadrants)).unwrap();
    let at = |x: usize, y: usize| &patterned[(y * 64 + x) * 4..][..3];
    assert!(at(24, 24)[0] > at(24, 24)[2], "top left stays warm");
    assert!(at(40, 24)[2] > at(40, 24)[0], "top right stays blue");
    assert!(at(24, 40)[2] > at(24, 40)[0], "bottom left stays blue");
    for pixel in [[0, 0, 0, 255], [255, 255, 255, 0]] {
        let dark = capture(&mut game("cookie.png", &pixel.repeat(4))).unwrap();
        assert!(dark.as_chunks::<4>().0.iter().all(|p| p[..3] == [0, 0, 0]));
    }
}
