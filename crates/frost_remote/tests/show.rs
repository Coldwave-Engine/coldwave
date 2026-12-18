//! `frame.show` hands the frame over in pictures the system shares: the picture
//! it answers holds the frame `frame.capture` gives of the same step, pixel for pixel, and
//! it answers the picture of the call before, so the card is never waited for but once.

#![cfg(feature = "show")]

mod common;

use common::{decode, no_adapter, send, served, unbase64};
use frost_remote::{Dialect, Server, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn answer(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = ask(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// The pixels of the picture a `frame.show` answer says to show, found by its id as
/// another program finds it.
fn shown(answer: &Value) -> (u32, u32, Vec<u8>) {
    let id = answer["surfaces"][answer["shown"].as_u64().unwrap() as usize].as_u64().unwrap() as u32;
    frost_gfx::shared_pixels(id).unwrap()
}

/// Where two pictures differ, in words short enough to read: "none", or how many pixels
/// and the first.
fn differs(a: &(u32, u32, Vec<u8>), b: &(u32, u32, Vec<u8>)) -> String {
    if (a.0, a.1) != (b.0, b.1) {
        return format!("{}x{} against {}x{}", a.0, a.1, b.0, b.1);
    }
    let pixel = |picture: &[u8], at: usize| picture[at * 4..at * 4 + 4].to_vec();
    let apart: Vec<usize> = (0..a.2.len() / 4).filter(|&at| pixel(&a.2, at) != pixel(&b.2, at)).collect();
    match apart.first() {
        None => "none".into(),
        Some(&at) => format!(
            "{} pixels, the first at ({}, {}): {:?} against {:?}",
            apart.len(),
            at % a.0 as usize,
            at / a.0 as usize,
            pixel(&a.2, at),
            pixel(&b.2, at)
        ),
    }
}

#[test]
fn frame_show_answers_the_frame_of_the_call_before_in_a_shared_picture() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let first = ask(&mut server, "frame.show", json!({}));
    if let Some(error) = first.get("error") {
        if no_adapter("frame_show", &error["data"]["code"]) {
            return;
        }
        // Elsewhere than macOS there is nothing to share, and it says so.
        assert_eq!(error["data"]["code"], "E0209", "{first}");
        assert!(std::env::consts::OS != "macos", "{first}");
        println!("SKIPPED: frames are shared on macOS only");
        return;
    }
    let first = first["result"].clone();
    assert_eq!(first["surfaces"].as_array().unwrap().len(), 3, "{first}");
    assert_eq!(
        (first["step"].as_u64(), first["behind"].as_u64()),
        (Some(0), Some(0)),
        "the first is its own"
    );

    // Four steps, the player moved each: the plain picture of each, and frame.show's.
    let moved =
        |step: u64| json!({"entity": "player", "component": "Transform", "field": "x", "value": 100 * step});
    let mut plain =
        vec![decode(&unbase64(answer(&mut server, "frame.capture", json!({}))["png"].as_str().unwrap()))];
    let mut answers = vec![first];
    let mut seen = vec![shown(&answers[0])];
    for step in 1..=4 {
        answer(&mut server, "world.set", moved(step));
        assert_eq!(answer(&mut server, "game.step", json!({}))["step"], step);
        let png = answer(&mut server, "frame.capture", json!({}))["png"].as_str().unwrap().to_owned();
        plain.push(decode(&unbase64(&png)));
        let said = answer(&mut server, "frame.show", json!({}));
        // Read now: a later call writes into this picture again.
        seen.push(shown(&said));
        answers.push(said);
    }
    assert_ne!(plain[1].2, plain[2].2, "the steps differ in their pictures");
    for (at, said) in answers.iter().enumerate().skip(1) {
        // Each answers the picture the call before copied into, which shows its step.
        let before = &answers[at - 1];
        assert_eq!(said["step"].as_u64(), Some(at as u64 - 1), "call {at}: {said}");
        assert_eq!(said["behind"], 1, "call {at}");
        assert_eq!(said["surfaces"], answers[0]["surfaces"], "the same pictures while the size holds");
        // The second shows the first's picture again; each after it another than the one before.
        assert_eq!(said["shown"] == before["shown"], at == 1, "call {at}: {said} after {before}");
        let size = (plain[at - 1].0 as u64, plain[at - 1].1 as u64);
        assert_eq!((said["width"].as_u64(), said["height"].as_u64()), (Some(size.0), Some(size.1)), "{said}");
        assert_eq!(
            differs(&seen[at], &plain[at - 1]),
            "none",
            "call {at}: frame.capture's picture of step {}",
            at - 1
        );
    }

    // Another size is three new pictures, the first of them its own frame.
    let filled = answer(&mut server, "frame.show", json!({"fill": true, "width": 200, "height": 100}));
    assert_ne!(filled["surfaces"], answers[0]["surfaces"]);
    assert_eq!((filled["step"].as_u64(), filled["behind"].as_u64()), (Some(4), Some(0)), "{filled}");
    let capture = answer(&mut server, "frame.capture", json!({"fill": true, "width": 200, "height": 100}));
    assert_eq!(filled["game_rect"], capture["game_rect"]);
    assert_eq!(differs(&shown(&filled), &decode(&unbase64(capture["png"].as_str().unwrap()))), "none");
}
