//! A tilemap's clips (`Tilemap.clips`): a character that plays a clip of `[clips]`, refused
//! (`E0589`) where the entry names no clip of the game or is not written as one. What the
//! clips draw is `frost_render`'s `tilemap.rs` tests; the game is `fixtures/tiles`.

use std::path::Path;

use frost_remote::Session;

const TILES: &str = "../../fixtures/tiles/art/tiles.png";

/// A game of one map whose `clips` are `clips`, and the clip `water`.
fn load(clips: &str) -> Result<Session, String> {
    let project = "scene = \"s.toml\"\n\n[clips]\nwater = { frame = [8, 8], at = [32, 56], count = 4, fps = 4 }\nwave = { frame = [8, 8], at = [32, 56], count = 2, fps = 4 }\n";
    let scene = format!(
        "[map]\nTransform = {{ x = 0, y = 0 }}\n\n[map.Tilemap]\nimage = \"tiles.png\"\ntile = 8\nlegend = \"#\"\nrows = \"#~\"\nclips = \"{clips}\"\n"
    );
    let picture = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(TILES)).unwrap();
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("tiles.png".to_owned(), picture),
    ];
    Session::from_files(Path::new("game.toml"), files).map_err(|error| error.to_string())
}

#[test]
fn a_map_plays_the_clips_its_characters_name_and_refuses_one_the_game_has_not() {
    assert!(load("~ = water").is_ok());
    assert!(load(" ~=water , # = wave ").is_ok(), "spaces round them; the legend's `#` plays a clip too");
    let error = load("~ = watr").err().expect("no such clip");
    assert!(error.starts_with("E0589: the Tilemap of entity e"), "{error}");
    assert!(error.contains("plays the clip \"watr\" in `clips`, which is not a clip of this game. Did you mean \"water\"? Its clips: water, wave."), "{error}");
    let error = load("~water").err().expect("not written as one");
    assert!(
        error.contains("has \"~water\" in `clips`, which is not a character, `=` and the name of a clip."),
        "{error}"
    );
}
