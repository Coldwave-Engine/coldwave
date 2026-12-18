//! A view model (`ViewModel`, `frost_render`'s `viewmodel.rs`) is drawn over the world: no
//! surface of the world is ever in front of it. `fixtures/viewmodel` walks its eye nose
//! first into a wall, along it at an angle and into a corner looking down, each 0.15 m from
//! the walls; at each, every pixel the rig covers when it is drawn alone must be the rig's
//! with the world drawn too. And the same rig with its `ViewModel` taken off, against the wall, is cut
//! by the wall: the test sees a poke-through when there is one.

mod common;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = common::send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

const WORLD: [&str; 7] = ["floor", "wall_n", "wall_s", "wall_w", "wall_e", "stripe", "crate"];

/// Hides things (and what is under them) by an `Opacity` of 0, or shows them again; and
/// the pane of glass with the world.
fn show(server: &mut Server, things: &[&str], on: bool) {
    for thing in things {
        match on {
            true => ask(server, "world.remove", json!({"entity": thing, "component": "Opacity"})),
            false => ask(
                server,
                "world.insert",
                json!({"entity": thing, "component": "Opacity", "fields": {"alpha": 0.0}}),
            ),
        };
    }
    if things == WORLD {
        let alpha = if on { 0.35 } else { 0.0 };
        ask(
            server,
            "world.set",
            json!({"entity": "glass", "component": "Opacity", "field": "alpha", "value": alpha}),
        );
    }
}

fn picture(server: &mut Server) -> Vec<u8> {
    let png = ask(server, "frame.capture", json!({}))["png"].as_str().expect("a png").to_owned();
    common::decode(&common::unbase64(&png)).2
}

/// Of the pixels the rig covers whole when it is drawn alone, how many, and how many of
/// them are, with the world drawn too, what the world alone draws there: hidden by it. The
/// rig glows for this (an `Emission` of magenta far past white, on the arms and so on the
/// pistol), so each of its pixels is red and blue to the top however it is lit, and no
/// pixel of this world is.
fn hidden(server: &mut Server) -> (usize, usize) {
    let glow =
        json!({"entity": "arms", "component": "Emission", "fields": {"color": 0xff00ff, "strength": 50.0}});
    ask(server, "world.insert", glow);
    let full = picture(server);
    show(server, &["arms"], false);
    let world = picture(server);
    show(server, &["arms"], true);
    show(server, &WORLD, false);
    let alone = picture(server);
    show(server, &WORLD, true);
    ask(server, "world.remove", json!({"entity": "arms", "component": "Emission"}));
    let glowing = |at: usize| at < alone.len() && alone[at] == 255 && alone[at + 2] == 255;
    let wide = 640 * 4;
    let (mut rig, mut cut) = (0, 0);
    for at in (0..full.len()).step_by(4) {
        // Whole: it and the pixels round it are the rig's (no edge a sample of it covers).
        if [at, at.wrapping_sub(4), at + 4, at.wrapping_sub(wide), at + wide].into_iter().all(glowing) {
            rig += 1;
            if (0..3).all(|c| full[at + c].abs_diff(world[at + c]) <= 2) {
                cut += 1;
            }
        }
    }
    (rig, cut)
}

#[test]
fn no_wall_or_corner_is_ever_drawn_in_front_of_the_view_model() {
    let game = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewmodel/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
    if common::no_adapter("viewmodel", &common::send(&mut server, &line)["error"]["data"]["code"]) {
        return;
    }
    let mut at = 0;
    for (step, pose) in [
        (160, "nose first into the wall"),
        (220, "along it"),
        (330, "into the corner"),
        (380, "down into it"),
    ] {
        ask(&mut server, "game.step", json!({"steps": step - at}));
        at = step;
        let (rig, cut) = hidden(&mut server);
        println!("{pose} (step {step}): the rig draws {rig} pixels, the world hides {cut}");
        assert!(rig > 5_000, "{pose}: the rig is in the picture");
        assert_eq!(cut, 0, "{pose}: the world hides {cut} of the rig's {rig} pixels");
    }
    // The same rig drawn as any mesh, nose first against the wall again: the wall cuts it.
    ask(&mut server, "game.seek", json!({"step": 160}));
    ask(&mut server, "world.remove", json!({"entity": "arms", "component": "ViewModel"}));
    let (rig, cut) = hidden(&mut server);
    println!("with no ViewModel, against the wall: the rig draws {rig} pixels, the world hides {cut}");
    assert!(cut * 5 > rig, "with no view model the wall hides much of the rig: {cut} of {rig}");
}

/// Two view models, or one with no camera to hold it, are refused as the game loads, with
/// the code and the things named; in a 2D game there is no such part.
#[test]
fn a_second_view_model_or_one_with_no_camera_is_refused() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("viewmodel-refused");
    std::fs::create_dir_all(&folder).unwrap();
    let load = |space: &str, scene: &str| {
        std::fs::write(folder.join("game.toml"), format!("space = \"{space}\"\nscene = \"scene.toml\"\n"))
            .unwrap();
        std::fs::write(folder.join("scene.toml"), scene).unwrap();
        Session::load(&folder.join("game.toml")).err().map(|error| error.to_string())
    };
    let eye = "[eye]\nTransform = {}\nCamera = {}\n";
    assert_eq!(
        load("3d", &format!("{eye}[gun]\nParent = {{ of = \"eye\" }}\nTransform = {{}}\nViewModel = {{}}\n")),
        None
    );
    let two = load(
        "3d",
        &format!(
            "{eye}[gun]\nTransform = {{}}\nViewModel = {{}}\n[knife]\nTransform = {{}}\nViewModel = {{}}\n"
        ),
    )
    .expect("two are refused");
    assert!(
        two.starts_with("E0449") && two.contains("gun.ViewModel") && two.contains("knife.ViewModel"),
        "{two}"
    );
    let none = load("3d", "[gun]\nTransform = {}\nViewModel = {}\n").expect("one with no camera is refused");
    assert!(none.starts_with("E0449") && none.contains("no thing has a `Camera`"), "{none}");
    let flat = load("2d", "[gun]\nTransform = {}\nViewModel = {}\n").expect("a 2D game has no view model");
    assert!(flat.contains("ViewModel"), "{flat}");
}

/// The rig moved by the last bit of its place (`arms`' height, then how far ahead it is,
/// one unit in the last place each) draws the picture it drew at every one of the
/// fixture's shots: which of its parts is before another is not decided by rounding. Its
/// depth has the precision of the world's (`frost_render`'s `viewmodel.rs`). Squeezed into
/// the 1/256 of reversed depth nearest the eye, it had 5 to 15 depths a millimetre at half
/// a metre to a third, and such a move took 133 pixels by more than 8 levels (to 41), along
/// seams where another part won the depth test. What is left moves a few pixels on an
/// edge, where a sample of the four may fall to the other side: never further than the
/// pixel next to it is from it.
#[test]
fn a_last_bit_move_of_the_rig_leaves_its_picture_as_it_was() {
    let game = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewmodel/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
    if common::no_adapter("viewmodel", &common::send(&mut server, &line)["error"]["data"]["code"]) {
        return;
    }
    let next = |value: f32| f64::from(f32::from_bits(value.to_bits() + 1));
    let (wide, high) = (640usize, 360usize);
    let mut at = 0;
    let (mut changed, mut far, mut past) = (0usize, 0usize, Vec::new());
    for step in [40, 160, 220, 330, 380, 450, 500, 540, 582] {
        ask(&mut server, "game.step", json!({"steps": step - at}));
        at = step;
        let before = picture(&mut server);
        let apart = |i: usize, j: usize| (0..3).map(|c| before[i * 4 + c].abs_diff(before[j * 4 + c])).max();
        for (field, value) in [("y", -1.76f32), ("z", 0.20)] {
            let set = |server: &mut Server, value: f64| {
                let place =
                    json!({"entity": "arms", "component": "Transform", "field": field, "value": value});
                ask(server, "world.set", place)
            };
            set(&mut server, next(value));
            let moved = picture(&mut server);
            set(&mut server, f64::from(value));
            let (mut pixels, mut over) = (0, 0);
            for i in 0..wide * high {
                let by = (0..3).map(|c| before[i * 4 + c].abs_diff(moved[i * 4 + c])).max().unwrap_or(0);
                pixels += usize::from(by > 0);
                if by > 8 {
                    over += 1;
                    let (x, y) = (i % wide, i / wide);
                    let round = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
                    let edge = round
                        .iter()
                        .filter_map(|(dx, dy)| {
                            let (x, y) = (x.checked_add_signed(*dx)?, y.checked_add_signed(*dy)?);
                            (x < wide && y < high).then(|| apart(i, y * wide + x)).flatten()
                        })
                        .max()
                        .unwrap_or(0);
                    if by > edge {
                        past.push(format!(
                            "step {step}, {field}: ({x}, {y}) by {by}, its neighbours {edge} apart"
                        ));
                    }
                }
            }
            println!(
                "step {step}, {field} by a last bit: {pixels} pixels changed, {over} by more than 8 levels"
            );
            changed += pixels;
            far += over;
        }
    }
    println!("in all: {changed} pixels changed, {far} by more than 8 levels");
    assert!(past.is_empty(), "moved further than the pixels round them: {past:?}");
    assert!(far <= 16, "{far} pixels of 18 pictures moved by more than 8 levels");
}
