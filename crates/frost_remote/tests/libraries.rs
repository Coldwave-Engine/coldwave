//! Libraries through a session: Luau files a project lists for its scripts to share.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Changed, Dialect, Server, Session, Trust};

/// A game whose one script moves `dot` with a function from `lib/kit.luau`.
fn game(kit: &str) -> Vec<(String, Vec<u8>)> {
    let project = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nlibraries = [\"lib/kit.luau\"]\n";
    let play = "local kit = library(\"lib/kit.luau\")\nfunction step(dt)\n  kit.push(find(\"dot\"))\nend\n";
    vec![
        ("game.toml".into(), project.into()),
        ("s.toml".into(), "[dot]\nTransform = { x = 1, y = 1 }\n".into()),
        ("play.luau".into(), play.into()),
        ("lib/kit.luau".into(), kit.into()),
    ]
}

const KIT: &str = "local kit = {}\nfunction kit.push(e)\n  set(e, \"Transform\", \"x\", get(e, \"Transform\", \"x\") + 2)\nend\nreturn kit\n";

#[test]
fn a_script_uses_a_library_of_the_project_and_a_changed_library_starts_the_game_again() {
    let mut session = Session::from_files(Path::new("game.toml"), game(KIT)).unwrap();
    let files: Vec<_> = session.files().iter().map(|file| file.to_str().unwrap().to_owned()).collect();
    assert_eq!(files, ["game.toml", "s.toml", "play.luau", "lib/kit.luau"]);
    assert_eq!(session.scripts(), ["play.luau"], "a library is not a script: it has no step of its own");
    assert!(session.warnings().is_empty(), "and is not warned about for that");
    session.step().unwrap();
    session.step().unwrap();
    let moved = session.checksum();

    session.put_file("lib/kit.luau", KIT.replace("+ 2", "+ 3"));
    let changed = session.file_changed(Path::new("lib/kit.luau"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Restarted));
    session.step().unwrap();
    session.step().unwrap();
    assert_ne!(session.checksum(), moved, "the new library is the one in use");
}

#[test]
fn a_library_that_is_missing_or_does_not_compile_is_found_by_a_check_with_its_file_and_line() {
    let broken = Session::from_files(Path::new("game.toml"), game("return {\n  oops = ,\n}")).err().unwrap();
    assert_eq!(
        (broken.code(), broken.file(), broken.line()),
        ("E0301", Some(Path::new("lib/kit.luau")), Some(2))
    );
    let mut files = game(KIT);
    files.pop();
    let gone = Session::from_files(Path::new("game.toml"), files).err().unwrap();
    assert_eq!((gone.code(), gone.file()), ("E0401", Some(Path::new("lib/kit.luau"))));

    let session = Session::from_files(Path::new("game.toml"), game(KIT)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    server.session().put_file("lib/kit.luau", "return {\n  oops = ,\n}");
    let found = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"game.check"}"#);
    let problems = found["result"]["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "the script that needs it is not blamed too: {problems:?}");
    assert_eq!(
        (&problems[0]["code"], &problems[0]["file"], &problems[0]["line"]),
        (&"E0301".into(), &"lib/kit.luau".into(), &2.into())
    );
}

#[test]
fn a_library_takes_in_another_by_a_name_from_its_own_folder_whatever_folder_the_project_is_in() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("libraries-relative");
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["shared/maths", "game"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let write = |file: &str, text: &str| std::fs::write(root.join(file), text).unwrap();
    // The project sits in `game/` and lists libraries from `../shared/`; the kit takes in
    // its neighbour and one a folder down by names from its own folder.
    write(
        "game/game.toml",
        "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nlibraries = [\"../shared/kit.luau\", \"../shared/maths/num.luau\", \"../shared/step.luau\"]\n",
    );
    write("game/s.toml", "[dot]\nTransform = { x = 1, y = 1 }\n");
    write(
        "game/play.luau",
        "local kit = library(\"../shared/kit.luau\")\nfunction step(dt)\n  kit.push(find(\"dot\"))\nend\n",
    );
    write("shared/step.luau", "return 2\n");
    write(
        "shared/maths/num.luau",
        "local step = library(\"../step.luau\")\nreturn { two = function() return step end }\n",
    );
    write(
        "shared/kit.luau",
        "local num = library(\"./maths/num.luau\")\nlocal kit = {}\nfunction kit.push(e)\n  set(e, \"Transform\", \"x\", get(e, \"Transform\", \"x\") + num.two())\nend\nreturn kit\n",
    );
    let mut session = Session::load(&root.join("game/game.toml")).unwrap();
    session.step().unwrap();
    session.step().unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let x = send(
        &mut server,
        r#"{"jsonrpc":"2.0","id":1,"method":"world.get","params":{"entity":"dot","component":"Transform"}}"#,
    );
    let x = &x["result"]["components"]["Transform"]["x"];
    assert_eq!(*x, 5.0, "two steps of 2, from ../step.luau through two libraries");

    // A name from the library's folder that the project does not list says what it was taken to be.
    write("shared/kit.luau", "local num = library(\"./missing.luau\")\nreturn {}\n");
    let refused = Session::load(&root.join("game/game.toml")).err().expect("the load fails").to_string();
    assert!(
        refused.contains("there is no library named \"./missing.luau\" (from ../shared/kit.luau, that is \"../shared/missing.luau\")"),
        "{refused}"
    );
}

#[test]
fn a_script_reads_a_data_file_as_a_new_table_and_a_changed_data_file_starts_the_game_again() {
    let project = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nlibraries = [\"lib/kit.luau\"]\ndata = [\"levels/one.toml\"]\n";
    // The script reads the level by its path; the library from its own folder, with `../`.
    let play = "local level = data(\"levels/one.toml\")\nlocal kit = library(\"lib/kit.luau\")\nlevel.step = 100\nfunction step(dt)\n  set(find(\"dot\"), \"Transform\", \"x\", get(find(\"dot\"), \"Transform\", \"x\") + level.waves[2].count + kit.bonus())\nend\n";
    let kit =
        "local level = data(\"../levels/one.toml\")\nreturn { bonus = function() return level.step end }\n";
    let files = |level: &str| -> Vec<(String, Vec<u8>)> {
        vec![
            ("game.toml".into(), project.into()),
            ("s.toml".into(), "[dot]\nTransform = { x = 0, y = 0 }\n".into()),
            ("play.luau".into(), play.into()),
            ("lib/kit.luau".into(), kit.into()),
            ("levels/one.toml".into(), level.as_bytes().to_vec()),
        ]
    };
    let level = "step = 1\n[[waves]]\ncount = 3\n[[waves]]\ncount = 5\n";
    let mut session = Session::from_files(Path::new("game.toml"), files(level)).unwrap();
    assert!(
        session.files().iter().any(|file| file == Path::new("levels/one.toml")),
        "a data file is a file of the game"
    );
    session.step().unwrap();
    session.step().unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let x = send(
        &mut server,
        r#"{"jsonrpc":"2.0","id":1,"method":"world.get","params":{"entity":"dot","component":"Transform"}}"#,
    );
    let x = &x["result"]["components"]["Transform"]["x"];
    assert_eq!(*x, 12.0, "two steps of 5 + 1: the script's change to its own table is not the library's");

    let mut session = Session::from_files(Path::new("game.toml"), files(level)).unwrap();
    session.step().unwrap();
    let before = session.checksum();
    session.put_file("levels/one.toml", level.replace("count = 5", "count = 7"));
    let changed = session.file_changed(Path::new("levels/one.toml"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Restarted));
    session.step().unwrap();
    assert_ne!(session.checksum(), before, "the new data is the data in use");

    // A date, with its file and line; a name nobody lists, with what is listed.
    let error =
        Session::from_files(Path::new("game.toml"), files("when = 2026-11-24\n")).err().unwrap().to_string();
    assert!(error.contains("levels/one.toml") && error.contains("E0408 line 1: `when` is a date"), "{error}");
    let mut missing = files(level);
    missing[2].1 = b"local level = data(\"levels/two.toml\")\n".to_vec();
    let error = Session::from_files(Path::new("game.toml"), missing).err().unwrap().to_string();
    assert!(
        error.contains(
            "there is no data file named \"levels/two.toml\". The project's data files: levels/one.toml."
        ),
        "{error}"
    );
}
