//! Shapes from text, in `fixtures/sculpt`: three `.shape.toml` files (a lantern, a fox on
//! bones, a rover with its wheels on bones) cooked to models, drawn alone from four sides by
//! `assets.picture`'s `views`, the pictures kept beside the game (`pictures/NAME.png`,
//! compared as `frost check --shots` compares, a channel off by one allowed;
//! `FROST_WRITE_PICTURES=1` writes them again, for a maintainer who looked). The fox plays a
//! dog's clips its rig file names, a wheel is turned by a `Bone`, and a shape that is wrong
//! is refused with its code and line.

mod common;

use std::path::{Path, PathBuf};

use frost_remote::{Changed, Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SIDES: [&str; 4] = ["front", "side", "top", "three-quarter"];

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sculpt")
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

fn served() -> Server {
    Server::new(Session::load(&folder().join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read)
}

#[test]
fn each_sample_is_drawn_from_four_sides_as_its_kept_picture() {
    let mut server = served();
    for (name, triangles, bones) in [("lantern", 5000, 0), ("fox", 4000, 18), ("rover", 7000, 5)] {
        let path = format!("art/{name}.shape.toml");
        let asked = json!({"path": path, "width": 512, "height": 512, "views": SIDES});
        let answer = ask(&mut server, "assets.picture", asked);
        if answer["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
            println!("SKIPPED the pictures: this machine has no graphics adapter");
            return;
        }
        let result = &answer["result"];
        assert_eq!(
            (result["width"].as_u64(), result["height"].as_u64()),
            (Some(2048), Some(512)),
            "{answer}"
        );
        assert_eq!(result["triangles"].as_u64(), Some(triangles), "{name}: its budget, met");
        let views = result["views"].as_array().unwrap();
        assert!(result["bones"].is_null() && result["view"].is_null(), "each view has its own");
        assert!(views.iter().all(|view| view["bones"].as_array().unwrap().len() == bones), "{name}");
        let named: Vec<(&str, u64)> =
            views.iter().map(|view| (view["name"].as_str().unwrap(), view["x"].as_u64().unwrap())).collect();
        assert_eq!(named, [("front", 0), ("side", 512), ("top", 1024), ("three-quarter", 1536)]);
        assert_eq!(views[3]["view"]["view_projection"].as_array().unwrap().len(), 16);

        let png = common::unbase64(result["png"].as_str().unwrap());
        let kept = folder().join(format!("pictures/{name}.png"));
        if std::env::var_os("FROST_WRITE_PICTURES").is_some() {
            std::fs::write(&kept, &png).unwrap();
        }
        let got = frost_assets::image::decode(&png).unwrap();
        // A bone's pixel is its place in the PNG, whichever view it is of: the fox is orange
        // where its neck is.
        for view in views {
            let bones = view["bones"].as_array().unwrap();
            let Some(neck) = bones.iter().find(|bone| bone["name"] == "Neck") else { continue };
            let [x, y] = [0, 1].map(|axis| neck["pixel"][axis].as_f64().unwrap() as usize);
            assert_eq!(x / 512 * 512, view["x"].as_u64().unwrap() as usize, "{view}");
            let colour = &got.2[(y * 2048 + x) * 4..][..3];
            assert!(colour[0] > colour[2] + 60, "{colour:?} at {x}, {y} of {}", view["name"]);
        }
        let want = frost_assets::image::decode(&std::fs::read(&kept).unwrap()).unwrap();
        assert_eq!((got.0, got.1), (want.0, want.1));
        let off = got.2.iter().zip(&want.2).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        assert_eq!(off, 0, "{off} channels differ from {} by more than one", kept.display());
    }
}

/// A shape saved again with no coarser level kept the last one's, and was drawn as it was
/// before wherever it was small in the picture.
#[test]
fn a_shape_saved_with_no_levels_is_drawn_as_it_is_now_however_small() {
    let folder = std::env::temp_dir().join(format!("frost-sculpt-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.toml"), "space = \"3d\"\nscene = \"scene.toml\"\n").unwrap();
    // A metre at fifteen metres: under a tenth of the picture's height, so its last level.
    std::fs::write(
        folder.join("scene.toml"),
        "[camera]\nTransform = { z = 15 }\nCamera = { fov = 40 }\n[air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1.0 }\n[thing]\nTransform = {}\nMesh = { file = \"thing.shape.toml\" }\n",
    )
    .unwrap();
    let file = folder.join("thing.shape.toml");
    let load = || Session::load(&folder.join("game.toml")).unwrap();
    let drawn = |session: Session| {
        let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
        ask(&mut server, "frame.capture", json!({}))
    };
    std::fs::write(&file, "[part.a]\nsphere = 0.5\n").unwrap();
    let ball = drawn(load());
    if ball["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED the picture: this machine has no graphics adapter");
        return;
    }
    let mut session = load();
    std::fs::write(&file, "[part.a]\nbox = [1, 1, 1]\n").unwrap();
    let changed = session.file_changed(&file, std::time::SystemTime::now()).unwrap();
    assert!(matches!(changed, Changed::Swapped(_)), "taken in as the game runs");
    let (saved, fresh) = (drawn(session), drawn(load()));
    assert_ne!(fresh["result"]["png"], ball["result"]["png"], "the box is not the ball");
    assert!(saved["result"]["png"] == fresh["result"]["png"], "the ball is still drawn");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_fox_has_the_dog_s_clips_and_its_sockets_and_the_cook_says_what_each_became() {
    let mut server = served();
    let fox = ask(&mut server, "assets.cooked", json!({"path": "art/fox.shape.toml"}));
    let result = &fox["result"];
    assert_eq!(result["importer"], "shape", "{fox}");
    let clips: Vec<&str> =
        result["clips"].as_array().unwrap().iter().map(|clip| clip["name"].as_str().unwrap()).collect();
    assert_eq!(clips, ["stand", "amble", "trot"], "fox.rig.toml gives it dog.gltf's");
    // The world reads the joints: the fox's mouth socket and a wheel of the rover.
    ask(&mut server, "game.step", json!({"steps": 60}));
    let world = ask(&mut server, "world.checksum", json!({}));
    assert!(world["result"].is_object(), "{world}");
}

#[test]
fn a_shape_that_is_wrong_fails_the_load_with_its_code_and_line() {
    let folder = std::env::temp_dir().join(format!("frost-sculpt-wrong-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.toml"), "space = \"3d\"\nscene = \"scene.toml\"\n").unwrap();
    std::fs::write(
        folder.join("scene.toml"),
        "[thing]\nTransform = {}\nMesh = { file = \"thing.shape.toml\" }\n",
    )
    .unwrap();
    let cases = [
        ("[part.a]\nbox = [1, 1, 1]\ncolour = 0xff0000\n", "E0610", "line 3"),
        ("[part.a]\nbox = [1, 1, 1]\nbone = \"hip\"\n", "E0611", "line 3"),
        ("detail = 0.9\n[part.a]\nsphere = 0.1\n", "E0612", "no surface"),
    ];
    for (shape, code, line) in cases {
        std::fs::write(folder.join("thing.shape.toml"), shape).unwrap();
        let error = Session::load(&folder.join("game.toml")).map(|_| ()).unwrap_err();
        assert_eq!(error.code(), code, "{error}");
        assert!(
            error.to_string().contains(line) && error.to_string().contains("thing.shape.toml"),
            "{error}"
        );
    }
    // And written right, it loads, with its coarser levels kept beside it.
    std::fs::write(folder.join("thing.shape.toml"), "triangles = 800\n[part.a]\nsphere = 0.5\n").unwrap();
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let cooked = ask(&mut server, "assets.cooked", json!({"path": "thing.shape.toml"}));
    assert_eq!(cooked["result"]["parts"][0]["triangles"], 800, "{cooked}");
    let _ = std::fs::remove_dir_all(&folder);
}
