//! Source notes through the protocol: `assets.from`, `assets.sources`, `W1410` and `W1411`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A picture of 2 by 1 pixels, the first `first`.
fn picture(first: [u8; 4]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    let pixels: Vec<u8> = first.into_iter().chain([9, 9, 9, 255]).collect();
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    file
}

/// A game in a folder of its own: a sprite a service made (with a note and its terms),
/// a sprite a person brought with a licence, and one made by hand with no note.
fn game(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("sources").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    let scene = "[slime]\nTransform = {}\nSprite = { image = \"art/slime.png\" }\n\n[rock]\nTransform = {}\nSprite = { image = \"art/rock.png\" }\n\n[tree]\nTransform = {}\nSprite = { image = \"art/tree.png\" }\n";
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\n").unwrap();
    fs::write(folder.join("scene.toml"), scene).unwrap();
    for file in ["slime", "rock", "tree"] {
        fs::write(folder.join(format!("art/{file}.png")), picture([1, 2, 3, 255])).unwrap();
    }
    folder
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn assets_from_says_changed_after_a_pixel_of_a_noted_file_is_edited() {
    let folder = game("changed");
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    // The hash of the file as it came, as the engine computes it: the same SHA-256 as
    // any other tool's, held to the standard's examples by its own test.
    let came = call(&mut server, "assets.from", json!({"path": "art/slime.png"}))["hash"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(came.starts_with("sha256:") && came.len() == 7 + 64, "{came}");
    let note = format!(
        "service = \"fal\"\nthrough = \"connector\"\nmodel = \"pixel-sheet\"\nasked = \"a slime that bounces\"\nmade = 2026-11-24T14:02:20Z\nlicence = \"\"\ncame = \"{came}\"\n"
    );
    fs::write(folder.join("art/slime.png.from.toml"), note).unwrap();
    fs::write(folder.join("art/slime.png.terms.txt"), "Yours to use.").unwrap();
    fs::write(folder.join("art/rock.png.from.toml"), "from = \"a jam's pack\"\nlicence = \"CC0-1.0\"\n")
        .unwrap();

    let from = call(&mut server, "assets.from", json!({"path": "art/slime.png"}));
    assert_eq!((from["by"].as_str(), from["changed"].as_bool()), (Some("service"), Some(false)), "{from}");
    assert_eq!(from["note"]["asked"], "a slime that bounces");
    assert_eq!(from["note"]["made"], "2026-11-24T14:02:20Z");
    assert_eq!(from["note_file"], "art/slime.png.from.toml");

    // One pixel edited: the note no longer describes the file as it is.
    fs::write(folder.join("art/slime.png"), picture([1, 2, 4, 255])).unwrap();
    let from = call(&mut server, "assets.from", json!({"path": "art/slime.png"}));
    assert_eq!(from["changed"], true, "{from}");
    assert_ne!(from["hash"], from["came"]);

    let tree = call(&mut server, "assets.from", json!({"path": "art/tree.png"}));
    assert_eq!((tree["by"].as_str(), tree["note"].is_null()), (Some("hand"), true), "{tree}");
    let rock = call(&mut server, "assets.from", json!({"path": "art/rock.png"}));
    assert_eq!(
        (rock["by"].as_str(), rock["note_file"].as_str()),
        (Some("brought"), Some("art/rock.png.from.toml"))
    );

    let asked =
        json!({"jsonrpc": "2.0", "id": 2, "method": "assets.from", "params": {"path": "art/none.png"}});
    let unknown = send(&mut server, &asked.to_string());
    assert!(
        unknown["error"]["message"].as_str().unwrap().contains("loads no file \"art/none.png\""),
        "{unknown}"
    );
}

#[test]
fn assets_sources_lists_every_file_and_the_unlicensed_and_check_warns_of_them() {
    let folder = game("listed");
    fs::write(folder.join("art/slime.png.from.toml"), "service = \"fal\"\nmodel = \"pixel-sheet\"\n")
        .unwrap();
    fs::write(folder.join("art/rock.png.from.toml"), "licence = \n").unwrap();
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let sources = call(&mut server, "assets.sources", json!({}));
    let files = sources["files"].as_array().unwrap();
    let paths: Vec<&str> = files.iter().map(|file| file["path"].as_str().unwrap()).collect();
    assert_eq!(paths[..2], ["game.toml", "scene.toml"], "in the order a load lists them: {paths:?}");
    assert!(paths.contains(&"art/tree.png"), "{paths:?}");
    assert_eq!(sources["unlicensed"], json!(["art/slime.png"]));
    let slime = files.iter().find(|file| file["path"] == "art/slime.png").unwrap();
    assert_eq!((slime["service"].as_str(), slime["noted"].as_bool()), (Some("fal"), Some(true)));
    // A note that does not parse is a problem of the answer, never of the game.
    let rock = files.iter().find(|file| file["path"] == "art/rock.png").unwrap();
    assert_eq!(rock["noted"], false);
    assert!(rock["problem"].as_str().unwrap().starts_with("art/rock.png.from.toml:1: "), "{rock}");

    let checked = call(&mut server, "game.check", json!({}));
    assert_eq!(checked["errors"], 0, "{checked}");
    let problems = checked["problems"].as_array().unwrap();
    let warned: Vec<&Value> = problems.iter().filter(|problem| problem["code"] == "W1410").collect();
    assert_eq!(warned.len(), 1, "{checked}");
    assert_eq!(warned[0]["file"], "art/slime.png");
    assert!(warned[0]["message"]
        .as_str()
        .unwrap()
        .contains("made by fal (pixel-sheet), and names no licence and no terms are saved"));
    assert!(!problems.iter().any(|problem| problem["code"] == "W1411"), "{checked}");

    // The service's terms saved beside it are enough: the engine cannot judge them.
    fs::write(folder.join("art/slime.png.terms.txt"), "Yours to use in games.").unwrap();
    let sources = call(&mut server, "assets.sources", json!({}));
    assert_eq!(sources["unlicensed"], json!([]));
    let slime =
        sources["files"].as_array().unwrap().iter().find(|file| file["path"] == "art/slime.png").unwrap();
    assert_eq!(slime["terms"], "art/slime.png.terms.txt");

    // A note whose file was renamed or deleted without it is a warning, and the game
    // ignores it.
    fs::write(folder.join("art/gone.png.from.toml"), "service = \"fal\"\n").unwrap();
    let checked = call(&mut server, "game.check", json!({}));
    let problems = checked["problems"].as_array().unwrap();
    let orphans: Vec<&Value> = problems.iter().filter(|problem| problem["code"] == "W1411").collect();
    assert_eq!(orphans.len(), 1, "only the note with no file: {checked}");
    assert_eq!(orphans[0]["file"], "art/gone.png.from.toml");
    assert!(orphans[0]["message"]
        .as_str()
        .unwrap()
        .starts_with("W1411 art/gone.png.from.toml: a source note for art/gone.png, which is not there"));
    assert_eq!(checked["errors"], 0, "{checked}");
}
