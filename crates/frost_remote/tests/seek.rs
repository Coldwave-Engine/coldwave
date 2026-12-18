//! What an editor's timeline asks of a game: stand at any step of the recorded game, and
//! hand over a frame no larger than the pane that shows it.

mod common;

use std::time::Instant;

use common::{decode, fixtures, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn cinder() -> Server {
    let session = Session::load(&fixtures().join("../platformer/game.toml")).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn seek(server: &mut Server, step: u64) -> String {
    let reply = call(server, "game.seek", json!({"step": step}));
    assert_eq!(reply["result"]["step"], step, "{reply}");
    reply["result"]["checksum"].as_str().unwrap().to_owned()
}

#[test]
fn seeking_stands_at_any_step_of_the_recorded_game_forwards_backwards_and_after_a_change() {
    // What a plain replay reaches at two steps.
    let mut plain = Session::load(&fixtures().join("../platformer/game.toml")).unwrap();
    let mut at = |step: u64| {
        while plain.steps() < step {
            plain.step_recorded().unwrap();
        }
        format!("{:016x}", plain.checksum())
    };
    let (early, late) = (at(400), at(1200));

    let mut server = cinder();
    assert_eq!(seek(&mut server, 1200), late);
    assert_eq!(seek(&mut server, 400), early, "backwards: loaded again and replayed");
    assert_eq!(seek(&mut server, 1200), late, "forwards: run on from where it stood");
    assert_eq!(seek(&mut server, 1200), late, "standing still is standing still");

    // A client's change strays from the recording; the next seek starts from the files.
    call(
        &mut server,
        "world.set",
        json!({"entity": "hero", "component": "Transform", "field": "x", "value": 900.0}),
    );
    assert_ne!(call(&mut server, "game.info", json!({}))["result"]["checksum"], json!(late));
    assert_eq!(seek(&mut server, 1200), late);
    // So do steps on live input, and a game dealt from another seed.
    call(&mut server, "game.step", json!({"steps": 5}));
    assert_eq!(seek(&mut server, 1205), at(1205));
    call(&mut server, "game.reset", json!({"seed": 99}));
    assert_eq!(seek(&mut server, 400), early);
    assert_eq!(
        seek(&mut server, 0),
        format!("{:016x}", Session::load(&fixtures().join("../platformer/game.toml")).unwrap().checksum())
    );

    let far = call(&mut server, "game.seek", json!({"step": 36001}));
    assert!(far["error"]["message"].as_str().unwrap().starts_with("E0413: "), "{far}");
    let none = call(&mut server, "game.seek", json!({}));
    assert!(none["error"]["message"].as_str().unwrap().starts_with("E0413: "), "{none}");
}

/// A forward seek executes only the intervening steps, including when the machine is busy.
#[test]
fn a_seek_forward_costs_only_the_steps_between() {
    let mut server = cinder();
    let mut counted = |to| {
        frost_profile::end_frame();
        seek(&mut server, to);
        frost_profile::end_frame();
        frost_profile::last_frame()
            .spans
            .iter()
            .filter(|span| span.name == "step")
            .map(|span| span.count)
            .sum::<u32>()
    };
    assert_eq!(counted(3000), 3000);
    assert_eq!(counted(3060), 60, "a forward seek must not start over");
    assert_eq!(counted(3060), 0, "standing still executes nothing");
}

#[test]
fn a_frame_is_captured_no_larger_than_the_bounds_given_in_its_own_shape() {
    let mut server = cinder();
    seek(&mut server, 400);
    let full = call(&mut server, "frame.capture", json!({}));
    if full.get("error").is_some()
        && no_adapter(
            "a_frame_is_captured_no_larger_than_the_bounds_given_in_its_own_shape",
            &full["error"]["data"]["code"],
        )
    {
        return;
    }
    let (_, _, whole) = decode(&unbase64(full["result"]["png"].as_str().unwrap()));
    for (bounds, size) in [
        (json!({"width": 480, "height": 270}), (480, 270)),
        (json!({"width": 480}), (480, 270)),
        (json!({"width": 2000, "height": 90}), (160, 90)),
        (json!({"width": 4000, "height": 4000}), (960, 540)),
    ] {
        let started = Instant::now();
        let reply = call(&mut server, "frame.capture", bounds.clone());
        let took = started.elapsed();
        let frame = &reply["result"];
        assert_eq!(
            (frame["width"].as_u64(), frame["height"].as_u64()),
            (Some(size.0), Some(size.1)),
            "{bounds}"
        );
        let (width, height, rgba) = decode(&unbase64(frame["png"].as_str().unwrap()));
        assert_eq!((u64::from(width), u64::from(height)), size);
        println!(
            "frame.capture {bounds}: {took:?}, {} bytes of PNG",
            frame["png"].as_str().unwrap().len() * 3 / 4
        );
        if size == (960, 540) {
            assert!(rgba == whole, "bounds larger than the frame change nothing");
        }
        if size == (480, 270) {
            // Cinder is pixel art (filter nearest): a half-size pixel is one of the frame's
            // own, the one at the middle of its two-by-two block.
            let at = |x: usize, y: usize| &whole[((y * 2 + 1) * 960 + x * 2 + 1) * 4..][..4];
            assert!((0..270).all(|y| (0..480).all(|x| &rgba[(y * 480 + x) * 4..][..4] == at(x, y))));
        }
    }
    let none = call(&mut server, "frame.capture", json!({"width": 0}));
    assert!(none["error"]["message"].as_str().unwrap().starts_with("E0413: "), "{none}");
}
