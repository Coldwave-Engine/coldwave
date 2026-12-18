//! `fixtures/seasheet`: a material's own pictures, its numbers past eight, the step clock
//! and a model's second uvs. Each is seen to be read: the foam drifts with the steps while
//! the world stays as it was; reading `uv` where the sea reads `uv2` is another picture;
//! the pictures are the material's own, in the order it names them; and a number past
//! eight written as its default moves no checksum.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const FILES: [&str; 6] =
    ["game.toml", "scene.toml", "sea.wgsl", "art/sea.gltf", "art/water.png", "art/shore.png"];

/// The fixture's picture after `steps` steps, with each of its files changed by `change`.
fn picture(test: &str, steps: u32, change: &dyn Fn(&str, Vec<u8>) -> Vec<u8>) -> Option<Vec<u8>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/seasheet");
    let files: Vec<(String, Vec<u8>)> = FILES
        .iter()
        .map(|name| (name.to_string(), change(name, std::fs::read(folder.join(name)).unwrap())))
        .collect();
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    for _ in 0..steps {
        session.step().unwrap();
    }
    match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => None,
        picture => picture.map(|(_, _, rgba)| rgba).ok(),
    }
}

/// `file`'s text with `from` written as `to`, which must be in it.
fn written(file: &str, bytes: Vec<u8>, (name, from, to): (&str, &str, &str)) -> Vec<u8> {
    if file != name {
        return bytes;
    }
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains(from), "{file} says {from}");
    text.replace(from, to).into_bytes()
}

#[test]
fn a_material_reads_its_own_pictures_its_second_uvs_and_the_step_clock() {
    let test = "a_material_reads_its_own_pictures_its_second_uvs_and_the_step_clock";
    let same = |_: &str, bytes: Vec<u8>| bytes;
    let Some(first) = picture(test, 1, &same) else { return };
    assert_eq!(picture(test, 1, &same).unwrap(), first, "the same step draws the same picture");
    assert_ne!(picture(test, 121, &same).unwrap(), first, "two seconds on, the foam has drifted");
    let first_uvs = |file: &str, bytes| {
        written(file, bytes, ("sea.wgsl", "picture_sampler, uv2)", "picture_sampler, uv)"))
    };
    assert_ne!(picture(test, 1, &first_uvs).unwrap(), first, "the shore is laid on by the second uvs");
    let swapped = |file: &str, bytes| {
        written(
            file,
            bytes,
            ("game.toml", r#"["art/water.png", "art/shore.png"]"#, r#"["art/shore.png", "art/water.png"]"#),
        )
    };
    assert_ne!(picture(test, 1, &swapped).unwrap(), first, "picture_0 is the first the material names");
    let no_foam = |file: &str, bytes| written(file, bytes, ("scene.toml", "p10 = 0.9", "p10 = 0"));
    assert_ne!(picture(test, 1, &no_foam).unwrap(), first, "p10, read by more(), is how much foam shows");
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = common::send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn a_number_past_eight_written_as_its_default_moves_no_checksum() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/seasheet/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    let sum = ask(&mut server, "world.checksum", json!({}))["checksum"].clone();
    let set = |server: &mut Server, field: &str, value: f64| {
        let asked = json!({"entity": "shading", "component": "Material", "field": field, "value": value});
        ask(server, "world.set", asked);
    };
    set(&mut server, "p15", 0.0);
    assert_eq!(
        ask(&mut server, "world.checksum", json!({}))["checksum"],
        sum,
        "p15 at 0 is as never written"
    );
    set(&mut server, "p15", 2.0);
    assert_ne!(
        ask(&mut server, "world.checksum", json!({}))["checksum"],
        sum,
        "and it is the world's once written"
    );
}
