//! What is only drawn or heard is taken in place while the game runs: a material's or an
//! effect's WGSL, a model and its pictures, a sound, a project file that changes only its
//! frame graph, its background or what its tests say. The game goes on at the step it was
//! at, its world and checksum untouched; a shader that does not compile is refused at its
//! file and line and the last good one is drawn.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::no_adapter;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A copy of fixture `name` in a folder of its own, and a server taking in its saves.
fn served(name: &str, test: &str) -> (PathBuf, Server) {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_swap_{test}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name), &folder);
    let session = Session::load(&folder.join("game.toml")).unwrap();
    (folder, Server::new(session, Dialect::Protocol, Trust::Write).taking_in())
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => copy(&path, &to.join(entry.file_name())),
            false => drop(fs::copy(&path, to.join(entry.file_name())).unwrap()),
        }
    }
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    serde_json::from_str(&server.handle(&line).unwrap()).unwrap()
}

fn result(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    reply.get("result").cloned().unwrap_or_else(|| panic!("{method} failed: {reply}"))
}

/// Writes a file so that its size or time is another than before.
fn save(file: &Path, bytes: impl AsRef<[u8]>) {
    let before = fs::metadata(file).ok().and_then(|meta| meta.modified().ok());
    fs::write(file, bytes).unwrap();
    if fs::metadata(file).unwrap().modified().ok() == before {
        let later = before.unwrap() + std::time::Duration::from_secs(1);
        fs::File::options().write(true).open(file).unwrap().set_modified(later).unwrap();
    }
}

/// Asks for an asset of the game by its path, which takes a save of it in at once: an
/// asset's save is otherwise taken in once the watcher has seen it (`watching.rs`, held by
/// `tests/watched.rs`).
fn ask_for(server: &mut Server, path: &str) {
    call(server, "assets.cooked", json!({"path": path}));
}

fn edit(file: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from} is in {}", file.display());
    save(file, text.replacen(from, to, 1));
}

/// The last file taken in, after the game was asked where it stands.
fn last_taken(server: &mut Server) -> Value {
    let info = result(server, "game.info", json!({}));
    info["taken_in"].as_array().unwrap().last().cloned().unwrap_or(Value::Null)
}

/// Where the game stands: its step and checksum.
fn stands(server: &mut Server) -> (Value, Value) {
    let info = result(server, "game.info", json!({}));
    (info["step"].clone(), info["checksum"].clone())
}

/// The frame's picture, or `None` on a machine with no graphics adapter.
fn picture(server: &mut Server, test: &str) -> Option<String> {
    let reply = call(server, "frame.capture", json!({"width": 160, "height": 90}));
    if no_adapter(test, &reply["error"]["data"]["code"]) {
        return None;
    }
    Some(reply["result"]["png"].as_str().unwrap_or_else(|| panic!("capture: {reply}")).to_owned())
}

/// A PNG file's picture with its first channel turned over, as a PNG file.
fn inverted(png: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let step = info.color_type.samples();
    pixels[..info.buffer_size()].iter_mut().step_by(step).for_each(|first| *first = 255 - *first);
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, info.width, info.height);
    encoder.set_color(info.color_type);
    encoder.set_depth(info.bit_depth);
    encoder.write_header().unwrap().write_image_data(&pixels[..info.buffer_size()]).unwrap();
    out
}

#[test]
fn a_saved_material_is_drawn_from_the_next_frame_and_a_broken_one_leaves_the_last_good() {
    let test = "material";
    let (folder, mut server) = served("bend", test);
    result(&mut server, "game.step", json!({"steps": 30}));
    let before = stands(&mut server);
    let first = picture(&mut server, test);
    let sea = folder.join("sea.wgsl");
    edit(&sea, "0.06, 0.1, 0.33", "0.9, 0.1, 0.33");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("sea.wgsl"), Some("swapped")));
    assert_eq!(stands(&mut server), before, "the game goes on where it was, its world untouched");
    let swapped = picture(&mut server, test);
    if first.is_some() {
        assert_ne!(first, swapped, "the new material is drawn");
    }
    // One that does not compile: refused at its file and line, in naga's words; the
    // last good one is still drawn.
    edit(&sea, "let band", "let band = ;\n    let bnd");
    let taken = last_taken(&mut server);
    assert_eq!(taken["what"], "refused");
    let error = taken["error"].as_str().unwrap();
    assert!(error.contains("material `sea`: sea.wgsl line 4: expected expression"), "{error}");
    assert_eq!(picture(&mut server, test), swapped, "the last good shader is drawn");
    assert_eq!(stands(&mut server), before);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_saved_sprite_material_is_drawn_from_the_next_frame_and_a_broken_one_leaves_the_last_good() {
    let test = "sprite_material";
    let (folder, mut server) = served("dissolve", test);
    // At step 30 the outline is lit (`clock()` is half a second).
    result(&mut server, "game.step", json!({"steps": 30}));
    let before = stands(&mut server);
    let first = picture(&mut server, test);
    let outline = folder.join("outline.wgsl");
    edit(&outline, "p[0].xyz, 1.0", "p[0].zyx, 1.0");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("outline.wgsl"), Some("swapped")));
    assert_eq!(stands(&mut server), before, "the game goes on where it was, its world untouched");
    let swapped = picture(&mut server, test);
    if first.is_some() {
        assert_ne!(first, swapped, "the new material is drawn");
    }
    edit(&outline, "let lit", "let lit = ;\n    let lt");
    let taken = last_taken(&mut server);
    assert_eq!(taken["what"], "refused");
    let error = taken["error"].as_str().unwrap();
    assert!(error.contains("material `outline`: outline.wgsl line 5: expected expression"), "{error}");
    assert_eq!(picture(&mut server, test), swapped, "the last good shader is drawn");
    assert_eq!(stands(&mut server), before);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_saved_effect_and_frame_graph_are_taken_in_place() {
    let test = "effect";
    let (folder, mut server) = served("scan", test);
    result(&mut server, "game.step", json!({"steps": 20}));
    let before = stands(&mut server);
    let first = picture(&mut server, test);
    edit(&folder.join("effects/lines.wgsl"), "colour.rgb * by", "colour.rgb * by * 0.5");
    assert_eq!(last_taken(&mut server)["what"], "swapped");
    assert_eq!(stands(&mut server), before);
    let darker = picture(&mut server, test);
    if first.is_some() {
        assert_ne!(first, darker);
    }
    // The graph itself: a pass's strength, then a pass naming no effect (refused, the
    // graph drawn as it was).
    let project = folder.join("game.toml");
    edit(&project, "strength = 0.5", "strength = 0.9");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("game.toml"), Some("swapped")));
    assert_eq!(stands(&mut server), before);
    let ghostlier = picture(&mut server, test);
    if first.is_some() {
        assert_ne!(darker, ghostlier);
    }
    edit(&project, "effect = \"ghost\"", "effect = \"nothing\"");
    assert_eq!(last_taken(&mut server)["what"], "refused");
    assert_eq!(picture(&mut server, test), ghostlier);
    assert_eq!(stands(&mut server), before);
    // What a test writes (`replay`) is no change to the running game.
    edit(&project, "effect = \"nothing\"", "effect = \"ghost\"");
    edit(&project, "steps = 40", "steps = 41");
    assert_eq!(last_taken(&mut server)["what"], "swapped");
    assert_eq!(stands(&mut server), before);
    // Nor is what a play of it is (`[playtest]`).
    let table = "[playtest]\nwin = { state = \"won\", value = true }\n[window]\n";
    edit(&project, "[window]\n", table);
    assert_eq!(last_taken(&mut server)["what"], "swapped");
    assert_eq!(stands(&mut server), before);
    // Anything else of the project's loads the game again.
    edit(&project, "size = [320, 180]", "size = [320, 200]");
    assert_eq!(last_taken(&mut server)["what"], "restarted");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_saved_model_and_its_picture_are_drawn_anew_and_the_game_goes_on() {
    let test = "model";
    let (folder, mut server) = served("materials", test);
    result(&mut server, "game.step", json!({"steps": 10}));
    let before = stands(&mut server);
    let first = picture(&mut server, test);
    let plain = folder.join("art/plain.gltf");
    let text = fs::read_to_string(&plain).unwrap();
    let at = text.find("\"baseColorFactor\"").unwrap();
    let end = at + text[at..].find(']').unwrap() + 1;
    save(&plain, format!("{}\"baseColorFactor\": [1, 0, 1, 1]{}", &text[..at], &text[end..]));
    ask_for(&mut server, "art/plain.gltf");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("art/plain.gltf"), Some("swapped")));
    assert_eq!(stands(&mut server), before);
    let magenta = picture(&mut server, test);
    if first.is_some() {
        assert_ne!(first, magenta);
    }
    // A picture a model names beside itself.
    let checker = folder.join("art/checker.png");
    save(&checker, inverted(&fs::read(&checker).unwrap()));
    ask_for(&mut server, "art/checker.png");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("art/checker.png"), Some("swapped")));
    assert_eq!(stands(&mut server), before);
    if first.is_some() {
        assert_ne!(picture(&mut server, test), magenta, "the model's picture is read again");
    }
    // A model that does not read: refused, the one drawn stays.
    save(&plain, "{");
    ask_for(&mut server, "art/plain.gltf");
    assert_eq!(last_taken(&mut server)["what"], "refused");
    assert_eq!(stands(&mut server), before);
    let _ = fs::remove_dir_all(&folder);
}

/// `fixtures/finer`'s pictures come by level, each only as fine as a view reads it: one
/// saved is drawn at once as a game loaded from the saved files draws it, whether it comes
/// by level then or whole, and no other picture is read again for it.
#[test]
fn a_saved_picture_that_comes_by_level_is_drawn_as_a_fresh_game_draws_it() {
    let test = "finer";
    let walked = |server: &mut Server| drop(result(server, "game.step", json!({"steps": 33})));
    let loads = |server: &mut Server| {
        let read = result(server, "stream.read", json!({}));
        read["view"]["by_kind"]["picture"]["levels_loaded"].as_u64().unwrap()
    };
    for drawn_before in [true, false] {
        let (folder, mut server) = served("finer", test);
        // Room for one of its pictures whole.
        edit(&folder.join("game.toml"), "device = \"3MiB\"", "device = \"8MiB\"");
        assert_eq!(last_taken(&mut server)["what"], "restarted");
        walked(&mut server);
        if drawn_before && picture(&mut server, test).is_none() {
            return;
        }
        let before = stands(&mut server);
        let large = fs::read(folder.join("art/stripes.png")).unwrap();
        let model = fs::read_to_string(folder.join("art/stripes.gltf")).unwrap();
        let covering = model.replace(
            "\"name\": \"stripes\"",
            "\"name\": \"stripes\", \"alphaMode\": \"MASK\", \"extras\": {\"coverage\": true}",
        );
        assert_ne!(covering, model);
        // The board's picture turned over; one so small that it is whole; the first again;
        // and that one whole, for its levels to keep its cover.
        let saves = [
            ("art/stripes.png", inverted(&large)),
            ("art/stripes.png", frost_assets::image::encode(64, 64, &[200, 40, 40, 255].repeat(64 * 64))),
            ("art/stripes.png", large),
            ("art/stripes.gltf", covering.into_bytes()),
        ];
        for (at, (name, bytes)) in saves.into_iter().enumerate() {
            let had = loads(&mut server);
            save(&folder.join(name), bytes);
            ask_for(&mut server, name);
            let taken = last_taken(&mut server);
            assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some(name), Some("swapped")));
            assert_eq!(stands(&mut server), before);
            let Some(now) = picture(&mut server, test) else { return };
            let fresh = Session::load(&folder.join("game.toml")).unwrap();
            let mut fresh = Server::new(fresh, Dialect::Protocol, Trust::Write);
            walked(&mut fresh);
            let said = format!("save {at}, drawn before it: {drawn_before}");
            assert!(picture(&mut fresh, test).unwrap() == now, "{said}: a fresh game draws another");
            let came = loads(&mut server) - had;
            assert!(came <= 11 || (at == 0 && !drawn_before), "{said}: {came} levels came for one picture");
        }
        let _ = fs::remove_dir_all(&folder);
    }
}

#[test]
fn a_saved_sound_is_taken_in_place_and_one_that_does_not_read_is_refused() {
    let (folder, mut server) = served("pong", "sound");
    result(&mut server, "game.step", json!({"steps": 30}));
    let before = stands(&mut server);
    let sounds = folder.join("sounds");
    save(&sounds.join("hit.wav"), fs::read(sounds.join("win.wav")).unwrap());
    ask_for(&mut server, "sounds/hit.wav");
    let taken = last_taken(&mut server);
    assert_eq!((taken["file"].as_str(), taken["what"].as_str()), (Some("sounds/hit.wav"), Some("swapped")));
    assert_eq!(stands(&mut server), before);
    save(&sounds.join("hit.wav"), b"RIFF");
    ask_for(&mut server, "sounds/hit.wav");
    let taken = last_taken(&mut server);
    assert_eq!(taken["what"], "refused", "{taken}");
    assert_eq!(stands(&mut server), before);
    let _ = fs::remove_dir_all(&folder);
}
