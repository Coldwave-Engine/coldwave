//! Particles: an `Emitter` part says what a thing's specks look like, and a script's
//! `emit(thing, n)` lets n of them go: a `Burst`, one entity for all of them (as a tween is
//! one), which the engine ages and takes away when they are gone. The specks themselves are
//! not in the world: each is worked out from the burst's seed, its number and its age, so
//! the same moment draws the same specks after a seek and on any machine, and drawing them
//! changes no checksum. At most 16,384 are alive at once (E0560).

mod common;

use std::path::Path;

use common::{decode, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A 2D game of 96 by 54 with a spark emitter in the middle that lets 40 go at step 2
/// and 20 more at step 30.
fn spark_game(script: &str) -> Server {
    let project =
        "scene = \"s.toml\"\nscripts = [\"s.luau\"]\n\n[window]\nsize = [96, 54]\nbackground = 0x000000\n";
    let scene = "[spark]\nTransform = { x = 48, y = 20 }\nEmitter = { life = 1, speed = 30, spread = 60, size = 2, color = 0xffc040, color_end = 0x401000, gravity = -20 }\n";
    let files = [("game.toml", project), ("s.toml", scene), ("s.luau", script)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

const EMITS: &str = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 2 then emit(find(\"spark\"), 40) end\n    if state.n == 30 then emit(find(\"spark\"), 20) end\nend\n";

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn bursts(server: &mut Server) -> Vec<Value> {
    let found = ask(server, "world.query", json!({"with": ["Burst"], "fields": ["Burst"]}));
    found["entities"].as_array().unwrap().iter().map(|entity| entity["components"]["Burst"].clone()).collect()
}

/// The frame as RGBA, or None on a machine with no graphics adapter.
fn picture(server: &mut Server, test: &str) -> Option<Vec<u8>> {
    let shot = call(server, "frame.capture", json!({}));
    if !shot["error"].is_null() && no_adapter(test, &shot["error"]["data"]["code"]) {
        return None;
    }
    Some(decode(&unbase64(shot["result"]["png"].as_str().unwrap())).2)
}

#[test]
fn an_emit_is_one_burst_aged_by_the_engine_and_fired_is_the_emitter_s_count() {
    let mut server = spark_game(EMITS);
    ask(&mut server, "game.step", json!({"steps": 2}));
    let spark = ask(&mut server, "world.get", json!({"entity": "spark", "component": "Emitter"}));
    assert_eq!(spark["components"]["Emitter"]["fired"], 40);
    let made = bursts(&mut server);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!((made[0]["first"].clone(), made[0]["count"].clone()), (json!(0), json!(40)));
    ask(&mut server, "game.step", json!({"steps": 28}));
    let made = bursts(&mut server);
    assert_eq!(made.len(), 2, "two bursts alive at once: {made:?}");
    assert_eq!((made[1]["first"].clone(), made[1]["count"].clone()), (json!(40), json!(20)));
    // A second after its emit, the first burst's life is over and it is gone.
    ask(&mut server, "game.step", json!({"steps": 40}));
    let made = bursts(&mut server);
    assert_eq!(made.len(), 1, "{made:?}");
    ask(&mut server, "game.step", json!({"steps": 40}));
    assert!(bursts(&mut server).is_empty());
    let fired = ask(&mut server, "world.get", json!({"entity": "spark", "component": "Emitter"}));
    assert_eq!(fired["components"]["Emitter"]["fired"], 60, "fired counts every speck ever let go");
}

#[test]
fn the_specks_are_drawn_the_same_after_a_seek_and_drawing_them_changes_nothing() {
    let test = "the_specks_are_drawn_the_same_after_a_seek_and_drawing_them_changes_nothing";
    let mut server = spark_game(EMITS);
    let Some(dark) = picture(&mut server, test) else { return };
    ask(&mut server, "game.step", json!({"steps": 12}));
    let before = ask(&mut server, "game.info", json!({}))["checksum"].clone();
    let Some(flying) = picture(&mut server, test) else { return };
    assert!(flying != dark, "the specks are drawn");
    let lit = flying.chunks(4).filter(|pixel| pixel[0] > 0).count();
    assert!(lit > 20 && lit < 96 * 54 / 4, "a spray of specks, not the whole frame: {lit} pixels");
    assert_eq!(ask(&mut server, "game.info", json!({}))["checksum"], before, "drawing writes nothing");
    // Played on and put back to step 12: the same picture.
    let kept = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    ask(&mut server, "game.step", json!({"steps": 30}));
    ask(&mut server, "game.restore", json!({"id": kept}));
    assert_eq!(picture(&mut server, test).unwrap(), flying);
}

#[test]
fn an_emit_that_cannot_be_done_stops_the_step_with_its_code() {
    let refused = |script: &str| {
        let mut server = spark_game(script);
        let reply = call(&mut server, "game.step", json!({"steps": 1}));
        reply["error"]["message"].as_str().unwrap_or_default().to_owned()
    };
    let none = refused("function step(dt) emit(spawn(\"Transform\"), 3) end");
    assert!(none.contains("E0561"), "{none}");
    let zero = refused("function step(dt) emit(find(\"spark\"), 0) end");
    assert!(zero.contains("E0562"), "{zero}");
    let many = refused("function step(dt) for i = 1, 17 do emit(find(\"spark\"), 1000) end end");
    assert!(many.contains("E0560") && many.contains("16384"), "{many}");
}

/// A 3D game with the sun's shadows, a floor and a camera above it, and an emitter the
/// script makes itself (no scene names one): its specks are drawn, and cast nothing.
fn spark_space(script: &str) -> Server {
    let project = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"s.luau\"]\n\n[window]\nsize = [96, 54]\nbackground = 0x000000\n";
    let scene = "[eye]\nTransform = { x = 0, y = 4, z = 6, turn = { x = -30 } }\nCamera = {}\n\n[air]\nLight = { kind = \"ambient\", energy = 0.3 }\n\n[sun]\nTransform = { turn = { x = -90 } }\nLight = { kind = \"sun\", energy = 1, shadows = true, range = 10 }\n\n[floor]\nTransform = { sx = 20, sz = 20 }\nMesh = { file = \"plane\", tint = 0x808080 }\n";
    let files = [("game.toml", project), ("s.toml", scene), ("s.luau", script)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

const LATER: &str = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 2 then\n        local made = spawn(\"Transform\", { Emitter = { life = 3, speed = 0.5, spread = 180, size = 0.4, size_end = 0.4, color = 0x40a0ff, color_end = 0x40a0ff } })\n        set(made, \"Transform\", \"y\", 2)\n        state.made = made\n    end\n    if state.n == 3 then emit(state.made, 200) end\nend\n";

#[test]
fn a_3d_emitter_a_script_made_draws_its_specks_and_they_cast_no_shadow() {
    let test = "a_3d_emitter_a_script_made_draws_its_specks_and_they_cast_no_shadow";
    let mut plain = spark_space("function step(dt) end");
    let mut sparked = spark_space(LATER);
    ask(&mut plain, "game.step", json!({"steps": 10}));
    ask(&mut sparked, "game.step", json!({"steps": 10}));
    let (Some(before), Some(after)) = (picture(&mut plain, test), picture(&mut sparked, test)) else {
        return;
    };
    assert!(after != before, "the specks are drawn");
    // Specks add light and cast none: no pixel of the floor is darker for them.
    let darker =
        before.chunks(4).zip(after.chunks(4)).filter(|(was, now)| (0..3).any(|c| now[c] < was[c])).count();
    assert_eq!(darker, 0, "{darker} pixels are darker with the specks: they cast a shadow");
}

/// The names of a game's components, in the order declared.
fn components(server: &mut Server) -> Vec<String> {
    let listed = ask(server, "world.components", json!({}));
    let all = listed["components"].as_array().unwrap();
    all.iter().map(|component| component["name"].as_str().unwrap().to_owned()).collect()
}

/// A game has specks when a text of it names `Emitter` or `Burst`: a scene, or a script
/// alone (`spawn`). Only then are the two declared, right after `Spin` as they always were;
/// a game with none has every other component in the same order, two fewer, and a name a
/// script builds as it runs finds no `Emitter` there, in words.
#[test]
fn a_game_has_emitter_and_burst_only_when_a_text_of_it_names_one() {
    let declared = |scene: &str, script: &str| {
        let project = "scene = \"s.toml\"\nscripts = [\"s.luau\"]\n";
        let files = [("game.toml", project), ("s.toml", scene), ("s.luau", script)]
            .map(|(name, text)| (name.to_owned(), text.to_owned()));
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
        (components(&mut server), server)
    };
    let (with, _) = declared("[spark]\nTransform = {}\nEmitter = {}\n", "");
    let (spawned, _) =
        declared("[a]\nTransform = {}\n", "function step()\n    spawn({ Emitter = {} })\nend\n");
    let (none, mut plain) = declared("[a]\nTransform = {}\n", "");
    let spin = with.iter().position(|name| name == "Spin").unwrap();
    assert_eq!(with[spin + 1..spin + 3], ["Emitter", "Burst"]);
    assert_eq!(spawned, with, "a script that names one brings both, in their place");
    let others: Vec<_> = with.iter().filter(|name| !["Emitter", "Burst"].contains(&name.as_str())).collect();
    assert_eq!(none.iter().collect::<Vec<_>>(), others, "a game with none: the rest, in the same order");
    let refused = call(&mut plain, "world.spawn", json!({"components": {"Emitter": {}}}));
    assert!(!refused["error"].is_null(), "{refused}");
}

/// `Ribbon` and `Decal` are the engine's in a 3D game alone: a 2D game may have either word
/// in a text, and ships no specks for it, and a component of its own of the name, which only
/// its own scripts move.
#[test]
fn a_2d_game_has_no_ribbons_or_decals_of_the_engine_s() {
    let project = "scene = \"s.toml\"\nscripts = [\"s.luau\"]\n\n[window]\nsize = [96, 54]\n\n\
                   [components.Decal]\nu = 0.0\nscroll = 1.0\n\n[components.Ribbon]\nlife = 1.0\n";
    let scene = "[prize]\nTransform = { x = 48, y = 20 }\nText = { text = \"Blue Ribbon\" }\n\
                 Decal = { u = 0.25, scroll = 1.0 }\nRibbon = { life = 2.0 }\n";
    let files = [("game.toml", project), ("s.toml", scene), ("s.luau", "function step(dt) end\n")]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert!(!session.speckled(), "its player is built without specks");
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 30}));
    let prize = ask(&mut server, "world.get", json!({"entity": "prize", "component": "Decal"}));
    assert_eq!(prize["components"]["Decal"], json!({"u": 0.25, "scroll": 1.0}), "nothing moved it");
}
