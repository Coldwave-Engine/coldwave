//! `frost add kit`: the engine's kit for C# brought from another engine, written into a
//! game as libraries of its own. `frost add tests`: an xUnit project in `tests/` beside the
//! game, for `dotnet test` and `frost test` (docs/guide/guides/csharp-testing.md).
//! `frost add shop`: accounts, payment and hooks for a game on the web (`shop.rs`). And
//! `frost add scene NAME` and `frost add script NAME`: a new scene or script for a game,
//! written from the engine's stub and named in its project file, as the protocol's
//! `project.add` does (the one implementation is `frost_remote::add`); `--from SCENE` starts
//! a scene as a copy of one of the game's, and `--empty` a script with nothing in it.
//! `frost remove`, the same taken back while the file is still the stub (`project.remove`).

mod shop;

use std::path::Path;

use crate::run::RunError;

const USAGE: &str =
    "Usage: frost add scene NAME [--from SCENE] [GAME.toml] | frost add script NAME [--empty] [GAME.toml] | frost add kit [GAME.toml] | frost add tests [GAME.toml] | frost add shop [GAME.toml]";

/// The kit for C# brought from another engine (`frost reference kit`): the files that are
/// the same in every game, and the view of a thing for a 2D game and for a 3D one. Kept
/// as text and written into a game that asks, where they are the game's own libraries.
const KIT: [(&str, &str); 5] = [
    ("kit/Mathf.cs", include_str!("../../frost_script/dotnet/kit/Mathf.cs")),
    ("kit/Vectors.cs", include_str!("../../frost_script/dotnet/kit/Vectors.cs")),
    ("kit/Quaternion.cs", include_str!("../../frost_script/dotnet/kit/Quaternion.cs")),
    ("kit/Color.cs", include_str!("../../frost_script/dotnet/kit/Color.cs")),
    ("kit/Play.cs", include_str!("../../frost_script/dotnet/kit/Play.cs")),
];
const VIEW_2D: (&str, &str) = ("kit/View2D.cs", include_str!("../../frost_script/dotnet/kit/View2D.cs"));
const VIEW_3D: (&str, &str) = ("kit/View3D.cs", include_str!("../../frost_script/dotnet/kit/View3D.cs"));

/// `frost add kit [GAME.toml]`: writes the kit into `kit/` beside the project file and
/// names its files under `libraries`. A file that is there already is the game's and is
/// left as it is.
fn kit(project: &str) -> Result<(), RunError> {
    let text = std::fs::read_to_string(project)
        .map_err(|error| frost_remote::RemoteError::Read { path: project.into(), reason: error.to_string() })
        .map_err(RunError::Game)?;
    let three = frost_remote::outline(&text).is_some_and(|(space, _)| space == "3d");
    let files: Vec<(&str, &str)> = KIT.into_iter().chain([if three { VIEW_3D } else { VIEW_2D }]).collect();
    let wrote = frost_remote::add_libraries(Path::new(project), &files).map_err(RunError::Game)?;
    let shown = Path::new(project).file_name().map_or(project.into(), |name| name.to_string_lossy());
    match wrote.len() {
        0 => println!("the kit is in {shown} already: its {} files under kit/ were left as they are", files.len()),
        count => println!(
            "added the kit to {shown}: {count} C# libraries under kit/ ({}), the game's own from here on. Write `using Coldwave.Kit;` in a script; `frost reference kit` says what is in it",
            if three { "for a 3D game" } else { "for a 2D game" }
        ),
    }
    Ok(())
}
/// The game's unit tests as `frost add tests` starts them: the project and a first test,
/// the game's own once written, and the client, the engine's, written again each time.
const TESTS: [(&str, &str); 3] = [
    ("tests/Tests.csproj", include_str!("../../frost_script/dotnet/testing/Tests.csproj")),
    ("tests/GameTests.cs", include_str!("../../frost_script/dotnet/testing/GameTests.cs")),
    ("tests/.gitignore", "bin/\nobj/\n"),
];
const CLIENT: (&str, &str) =
    ("tests/Coldwave.Testing.cs", include_str!("../../frost_script/dotnet/testing/Coldwave.Testing.cs"));

/// `frost add tests [GAME.toml]`: writes `tests/` beside the project file. A file of the
/// game's that is there already is left as it is; the client is written over.
fn tests(project: &str) -> Result<(), RunError> {
    let folder =
        Path::new(project).parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !Path::new(project).is_file() {
        let reason = "there is no such project file".to_owned();
        return Err(RunError::Game(frost_remote::RemoteError::Read { path: project.into(), reason }));
    }
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    std::fs::create_dir_all(folder.join("tests")).map_err(|error| failed(&folder.join("tests"), error))?;
    let mut wrote = Vec::new();
    for (name, text) in TESTS.into_iter().chain([CLIENT]) {
        let path = folder.join(name);
        if path.exists() && name != CLIENT.0 {
            continue;
        }
        std::fs::write(&path, text).map_err(|error| failed(&path, error))?;
        wrote.push(name);
    }
    println!(
        "wrote {} into tests/: an xUnit project that loads the game and steps it. `dotnet test` in tests/ runs it, and `frost test` runs it beside the recorded run; `frost reference csharp` (Testing your C#) says how to write more",
        wrote.join(", ")
    );
    Ok(())
}

const REMOVE_USAGE: &str =
    "Usage: frost remove scene NAME [GAME.toml] | frost remove script NAME [GAME.toml]";

/// Adds the scene or script and prints what was written. The project file is
/// `game.toml` in this folder when none is named.
pub(crate) fn add(args: &[String]) -> Result<(), RunError> {
    // `--from SCENE` and `--empty` say how the new file starts; the rest is as before.
    let mut start = frost_remote::Start::Stub;
    let mut plain = Vec::new();
    let mut given = args.iter();
    while let Some(arg) = given.next() {
        match (arg.as_str(), start) {
            ("--from", frost_remote::Start::Stub) => match given.next() {
                Some(scene) => start = frost_remote::Start::Copy(scene),
                None => {
                    return Err(RunError::Usage("`--from` takes the scene to copy.".to_owned(), USAGE));
                }
            },
            ("--empty", frost_remote::Start::Stub) => start = frost_remote::Start::Empty,
            ("--from" | "--empty", _) => {
                return Err(RunError::Usage(
                    "`--from` and `--empty` are two ways to start: write one of them.".to_owned(),
                    USAGE,
                ));
            }
            _ => plain.push(arg.clone()),
        }
    }
    let (kind, name, project) = match plain.as_slice() {
        [kit] if kit == "kit" => return self::kit("game.toml"),
        [kit, project] if kit == "kit" && project.ends_with(".toml") => return self::kit(project),
        [tests] if tests == "tests" => return self::tests("game.toml"),
        [tests, project] if tests == "tests" && project.ends_with(".toml") => return self::tests(project),
        [shop] if shop == "shop" => return self::shop::write("game.toml"),
        [shop, project] if shop == "shop" && project.ends_with(".toml") => return self::shop::write(project),
        [kind, name] => (kind, name, "game.toml"),
        [kind, name, project] => (kind, name, project.as_str()),
        _ => {
            return Err(RunError::Usage(
                "`frost add` takes what to add, its name and, optionally, the project file.".to_owned(),
                USAGE,
            ))
        }
    };
    if kind != "scene" && kind != "script" {
        return Err(RunError::Usage(
            format!("`{kind}` is not something to add: write `scene`, `script`, `kit`, `tests` or `shop`."),
            USAGE,
        ));
    }
    let added = frost_remote::add(Path::new(project), kind, name, start).map_err(RunError::Game)?;
    println!("added {} to {}", added.file, added.project);
    Ok(())
}

/// Takes back a scene or script `frost add` made, while it is still the stub, and prints what
/// was removed. The project file is `game.toml` in this folder when none is named.
pub(crate) fn remove(args: &[String]) -> Result<(), RunError> {
    let (kind, name, project) = match args {
        [kind, name] => (kind, name, "game.toml"),
        [kind, name, project] => (kind, name, project.as_str()),
        _ => {
            return Err(RunError::Usage(
                "`frost remove` takes what to remove, its name and, optionally, the project file.".to_owned(),
                REMOVE_USAGE,
            ))
        }
    };
    if kind != "scene" && kind != "script" {
        return Err(RunError::Usage(
            format!("`{kind}` is not something to remove: write `scene` or `script`."),
            REMOVE_USAGE,
        ));
    }
    let removed = frost_remote::remove(Path::new(project), kind, name).map_err(RunError::Game)?;
    println!("removed {} from {}", removed.file, removed.project);
    Ok(())
}
