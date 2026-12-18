//! An export's .NET load kept (`session/recall.rs`): a second export of a game in C# that
//! nothing changed takes its load from the record of the first, and every kind of input the
//! load reads or looks for is noticed: changed, it is a miss; put back, the record is used
//! again. And a hit, checked against a real load, answers what the export reads as that
//! load does, though the game's `OnScene` made things a feature could follow.
#![cfg(all(feature = "dotnet", feature = "protocol"))]

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::Session;

const MAIN: &str = r#"using Coldwave;
[State] public struct Kept { public int Steps; }
public static class Main {
    public static void OnScene(string scene, ref Kept kept) {
        // What a script could change that an export might follow: things drawn, written.
        Thing made = World.Spawn("Transform", "Sprite", "Text", name: "made");
        World.Set(made, "Transform", "x", Help.Twice(3));
    }
    public static void Step(float dt, ref Kept kept) { kept.Steps += Help.Twice(1); }
}
"#;

const HELP: &str = "public static class Help { public static int Twice(int x) => x * 2; }\n";

const GAME: &str = r#"scene = "scene.toml"
scripts = ["main.cs"]
libraries = ["lib/help.cs"]
images = ["art/dot.png"]
"#;

const SCENE: &str =
    "[hero]\nTransform = { x = 1, y = 2 }\nSprite = { image = \"art/hero.atlas.toml\", frame = \"idle\" }\n";

/// A game in a folder of its own under the build folder, with an atlas whose pictures are
/// listed from a folder.
fn game(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("kept-load").join(name);
    let _ = fs::remove_dir_all(&folder);
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/atlas/art");
    fs::create_dir_all(folder.join("art/hero")).unwrap();
    fs::create_dir_all(folder.join("lib")).unwrap();
    for entry in fs::read_dir(art.join("hero")).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), folder.join("art/hero").join(entry.file_name())).unwrap();
    }
    fs::copy(art.join("hero.atlas.toml"), folder.join("art/hero.atlas.toml")).unwrap();
    fs::copy(art.join("coins.png"), folder.join("art/dot.png")).unwrap();
    for (file, text) in [("game.toml", GAME), ("scene.toml", SCENE), ("main.cs", MAIN), ("lib/help.cs", HELP)]
    {
        fs::write(folder.join(file), text).unwrap();
    }
    folder
}

/// Loads the game as an export does, asks the walk as an export does, and keeps the load:
/// whether it was taken from a record. `None` when the load refused the game.
fn exported(folder: &Path) -> Option<bool> {
    let (mut session, kept) = Session::load_exported(&folder.join("game.toml"), &["desktop".into()]).ok()?;
    session.csharp_fusion_verdicts().unwrap();
    kept.keep(&mut session);
    Some(kept.recalled)
}

/// Where a load looks for the game's scripts compiled ahead of time (`csharp.rs`'s `native_name`).
fn native() -> String {
    format!("csharp/scripts.{}", std::env::consts::DLL_EXTENSION)
}

/// A change to the game, or how it is put back.
type Change<'a> = Box<dyn Fn() + 'a>;

/// One test at a time: they set variables a load reads.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `record` with the first path of the SDK it names said to be another size and time.
fn sdk_moved(record: &str) -> String {
    let lines = record.lines().map(|line| match line.strip_prefix("sdk\t") {
        Some(rest) => format!("sdk\t{}\tfile 0 0", rest.split('\t').next().unwrap()),
        None => line.to_owned(),
    });
    lines.collect::<Vec<_>>().join("\n") + "\n"
}

#[test]
fn every_input_of_a_kept_load_is_noticed_and_a_hit_answers_as_a_load() {
    let _alone = ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = game("inputs");
    assert_eq!(exported(&folder), Some(false), "the first export loads");
    assert_eq!(exported(&folder), Some(true), "the second takes the record");
    // Each change, and how it is put back.
    let file = |name: &str| folder.join(name);
    let changes: Vec<(&str, Change<'_>, Change<'_>)> = vec![
        (
            "a script's text",
            Box::new(|| fs::write(file("main.cs"), MAIN.replace("Twice(1)", "Twice(2)")).unwrap_or_default()),
            Box::new(|| fs::write(file("main.cs"), MAIN).unwrap()),
        ),
        (
            "a library",
            Box::new(|| fs::write(file("lib/help.cs"), HELP.replace("x * 2", "x + x")).unwrap()),
            Box::new(|| fs::write(file("lib/help.cs"), HELP).unwrap()),
        ),
        (
            "a scene",
            Box::new(|| fs::write(file("scene.toml"), SCENE.replace("y = 2", "y = 3")).unwrap()),
            Box::new(|| fs::write(file("scene.toml"), SCENE).unwrap()),
        ),
        (
            "a picture",
            Box::new(|| {
                fs::copy(file("art/hero/idle.png"), file("art/dot.png")).unwrap();
            }),
            Box::new(|| {
                fs::copy(
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/atlas/art/coins.png"),
                    file("art/dot.png"),
                )
                .unwrap();
            }),
        ),
        (
            "the project file",
            Box::new(|| fs::write(file("game.toml"), format!("{GAME}seed = 7\n")).unwrap()),
            Box::new(|| fs::write(file("game.toml"), GAME).unwrap()),
        ),
        (
            "a new file in a listed folder",
            Box::new(|| {
                fs::copy(file("art/hero/idle.png"), file("art/hero/zz.png")).unwrap();
            }),
            Box::new(|| fs::remove_file(file("art/hero/zz.png")).unwrap()),
        ),
        (
            "a file at a probed path",
            Box::new(|| {
                fs::create_dir_all(file("csharp"))
                    .and_then(|()| fs::write(file(&native()), b"no library"))
                    .unwrap()
            }),
            Box::new(|| fs::remove_dir_all(file("csharp")).unwrap()),
        ),
        (
            "global.json above the game",
            Box::new(|| fs::write(file("global.json"), "{}").unwrap()),
            Box::new(|| fs::remove_file(file("global.json")).unwrap()),
        ),
        (
            "an environment variable a load reads",
            Box::new(|| std::env::set_var("FROST_KEPT_LOAD_TEST", "1")),
            Box::new(|| std::env::remove_var("FROST_KEPT_LOAD_TEST")),
        ),
    ];
    for (what, change, back) in &changes {
        change();
        assert_ne!(exported(&folder), Some(true), "{what} changed, and the record was taken");
        back();
        assert_eq!(exported(&folder), Some(true), "{what} put back, and the record was not taken");
    }
    // A hit, loaded for real beside it, answers the same: the walk, the warnings, and every
    // value an export reads though the real load ran `OnScene`, which made a thing.
    std::env::set_var("FROST_CSHARP_RECALL_CHECK", "1");
    let checked = Session::load_exported(&folder.join("game.toml"), &["desktop".into()]);
    std::env::remove_var("FROST_CSHARP_RECALL_CHECK");
    let (held, kept) = checked.unwrap();
    assert!(kept.recalled);
    let real = Session::load(&folder.join("game.toml")).unwrap();
    assert_eq!(held.read_by_export(), real.read_by_export());
}

#[test]
fn a_record_that_is_not_whole_or_not_this_load_s_is_a_miss() {
    let _alone = ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = game("broken");
    assert_eq!(exported(&folder), Some(false));
    let loads =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/frost-cache/frost-csharp/loads/kept");
    let cache = std::env::var_os("FROST_CACHE")
        .map_or(loads, |cache| PathBuf::from(cache).join("frost-csharp/loads/kept"));
    // The newest record is this game's.
    let mut records: Vec<PathBuf> =
        fs::read_dir(&cache).unwrap().map(|entry| entry.unwrap().path().join("record")).collect();
    records.sort_by_key(|record| fs::metadata(record).and_then(|meta| meta.modified()).ok());
    let record = records.pop().unwrap();
    let whole = fs::read_to_string(&record).unwrap();
    for (what, broken) in [
        ("cut short", whole[..whole.len() / 2].to_owned()),
        ("another kind", whole.replacen("frost-recall 1", "frost-recall 0", 1)),
        ("of an SDK not as it was", sdk_moved(&whole)),
        ("empty", String::new()),
    ] {
        fs::write(&record, broken).unwrap();
        assert_eq!(exported(&folder), Some(false), "a record {what} was taken");
    }
    assert_eq!(exported(&folder), Some(true));
}
