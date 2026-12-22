//! Scatters: `fixtures/meadow`'s places drawn over its painted fields, and drawing data alone:
//! how many there are never moves the world.

mod common;

use common::fixtures;
use frost_remote::Session;

/// `fixtures/meadow` copied into a folder of its own, with its scatter's densities times
/// `times` (none: no `Scatter` at all), loaded and played for ten steps.
fn meadow(name: &str, times: Option<f64>) -> Session {
    let from = fixtures().join("../meadow");
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_scatter_{name}_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("art")).unwrap();
    for entry in std::fs::read_dir(from.join("art")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, folder.join("art").join(path.file_name().unwrap())).unwrap();
    }
    for file in ["game.toml", "scene.toml", "look.luau"] {
        std::fs::copy(from.join(file), folder.join(file)).unwrap();
    }
    let scatter = folder.join("art/meadow.scatter.toml");
    let text = std::fs::read_to_string(&scatter).unwrap();
    match times {
        Some(times) => {
            let mut out = String::new();
            for line in text.lines() {
                let (before, after) = line.split_once("density = ").unwrap_or((line, ""));
                if after.is_empty() {
                    out.push_str(line);
                } else {
                    let (number, rest) = after.split_once(',').unwrap();
                    let more = number.parse::<f64>().unwrap() * times;
                    out.push_str(&format!("{before}density = {more},{rest}"));
                }
                out.push('\n');
            }
            std::fs::write(&scatter, out).unwrap();
        }
        None => {
            let scene = std::fs::read_to_string(folder.join("scene.toml")).unwrap();
            let without: String =
                scene.lines().filter(|line| !line.starts_with("Scatter")).map(|l| format!("{l}\n")).collect();
            std::fs::write(folder.join("scene.toml"), without).unwrap();
        }
    }
    let mut session = Session::load(&folder.join("game.toml")).unwrap();
    for _ in 0..10 {
        session.step().unwrap();
    }
    session
}

#[test]
fn a_scatter_s_places_are_drawn_and_how_many_never_moves_the_world() {
    let (mut few, mut many, mut none) =
        (meadow("few", Some(1.0)), meadow("many", Some(10.0)), meadow("none", None));
    assert_eq!(few.checksum(), many.checksum(), "ten times the places, the same world");
    // The `Scatter` part itself is the world's, as any part is.
    assert_ne!(few.checksum(), none.checksum());
    let pictures = [&mut few, &mut many, &mut none].map(|session| session.capture().map(|frame| frame.png));
    let [Ok(few), Ok(many), Ok(none)] = pictures else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert_ne!(few, none, "its places are drawn");
    assert_ne!(few, many, "and more of them where there are more");
}

#[test]
fn a_scatter_on_a_ground_it_cannot_read_is_e0590() {
    let files = [
        ("game.toml", "space = \"3d\"\nscene = \"s.toml\"\n"),
        ("s.toml", "[field]\nTransform = {}\nScatter = { file = \"f.scatter.toml\" }\n"),
        ("f.scatter.toml", "ground = \"none.ground.toml\"\nkinds = [{ model = \"box\" }]\n"),
    ]
    .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let Err(error) = Session::from_files(std::path::Path::new("game.toml"), files) else {
        panic!("it loaded")
    };
    assert!(error.to_string().starts_with("E0590: f.scatter.toml cannot be scattered"), "{error}");
}
