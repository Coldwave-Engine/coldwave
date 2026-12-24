//! `frost add`: the command line's way to `project.add`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str], folder: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .current_dir(folder)
        .output()
        .expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn game(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"start.toml\" # the first room\n").unwrap();
    fs::write(folder.join("start.toml"), "").unwrap();
    folder
}

#[test]
fn frost_add_writes_a_script_and_a_scene_into_the_game_here_or_the_one_named() {
    let folder = game("cli-add");
    let here = frost(&["add", "script", "rules"], &folder);
    assert!(here.status.success(), "{}", text(&here.stderr));
    assert_eq!(text(&here.stdout), "added rules.luau to game.toml\n");
    assert_eq!(text(&here.stderr), "next: frost test\n");
    let named = frost(
        &["add", "scene", "rooms/two.toml", folder.join("game.toml").to_str().unwrap()],
        Path::new("/"),
    );
    assert!(named.status.success(), "{}", text(&named.stderr));
    assert_eq!(text(&named.stdout), "added rooms/two.toml to game.toml\n");
    assert_eq!(
        fs::read_to_string(folder.join("game.toml")).unwrap(),
        "scene = \"start.toml\" # the first room\nscripts = [\"rules.luau\"]\nscenes = [\"rooms/two.toml\"]\n"
    );
    assert!(folder.join("rules.luau").is_file() && folder.join("rooms/two.toml").is_file());
    let check = frost(&["check", "game.toml"], &folder);
    assert!(check.status.success(), "{}{}", text(&check.stdout), text(&check.stderr));
}

#[test]
fn frost_add_starts_a_scene_as_a_copy_of_one_and_a_script_empty() {
    let folder = game("cli-add-from");
    let room = "# The first room.\n[lamp]\nTransform = { x = 10, y = 10 }\n";
    fs::write(folder.join("start.toml"), room).unwrap();
    let copied = frost(&["add", "scene", "two", "--from", "start"], &folder);
    assert!(copied.status.success(), "{}", text(&copied.stderr));
    assert_eq!(text(&copied.stdout), "added two.toml to game.toml\n");
    assert_eq!(fs::read_to_string(folder.join("two.toml")).unwrap(), room);
    let empty = frost(&["add", "--empty", "script", "rules"], &folder);
    assert!(empty.status.success(), "{}", text(&empty.stderr));
    assert_eq!(fs::read(folder.join("rules.luau")).unwrap(), b"");
    let check = frost(&["check", "game.toml"], &folder);
    assert!(check.status.success(), "{}{}", text(&check.stdout), text(&check.stderr));
    // A scene the project does not name is not copied, and both ways at once are one too many.
    let stray = frost(&["add", "scene", "three", "--from", "nowhere"], &folder);
    assert_eq!(stray.status.code(), Some(2));
    assert!(
        text(&stray.stderr).contains("`nowhere.toml` is not a scene of the game to copy"),
        "{}",
        text(&stray.stderr)
    );
    let both = frost(&["add", "script", "x", "--empty", "--from", "start"], &folder);
    assert_eq!(both.status.code(), Some(2));
    assert!(!folder.join("three.toml").exists() && !folder.join("x.luau").exists());
}

#[test]
fn frost_add_refuses_a_taken_name_with_its_code() {
    let folder = game("cli-add-taken");
    let taken = frost(&["add", "scene", "start"], &folder);
    assert_eq!(taken.status.code(), Some(2));
    assert!(
        text(&taken.stderr)
            .starts_with("frost add: E0446: nothing was added: the name `start.toml` is taken"),
        "{}",
        text(&taken.stderr)
    );
    let wrong = frost(&["add", "sound", "x"], &folder);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(text(&wrong.stderr).contains("Usage: frost add scene NAME"), "{}", text(&wrong.stderr));
}

#[test]
fn frost_remove_takes_back_what_frost_add_made_and_nothing_else() {
    let folder = game("cli-remove");
    let before = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert!(frost(&["add", "script", "rules"], &folder).status.success());
    let removed = frost(&["remove", "script", "rules"], &folder);
    assert!(removed.status.success(), "{}", text(&removed.stderr));
    assert_eq!(text(&removed.stdout), "removed rules.luau from game.toml\n");
    assert_eq!(fs::read_to_string(folder.join("game.toml")).unwrap(), before);
    assert!(!folder.join("rules.luau").exists());
    let start = frost(&["remove", "scene", "start"], &folder);
    assert_eq!(start.status.code(), Some(2));
    assert!(
        text(&start.stderr).starts_with("frost remove: E0446: nothing was removed: "),
        "{}",
        text(&start.stderr)
    );
    let wrong = frost(&["remove", "sound", "x"], &folder);
    assert!(text(&wrong.stderr).contains("Usage: frost remove scene NAME"), "{}", text(&wrong.stderr));
}

#[test]
fn frost_add_kit_writes_the_kit_for_the_games_space_and_names_it_under_libraries() {
    let folder = game("cli-add-kit");
    let added = frost(&["add", "kit"], &folder);
    assert!(added.status.success(), "{}", text(&added.stderr));
    assert!(text(&added.stdout)
        .starts_with("added the kit to game.toml: 6 C# libraries under kit/ (for a 2D game)"));
    // After the scene's line, its comment kept; a 2D game gets the view of a 2D thing.
    assert_eq!(
        fs::read_to_string(folder.join("game.toml")).unwrap(),
        "scene = \"start.toml\" # the first room\nlibraries = [\"kit/Mathf.cs\", \"kit/Vectors.cs\", \"kit/Quaternion.cs\", \"kit/Color.cs\", \"kit/Play.cs\", \"kit/View2D.cs\"]\n"
    );
    let files = |folder: &Path| {
        let mut names: Vec<String> = fs::read_dir(folder.join("kit"))
            .unwrap()
            .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        files(&folder),
        ["Color.cs", "Mathf.cs", "Play.cs", "Quaternion.cs", "Vectors.cs", "View2D.cs"]
    );
    // A 3D game gets the view of a 3D thing, and a list that is there is added to.
    let space = game("cli-add-kit-3d");
    fs::write(
        space.join("game.toml"),
        "space = \"3d\"\nscene = \"start.toml\"\nlibraries = [\"lib.luau\"]\n",
    )
    .unwrap();
    let added = frost(&["add", "kit", "game.toml"], &space);
    assert!(added.status.success(), "{}", text(&added.stderr));
    assert!(
        files(&space).contains(&"View3D.cs".to_owned()) && !files(&space).contains(&"View2D.cs".to_owned())
    );
    let project = fs::read_to_string(space.join("game.toml")).unwrap();
    assert!(
        project.contains("libraries = [\"lib.luau\", \"kit/Mathf.cs\",")
            && project.ends_with("\"kit/View3D.cs\"]\n"),
        "{project}"
    );
    // A bare scene has no project file to name them in: refused, nothing written.
    let bare = game("cli-add-kit-bare");
    fs::write(bare.join("game.toml"), "[lamp]\nTransform = { x = 1, y = 1 }\n").unwrap();
    let refused = frost(&["add", "kit"], &bare);
    assert!(
        !refused.status.success() && text(&refused.stderr).contains("E0446") && !bare.join("kit").exists()
    );
}

/// `frost add shop` starts a shop that knows its game, writes the engine's files again and
/// never the game's, and its own tests pass where it was written (they need Node, as the
/// gate's machines have it).
#[test]
fn frost_add_shop_writes_a_shop_that_knows_its_game_and_passes_its_own_tests() {
    let folder = game("cli-add-shop");
    let without = frost(&["add", "shop"], &folder);
    assert!(!without.status.success() && text(&without.stderr).contains("needs an `id`"), "{without:?}");
    assert!(!folder.join("shop").exists());
    let project = "id = \"com.example.duel\"\ntitle = \"Duel \\\"at\\\" dawn\"\nscene = \"start.toml\"\n";
    fs::write(folder.join("game.toml"), project).unwrap();
    let added = frost(&["add", "shop"], &folder);
    assert!(added.status.success(), "{added:?}");
    let shop = folder.join("shop");
    let catalogue = fs::read_to_string(shop.join("shop.toml")).unwrap();
    assert!(catalogue.contains("game = \"com.example.duel\"\n"), "{catalogue}");
    assert!(catalogue.contains("title = \"Duel \\\"at\\\" dawn\"\n"), "{catalogue}");
    // The shop as written, then as the engine keeps it, with the parts of its browser proof.
    for folder in [&shop, &Path::new(env!("CARGO_MANIFEST_DIR")).join("shop")] {
        let node = Command::new("node").arg("--test").current_dir(folder).output().expect("node runs");
        assert!(node.status.success(), "{}", text(&node.stdout));
    }
    fs::write(shop.join("shop.toml"), "# mine\n").unwrap();
    fs::write(shop.join("page.js"), "old").unwrap();
    let again = frost(&["add", "shop", "game.toml"], &folder);
    assert!(again.status.success() && text(&again.stdout).contains("left as they are"), "{again:?}");
    assert_eq!(fs::read_to_string(shop.join("shop.toml")).unwrap(), "# mine\n");
    assert_ne!(fs::read_to_string(shop.join("page.js")).unwrap(), "old");
    // The page's script is the shop's, named once, and the export's own check knows it.
    let named = "scene = \"start.toml\"\n\n[web]\nscript = \"shop/game.js\"\n";
    let written = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert!(written.ends_with(named), "{written}");
    let checked = frost(&["check", "game.toml"], &folder);
    assert!(checked.status.success() && !text(&checked.stderr).contains("shop"), "{checked:?}");
    fs::remove_file(shop.join("page.js")).unwrap();
    let checked = text(&frost(&["check", "game.toml"], &folder).stdout).to_owned();
    assert!(checked.contains("E0616: shop/game.js line 3: "), "{checked}");
    // A page with a script of its own keeps it, and is told how that one brings the shop's.
    let own = "id = \"com.example.duel\"\nscene = \"start.toml\"\n[web] # the page\nscript = \"web/my.js\"\n";
    fs::write(folder.join("game.toml"), own).unwrap();
    fs::remove_file(shop.join("game.js")).unwrap();
    let added = frost(&["add", "shop"], &folder);
    assert!(text(&added.stdout).contains("write `import '../shop/game.js'` in it"), "{added:?}");
    assert_eq!(fs::read_to_string(folder.join("game.toml")).unwrap(), own);
    fs::write(folder.join("game.toml"), own.replace("script = \"web/my.js\"\n", "title = \"Duel\"\n"))
        .unwrap();
    assert!(frost(&["add", "shop"], &folder).status.success());
    let written = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert!(
        written.ends_with("[web] # the page\nscript = \"shop/game.js\"\ntitle = \"Duel\"\n"),
        "{written}"
    );
}
