//! A process's first picture is the settled one: every 3D game of the engine's own,
//! drawn twice at one step with nothing between, gives the same bytes both times. A
//! pipeline's first draws of a mesh or a picture read the picture's levels otherwise at the
//! edges of surfaces on an Apple card, so a game's first shot failed now and then; a picture
//! that is read back is drawn again when it holds one (`Gfx::drew_anew`).
//! `frost_cli`'s `tests/repeats.rs` holds a scene made to show it, across processes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::load_game;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every 3D game of a folder of games: each `game.toml` one folder down.
fn games(folder: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("game.toml"))
        .filter(|game| fs::read_to_string(game).is_ok_and(|text| text.contains("space = \"3d\"")))
        .collect();
    found.sort();
    found
}

#[test]
fn every_3d_game_s_first_picture_is_the_picture_drawn_after_it() {
    let all: Vec<PathBuf> = ["fixtures", "demos", "stress"].into_iter().flat_map(games).collect();
    assert!(all.len() > 30, "the 3D games were found: {}", all.len());
    let mut differ = Vec::new();
    for game in &all {
        let Some(mut session) = load_game(game) else { continue };
        session.step_recorded().unwrap();
        let first = match session.pixels() {
            Ok(first) => first,
            Err(error) if error.code() == "E0201" => {
                println!("SKIPPED: this machine has no graphics adapter");
                return;
            }
            Err(error) => panic!("{}: {error}", game.display()),
        };
        let again = session.pixels().unwrap();
        assert_eq!((first.0, first.1), (again.0, again.1), "{}", game.display());
        let apart =
            first.2.as_chunks::<4>().0.iter().zip(again.2.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
        if apart > 0 {
            differ.push(format!("{}: {apart} pixels", game.display()));
        }
    }
    assert!(
        differ.is_empty(),
        "the first picture differs from the one drawn after it:\n{}",
        differ.join("\n")
    );
}
