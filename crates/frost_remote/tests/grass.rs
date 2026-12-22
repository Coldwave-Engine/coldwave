//! Grass: `fixtures/meadow/grass.toml`'s blades grown on its painted grass layer, and
//! drawing data alone: how thick it grows never moves the world.

mod common;

use common::fixtures;
use frost_remote::Session;

/// `fixtures/meadow` copied into a folder of its own, its grass's `Grass` part written as
/// `grass` (none: no `Grass` at all), with `more` things after, loaded and played for ten
/// steps.
fn meadow(name: &str, grass: Option<&str>, more: &str) -> Session {
    let from = fixtures().join("../meadow");
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_grass_{name}_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("art")).unwrap();
    for entry in std::fs::read_dir(from.join("art")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, folder.join("art").join(path.file_name().unwrap())).unwrap();
    }
    for file in ["grass.toml", "look.luau"] {
        std::fs::copy(from.join(file), folder.join(file)).unwrap();
    }
    let scene = std::fs::read_to_string(from.join("grass_scene.toml")).unwrap();
    let scene: String = scene
        .lines()
        .filter_map(|line| match (line.starts_with("Grass"), grass) {
            (true, None) => None,
            (true, Some(grass)) => Some(format!("Grass = {grass}\n")),
            (false, _) => Some(format!("{line}\n")),
        })
        .collect();
    std::fs::write(folder.join("grass_scene.toml"), scene + more).unwrap();
    let mut session = Session::load(&folder.join("grass.toml")).unwrap();
    for _ in 0..10 {
        session.step().unwrap();
    }
    session
}

#[test]
fn grass_is_drawn_thicker_where_it_is_asked_and_drawing_it_never_moves_the_world() {
    let thin = "{ layers = \"0\", density = 20, far = 45 }";
    let thick = "{ layers = \"0\", density = 200, far = 45 }";
    let (mut few, mut many, mut none) =
        (meadow("few", Some(thin), ""), meadow("many", Some(thick), ""), meadow("none", None, ""));
    let before = few.checksum();
    let pictures = [&mut few, &mut many, &mut none].map(|session| session.capture().map(|frame| frame.png));
    assert_eq!(few.checksum(), before, "drawing its blades writes nothing of the world");
    let [Ok(few), Ok(many), Ok(none)] = pictures else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert_ne!(few, none, "its blades are drawn");
    assert_ne!(few, many, "and more of them where it is thicker");
}

/// A second thing on the same ground file, far below, asking another density: the grass is
/// drawn the same frame after frame (the two once took the one model by turns).
#[test]
fn two_things_on_one_ground_file_keep_one_grass() {
    let thick = "{ layers = \"0\", density = 200, far = 45 }";
    let below = "\n[below]\nTransform = { y = -500 }\nGround = { file = \"art/hills.ground.toml\" }\nGrass = { layers = \"0\", density = 20 }\n";
    let mut two = meadow("two", Some(thick), below);
    let (Ok(first), Ok(second)) = (two.capture(), two.capture()) else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert!(first.png == second.png, "the grass is the same model frame after frame");
}
