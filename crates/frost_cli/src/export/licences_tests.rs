//! The libraries a player is said to have, by the parts it is built with, and the file
//! they are written into.

use frost_remote::Session;

use super::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The libraries of the player a fixture is exported with: a desktop's, or with `web`
/// one of a browser's two.
fn of(game: &str, backend: &str, web: bool) -> Vec<Library> {
    let session = Session::load(&root().join("fixtures").join(game)).unwrap();
    let features = crate::export::features(&session, backend, web);
    built(&root(), &features, web.then_some(crate::export::TARGET)).unwrap()
}

/// Whether a library whose name starts with `name` is listed: a crate without its
/// version, or one kept in the checkout by its whole name.
fn has(libraries: &[Library], name: &str) -> bool {
    libraries.iter().any(|library| library.name == name || library.name.starts_with(&format!("{name} ")))
}

fn assert_lists(libraries: &[Library], with: &[&str], without: &[&str], game: &str) {
    let names: Vec<&str> = libraries.iter().map(|library| library.name.as_str()).collect();
    for name in with {
        assert!(has(libraries, name), "{game} lacks {name}: {names:?}");
    }
    for name in without {
        assert!(!has(libraries, name), "{game} has {name}: {names:?}");
    }
    // Every one comes with a text, and none is the engine's own or a macro's.
    for library in libraries {
        assert!(!library.texts.is_empty(), "{game}: {} has no text", library.name);
        assert!(!library.name.starts_with("frost_"), "{game}: {}", library.name);
    }
    assert_lists_no_macros(libraries, game);
}

fn assert_lists_no_macros(libraries: &[Library], game: &str) {
    for name in ["syn", "quote", "proc-macro2", "bytemuck_derive", "cc"] {
        assert!(!has(libraries, name), "{game} lists {name}, which only ran while the player compiled");
    }
}

/// What each part of a player brings, by the library that only that part has.
const SOUND: &str = "cpal";
const LUAU: [&str; 3] = ["luau0-src", "mlua", "mlua-sys"];
const PADS: &str = "gilrs";

#[test]
fn a_2d_game_in_luau_lists_its_script_host_and_no_part_it_does_not_use() {
    // Scripts and nothing else: no sound, no physics, no fonts, no gamepads.
    let silent = of("anim/game.toml", "wgpu", false);
    assert_lists(
        &silent,
        &[LUAU[0], LUAU[1], LUAU[2], "wgpu", "winit", "toml"],
        &[SOUND, PADS, "Box2D", "Jolt Physics", "stb_truetype", "stb_vorbis"],
        "anim",
    );
    // The same kind of game with sounds has the sound device's library, and that is all
    // that is more.
    let pong = of("pong/game.toml", "wgpu", false);
    assert_lists(&pong, &[LUAU[0], SOUND], &[PADS, "Box2D", "Jolt Physics", "stb_vorbis"], "pong");
    let more: Vec<&Library> = pong.iter().filter(|library| !silent.contains(library)).collect();
    assert!(
        more.iter().any(|library| has(&[(*library).clone()], SOUND))
            && silent.iter().all(|had| pong.contains(had))
    );
    // With 2D physics: Box2D, and still no Jolt. In Ogg Vorbis: its reader. A game with
    // no script: no Luau.
    assert_lists(
        &of("physics/game.toml", "wgpu", false),
        &["Box2D", LUAU[0]],
        &["Jolt Physics", SOUND],
        "physics",
    );
    assert_lists(&of("music/game.toml", "wgpu", false), &["stb_vorbis", SOUND], &["stb_truetype"], "music");
    assert_lists(
        &of("fonts/game.toml", "wgpu", false),
        &["stb_truetype"],
        &[LUAU[0], LUAU[1], SOUND],
        "fonts",
    );
    assert_lists(
        &of("empty/scene.toml", "wgpu", false),
        &["wgpu"],
        &[LUAU[0], LUAU[1], SOUND, "Box2D"],
        "empty",
    );
}

/// A game whose scripts are all C# is played with no Luau (`frost_script` without its
/// `luau`), so neither Luau nor its binding is in the list, on a desktop or a page, with
/// .NET's code compiled ahead of time or Fusion's; a game with a Luau script too has both.
#[test]
fn a_game_in_c_sharp_lists_no_luau() {
    for (features, web) in [
        ("wgpu,render,anim,ui,screens,csharp", false),
        ("wgpu,render,fusion-native", false),
        ("wgpu,render,csharp,fusion-native", false),
        ("webgpu,render,fusion", true),
        ("wgpu,render,csweb,fusion", true),
    ] {
        let target = web.then_some(crate::export::TARGET);
        let libraries = built(&root(), features, target).unwrap();
        assert_lists(&libraries, &["toml"], &LUAU, features);
        let mixed = built(&root(), &format!("{features},script"), target).unwrap();
        assert_lists(&mixed, &LUAU, &[], features);
    }
}

#[test]
fn a_3d_game_with_physics_lists_jolt() {
    let car = of("wheels/game.toml", "wgpu", false);
    // Box2D is compiled into every player that has the physics crate, in 3D too.
    assert_lists(&car, &["Jolt Physics", "Box2D", LUAU[0]], &[SOUND, PADS, "stb_vorbis"], "wheels");
    let jolt = car.iter().find(|library| library.name == "Jolt Physics").unwrap();
    assert!(jolt.texts[0].1.contains("Jorrit Rouwe"), "{:?}", jolt.texts);
}

#[test]
fn a_game_with_a_ktx2_picture_lists_its_reader_with_both_its_texts_and_no_other_game_does() {
    for game in ["packed/game.toml", "packed/sprite.toml"] {
        let packed = of(game, "wgpu", false);
        assert_lists(&packed, &["Basis Universal and Zstandard"], &["meshoptimizer", "Jolt Physics"], game);
        let basis = packed.iter().find(|library| library.name.starts_with("Basis")).unwrap();
        let files: Vec<&str> = basis.texts.iter().map(|(file, _)| file.as_str()).collect();
        assert_eq!(files, ["LICENSE", "LICENSE-ZSTD"]);
        assert!(basis.texts[0].1.contains("Apache License"), "{}", basis.texts[0].1);
        assert!(basis.texts[1].1.contains("Redistribution and use"), "{}", basis.texts[1].1);
    }
    // A JPEG's reader is in the player of a game that has one, and in no other; the cook's own
    // unpacker of models is in `frost` and in no player.
    assert_lists(&of("packed/game.toml", "wgpu", false), &[], &["zune-jpeg"], "packed");
    assert_lists(
        &of("jpeg/game.toml", "wgpu", false),
        &["wgpu", "zune-jpeg", "zune-core"],
        &["Basis Universal and Zstandard", "meshoptimizer"],
        "jpeg",
    );
}

#[test]
fn a_browser_s_two_players_differ_by_the_graphics_library_and_the_file_says_which_has_it() {
    let gpu = of("pong/game.toml", "webgpu", true);
    let gl = of("pong/game.toml", "wgpu", true);
    // The browser plays the sound and opens the window: neither player has a library for it.
    assert_lists(&gpu, &[LUAU[0], "toml"], &["wgpu", "naga", SOUND, "winit"], "pong for WebGPU");
    assert_lists(&gl, &[LUAU[0], "wgpu", "naga"], &[SOUND, "winit"], "pong for WebGL2");
    let text = text(&[("gpu", gpu), ("gl", gl.clone())]);
    let about = |name: &str| {
        let from = text.find(&format!("\n{name} ")).unwrap();
        text[from + 1..].split("\n\n").next().unwrap().to_owned()
    };
    assert!(about("naga").contains("\n  in: gl only"), "{}", about("naga"));
    assert!(!about("mlua").contains("  in: "), "{}", about("mlua"));
    assert!(
        text.contains(&format!("\n{} libraries\n", gl.len())),
        "the gl player has all the gpu player has"
    );
}

#[test]
fn a_game_in_csharp_lists_what_its_player_has_and_the_file_says_what_its_scripts_bring() {
    // The player a game in C# is exported with has the script host, and so Luau, and
    // the part that opens the game's compiled scripts, which is the engine's own.
    let features = "wgpu,render,script,audio,anim,csharp";
    let sharp = built(&root(), features, None).unwrap();
    assert_lists(&sharp, &[LUAU[0], SOUND, "wgpu"], &[PADS, "Box2D", "Jolt Physics"], "a game in C#");
    let plain = built(&root(), "wgpu,render,script,audio,anim", None).unwrap();
    assert_eq!(sharp, plain, "the part for C# brings no library into the player");
    // Its C# compiled ahead of time carries .NET's runtime, which `write` adds.
    let said = text(&[("", [sharp, vec![dotnet()]].concat())]);
    assert!(said.contains("\n.NET's runtime\n  licence: MIT\n"), "{said}");
    assert!(said.contains(".NET Foundation") && said.contains("Third party notice for W3C"), "its notices");
    assert!(!text(&[("", plain)]).contains(".NET"));
}

#[test]
fn a_text_many_libraries_share_is_written_once_and_each_names_it() {
    let library = |name: &str, texts: &[(&str, &str)]| Library {
        name: name.to_owned(),
        about: vec!["licence: MIT".to_owned()],
        texts: texts.iter().map(|(file, text)| ((*file).to_owned(), (*text).to_owned())).collect(),
    };
    let list = vec![
        library(
            "b 2.0.0",
            &[("LICENSE-APACHE", "Apache, the text\r\nof it\r\n"), ("LICENSE-MIT", "MIT, by b")],
        ),
        library("a 1.0.0", &[("LICENSE", "Apache, the text\nof it")]),
        library("Box2D", &[("LICENSE", "MIT, by Erin")]),
    ];
    let said = text(&[("", list)]);
    assert!(said.contains("\n3 libraries\n"), "{said}");
    // The engine's own licence and NOTICE come first, as texts 1 and 2.
    assert!(
        said.contains("Coldwave License, Version 1.0: text 1, with Coldwave's NOTICE,\ntext 2."),
        "{said}"
    );
    assert!(said.contains("======== text 1 ========\n\nColdwave License\nVersion 1.0"), "{said}");
    assert!(
        said.contains("======== text 2 ========\n\nColdwave\nCopyright 2026 JOYDLE INTERACTIVE LTD"),
        "{said}"
    );
    assert!(said.contains("\nBox2D\n  licence: MIT\n  texts: 3 (LICENSE)\n"), "{said}");
    assert!(said.contains("\na 1.0.0\n  licence: MIT\n  texts: 4 (LICENSE)\n"), "{said}");
    assert!(
        said.contains("\nb 2.0.0\n  licence: MIT\n  texts: 4 (LICENSE-APACHE), 5 (LICENSE-MIT)\n"),
        "{said}"
    );
    assert!(said.contains("======== text 4 ========\n\nApache, the text\nof it\n"), "{said}");
    assert_eq!(said.matches("Apache, the text").count(), 1, "{said}");
    assert_eq!(said.matches("======== text ").count(), 5, "{said}");
    assert!(!said.contains("in: ") && !said.contains("players ("), "{said}");
}

#[test]
fn what_the_toolchain_builds_in_is_listed_by_the_player_s_target_with_its_own_texts() {
    let names = |target| runtimes(target).into_iter().map(|library| library.name).collect::<Vec<_>>();
    let rust = "The Rust standard library";
    let cxx = "libc++ and libc++abi (LLVM)";
    // A desktop and an iPhone: the system's C and C++ libraries are not shipped.
    assert_eq!(names(None), [rust]);
    assert_eq!(names(Some("aarch64-apple-ios")), [rust]);
    assert_eq!(names(Some("aarch64-linux-android")), [rust, cxx]);
    assert_eq!(
        names(Some(crate::export::TARGET)),
        [rust, "Emscripten's runtime", "musl, Emscripten's C library", cxx]
    );
    // Each with its projects' real texts.
    let web = runtimes(Some(crate::export::TARGET));
    let has = |name: &str, words: &str| {
        let library = web.iter().find(|library| library.name == name).unwrap();
        library.texts.iter().any(|(_, text)| text.contains(words))
    };
    assert!(has(rust, "The Rust Project Contributors") && has(rust, "Apache License"));
    assert!(has("musl, Emscripten's C library", "Rich Felker"));
    assert!(has(cxx, "LLVM Exceptions") && has("Emscripten's runtime", "Emscripten"));
    // In the file, the standard library's texts and the crates' shared ones are written once.
    let said = text(&[("", web)]);
    assert!(said.contains("\nThe Rust standard library\n  licence: Apache-2.0 OR MIT\n"), "{said}");
}

#[test]
fn the_tree_cargo_prints_is_read_a_crate_once_with_its_features() {
    let printed = "frost_player v0.0.1 (/a b/crates/frost_player)\trender,wgpu\tMIT OR Apache-2.0\thttps://example.org/e\n\
                   adler2 v2.0.1\t\t0BSD OR MIT OR Apache-2.0\thttps://github.com/Oyvindkl/adler2\n\
                   frost_physics v0.0.1 (/a b/crates/frost_physics)\t3d\tMIT\t\n\
                   adler2 v2.0.1\t\t0BSD OR MIT OR Apache-2.0\thttps://github.com/Oyvindkl/adler2 (*)\n\
                   luau0-src v0.22.0+luau740\t\tMIT\thttps://github.com/mlua-rs/luau-src-rs.git\n\
                   winit v0.30.13 (https://example.org/fork/winit?rev=94d6a23c#94d6a23c)\t\tApache-2.0\thttps://example.org/w\n";
    let crates = read_tree(printed);
    let names: Vec<(&str, &str, bool)> =
        crates.iter().map(|built| (built.name.as_str(), built.version.as_str(), built.own)).collect();
    assert_eq!(
        names,
        [
            ("adler2", "2.0.1", false),
            ("frost_physics", "0.0.1", true),
            ("frost_player", "0.0.1", true),
            ("luau0-src", "0.22.0+luau740", false),
            // A crate from a git repository has its address in brackets, and is not ours.
            ("winit", "0.30.13", false)
        ]
    );
    assert_eq!(crates[1].features, ["3d"]);
    assert_eq!(crates[2].features, ["render", "wgpu"]);
    assert!(crates[0].features.is_empty());
    assert_eq!(crates[0].repository, "https://github.com/Oyvindkl/adler2");
    assert_eq!(repository(&crates[3].repository), "github.com/mlua-rs/luau-src-rs");
    assert_eq!(
        repository("https://GitHub.com/madsmtm/objc2/tree/main/crates/block2"),
        "github.com/madsmtm/objc2"
    );
}

#[test]
fn a_crate_s_texts_are_read_where_cargo_put_it_from_a_registry_or_a_git_checkout() {
    // A Cargo home of its own: what a machine's real one holds is not the test's to know
    // (one with an old release of a git crate's name in its registry passed for it).
    let home = std::env::temp_dir().join(format!("frost-licences-home-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let write = |path: &str, text: &str| {
        let path = home.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("registry/src/index.crates.io-1949cf8c6b5b557f/adler2-2.0.1/LICENSE-MIT", "adler2's");
    // A repository of two crates, checked out at a commit Cargo names by its first seven.
    let checkout = "git/checkouts/winit-3cbfdd1978528060/6cba6f7";
    write(
        &format!("{checkout}/Cargo.toml"),
        "[workspace]\nmembers = [\"dpi\"]\n\n[package]\nname = \"winit\"\n",
    );
    write(&format!("{checkout}/LICENSE"), "winit's");
    write(&format!("{checkout}/dpi/Cargo.toml"), "[package]\nname = \"dpi\"\nversion = \"0.1.1\"\n");
    write(&format!("{checkout}/dpi/LICENSE"), "dpi's");
    // The same name and version released to the registry, which is not the source built.
    write("registry/src/index.crates.io-1949cf8c6b5b557f/dpi-0.1.1/LICENSE", "a release's");
    let printed = "adler2 v2.0.1\t\t0BSD OR MIT OR Apache-2.0\thttps://github.com/Oyvindkl/adler2\n\
                   dpi v0.1.1 (https://github.com/joydle/winit?rev=6cba6f7fb5ba#6cba6f7f)\t\tApache-2.0\thttps://github.com/rust-windowing/winit\n\
                   winit v0.30.13 (https://github.com/joydle/winit?rev=6cba6f7fb5ba#6cba6f7f)\t\tApache-2.0\thttps://github.com/rust-windowing/winit\n\
                   other v1.0.0 (https://example.org/other#0123abcd)\t\tMIT\t\n";
    let texts: BTreeMap<String, Vec<(String, String)>> = read_tree(printed)
        .iter()
        .map(|built| {
            let texts = source_folder(&home, built).map(|folder| texts_in(&folder));
            (built.name.clone(), texts.unwrap_or_default())
        })
        .collect();
    let _ = fs::remove_dir_all(&home);
    let one = |name: &str, text: &str| vec![(name.to_owned(), text.to_owned())];
    assert_eq!(texts["adler2"], one("LICENSE-MIT", "adler2's"));
    assert_eq!(texts["dpi"], one("LICENSE", "dpi's"));
    assert_eq!(texts["winit"], one("LICENSE", "winit's"));
    // A commit that was never checked out has no folder, and so no texts from one.
    assert!(texts["other"].is_empty());
}

#[test]
fn every_library_the_table_names_is_in_the_checkout_or_said_to_be_absent() {
    // A crate kept under `scripts/licences/` has its files there; a source kept under
    // `crates/` either is there with a licence or is not there at all.
    for words in rows("kept") {
        let folder = root().join("scripts/licences").join(words[1]);
        assert!(!texts_in(&folder).is_empty(), "{} has no licence file", frost_platform::slashed(&folder));
    }
    let vendored: Vec<Vec<&str>> = rows("vendored").collect();
    assert!(vendored.len() >= 4 && rows("compiled").next() == Some(vec!["luau0-src"]));
    for words in &vendored {
        let folder = root().join("crates").join(words[1]).join(words[0]);
        assert!(words.len() >= 4, "{words:?}");
        assert!(!texts_in(&folder).is_empty(), "{} has no licence", frost_platform::slashed(&folder));
    }
    // And each source with a licence under `crates/` has a line.
    for of in fs::read_dir(root().join("crates")).unwrap().flatten() {
        for kept in fs::read_dir(of.path()).unwrap().flatten().filter(|kept| kept.path().is_dir()) {
            let named = (
                kept.file_name().to_string_lossy().into_owned(),
                of.file_name().to_string_lossy().into_owned(),
            );
            // In a player (`vendored`), or in a game's own library (`game`).
            let listed = vendored
                .iter()
                .cloned()
                .chain(rows("game"))
                .any(|words| (words[0], words[1]) == (named.0.as_str(), named.1.as_str()));
            // As `scripts/release` finds one: by a file whose name starts with LICENSE.
            let licensed = texts_in(&kept.path()).iter().any(|(file, _)| file.starts_with("LICENSE"));
            assert!(listed || !licensed, "crates/{}/{} has no `vendored` or `game` line", named.1, named.0);
        }
    }
}

#[test]
fn a_player_that_came_with_frost_lists_what_the_release_wrote_beside_it() {
    let home = frost_platform::test_folder().join(format!("frost_shipped_licences_{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let player = home.join("players/desktop");
    fs::create_dir_all(&player).unwrap();
    assert_eq!(shipped(&player), None, "a player with no list");
    for (folder, file, text) in [
        ("adler2-2.0.1", "licence.txt", "adler2 2.0.1\nlicence: 0BSD OR MIT\nsource: https://example.org/adler2\nthe files here are from: its package\n"),
        ("adler2-2.0.1", "LICENSE-MIT", "MIT, by adler2"),
        ("box2d-in-frost_physics", "licence.txt", "Box2D\n"),
        ("box2d-in-frost_physics", "LICENSE", "MIT, by Erin"),
        ("unlisted-1.0.0", "LICENSE", "not in this player"),
    ] {
        fs::create_dir_all(home.join("licences").join(folder)).unwrap();
        fs::write(home.join("licences").join(folder).join(file), text).unwrap();
    }
    fs::write(player.join(FILE), "adler2-2.0.1\nbox2d-in-frost_physics\n").unwrap();
    let libraries = shipped(&player).unwrap();
    assert_eq!(
        libraries,
        [
            Library {
                name: "adler2 2.0.1".to_owned(),
                about: vec![
                    "licence: 0BSD OR MIT".to_owned(),
                    "source: https://example.org/adler2".to_owned()
                ],
                texts: vec![("LICENSE-MIT".to_owned(), "MIT, by adler2".to_owned())],
            },
            Library {
                name: "Box2D".to_owned(),
                about: Vec::new(),
                texts: vec![("LICENSE".to_owned(), "MIT, by Erin".to_owned())],
            },
        ]
    );
    fs::remove_dir_all(&home).unwrap();
}
