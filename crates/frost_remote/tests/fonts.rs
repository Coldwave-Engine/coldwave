//! Text styles through a session: the project's `[fonts]`, loaded and asked for.

mod common;

use std::path::Path;

use common::fixtures;
use frost_remote::Session;

fn load(project: &str, scene: &str, fonts: &[(&str, Vec<u8>)]) -> Result<Session, frost_remote::RemoteError> {
    let mut files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    files.extend(fonts.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.clone())));
    Session::from_files(Path::new("game.toml"), files)
}

fn block() -> Vec<u8> {
    std::fs::read(fixtures().join("../fonts/Block.ttf")).unwrap()
}

#[test]
fn the_fonts_fixture_loads_its_styles_and_says_it_has_them() {
    let session = Session::load(&fixtures().join("../fonts/game.toml")).unwrap();
    assert!(session.styled());
    assert_eq!(session.warnings(), [] as [String; 0]);
    let watched: Vec<String> =
        session.files().iter().map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
    // A style's files are watched with the game; DejaVu, named by both styles, is one
    // file: watched once, and exported and counted once.
    assert_eq!(watched, ["game.toml", "scene.toml", "DejaVuSans.ttf", "Block.ttf"]);
    assert!(!Session::load(&fixtures().join("../glow/game.toml")).unwrap().styled());
}

#[test]
fn a_style_that_cannot_be_loaded_or_is_asked_for_in_vain_fails_the_load_and_says_what_to_do() {
    let project = "scene = \"scene.toml\"\n\n[fonts]\nbody = { files = [\"Block.ttf\"], size = 16 }\n";
    let plain = "[a]\nTransform = {}\nText = { text = \"A\" }\nFont = { style = \"body\" }\n";
    assert!(load(project, plain, &[("Block.ttf", block())]).is_ok());

    let error = load(project, plain, &[("Block.ttf", b"<svg></svg> is not a font".to_vec())]).err().unwrap();
    assert_eq!(
        error.to_string(),
        "game.toml: E1201: font 1 of the text style `body` is not a font the engine reads. Use a TrueType or OpenType file (.ttf or .otf); a .woff, a .woff2 and a bitmap font are not read."
    );
    assert_eq!(error.code(), "E1201");

    let error = load(project, plain, &[]).err().unwrap();
    assert_eq!(error.code(), "E0401", "a font file that is not there: {error}");

    let asks = "[a]\nTransform = {}\nText = { text = \"A\" }\nFont = { style = \"title\" }\n";
    let error = load(project, asks, &[("Block.ttf", block())]).err().unwrap();
    assert_eq!(
        error.to_string(),
        "E0429: the `Font` of entity e0.0 asks for the text style \"title\", which the game does not have. Its styles: body. Declare \"title\" under `[fonts]` in the project file, or leave `style` empty for the built-in font. See `frost reference ui`."
    );
}

#[test]
fn a_check_finds_a_font_that_asks_for_a_style_the_game_does_not_have() {
    // A bare scene has no styles at all; before, it passed a check and failed to run.
    let asks = "[a]\nTransform = {}\nText = { text = \"A\" }\nFont = { style = \"title\" }\n";
    let bare = Session::from_files(Path::new("scene.toml"), [("scene.toml".to_owned(), "")]).unwrap();
    let mut bare = bare;
    bare.put_file("scene.toml", asks);
    let problems = bare.problems();
    let found: Vec<_> = problems.iter().map(|problem| (problem.error, problem.code.as_str())).collect();
    assert_eq!(found, [(true, "E0429")], "{problems:?}");
    assert!(problems[0].message.contains("asks for the text style \"title\""), "{problems:?}");
    let run = Session::from_files(Path::new("scene.toml"), [("scene.toml".to_owned(), asks)]);
    assert_eq!(run.err().unwrap().to_string(), problems[0].message, "what running it says");

    // In a project, in a scene the game only loads later, and once: a style whose file
    // is wrong is said as that, not also as a style nobody has.
    let project = "scene = \"scene.toml\"\nscenes = [\"two.toml\"]\n\n[fonts]\nbody = { files = [\"Block.ttf\"], size = 16 }\n";
    let mut files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), asks.replace("title", "body").into_bytes()),
        ("two.toml".to_owned(), asks.as_bytes().to_vec()),
        ("Block.ttf".to_owned(), block()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files.clone()).unwrap();
    let codes = |session: &Session| session.problems().iter().map(|p| p.code.clone()).collect::<Vec<_>>();
    assert_eq!(codes(&session), ["E0429"], "the second scene's");
    files[2].1 = asks.replace("title", "body").into_bytes();
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(codes(&session), [] as [&str; 0]);
    session.put_file("Block.ttf", "not a font");
    assert_eq!(codes(&session), ["E1201"]);
}
