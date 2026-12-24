//! Export selection, packaging and command-line checks.

use super::*;

/// A game whose scripts are all C# is played by the C# host alone: its player has no Luau,
/// 0.4 MB of a browser's download with gzip.
#[cfg(feature = "dotnet")]
#[test]
fn a_game_all_in_csharp_ships_no_luau() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let game = Session::load(&fixtures.join("csharp/again/game.toml")).unwrap();
    for (backend, web) in [("wgpu", false), ("wgpu", true), ("webgpu", true)] {
        let features = features(&game, backend, web);
        let has = |part: &str| features.split(',').any(|had| had == part);
        assert!(!has("script"), "{features}");
        assert!(has("csharp") || has("csweb") || has("fusion") || has("fusion-native"), "{features}");
    }
}

#[test]
fn a_player_is_built_with_what_its_game_uses_and_nothing_else() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let of = |game: &str, backend: &str, web| {
        features(&Session::load(&fixtures.join(game)).unwrap(), backend, web)
    };
    // The empty game: no scripts, no sounds, no gamepad library.
    assert_eq!(of("empty/scene.toml", "wgpu", false), "wgpu,render");
    // Scripts: the host, and animation with it, since any script may call `tween`; and
    // specks, which Pong's court and script name.
    assert_eq!(of("pong/game.toml", "wgpu", false), "wgpu,render,script,audio,anim,specks");
    // The debugger is no subsystem of a game: the game made to be debugged ships
    // with its scripts and nothing for a debugger, and so does every other game.
    assert_eq!(of("debug/game.toml", "wgpu", false), "wgpu,render,script,anim");
    for game in fs::read_dir(&fixtures).unwrap().flatten() {
        let project = game.path().join("game.toml");
        if !project.is_file() {
            continue;
        }
        for (backend, web) in [("wgpu", false), ("webgpu", true)] {
            let features = features(&Session::load(&project).unwrap(), backend, web);
            let named = |feature| features.split(',').any(|known| known == feature);
            assert!(!named("debug") && !named("protocol"), "{}: {features}", slashed(&project));
        }
    }
    // A game that binds a pad reads pads on a desktop; in a browser the page does.
    assert_eq!(of("blank/game.toml", "wgpu", false), "wgpu,render,script,anim,pads");
    assert_eq!(of("blank/game.toml", "webgpu", true), "webgpu,render,script,anim");
    assert_eq!(of("pong/game.toml", "wgpu", true), "wgpu,render,script,webaudio,anim,specks");
    assert_eq!(of("anim/game.toml", "webgpu", true), "webgpu,render,script,anim");
    assert_eq!(of("physics/game.toml", "wgpu", false), "wgpu,render,script,physics,anim");
    assert_eq!(of("physics/game.toml", "webgpu", true), "webgpu,render,script,physics,anim");
    // Phones use this same native feature selection. A 3D game (`space = "3d"`) is drawn
    // with `3d`: its materials are part of it, and with `specks` its specks' pipeline. A 2D
    // game's player has none of the 3D, and its specks are quads.
    assert_eq!(of("materials/game.toml", "wgpu", false), "wgpu,render,3d");
    assert_eq!(of("sparks/game.toml", "wgpu", false), "wgpu,render,script,anim,specks");
    assert_eq!(of("sparks3d/game.toml", "wgpu", false), "wgpu,render,3d,script,anim,specks");
    // So are the first-person, view-model, robot and model-blocks fixtures, by `space`.
    for game in ["flint", "viewmodel", "kestle", "modelblocks"] {
        let features = of(&format!("{game}/game.toml"), "wgpu", false);
        assert!(features.split(',').any(|feature| feature == "3d"), "{game}: {features}");
    }
    // A 2D game whose frame graph draws meshes is drawn with `3d` too: read from its
    // project file, as `space` is (`Session::three`).
    let files = [
        (
            "game.toml".to_owned(),
            "scene = \"s.toml\"\n[render]\ntargets = { depth = { format = \"depth\" } }\npasses = [{ name = \"world\", draw = \"meshes\", depth = \"depth\" }, { name = \"ui\", draw = \"layers\" }]\n".to_owned(),
        ),
        ("s.toml".to_owned(), String::new()),
    ];
    let meshes = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&meshes, "wgpu", false), "wgpu,render,3d");
    // And one that runs ambient occlusion, which reads how far ahead meshes are.
    let files = [
        (
            "game.toml".to_owned(),
            "scene = \"s.toml\"\n[render]\ntargets = { scene = {} }\npasses = [{ name = \"world\", draw = \"layers\", into = \"scene\" }, { name = \"open\", effect = \"ao\", read = [\"scene\"] }]\n".to_owned(),
        ),
        ("s.toml".to_owned(), String::new()),
    ];
    let occluded = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&occluded, "wgpu", false), "wgpu,render,3d");
    // A library is loaded by the script host, even when no script takes it in: a
    // player without the host could not start such a game (E0407).
    let files = [
        ("game.toml".to_owned(), "scene = \"s.toml\"\nscripts = []\nlibraries = [\"kit.luau\"]\n"),
        ("s.toml".to_owned(), ""),
        ("kit.luau".to_owned(), "return {}\n"),
    ];
    let shared = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&shared, "wgpu", false), "wgpu,render,script");
    // The scene reader: for a game that loads 64 KB of scene text at once, a scene with
    // what it includes; two scenes of 40 KB that load apart are small.
    let things = |from: usize, bytes: usize| {
        let (mut text, mut at) = (String::new(), from);
        while text.len() < bytes {
            text.push_str(&format!("[t{at:06}]\nTransform = {{ x = 1 }}\n"));
            at += 1;
        }
        text
    };
    let large = || {
        let files = [
            ("game.toml".to_owned(), "scene = \"a.toml\"\n".to_owned()),
            ("a.toml".to_owned(), format!("include = [\"c.toml\"]\n{}", things(0, 40 * 1024))),
            ("b.toml".to_owned(), things(100_000, 40 * 1024)),
            ("c.toml".to_owned(), things(200_000, 30 * 1024)),
        ];
        Session::from_files(Path::new("game.toml"), files).unwrap()
    };
    assert_eq!(features(&large(), "webgpu", true), "webgpu,render,reader");
    let files = [
        ("game.toml".to_owned(), "scene = \"a.toml\"\nscenes = [\"b.toml\"]\n".to_owned()),
        ("a.toml".to_owned(), things(0, 40 * 1024)),
        ("b.toml".to_owned(), things(100_000, 40 * 1024)),
    ];
    let apart = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&apart, "wgpu", false), "wgpu,render");
    // Text styles: the font reader. Its panel of nodes: the interface.
    assert_eq!(of("fonts/game.toml", "wgpu", false), "wgpu,render,ui,fonts");
    assert_eq!(of("music/game.toml", "wgpu", false), "wgpu,render,script,audio,ogg,anim");
    // A KTX2 picture: its reader, which a game with none never ships.
    assert_eq!(of("packed/sprite.toml", "wgpu", false), "wgpu,render,basis");
    // Nodes or a `[ui]` table: the interface.
    assert_eq!(of("menu/game.toml", "wgpu", false), "wgpu,render,script,audio,ogg,anim,ui,pads");
    assert_eq!(of("menu/game.toml", "webgpu", true), "webgpu,render,script,webaudio,ogg,anim,ui");
    assert_eq!(of("music/game.toml", "webgpu", true), "webgpu,render,script,webaudio,ogg,anim");
    // A script that never writes `tween(` may still call it: by another name, or
    // through a library. The text is not searched; scripts are enough.
    let files = [
        ("game.toml".to_owned(), "scene = \"s.toml\"\nscripts = [\"a.luau\"]\n"),
        ("s.toml".to_owned(), ""),
        ("a.luau".to_owned(), "local ease = tween\nfunction step(dt) end\n"),
    ];
    let renamed = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&renamed, "wgpu", false), "wgpu,render,script,anim");
    // A scene with a clip and no script animates too.
    let files = [
        (
            "game.toml".to_owned(),
            "scene = \"s.toml\"\n[clips]\nwalk = { frame = [1, 1], count = 1, fps = 1 }\n",
        ),
        ("s.toml".to_owned(), ""),
    ];
    let clips = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(features(&clips, "wgpu", false), "wgpu,render,anim");
}

#[test]
fn a_game_is_named_by_its_title_or_its_folder_and_the_program_by_what_a_file_can_be_named() {
    let titled = |title: &str| {
        let project = format!("scene = \"s.toml\"\n{title}");
        let files = [("game.toml".to_owned(), project), ("s.toml".to_owned(), String::new())];
        Session::from_files(Path::new("held/game.toml"), files).unwrap()
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    assert_eq!(game_name(&titled("title = \"Night Signal: Act 1\"\n"), &game), "Night Signal: Act 1");
    assert_eq!(game_name(&titled(""), &game), "pong", "no title: the folder");
    assert_eq!(game_name(&titled("title = \" \"\n"), &game), "pong", "an empty title is none");
    // The page: `[web]`'s title, or else the game's, in the tab and on the loader.
    let names = |title: &str| page_names(&titled(title), &game);
    assert_eq!(
        names("title = \"Night Signal\"\n"),
        ("Night Signal".to_owned(), Some("Night Signal".to_owned()))
    );
    let both = names("title = \"Night Signal\"\n[web]\ntitle = \"The demo\"\n");
    assert_eq!(both, ("The demo".to_owned(), Some("The demo".to_owned())));
    assert_eq!(names(""), ("pong".to_owned(), None), "no title: the folder, and the engine's mark");
    let page = |title: &str| {
        let (tab, on_loader) = names(title);
        frost_platform::web_page(&WebPage {
            title: &tab,
            project: "game.toml",
            files: &["game.toml".to_owned()],
            loader: Some(Loader { title: on_loader.as_deref(), accent: 0xd3e5ee, own: None, still: false }),
            ..WebPage::default()
        })
    };
    let titled_page = page("title = \"Night Signal\"\n");
    assert!(titled_page.contains("<title>Night Signal</title>"), "the tab");
    assert!(
        titled_page.contains("<b>Night Signal</b>") && !titled_page.contains("0 0 512 512"),
        "the loader"
    );
    assert!(page("").contains("0 0 512 512"), "with no title the loader shows the engine's mark");
    assert_eq!(file_name("Night Signal: Act 1"), "Night Signal- Act 1");
    assert_eq!(file_name("a/b\\c?"), "a-b-c-");
    assert_eq!(file_name(" ..Dots. "), "Dots");
    assert_eq!(file_name("..."), "game");
    // The player is never named as the exported game's own folder, in any case.
    assert_eq!(program_name(&file_name("game")), "game-player");
    assert_eq!(program_name("Game"), "Game-player");
    assert_eq!(program_name("games"), "games");
}

#[test]
fn a_build_is_announced_with_its_reason_and_a_player_that_is_built_already_is_not() {
    let last = "0123456789abcdef wgpu,render,script";
    assert_eq!(why_built(last, "0123456789abcdef", "wgpu,render,script"), None);
    assert_eq!(
        why_built("", "0123456789abcdef", "wgpu,render").unwrap(),
        "it has not been built here before"
    );
    assert_eq!(
        why_built(last, "fedcba9876543210", "wgpu,render,script").unwrap(),
        "the engine has changed since it was built"
    );
    assert_eq!(
        why_built(last, "0123456789abcdef", "wgpu,render,script,physics,audio").unwrap(),
        "this game uses what the last one exported did not: physics, audio"
    );
    assert_eq!(
        why_built(last, "0123456789abcdef", "wgpu,render").unwrap(),
        "this game does not use what the last one did: script"
    );
}

#[test]
fn players_that_came_with_frost_are_used_unless_a_build_is_asked_for_or_they_are_another_engine() {
    let folder = frost_platform::test_folder().join(format!("frost-export-shipped-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("source.txt"), "00000000000000aa\ndesktop wgpu,render\n").unwrap();
    let beside = || Shipped::read(&folder);
    let (plain, slim) = (Engine::default(), Engine { slim: true, ..Engine::default() });
    let any = Engine { any: true, ..Engine::default() };
    assert!(shipped(beside(), "00000000000000aa", plain).unwrap().is_some());
    assert!(shipped(beside(), "00000000000000aa", slim).unwrap().is_none(), "--slim builds");
    assert!(shipped(None, "00000000000000aa", plain).unwrap().is_none(), "a frost built by cargo");
    let refused = shipped(beside(), "00000000000000bb", plain).unwrap_err().to_string();
    assert!(refused.starts_with("E0517: the players in "), "{refused}");
    assert!(shipped(beside(), "00000000000000bb", any).unwrap().is_some(), "--any-engine");
    // `--slim` never reads them, so theirs being another engine is nothing to it.
    assert!(shipped(beside(), "00000000000000bb", slim).unwrap().is_none());
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_checkout_that_is_not_the_source_frost_was_built_from_is_refused_with_both_commits() {
    // This test's `frost` was built from this checkout a moment ago.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = crate::engine_source::engine_source(&root).map(|sum| format!("{sum:016x}"));
    assert_eq!(source.as_deref(), Some(env!("FROST_SOURCE")));
    assert!(checkout(false).is_ok());
    let skew = RunError::Skew { root: "engine".into(), built: "3996ddb00000", now: "ae55fb700000+".into() };
    let said = skew.to_string();
    assert!(said.starts_with("E0517: this `frost` was built from the engine at commit 3996ddb00000, and the checkout it builds players from (engine) is now at commit ae55fb700000+. "), "{said}");
    assert!(
        said.contains("`cargo build -p frost_cli`") && said.ends_with("`--any-engine` exports all the same.")
    );
    let edited = RunError::Skew { root: "engine".into(), built: "3996ddb00000", now: "3996ddb00000".into() };
    assert!(edited.to_string().contains("is now at commit 3996ddb00000, with other changes in its files."));
}

#[test]
fn a_font_file_two_styles_name_is_exported_and_counted_once() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fonts/game.toml");
    let names = game_files(&Session::load(&game).unwrap(), &game, false).unwrap();
    let names: Vec<&str> = names.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["game.toml", "scene.toml", "DejaVuSans.ttf", "Block.ttf"]);
}

#[test]
fn the_page_options_the_help_names_are_the_ones_the_page_and_the_player_take() {
    let page = frost_platform::web_page(&WebPage {
        title: "t",
        project: "game.toml",
        files: &["game.toml".to_owned()],
        ..WebPage::default()
    });
    for (said, read) in [
        ("/?hold=N", "options.has(\"hold\") ? [\"--hold\", options.get(\"hold\")]"),
        ("&backend=gl or &backend=gpu", "options.get(\"backend\")"),
        ("&size=WxH", "options.get(\"size\")"),
        ("&report=/path", "options.get(\"report\")"),
        ("X-Frost-Lines", "\"X-Frost-Lines\": encodeURIComponent(lines.join(\"\\n\"))"),
        ("X-Frost-Backend", "\"X-Frost-Backend\": frost.backend"),
        ("`frost_player: holding at step N checksum X`", "\"frost_player: holding at step \""),
    ] {
        assert!(crate::help::HELP.contains(said), "the help says {said}");
        assert!(page.contains(read), "and the page has {read}");
    }
    // A page of a game with sounds reads `mute` too.
    let sounding = frost_platform::web_page(&WebPage {
        title: "t",
        project: "game.toml",
        files: &["game.toml".to_owned(), "blip.wav".to_owned()],
        sounds: &["blip.wav".to_owned()],
        ..WebPage::default()
    });
    assert!(crate::help::HELP.contains("&mute") && sounding.contains("options.has(\"mute\")"));
}

#[test]
fn a_game_that_saves_ships_with_an_id_and_one_that_does_not_ships_as_it_was() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    // The fixture gives its own id; nothing is to be written.
    let tally = fixtures.join("saves/game.toml");
    assert_eq!(
        save_id(&Session::load(&tally).unwrap(), &tally),
        Some(("frost.fixtures.tally".into(), false))
    );
    // A game that saves nothing has none, and a page with no code for saves.
    let plain = fixtures.join("2d/game.toml");
    assert_eq!(save_id(&Session::load(&plain).unwrap(), &plain), None);

    // A game that saves and gives no id gets one from its folder's name, written
    // first in the project file it ships with.
    let folder = frost_platform::test_folder()
        .join(format!("frost-export-id-{}", std::process::id()))
        .join("Night Signal");
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "# A game.\nscene = \"s.toml\"\nscripts = [\"k.luau\"]\nshots = []\n\n[window]\nsize = [8, 8]\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "").unwrap();
    fs::write(folder.join("k.luau"), "function step(dt) save.set(\"a\", {}) end").unwrap();
    let session = Session::load(&game).unwrap();
    assert_eq!(save_id(&session, &game), Some(("night-signal".into(), true)));
    let warned = files::no_id("night-signal");
    assert!(
        warned.starts_with("W0452: ") && warned.contains("id = \"com.example.night-signal\""),
        "{warned}"
    );
    let names = [(game.clone(), "game.toml".to_owned())];
    let none = frost_remote::Pictures::default();
    for recorded in [false, true] {
        let loose = Packing::Loose;
        copy_game(
            &names,
            &folder.join("out"),
            recorded,
            "id = \"night-signal\"\n",
            ("desktop", &none),
            (loose, &[]),
        )
        .unwrap();
        let shipped = fs::read_to_string(folder.join("out/game.toml")).unwrap();
        // Sealed, the pack holds the same bytes under the same name.
        let packed = copy_game(
            &names,
            &folder.join("sealed"),
            recorded,
            "id = \"night-signal\"\n",
            ("desktop", &none),
            (Packing::Pack, &[]),
        );
        assert_eq!(packed.unwrap(), ["game.pack"]);
        let pack = frost_remote::Pack::open(&folder.join("sealed/game.pack")).unwrap();
        assert_eq!(pack.read("game.toml").unwrap(), shipped.as_bytes());
        assert!(shipped.starts_with("id = \"night-signal\"\n# A game.\nscene = \"s.toml\"\n"), "{shipped}");
        assert_eq!(shipped.contains("shots"), recorded, "{shipped}");
        assert_eq!(Session::load(&folder.join("out/game.toml")).err().map(|e| e.code()), Some("E0401"));
    }
    fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// A script Fusion compiled ships as its description, which is what a player reads in its
/// place: sealed in the pack as in the loose files, never its C# (a description written
/// beside a pack that still held the C# made every packed Fusion export, for the web, a
/// desktop or a phone, look for .NET: E0309).
#[test]
fn a_script_fusion_compiled_ships_as_its_description_in_the_pack_as_loose() {
    let folder = frost_platform::test_folder().join(format!("frost-export-described-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"m.cs\", \"k.luau\"]\n").unwrap();
    fs::write(folder.join("m.cs"), "public static class M {}").unwrap();
    fs::write(folder.join("k.luau"), "function step(dt) end").unwrap();
    let names: Vec<(PathBuf, String)> =
        ["game.toml", "m.cs", "k.luau"].iter().map(|name| (folder.join(name), name.to_string())).collect();
    let described = [("m.cs".to_owned(), b"compiled 0\n".to_vec())];
    let none = frost_remote::Pictures::default();
    let packed =
        copy_game(&names, &folder.join("sealed"), false, "", ("desktop", &none), (Packing::Pack, &described));
    assert_eq!(packed.unwrap(), ["game.pack"]);
    let pack = frost_remote::Pack::open(&folder.join("sealed/game.pack")).unwrap();
    assert_eq!(pack.read("m.cs").unwrap(), b"compiled 0\n");
    assert_eq!(pack.read("k.luau").unwrap(), b"function step(dt) end");
    assert!(!folder.join("sealed/m.cs").exists(), "nothing beside the pack");
    copy_game(&names, &folder.join("out"), false, "", ("desktop", &none), (Packing::Loose, &described))
        .unwrap();
    assert_eq!(fs::read_to_string(folder.join("out/m.cs")).unwrap(), "compiled 0\n");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn sizes_are_reported_per_kind_of_browser_with_a_total() {
    let files = |build: &str, wasm| {
        vec![("index.html".to_owned(), 4000, 1500), (format!("{build}/frost_player.wasm"), wasm, wasm / 2)]
    };
    let downloads = [
        Download { build: "gpu", files: files("gpu", 1_000_000), later: Vec::new() },
        Download { build: "gl", files: files("gl", 3_000_000), later: Vec::new() },
    ];
    assert_eq!(downloads[0].total(), (1_004_000, 501_500));
    let text = report(&downloads);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines[0], "a browser with WebGPU downloads 1,004,000 bytes, 501,500 with gzip:");
    assert_eq!(lines[2], "  gpu/frost_player.wasm      1,000,000     500,000");
    assert_eq!(lines[3], "a browser without it (WebGL2) downloads 3,004,000 bytes, 1,501,500 with gzip:");
    assert_eq!(
        (grouped(0), grouped(999), grouped(1000), grouped(1234567)),
        ("0".into(), "999".into(), "1,000".into(), "1,234,567".into())
    );
}

#[test]
fn gzip_sizes_are_real_gzip() {
    // Ten kilobytes of one letter shrink to a few dozen bytes; the 18 bytes of
    // header and trailer are counted.
    let small = gzip(&[b'a'; 10_000]);
    assert!((19..80).contains(&small), "{small}");
    assert_eq!(gzip(b""), 20, "an empty gzip stream: header, one empty block, trailer");
}

#[test]
fn a_bad_command_line_is_a_usage_error() {
    let args = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let cases = [
        ("", "export to what?"),
        (
            "switch game.toml",
            "`switch` is not something to export to. The targets are `web`, `desktop`, `ios` and `android`.",
        ),
        ("android a.toml --out dir --device", "`--device` needs a device's name or serial"),
        ("android a.toml --out dir --device pixel", "add `--play`"),
        ("android a.toml --out dir --reinstall", "add `--play`"),
        ("desktop a.toml --out dir --reinstall", "`--reinstall` is not an option of `frost export`"),
        ("web a.toml --out dir --play", "`--play` is not an option of `frost export`"),
        ("desktop a.toml --out dir --play", "`--play` is not an option of `frost export`"),
        (
            "ios a.toml --out dir --sign Ada",
            "`--sign`, `--profile` and `-- ARGS` are for playing on an iPhone",
        ),
        ("ios a.toml --out dir --play -- --hold 60", "add `--device --play`"),
        ("ios a.toml --out dir --play --profile p.mobileprovision", "add `--device --play`"),
        ("ios a.toml --out dir --device --play --sign", "`--sign` needs a name after it"),
        ("android a.toml --out dir --sign Ada", "`--sign` is not an option of `frost export`"),
        ("desktop game.toml", "where to? Add `--out DIR`."),
        ("web --out dir", "which game?"),
        ("web game.toml", "where to? Add `--out DIR`."),
        ("web game.toml --out", "`--out` needs a folder after it"),
        ("web a.toml b.toml --out dir", "`b.toml` is a second game"),
        ("web a.toml --out dir --zip", "`--zip` is not an option of `frost export`"),
        ("web a.toml --out dir --player-name", "`--player-name` needs a name after it"),
        ("web a.toml --out dir --player-name My-Player", "`--player-name My-Player` cannot name the player"),
        ("web a.toml --out dir --player-name 9lives", "`--player-name 9lives` cannot name the player"),
        (
            "desktop a.toml --out dir --player-name player",
            "`--player-name` is not an option of `frost export`",
        ),
    ];
    for (line, says) in cases {
        let message = export(&args(line)).unwrap_err().to_string();
        assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
    }
}

#[test]
fn a_phone_s_game_is_cooked_for_a_phone_not_for_a_desktop() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jpeg/game.toml");
    let session = Session::load(&game).unwrap();
    let names = project_named(&session, &game, false).unwrap();
    let to = frost_platform::test_folder().join(format!("frost_phone_cook_{}", std::process::id()));
    let _ = fs::remove_dir_all(&to);
    // Sealed, as an app has it by default: the pack holds the phone's cook.
    mobile::phone_game(&names, &to, false, ("", session.pictures_chosen()), (Packing::Pack, &[])).unwrap();
    // The model's own cook for each profile: a phone's has the picture inside it packed, a
    // desktop's does not, and what is in the app is the phone's.
    let model = game.with_file_name("art/crate.glb");
    let source = fs::read(&model).unwrap();
    let folder = model.parent().unwrap().to_owned();
    let beside = |name: &str| fs::read(folder.join(name)).map_err(|error| error.to_string());
    let listed = frost_remote::listed(&folder);
    let cooked = |profile: &str| {
        let name = model.to_string_lossy();
        frost_assets::cook_uncached_listed(&name, &source, profile, &beside, &listed).unwrap().unwrap()
    };
    let shipped =
        frost_remote::Pack::open(&to.join("game.pack")).unwrap().read("art/crate.glb.vmsh").unwrap();
    assert_ne!(cooked("phone"), cooked("desktop"), "the fixture's model cooks alike for both");
    assert!(shipped == cooked("phone"), "the app's model is not the phone's cook");
    let _ = fs::remove_dir_all(&to);
}

#[test]
fn play_finds_the_device_adb_has_and_the_newest_iphone_simulator() {
    let adb =
        "List of devices attached\nemulator-5584\tdevice\nR58M\tunauthorized\nemulator-5556\toffline\n\n";
    assert_eq!(play::android_devices(adb), ["emulator-5584"]);
    assert!(play::android_devices("List of devices attached\n\n").is_empty());
    assert_eq!(
        play::android_starting(adb),
        ["emulator-5556"],
        "one that starts is waited for, no second started"
    );
    assert!(
        play::android_starting("List of devices attached\nR58M\toffline\n").is_empty(),
        "a phone is no emulator"
    );
    let simctl = "== Devices ==\n-- iOS 26.0 --\n    iPhone 17 Pro (57D8A8CE-E52B-4F72-8E80-FD4AE1A8F929) (Shutdown) \n-- iOS 26.5 --\n    iPhone 17 Pro (2D037071-4A13-4C3B-8F86-1FF55D26BC13) (Shutdown) \n    iPhone 17 (22966DC8-FF0C-4319-9E6A-199453A1632B) (Shutdown) \n    iPad (A16) (3DCAA194-FB1F-4F6A-A821-7034D72B2D78) (Shutdown) \n-- tvOS 26.0 --\n    Apple TV (11111111-2222-3333-4444-555555555555) (Shutdown) \n";
    assert_eq!(
        play::newest_iphone(simctl),
        Some(("iPhone 17".to_owned(), "22966DC8-FF0C-4319-9E6A-199453A1632B".to_owned())),
        "the last iPhone of the newest iOS, never an iPad or another system's"
    );
    assert_eq!(play::newest_iphone("== Devices ==\n-- iOS 26.5 --\n    iPad (A16) (3DCAA194-FB1F-4F6A-A821-7034D72B2D78) (Shutdown) \n"), None);
}

/// What `--play` reads of an iOS app that quit as it started: whether `launchctl`
/// still has it, the system's reason in the log, and which iOS refused it. The lines are
/// an iOS 27.0 simulator's, refusing an app with no UIScene life cycle.
#[test]
fn play_says_why_ios_refused_an_app() {
    let listed = "PID\tStatus\tLabel\n14610\t0\tUIKitApplication:com.apple.Preferences[8b0f][rb-legacy]\n-\t0\tUIKitApplication:dev.coldwave.2d[51aa][rb-legacy]\n";
    assert!(play::running(listed, "com.apple.Preferences"));
    assert!(!play::running(listed, "dev.coldwave.2d"), "a label with no process number has ended");
    assert!(!play::running(listed, "dev.coldwave"), "another app's id is not a part of one");
    let log = "Timestamp               Ty Process[PID:TID]\n2026-12-06 04:27:16.968 Df 2d[6529:3bd18e1] [com.apple.FrontBoard:Common] FBSWorkspace registering source: com.apple.UIKit.KeyboardManagement.hosted\n2026-12-06 04:27:16.969 E  2d[6529:3bd18e1] (UIKitCore) failure in void _UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption(void)_block_invoke (UIApplication_RuntimeIssues.m:106) : Application failed to launch: UIScene life cycle is required for apps built with this SDK.\n";
    assert_eq!(
        play::refusal(log).as_deref(),
        Some("Application failed to launch: UIScene life cycle is required for apps built with this SDK.")
    );
    assert_eq!(play::refusal("Timestamp               Ty Process[PID:TID]\n"), None);
    let booted = "== Devices ==\n-- iOS 26.5 --\n-- iOS 27.0 --\n    Frost iPhone 17 27.0 (5C0E7B3A-1D2C-4E5F-8A9B-0C1D2E3F4A5B) (Booted) \n";
    assert_eq!(play::booted_runtime(booted).as_deref(), Some("iOS 27.0"));
}

#[test]
fn a_failed_install_names_its_fix() {
    let said = |adb: &str| play::install_failed(adb, "Pixel 7 (Android 14)", "dev.coldwave.brawler");
    let signed = said("Performing Streamed Install\nadb: failed to install Brawler.apk: Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Package dev.coldwave.brawler signatures do not match previously installed version; ignoring!]").unwrap();
    assert!(
        signed.contains("signed with another key")
            && signed.contains("`--reinstall`")
            && signed.contains("saves"),
        "{signed}"
    );
    let old = said("Failure [INSTALL_FAILED_OLDER_SDK: Failed parse during installPackageLI: /data/app/vmdl.tmp/base.apk (at Binary XML file line #7): Requires newer sdk version #26 (current version is #24)]").unwrap();
    assert!(old.contains("Android 8.0 (API 26)") && old.contains("--device"), "{old}");
    assert!(said("Failure [INSTALL_FAILED_NO_MATCHING_ABIS: Failed to extract native libraries, res=-113]")
        .unwrap()
        .contains("arm64"));
    assert!(said("Failure [INSTALL_FAILED_USER_RESTRICTED: Install canceled by user]")
        .unwrap()
        .contains("Install via USB"));
    assert!(said("Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]").unwrap().contains("free some space"));
    assert_eq!(
        said("Failure [INSTALL_FAILED_INVALID_APK: Split lib_slice was defined multiple times]"),
        None,
        "adb's own words"
    );
    assert_eq!(said("adb: device offline"), None);
}

/// What a web export of the game at `game` writes into `game/` of `out` (packs, or loose):
/// what is fetched first, and the names of the game's files fetched while it plays.
fn exported_for_the_web(game: &Path, out: &Path, files: Packing) -> (Vec<String>, Vec<String>) {
    let session = Session::load(game).unwrap();
    let names = project_named(&session, game, false).unwrap();
    let over = files::over(&session, game, &names, Vec::new()).unwrap();
    let _ = fs::remove_dir_all(out);
    let fetched = copy_web(&session, &names, out, (false, ""), (files, &over), true).unwrap();
    let later = fetched.later.iter().flat_map(|(name, count)| match files {
        Packing::Loose => vec![name.clone()],
        Packing::Pack => {
            let held = frost_remote::Pack::open(&out.join(name)).unwrap();
            let names: Vec<String> = held.list().map(|(name, _)| name.to_owned()).collect();
            assert_eq!(names.len(), *count, "{name}");
            names
        }
    });
    let later = later.collect();
    (fetched.first, later)
}

/// A pack for a page is gzipped whole, or cut into pieces a host takes; both open as any
/// pack does, and what an export before left beside them is gone.
#[test]
fn a_pack_for_a_page_is_gzipped_or_in_pieces_and_opens_as_any_pack_does() {
    let folder = frost_platform::test_folder().join(format!("frost-web-pieces-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let files = [
        ("a.toml".to_owned(), b"scene = \"a.toml\"\n".repeat(9)),
        ("b.bin".to_owned(), vec![7; 2 * files::LARGEST]),
    ];
    let opened = || {
        let pack = frost_remote::Pack::open(&folder.join("later.1.pack")).unwrap();
        files.iter().all(|(name, bytes)| pack.read(name).unwrap() == *bytes)
    };
    let here = |piece: &str| fs::metadata(folder.join(piece)).map(|file| file.len() as usize).ok();
    assert_eq!(files::write_for_a_page(&folder, "later.1.pack", &files, false).unwrap(), 3);
    assert_eq!(here("later.1.2.pack"), Some(files::LARGEST));
    assert!(here("later.1.3.pack").is_some_and(|size| size < 1000) && opened());
    let later = [("later.1.pack".to_owned(), 2), ("later.2.pack".to_owned(), 1)];
    assert_eq!(
        files::on_disk(later.iter().map(|(name, _)| name), &[("later.1.pack".to_owned(), 3)]),
        ["later.1.pack", "later.1.2.pack", "later.1.3.pack", "later.2.pack"]
    );
    assert_eq!(files::write_for_a_page(&folder, "later.1.pack", &files, true).unwrap(), 1);
    assert!(here("later.1.pack").is_some_and(|size| size < 100_000), "gzipped");
    assert!(here("later.1.2.pack").is_none() && opened());
    // One cut short is refused with the pack's own sentence.
    let short = fs::read(folder.join("later.1.pack")).unwrap();
    fs::write(folder.join("later.1.pack"), &short[..short.len() / 2]).unwrap();
    let said = frost_remote::Pack::open(&folder.join("later.1.pack")).unwrap_err().to_string();
    assert!(said.starts_with("E0803: ") && said.contains("cut short"), "{said}");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_web_export_fetches_first_what_the_first_scene_needs_and_what_is_small() {
    // A game of three pictures: `named` its scene shows, `small` and `large` it does not;
    // `large` is noise, larger deflated than one round trip carries (`frost_remote::SMALL`).
    let folder = frost_platform::test_folder().join(format!("frost-web-later-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let pictures = [("named", 160), ("small", 8), ("large", 160)];
    for (name, side) in pictures {
        fs::write(folder.join(format!("{name}.png")), noise(side)).unwrap();
    }
    fs::write(
        folder.join("s.toml"),
        "[shown]\nTransform = { x = 0.0, y = 0.0 }\nSprite = { image = \"named.png\" }\n",
    )
    .unwrap();
    let project = "scene = \"s.toml\"\nimages = [\"named.png\", \"small.png\", \"large.png\"]\n";
    fs::write(folder.join("game.toml"), project).unwrap();
    let game = folder.join("game.toml");
    assert!(frost_assets::pack::deflated(&fs::read(folder.join("large.png")).unwrap()) > frost_remote::SMALL);

    let out = folder.join("loose");
    let (first, later) = exported_for_the_web(&game, &out, Packing::Loose);
    assert_eq!(later, ["large.png"]);
    for name in ["named.png", "small.png", frost_remote::LATER] {
        assert!(first.contains(&name.to_owned()), "{name}: {first:?}");
    }
    assert!(out.join("large.png").is_file());
    let said = fs::read_to_string(out.join(frost_remote::LATER)).unwrap();
    assert!(said.contains("name = \"large.png\"") && said.contains("picture = [160, 160]"), "{said}");
    // Sealed, the first files are the pack, `later.toml` in it, and the rest a pack beside it.
    let out = folder.join("sealed");
    let (first, sealed) = exported_for_the_web(&game, &out, Packing::Pack);
    assert_eq!((first, sealed), (vec![frost_remote::PACK.to_owned()], later));
    let pack = frost_remote::Pack::open(&out.join(frost_remote::PACK)).unwrap();
    assert!(pack.read(frost_remote::LATER).is_ok() && pack.read("small.png").is_ok());
    assert!(pack.read("large.png").is_err() && !out.join("large.png").exists());
    // Pong's sounds are small, and its first scene plays them: it fetches all first.
    let pong = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let (first, later) = exported_for_the_web(&pong, &folder.join("pong"), Packing::Loose);
    assert!(later.is_empty() && !first.contains(&frost_remote::LATER.to_owned()), "{first:?}");
}

#[test]
fn a_picture_cooked_into_blocks_waits_as_its_ktx2_file_like_any_picture() {
    // A painted picture of 512 by 512, in blocks by default, that the first scene does not
    // show: the page fetches its KTX2 file later, by its size and that file's SHA-256.
    let folder = frost_platform::test_folder().join(format!("frost-web-later-blocks-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let side = 512u32;
    let mut seed = 0x2545_f491_u32;
    let painted: Vec<u8> = (0..side * side)
        .flat_map(|at| {
            let (x, y) = (at % side, at / side);
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let grain = (seed % 9) as u8;
            [(x / 3) as u8 + grain, (y / 3) as u8 + grain, ((x + y) / 5) as u8 + grain, 255]
        })
        .collect();
    fs::write(folder.join("far.png"), frost_assets::image::encode(side, side, &painted)).unwrap();
    fs::write(folder.join("named.png"), noise(8)).unwrap();
    fs::write(
        folder.join("s.toml"),
        "[shown]\nTransform = { x = 0.0, y = 0.0 }\nSprite = { image = \"named.png\" }\n",
    )
    .unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nimages = [\"named.png\", \"far.png\"]\n")
        .unwrap();

    let out = folder.join("out");
    let (first, later) = exported_for_the_web(&folder.join("game.toml"), &out, Packing::Pack);
    assert_eq!((first, later), (vec![frost_remote::PACK.to_owned()], vec!["far.png".to_owned()]));
    let shipped = frost_remote::Pack::open(&out.join("later.1.pack")).unwrap().read("far.png").unwrap();
    assert!(frost_assets::ktx2::is(&shipped), "the picture is shipped in blocks");
    let pack = frost_remote::Pack::open(&out.join(frost_remote::PACK)).unwrap();
    let said = String::from_utf8(pack.read(frost_remote::LATER).unwrap().to_vec()).unwrap();
    let sha256 = frost_assets::sha256::sha256(&shipped);
    assert!(
        said.contains(&format!("sha256 = \"{sha256}\"")) && said.contains("picture = [512, 512]"),
        "{said}"
    );
    fs::remove_dir_all(&folder).unwrap();
}

/// The fixture `name` copied into a folder of its own, for a test to change.
fn fixture_copy(name: &str) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            match entry.path().is_dir() {
                true => copy(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    let to = frost_platform::test_folder().join(format!("frost-web-copy-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&to);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name), &to);
    to
}

/// A PNG of noise `side` pixels on a side: larger deflated than [`frost_remote::SMALL`]
/// from 100 up.
fn noise(side: u32) -> Vec<u8> {
    let mut seed = 0x9e37_79b9_u32;
    let pixels: Vec<u8> = (0..side * side * 4)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    frost_assets::image::encode(side, side, &pixels)
}

#[test]
fn a_picture_a_material_or_a_model_reads_never_waits() {
    // A material's own pictures, made large: its meshes read them as they are drawn.
    let sea = fixture_copy("seasheet");
    fs::write(sea.join("art/water.png"), noise(160)).unwrap();
    let (_, later) = exported_for_the_web(&sea.join("game.toml"), &sea.join("out"), Packing::Loose);
    assert!(!later.contains(&"art/water.png".to_owned()), "{later:?}");
    // A model's picture beside it that the project also lists, and nothing else shows: the
    // model reads its header as it loads.
    let fire = fixture_copy("flipbook3d");
    fs::write(fire.join("art/puff.png"), noise(160)).unwrap();
    let scene = fs::read_to_string(fire.join("scene.toml")).unwrap();
    let scene = &scene[..scene.find("[smoke]").unwrap()];
    fs::write(fire.join("scene.toml"), scene).unwrap();
    let project = fs::read_to_string(fire.join("game.toml")).unwrap();
    let project = project.replace(
        "[clips]\npuff = { image = \"art/puff.png\", frame = [16, 16], count = 4, fps = 5, loop = false }\n",
        "",
    );
    let project =
        project.replace("scene = \"scene.toml\"\n", "scene = \"scene.toml\"\nimages = [\"art/puff.png\"]\n");
    fs::write(fire.join("game.toml"), project).unwrap();
    let (_, later) = exported_for_the_web(&fire.join("game.toml"), &fire.join("out"), Packing::Loose);
    assert!(!later.contains(&"art/puff.png".to_owned()), "{later:?}");
}

thread_local! {
    // What a page has fetched so far of the game `WEB_GAME`, a folder.
    static HERE: std::cell::RefCell<(PathBuf, Vec<String>)> = std::cell::RefCell::default();
}

/// Reads a file the way a page does: one it has, and an error for one not here yet.
fn page(path: &Path) -> Result<Vec<u8>, String> {
    HERE.with_borrow(|(folder, here)| match here.iter().any(|name| Path::new(name) == path) {
        true => fs::read(folder.join(path)).map_err(|error| error.to_string()),
        false => Err("the page has no such file".to_owned()),
    })
}

/// A 3D game on a slow line and on a fast one is the same game step for step: a rigged
/// gun held by rigged arms, whose large pictures and level of detail arrive while it plays.
#[test]
fn a_models_pictures_and_levels_arrive_at_any_step_and_the_world_is_the_same() {
    let folder = fixture_copy("viewmodel");
    fs::copy(folder.join("art/pistol.glb"), folder.join("art/pistol.lod1.glb")).unwrap();
    let game = folder.join("game.toml");
    let (out, sealed) = (folder.join("out"), folder.join("sealed"));
    let (first, later) = exported_for_the_web(&game, &out, Packing::Loose);
    let level = "art/pistol.lod1.glb.vmsh".to_owned();
    assert_eq!(later[0], level, "the levels before the pictures: {later:?}");
    let pictures = later[1..].iter().filter(|name| name.ends_with(".vtex")).count();
    assert!(pictures >= 2 && pictures == later.len() - 1, "{later:?}");
    assert!(first.iter().any(|name| name == "art/pistol.glb.vmsh"), "a rigged model is first: {first:?}");
    let (first_pack, later_packed) = exported_for_the_web(&game, &sealed, Packing::Pack);
    assert_eq!(first_pack, [frost_remote::PACK]);
    assert_eq!(later_packed, later, "in the same order");

    let started = |here: Vec<String>| {
        HERE.set((out.clone(), here));
        Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap()
    };
    let arrive = |session: &mut Session, name: &String| {
        HERE.with_borrow_mut(|(_, here)| here.push(name.clone()));
        let changed = session.file_changed(Path::new(name), std::time::SystemTime::now()).unwrap();
        assert!(matches!(changed, frost_remote::Changed::Swapped(_)), "{name}: {changed:?}");
    };
    let steps = 600;
    let played = |mut session: Session, arrivals: &[(u64, &String)]| {
        let mut sums = vec![session.checksum()];
        for step in 1..=steps {
            for (_, name) in arrivals.iter().filter(|(at, _)| *at == step) {
                arrive(&mut session, name);
            }
            session.step().unwrap();
            sums.push(session.checksum());
        }
        sums
    };
    let whole = played(Session::load(&game).unwrap(), &[]);
    let all = first.iter().chain(&later).cloned().collect();
    assert!(played(started(all), &[]) == whole, "with every file here is the game's own run");
    assert!(played(started(first.clone()), &[]) == whole, "with files that never arrive");
    let at_once: Vec<_> = later.iter().map(|name| (1, name)).collect();
    assert!(played(started(first.clone()), &at_once) == whole, "with every file at step 1");
    let reversed: Vec<_> = (2..).zip(later.iter().rev()).collect();
    assert!(played(started(first.clone()), &reversed) == whole, "with one a step, the last first");
    // Half of them here, then back to the start and forward again.
    let mut session = started(first.clone());
    for name in later.iter().step_by(2) {
        arrive(&mut session, name);
    }
    session.reset().unwrap();
    assert_eq!(session.checksum(), whole[0]);
    session.seek(300).unwrap();
    assert_eq!(session.checksum(), whole[300]);
    // One that is not the file exported is refused, and the game goes on as it was.
    fs::write(out.join(&later[1]), b"something else").unwrap();
    HERE.with_borrow_mut(|(_, here)| here.push(later[1].clone()));
    let refused = session.file_changed(Path::new(&later[1]), std::time::SystemTime::now()).unwrap_err();
    assert!(refused.to_string().contains("SHA-256"), "{refused}");
    assert_eq!(session.checksum(), whole[300]);
    fs::remove_dir_all(&folder).unwrap();
}

/// A picture only a model paints is the model's file, shipped as the model reads it: never
/// cooked into blocks as a sprite's picture is by default, which a player with no KTX2
/// reader cannot read (each 3D game of fixtures/edges drew nothing in a browser).
#[test]
fn a_picture_only_a_model_paints_ships_as_the_model_reads_it() {
    let edges = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/edges/game.toml");
    let out = frost_platform::test_folder().join(format!("frost-web-model-picture-{}", std::process::id()));
    exported_for_the_web(&edges, &out, Packing::Loose);
    assert!(fs::read(out.join("art/grid.png")).unwrap().starts_with(b"\x89PNG"), "art/grid.png is not a PNG");
    fs::remove_dir_all(&out).unwrap();
}

/// The game's files a page fetches before its first frame, with gzip, before this and
/// now, for every template and Embers: `cargo test -p frost_cli first_play_bytes --
/// --ignored --nocapture`. The players are the same bytes either way and left out.
#[test]
#[ignore = "a measurement: prints the table"]
fn first_play_bytes() {
    let gzipped = |out: &Path, names: &[String]| -> u64 {
        names.iter().map(|name| sizes::gzip(&fs::read(out.join(name)).unwrap())).sum()
    };
    println!("| game | before | first play | while it plays |\n| --- | ---: | ---: | ---: |");
    for name in ["pong", "platformer", "arena", "breaker", "shooter", "ballast", "flint", "blank", "embers"] {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
        let session = Session::load(&game).unwrap();
        let names = project_named(&session, &game, false).unwrap();
        let over = files::over(&session, &game, &names, Vec::new()).unwrap();
        let before =
            frost_platform::test_folder().join(format!("frost-web-before-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&before);
        let profile = ("web", session.pictures_chosen());
        let whole = copy_game(&names, &before, false, "", profile, (Packing::Pack, &over)).unwrap();
        let out =
            frost_platform::test_folder().join(format!("frost-web-after-{}-{name}", std::process::id()));
        let (first, later) = exported_for_the_web(&game, &out, Packing::Loose);
        let kb = |bytes: u64| format!("{:.1} KB", bytes as f64 / 1e3);
        println!(
            "| {name} | {} | {} | {} ({} files) |",
            kb(gzipped(&before, &whole)),
            kb(gzipped(&out, &first)),
            kb(gzipped(&out, &later)),
            later.len()
        );
    }
}

#[test]
fn files_fetched_while_the_game_plays_are_measured_apart_and_packed_too() {
    let out = frost_platform::test_folder().join(format!("frost-web-measured-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    for (path, bytes) in [
        ("gpu/frost_player.wasm", vec![1; 400]),
        ("gpu/frost_player.js", vec![2; 100]),
        ("gl/frost_player.wasm", vec![3; 800]),
        ("gl/frost_player.js", vec![4; 100]),
        ("game/game.pack", vec![5; 300]),
        ("game/sounds/theme.wav", vec![0; 50_000]),
        // An export made there before left it: the page fetches it never.
        ("game/art/old.png", vec![6; 70_000]),
    ] {
        fs::create_dir_all(out.join(path).parent().unwrap()).unwrap();
        fs::write(out.join(path), bytes).unwrap();
    }
    let later = ["sounds/theme.wav".to_owned()];
    let downloads = measure(&out, false, (&["game.pack".to_owned()], &later)).unwrap();
    for download in &downloads {
        // What the page waits for leaves the theme out; what it sends has it.
        let game =
            download.files.iter().map(|(path, ..)| path.as_str()).filter(|path| path.starts_with("game/"));
        assert_eq!(game.collect::<Vec<_>>(), ["game/game.pack"]);
        assert_eq!(
            download.later.iter().map(|(path, raw, _)| (path.as_str(), *raw)).collect::<Vec<_>>(),
            [("game/sounds/theme.wav", 50_000)]
        );
    }
    assert!(sizes::briefly(&downloads).contains("more while it plays"), "{}", sizes::briefly(&downloads));
    assert!(report(&downloads).contains("and while the game plays, 50,000 bytes"));
    // `--compressed` packs it beside itself as it does every file a browser is sent.
    packed::write(&out, &downloads).unwrap();
    assert!(out.join("game/sounds/theme.wav.gz").is_file());
}
