//! Terrains (`[terrains]`): the project's sets read, their mistakes refused at their line,
//! and what `frost check` says of a map that draws one: an arrangement no key has
//! (W1206), a legend character that is a terrain (W1207), a corner set on odd cells
//! (W1208). The rule itself is `frost_render`'s `terrain_tests.rs`; the fixture is
//! `fixtures/terrain`.

mod common;

use std::path::Path;

use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// The fixture's grass: cell 0 a stone, then the 47 tiles (`make.py`).
const MEADOW: &str = "../../fixtures/terrain/art/meadow.png";

fn session(terrains: &str, rows: &str, legend: &str, tile: u32) -> Result<Session, String> {
    spelled(terrains, "meadow.png", (rows, legend, tile))
}

/// [`session`] with the map's picture spelled `image`.
fn spelled(terrains: &str, image: &str, (rows, legend, tile): (&str, &str, u32)) -> Result<Session, String> {
    let project = format!("scene = \"s.toml\"\n\n{terrains}");
    let scene = format!(
        "[map]\nTransform = {{ x = 0, y = 0 }}\n\n[map.Tilemap]\nimage = \"{image}\"\ntile = {tile}\nlegend = \"{legend}\"\nrows = \"\"\"\n{rows}\n\"\"\"\n"
    );
    let picture = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(MEADOW)).unwrap();
    let files = vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("meadow.png".to_owned(), picture),
    ];
    Session::from_files(Path::new("game.toml"), files).map_err(|error| error.to_string())
}

/// What a check of the game says, a line a problem.
fn said(terrains: &str, rows: &str, legend: &str, tile: u32) -> Vec<String> {
    let game = session(terrains, rows, legend, tile).expect("the game loads");
    game.problems().into_iter().map(|problem| problem.message).collect()
}

/// A set of two tiles of grass: alone, and with grass all round.
const TWO: &str = "[terrains.grass]\nimage = \"meadow.png\"\nmatch = \"both\"\nkeys = \"\"\"\n... ggg\n.g. ggg\n... ggg\n\"\"\"\n";

#[test]
fn a_map_with_every_arrangement_keyed_has_nothing_said() {
    assert!(said(TWO, "...\n.g.\n...", "", 16).is_empty());
    assert!(said(TWO, "gg\ngg", "", 16).is_empty(), "the edge runs on: every cell has grass all round");
}

#[test]
fn an_arrangement_no_key_has_is_named_with_its_place_and_what_is_drawn_meanwhile() {
    let said = said(TWO, "....\n.gg.\n....", "", 16);
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(
        said[0],
        "W1206 s.toml: `map` has terrain `g` of the terrain set of meadow.png with no tile for the neighbours .../.gg/... (first at column 1, line 1 of its rows from 0 at the top; 1 in all): it draws the tile at column 0, row 0 of the picture meanwhile. Draw a tile for it and add its key, `.../.gg/...`, to the set's `keys`, or change the map."
    );
    assert!(said[1].contains("neighbours .../gg./..."), "{said:?}");
}

#[test]
fn a_map_that_spells_the_set_s_picture_otherwise_draws_and_is_checked_by_the_set() {
    // The set is drawn on `meadow.png`; the map names `./meadow.png`, the same file.
    let game = spelled(TWO, "./meadow.png", ("....\n.gg.\n....", "", 16)).expect("the game loads");
    let said: Vec<String> = game.problems().into_iter().map(|problem| problem.message).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].starts_with("W1206 s.toml: `map` has terrain `g` of the terrain set of ./meadow.png"),
        "{said:?}"
    );
}

#[test]
fn a_legend_character_that_is_a_terrain_is_the_legend_s_and_said() {
    let said = said(TWO, "g", "g", 16);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("W1207 s.toml: `map` has `g` in its legend"), "{said:?}");
}

#[test]
fn a_corner_set_on_cells_of_an_odd_size_is_said() {
    let corners =
        "[terrains.c]\nimage = \"meadow.png\"\nmatch = \"corners\"\nkeys = \"\"\"\ngg\ngg\n\"\"\"\n";
    let said = said(corners, "g", "", 15);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("W1208 s.toml: `map` has cells 15 by 15"), "{said:?}");
}

#[test]
fn a_set_s_mistakes_are_refused_at_their_line() {
    let refused = |terrains: &str| session(terrains, "g", "", 16).err().expect("refused");
    // The keys' third line, the file's ninth, ends two characters short of a block.
    let short = "[terrains.grass]\nimage = \"meadow.png\"\nmatch = \"both\"\nkeys = \"\"\"\n... ...\n.g. .g.\n... .\n\"\"\"\n";
    let error = refused(short);
    assert!(error.starts_with("game.toml: E0408 line 9: `terrains.grass.keys` has `... .`"), "{error}");
    let error = refused("[terrains.grass]\nimage = \"meadow.png\"\nmatch = \"blob\"\nkeys = \"g\"\n");
    assert!(error.starts_with("game.toml: E0408 line 5: `terrains.grass.match` is \"blob\""), "{error}");
    let error = refused("[terrains.grass]\nmatch = \"both\"\nkeys = \"g\"\n");
    assert!(error.contains("`terrains.grass` has no `image`"), "{error}");
    let twice = format!("{TWO}\n{}", TWO.replace("terrains.grass", "terrains.again"));
    let error = refused(&twice);
    // The table's sets are read in the order of their names.
    assert!(
        error.contains("`terrains.grass.image` is \"meadow.png\", which the set `again` is drawn on"),
        "{error}"
    );
    let error =
        refused("[terrains.grass]\nimage = \"meadow.png\"\nmatch = \"both\"\nkeys = \"g\"\nlegend = \"x\"\n");
    assert!(error.starts_with("game.toml: E0404"), "{error}");
}

/// The fixture, served.
fn fixture() -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/terrain/game.toml");
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let answer =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(
        answer["error"].is_null()
            || answer["error"]["message"].as_str().is_some_and(|m| m.starts_with("E0201")),
        "{method}: {answer}"
    );
    answer
}

/// The frame drawn now (with `params`), or `None` on a machine with no graphics adapter.
fn frame(server: &mut Server, params: Value) -> Option<Vec<u8>> {
    let answer = call(server, "frame.capture", params);
    let png = answer["result"]["png"].as_str()?;
    Some(decode(&unbase64(png)).2)
}

/// The frame of the game at `step` of its recording, served afresh.
fn afresh(step: u64) -> Option<Vec<u8>> {
    let mut server = fixture();
    call(&mut server, "game.seek", json!({"step": step}));
    frame(&mut server, json!({}))
}

/// The renderer keeps each terrain map's tiles beside the world: whatever puts another world,
/// or another moment, under it (a seek back and forward, a snapshot put back, a moment drawn
/// aside by `{step}`, `{from}` or a `view`, a script swapped, the game loaded again) draws
/// what a game served afresh at that step draws, pixel for pixel.
#[test]
fn every_way_the_world_is_replaced_draws_the_tiles_a_fresh_game_draws() {
    let mut server = fixture();
    call(&mut server, "game.seek", json!({"step": 150}));
    let Some(now) = frame(&mut server, json!({})) else {
        println!("SKIPPED every_way_the_world_is_replaced_draws_the_tiles_a_fresh_game_draws: no graphics adapter (E0201)");
        return;
    };
    assert!(now == afresh(150).unwrap(), "step 150");
    // The pictures say something: the script dug and filled cells between these steps.
    assert!(afresh(40).unwrap() != now, "steps 40 and 150 are drawn alike");
    let at = |server: &mut Server, step: u64, said: &str| {
        assert!(
            frame(server, json!({})).unwrap() == afresh(step).unwrap(),
            "{said}: not the frame of step {step} afresh"
        );
    };
    call(&mut server, "game.seek", json!({"step": 40}));
    at(&mut server, 40, "a seek back");
    call(&mut server, "game.seek", json!({"step": 120}));
    at(&mut server, 120, "a seek forward");
    let id = call(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    call(&mut server, "game.step", json!({"steps": 30}));
    at(&mut server, 150, "stepped on past a write");
    call(&mut server, "game.restore", json!({"id": id}));
    at(&mut server, 120, "a snapshot put back");
    assert!(frame(&mut server, json!({"step": 60})).unwrap() == afresh(60).unwrap(), "a moment drawn aside");
    at(&mut server, 120, "the game after a moment drawn aside");
    frame(&mut server, json!({"from": id, "steps": 30})).unwrap();
    at(&mut server, 120, "the game after a snapshot played aside");
    frame(&mut server, json!({"view": {"left": 0, "bottom": 0, "right": 160, "top": 96}})).unwrap();
    at(&mut server, 120, "the game after a view");
    let dig = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/terrain/dig.luau"),
    )
    .unwrap();
    call(&mut server, "script.reload", json!({"name": "dig.luau", "source": format!("{dig}\n-- again\n")}));
    at(&mut server, 120, "a script swapped");
    call(&mut server, "game.reset", json!({}));
    at(&mut server, 0, "the game loaded again");
}

/// What a terrain brush reads: `game.info` lists the sets with their terrains, and
/// `frame.at` says which terrain a map's cell under a pixel draws, none for a legend's tile.
#[test]
fn game_info_lists_the_sets_and_frame_at_says_the_terrain_under_a_pixel() {
    let mut server = fixture();
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(
        info["result"]["terrains"],
        json!([
            {"name": "meadow", "image": "art/meadow.png", "match": "both", "terrains": "g"},
            {"name": "shore", "image": "art/shore.png", "match": "corners", "terrains": "sw"},
        ])
    );
    // Every map cell under a grid of pixels, by the terrain frame.at says it draws.
    let mut seen = std::collections::BTreeMap::new();
    for y in (8..192).step_by(16) {
        for x in (8..320).step_by(16) {
            let answer = call(&mut server, "frame.at", json!({"x": x, "y": y}));
            for hit in answer["result"]["hits"].as_array().into_iter().flatten() {
                if !hit["tile"].is_null() {
                    *seen.entry(hit["tile"]["terrain"].to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    for terrain in ["\"g\"", "\"s\"", "\"w\"", "null"] {
        assert!(seen.contains_key(terrain), "{terrain} under no pixel: {seen:?}");
    }
}
