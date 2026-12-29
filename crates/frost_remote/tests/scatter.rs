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

/// `fixtures/sward`'s files, its scene and its scatter's lines as `keep` leaves them.
fn sward(keep: fn(&str) -> bool) -> Vec<(String, Vec<u8>)> {
    let from = fixtures().join("../sward");
    let mut files = Vec::new();
    for folder in ["", "art"] {
        for entry in std::fs::read_dir(from.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let name = path.strip_prefix(&from).unwrap().to_str().unwrap().replace('\\', "/");
                let mut bytes = std::fs::read(&path).unwrap();
                if name == "scene.toml" || name.ends_with(".scatter.toml") {
                    let text = String::from_utf8(bytes).unwrap();
                    let kept = text.lines().filter(|line| keep(line)).map(|line| format!("{line}\n"));
                    bytes = kept.collect::<String>().into_bytes();
                }
                files.push((name, bytes));
            }
        }
    }
    files
}

#[test]
fn what_grows_is_drawn_and_never_moves_the_world() {
    let play = |keep: fn(&str) -> bool| {
        let mut session = Session::from_files(std::path::Path::new("game.toml"), sward(keep)).unwrap();
        for _ in 0..10 {
            session.step().unwrap();
        }
        session
    };
    let (mut all, mut fewer) = (play(|_| true), play(|line| !line.contains("\"turf.glb\"")));
    assert_eq!(all.checksum(), fewer.checksum(), "the turf is no part of the world");
    let [Ok(all), Ok(fewer)] = [&mut all, &mut fewer].map(|session| session.capture().map(|frame| frame.png))
    else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert_ne!(all, fewer, "and it is drawn");
}

/// A kind grown round the eye has no places to draw from far pictures, whatever its triangles.
#[test]
fn what_grows_has_no_far_pictures_and_the_same_model_strewn_has() {
    let far = |grown: bool| {
        let mut files = sward(|_| true);
        // One triangle five thousand times over, two metres tall.
        let (count, corners) = (5000 * 3, "AAAAAAAAAAAAAAAAAACAPAAAAAAAAAAAAAAAAAAAAEAAAAAA");
        let (long, bytes, indices) = (count * 2, 36 + count * 2, "AAABAAIA".repeat(5000));
        let model = format!(
            r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.015625,2,0]}},{{"bufferView":1,"componentType":5123,"count":{count},"type":"SCALAR"}}],"bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":{long}}}],"buffers":[{{"byteLength":{bytes},"uri":"data:application/octet-stream;base64,{corners}{indices}"}}]}}"#
        );
        let grown = if grown { ", grown = true, far = [20, 30]" } else { "" };
        let scatter = format!(
            "ground = \"land.ground.toml\"\nkinds = [{{ model = \"many.gltf\", density = 1{grown} }}]\n"
        );
        files.retain(|(name, _)| name != "art/sward.scatter.toml");
        files.push(("art/sward.scatter.toml".to_owned(), scatter.into_bytes()));
        files.push(("art/many.gltf".to_owned(), model.into_bytes()));
        let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        session.far_files().into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    assert_eq!(far(true), Vec::<String>::new());
    assert_eq!(far(false), ["art/many.gltf.vfar"]);
}

#[test]
fn what_grows_on_a_ground_the_scene_has_not_is_e0590_and_says_what_to_write() {
    let files = sward(|line| !line.starts_with("Ground"));
    let Err(error) = Session::from_files(std::path::Path::new("game.toml"), files) else {
        panic!("it loaded")
    };
    let said = error.to_string();
    assert!(said.starts_with("E0590: art/sward.scatter.toml"), "{said}");
    assert!(said.contains("Ground.file = \"art/land.ground.toml\""), "{said}");
}
