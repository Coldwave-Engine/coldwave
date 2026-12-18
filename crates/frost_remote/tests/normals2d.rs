//! 2D normal maps (`parts/lit2d.rs`): a picture's normal map is the picture beside it named
//! `_n`, read in a lit game and then one of its files (packed, watched), and what makes a
//! player have them (`Session::normaled`); one of another size is not drawn and is said
//! (W1217), and so is one beside an atlas's sheet, whose pages are lit flat (W1218). An unlit
//! game reads none.

use std::path::{Path, PathBuf};

use frost_remote::Session;

fn art(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lights2d/art");
    std::fs::read(root.join(name)).unwrap()
}

const LIT: &str = "[night]\nLight = { kind = \"ambient\", color = 0x283048 }\n\n\
[lamp]\nTransform = { x = 10, y = 10 }\nLight = { range = 50 }\n\n\
[shield]\nTransform = { x = 20, y = 20 }\nSprite = { image = \"art/shield.png\", w = 24, h = 24 }\n";

/// A game of `scene` with the shield's picture and, beside it, `normal` as its normal map.
fn game(scene: &str, normal: Option<Vec<u8>>, more: Vec<(&str, Vec<u8>)>) -> Session {
    let mut files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\n".to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("art/shield.png".to_owned(), art("shield.png")),
    ];
    files.extend(normal.map(|normal| ("art/shield_n.png".to_owned(), normal)));
    files.extend(more.into_iter().map(|(name, bytes)| (name.to_owned(), bytes)));
    Session::from_files(Path::new("game.toml"), files).expect("the game loads")
}

fn said(session: &Session) -> Vec<String> {
    session.problems().into_iter().map(|problem| problem.message).collect()
}

#[test]
fn a_lit_game_reads_a_pictures_normal_map_beside_it_and_ships_it() {
    let session = game(LIT, Some(art("shield_n.png")), vec![]);
    assert!(session.normaled(), "a lit game with a normal map has them");
    assert!(session.files().contains(&PathBuf::from("art/shield_n.png")), "{:?}", session.files());
    assert_eq!(said(&session), Vec::<String>::new());
    // The fixture: a tileset's and a sprite's.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lights2d");
    for (game, normaled) in [("normals.toml", true), ("game.toml", false), ("shadows.toml", false)] {
        let session = Session::load(&fixture.join(game)).unwrap();
        assert_eq!(session.normaled(), normaled, "{game}");
    }
}

#[test]
fn an_unlit_game_reads_no_normal_map() {
    let unlit = LIT
        .replace("Light = { kind = \"ambient\", color = 0x283048 }", "")
        .replace("Light = { range = 50 }", "");
    let session = game(&unlit, Some(art("shield_n.png")), vec![]);
    assert!(!session.normaled());
    assert!(!session.files().contains(&PathBuf::from("art/shield_n.png")));
}

#[test]
fn a_normal_map_of_another_size_is_said_and_not_drawn() {
    let session = game(LIT, Some(art("stones_n.png")), vec![]);
    assert!(!session.normaled(), "not taken: the picture is lit flat");
    let got = said(&session);
    assert!(
        got.iter().any(|line| line
            .starts_with("W1217 art/shield_n.png: the normal map of art/shield.png is 48 by 16 pixels and its picture 24 by 24")),
        "{got:?}"
    );
}

#[test]
fn a_normal_map_beside_an_atlas_s_sheet_is_said() {
    let atlas = b"sheet = \"shield.png\"\ngrid = [12, 12]\nnames = [\"a\", \"b\"]\n".to_vec();
    let scene = LIT.replace(
        "Sprite = { image = \"art/shield.png\", w = 24, h = 24 }",
        "Sprite = { image = \"art/shields.atlas.toml\", frame = \"a\", w = 12, h = 12 }",
    );
    let more = vec![("art/shields.atlas.toml", atlas)];
    let session = game(&scene, Some(art("shield_n.png")), more);
    let got = said(&session);
    assert!(
        got.iter().any(|line| line.starts_with(
            "W1218 art/shields.atlas.toml: its sheet shield.png has a normal map beside it, shield_n.png, and an atlas's pages are lit flat"
        )),
        "{got:?}"
    );
}
