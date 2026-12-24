//! `game.info`'s `cooked`: what loading the game cooked now and what it took from the cook's
//! cache, and why it cooked: no cache ("off"), the engine's importer changed since a
//! program last cooked in the cache ("importers"), or the game's files are new or changed
//! ("files"). The cache a program cooks through is the process's, named once, so this is
//! the file's only test.

mod common;

use std::fs;
use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn cooked(files: Vec<(String, Vec<u8>)>) -> Value {
    asked(Session::from_files(Path::new("game.toml"), files).unwrap())
}

fn asked(session: Session) -> Value {
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.info", "params": {}});
    let reply = send(&mut server, &request.to_string());
    assert!(reply["error"].is_null(), "{reply}");
    reply["result"]["cooked"].clone()
}

#[test]
fn a_load_says_what_it_cooked_and_why() {
    let painted = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/painted/art");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nmodels = [\"art/box.gltf\"]\n";
    let scene = "[box]\nTransform = {}\nMesh = { file = \"art/box.gltf\" }\n";
    let files = |model: Vec<u8>| {
        vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            ("art/box.gltf".to_owned(), model),
            ("art/boards.png".to_owned(), fs::read(painted.join("boards.png")).unwrap()),
        ]
    };
    let model = fs::read(painted.join("box.gltf")).unwrap();

    // No cache named: the model is cooked at every load.
    let off = cooked(files(model.clone()));
    assert_eq!((&off["why"], &off["cached"]), (&json!("off"), &json!(0)), "{off}");
    assert!(off["fresh"].as_u64().unwrap() >= 1 && off["ms"].is_u64(), "{off}");

    // A cache a program with an older model importer cooked in: the model is cooked again,
    // because of the importer. (Its picture beside it is read at the first draw, and this
    // game draws nothing, so the load counts the model alone.)
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_remote_cold_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let now = frost_assets::Importer::all();
    let older: String = now
        .iter()
        .map(|importer| {
            let version = if importer.name == "model" { importer.version - 1 } else { importer.version };
            format!("{} {version} {}\n", importer.name, importer.code)
        })
        .collect();
    fs::write(folder.join("importers"), older).unwrap();
    assert!(frost_remote::cook_pictures(frost_assets::Cache::at(&folder), "desktop"));
    let again = cooked(files(model.clone()));
    assert_eq!(
        (&again["why"], &again["fresh"], &again["cached"]),
        (&json!("importers"), &json!(1), &json!(0)),
        "{again}"
    );
    let kept = fs::read_to_string(folder.join("importers")).unwrap();
    let expected: String = now
        .iter()
        .map(|importer| format!("{} {} {}\n", importer.name, importer.version, importer.code))
        .collect();
    assert_eq!(kept, expected, "the load wrote this program's importers into the cache");

    // The same files again: everything from the cache, nothing to say why.
    let warm = cooked(files(model.clone()));
    assert_eq!(
        (&warm["why"], &warm["fresh"], &warm["cached"]),
        (&json!(null), &json!(0), &json!(1)),
        "{warm}"
    );

    // The model's file changed: it is cooked again, because of the file.
    let mut changed = model.clone();
    changed.push(b'\n');
    let model_again = || model.clone();
    let edited = cooked(files(changed));
    assert_eq!(
        (&edited["why"], &edited["fresh"], &edited["cached"]),
        (&json!("files"), &json!(1), &json!(0)),
        "{edited}"
    );

    // Drawn: the picture beside the model is cooked at the first frame, and counted. It is
    // not in the cache yet, and its importer did not change: because of the file.
    let mut drawn = Session::from_files(Path::new("game.toml"), files(model_again())).unwrap();
    match drawn.capture() {
        Ok(_) => {
            let after = asked(drawn);
            assert_eq!(
                (&after["why"], &after["fresh"], &after["cached"]),
                (&json!("files"), &json!(1), &json!(1)),
                "the model from the cache, its picture cooked for the first frame: {after}"
            );
        }
        Err(error) => println!("SKIPPED the drawn half: {error}"),
    }
    a_blob_let_go_of_while_a_game_plays_is_cooked_again(&folder);
    fs::remove_dir_all(&folder).unwrap();
}

/// A view ring reads a model's picture from the cache a level at a time, long after the load:
/// with every blob taken away in between, the finer level is the same picture, and the blob
/// is there again.
fn a_blob_let_go_of_while_a_game_plays_is_cooked_again(folder: &Path) {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/finer/game.toml");
    let blobs = || {
        let folders = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap());
        let folders = folders.filter(|entry| entry.file_name().len() == 2).map(|entry| entry.path());
        folders.flat_map(|folder| fs::read_dir(folder).unwrap()).map(|entry| entry.unwrap().path())
    };
    // The far end first, where the near boards are seen coarse; then the near one.
    let near = |let_go: bool| {
        let mut session = Session::load(&game).unwrap();
        session.seek(150).unwrap();
        let far = session.capture().ok()?.png;
        if let_go {
            blobs().for_each(|blob| fs::remove_file(blob).unwrap());
        }
        session.seek(33).unwrap();
        let near = session.capture().unwrap().png;
        assert_ne!(far, near);
        Some(near)
    };
    let Some(whole) = near(false) else { return println!("SKIPPED: no graphics adapter") };
    assert!(near(true).unwrap() == whole, "another picture");
    assert!(blobs().count() > 0, "what it read again is kept again");
}
