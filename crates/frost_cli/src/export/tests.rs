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
            name: None,
            title: &tab,
            project: "game.toml",
            files: &["game.toml".to_owned()],
            sounds: &[],
            saves: None,
            asks: false,
            dev: false,
            frame: (320, 180),
            fill: false,
            under: false,
            background: 0,
            loader: Some(Loader { title: on_loader.as_deref(), accent: 0xd3e5ee }),
            sizes: [(0, 0); 2],
            threaded: None,
            around: frost_platform::Around::default(),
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
        name: None,
        title: "t",
        project: "game.toml",
        files: &["game.toml".to_owned()],
        sounds: &[],
        saves: None,
        asks: false,
        dev: false,
        frame: (320, 180),
        fill: false,
        under: false,
        background: 0,
        loader: None,
        sizes: [(0, 0); 2],
        threaded: None,
        around: frost_platform::Around::default(),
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
        name: None,
        title: "t",
        project: "game.toml",
        files: &["game.toml".to_owned(), "blip.wav".to_owned()],
        sounds: &["blip.wav".to_owned()],
        saves: None,
        asks: false,
        dev: false,
        frame: (320, 180),
        fill: false,
        under: false,
        background: 0,
        loader: None,
        sizes: [(0, 0); 2],
        threaded: None,
        around: frost_platform::Around::default(),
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
    let warned = no_id("night-signal");
    assert!(
        warned.starts_with("W0452: ") && warned.contains("id = \"com.example.night-signal\""),
        "{warned}"
    );
    let names = [(game.clone(), "game.toml".to_owned())];
    for recorded in [false, true] {
        let loose = Packing::Loose;
        copy_game(&names, &folder.join("out"), recorded, Some("night-signal"), "desktop", (loose, &[]))
            .unwrap();
        let shipped = fs::read_to_string(folder.join("out/game.toml")).unwrap();
        // Sealed, the pack holds the same bytes under the same name.
        let packed = copy_game(
            &names,
            &folder.join("sealed"),
            recorded,
            Some("night-signal"),
            "desktop",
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
    let packed =
        copy_game(&names, &folder.join("sealed"), false, None, "desktop", (Packing::Pack, &described));
    assert_eq!(packed.unwrap(), ["game.pack"]);
    let pack = frost_remote::Pack::open(&folder.join("sealed/game.pack")).unwrap();
    assert_eq!(pack.read("m.cs").unwrap(), b"compiled 0\n");
    assert_eq!(pack.read("k.luau").unwrap(), b"function step(dt) end");
    assert!(!folder.join("sealed/m.cs").exists(), "nothing beside the pack");
    copy_game(&names, &folder.join("out"), false, None, "desktop", (Packing::Loose, &described)).unwrap();
    assert_eq!(fs::read_to_string(folder.join("out/m.cs")).unwrap(), "compiled 0\n");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn sizes_are_reported_per_kind_of_browser_with_a_total() {
    let files = |build: &str, wasm| {
        vec![("index.html".to_owned(), 4000, 1500), (format!("{build}/frost_player.wasm"), wasm, wasm / 2)]
    };
    let downloads = [
        Download { build: "gpu", files: files("gpu", 1_000_000) },
        Download { build: "gl", files: files("gl", 3_000_000) },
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
    mobile::phone_game(&names, &to, false, None, (Packing::Pack, &[])).unwrap();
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
