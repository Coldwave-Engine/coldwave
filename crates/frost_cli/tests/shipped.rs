//! What only a shipped player does: it is built with the `ship` profile, which no other
//! test's program is.
use std::path::Path;
use std::process::Command;

mod nameless;
#[path = "shipped/sealed.rs"]
mod sealed;

/// In a player built to abort on a panic, an engine call's error ended the
/// program on its way to the script's `pcall`, which `frost run` catches. No window opens.
#[test]
fn an_exported_game_s_pcall_catches_what_an_engine_call_raises() {
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_pcall");
    let _ = std::fs::remove_dir_all(&game);
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n").unwrap();
    std::fs::write(game.join("s.toml"), "").unwrap();
    let script = r#"
local function caught(what, f)
    local ok, message = pcall(f)
    assert(not ok and message ~= nil, what .. " was not caught")
end
caught("error()", function() error("mine") end)
caught("assert", function() assert(false, "mine") end)
caught("a tuning name there is none of", function() return tuning.missing end)
caught("a wrong argument", function() math.sin({}) end)
caught("a coroutine", function() coroutine.wrap(function() return tuning.missing end)() end)
print("caught all five")
function step(dt) end
"#;
    std::fs::write(game.join("go.luau"), script).unwrap();
    let out = game.join("out");
    let project = game.join("game.toml");
    let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["export", "desktop", project.to_str().unwrap(), "--out", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(exported.status.success(), "{}", String::from_utf8_lossy(&exported.stderr));
    let picture = out.join("picture.png");
    let played = Command::new(out.join(format!("shipped_pcall{}", std::env::consts::EXE_SUFFIX)))
        .args(["--picture-at", "1", "--out", picture.to_str().unwrap()])
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&played.stdout).into_owned() + &String::from_utf8_lossy(&played.stderr);
    assert!(said.contains("caught all five"), "{said}");
    assert!(played.status.success() || said.contains("E0201"), "{said}");
}

/// fixtures/blocks exported for a desktop: its faithful pictures are shipped as KTX2 files
/// of blocks under their own names, the player is built with the reader for them, and the
/// player's own picture of step 90 is `frost run`'s, to the pixel: both make the same blocks
/// into the device's own.
#[test]
fn a_game_s_pictures_in_blocks_are_shipped_so_and_drawn_by_the_player_as_by_frost_run() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_blocks");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/blocks/game.toml");
    let frost = || Command::new(env!("CARGO_BIN_EXE_frost"));
    let out = folder.join("out");
    // What its pictures take is part of what `--verbose` says.
    let exported =
        frost().args(["export", "desktop", "--verbose"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    let said = String::from_utf8_lossy(&exported.stdout).into_owned();
    assert!(exported.status.success(), "{}", String::from_utf8_lossy(&exported.stderr));
    assert!(said.contains("\npictures: 4 of 6 pictures in blocks (KTX2): 56,960 bytes of graphics memory, 190,576 with plain pictures; 1 asked for in blocks kept as pixels"), "{said}");
    let pack = frost_remote::Pack::open(&out.join("game/game.pack")).unwrap();
    let ktx2 = |file: &str| pack.read(&format!("art/{file}")).unwrap().starts_with(b"\xabKTX 20\xbb");
    assert!(
        ktx2("sky.png") && ktx2("hill.png") && ktx2("odd.png") && !ktx2("pixels.png") && !ktx2("sign.png")
    );
    let (shot, picture) = (folder.join("run.png"), folder.join("player.png"));
    let run = frost()
        .args(["run", "--headless", "--steps", "90", "--shot"])
        .arg(&shot)
        .arg(&game)
        .output()
        .unwrap();
    if String::from_utf8_lossy(&run.stderr).contains("E0201") {
        return println!("SKIPPED the pictures: this machine has no graphics adapter (E0201)");
    }
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let played = Command::new(out.join(format!("blocks{}", std::env::consts::EXE_SUFFIX)))
        .args(["--picture-at", "90", "--out", picture.to_str().unwrap()])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&played.stderr).into_owned();
    if said.contains("E0201") {
        eprintln!("SKIPPED the player's picture: no graphics adapter");
        return;
    }
    assert!(played.status.success(), "{said}");
    let pixels = |file: &Path| {
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();
        buffer.truncate(info.buffer_size());
        (info.width, info.height, buffer)
    };
    assert!(pixels(&shot) == pixels(&picture), "the player's picture is frost run's");
}

/// What UI 2 puts in a player: a game with screens gets the reader of what the compiler
/// made (the `screens` feature) and never the compiler; a game with an interface and no
/// screens gets neither, so its player is what it was.
#[test]
fn a_player_has_no_screen_compiler_and_reads_screens_only_for_a_game_with_them() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_screens");
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let player = |name: &str| {
        let out = folder.join(name);
        let game = fixtures.join(name).join("game.toml");
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(&game)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        let binary = std::fs::read_dir(&out)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.len() > 1_000_000))
            .expect("a player");
        std::fs::read(binary).unwrap()
    };
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let (screens, menu) = (player("ui2"), player("menu"));
    // The compiler's runtime and its messages are the tools' alone.
    for bytes in [&screens, &menu] {
        assert!(!has(bytes, "Made by frost from the game's ui/*.tsx"));
        assert!(!has(bytes, "is not taken on `<"));
    }
    // The counts of work only the tools read (`frost_profile::work`) are not in a player.
    for bytes in [&screens, &menu] {
        for name in ["quads_left_out", "ui.written", "pipeline_binds", "text_laid"] {
            assert!(!has(bytes, name), "a player counts no {name}");
        }
    }
    assert!(has(&screens, ".frost/ui"), "the player of a game with screens reads what they made");
    assert!(!has(&menu, ".frost/ui"), "a game with no screens has no reader of them");
    // The exported game has what the compiler made, and no TSX: in its sealed pack.
    let pack = frost_remote::Pack::open(&folder.join("ui2/game/game.pack")).unwrap();
    // The screens' logic in the engine's form, which the player runs: no script of them.
    assert!(pack.read("screens/screens.form").is_ok() && pack.read("screens/menu.toml").is_ok());
    assert!(pack.read("screens/screens.luau").is_err());
    assert!(pack.read("ui/menu.tsx").is_err() && pack.read("ui/theme.css").is_err());
}

/// A 2D game's player is built without 3D (the `3d` feature): none of the 3D shaders' text
/// is in it (the lit meshes', their outlines', the sky's, the culling's, ambient
/// occlusion's), a 3D game's player has it, and the 2D player given a 3D game refuses it
/// as it loads, in words that say what to do (E0605). And neither export holds this
/// machine's folders or its user's name (`nameless`): a player is built with them written short.
#[test]
fn a_2d_game_s_player_has_no_3d_and_refuses_a_3d_game() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_three");
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let export = |name: &str| {
        let out = folder.join(name);
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(fixtures.join(name).join("game.toml"))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        // Nor any player this machine's folders or its user's name (`nameless`).
        nameless::nameless(&out);
        out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    let (flat, solid) = (export("2d"), export("room"));
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let (flat_bytes, solid_bytes) = (std::fs::read(&flat).unwrap(), std::fs::read(&solid).unwrap());
    assert!(has(&solid_bytes, "fn mesh_vertex("), "a 3D game's player has the lit meshes' shader");
    assert!(!has(&solid_bytes, "var mirror_map"), "but no flat mirror's: it has none (the `mirror` part)");
    for text in [
        "fn mesh_vertex(",
        "fn mesh_fragment(",
        "fn outline_vertex(",
        "fn sky_vertex(",
        "fn cull(",
        "AO_KERNEL",
        "fn reset_vertex(",
        // Nor, for a game that uses none of them, pixel-perfect drawing's, a mask's cut or
        // the code that ranks an `Order` (`tests/web/three.rs` holds both web players so,
        // and those of games that use each to having it).
        "pixel_vertex",
        "pixel_fragment",
        "mask_fragment",
        "frost_render/src/masked.rs",
        "frost_gfx/src/run/stencil.rs",
        "frost_render/src/order.rs",
        "var mirror_map",
        "fn mirrored(",
    ] {
        assert!(!has(&flat_bytes, text), "a 2D game's player has no `{text}`");
    }
    let played = Command::new(&flat)
        .arg(fixtures.join("room/game.toml"))
        .args(["--picture-at", "1", "--out"])
        .arg(folder.join("never.png"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&played.stderr);
    assert!(!played.status.success(), "{said}");
    assert!(
        said.contains("E0605: ")
            && said.contains("is a 3D game")
            && said.contains("this player was built for 2D games, without 3D")
            && said.contains("Export the game again"),
        "{said}"
    );
}

/// The scene reader is in a game's player only when the game loads a large scene (64 KB of
/// text at once): its code's file, where a panic would say it happened, is not in the empty
/// game's desktop player and is in that of a game of 2,000 things in one scene, which plays.
/// (`tests/web/three.rs` holds both web players so.)
#[test]
fn a_player_has_the_scene_reader_only_for_a_game_that_loads_a_large_scene() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_reader");
    let _ = std::fs::remove_dir_all(&folder);
    let large = folder.join("large");
    std::fs::create_dir_all(&large).unwrap();
    let mut scene = String::new();
    for at in 0..2000 {
        scene.push_str(&format!(
            "[box_{at:05}]\nTransform = {{ x = {}, y = {} }}\nRect = {{ w = 4, h = 4 }}\n\n",
            at % 50,
            at / 50
        ));
    }
    std::fs::write(large.join("scene.toml"), scene).unwrap();
    std::fs::write(large.join("game.toml"), "scene = \"scene.toml\"\n").unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    for (name, game, reads) in
        [("empty", fixtures.join("empty/scene.toml"), false), ("large", large.join("game.toml"), true)]
    {
        let out = folder.join(format!("{name}-desktop"));
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(&game)
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        let player = std::fs::read_dir(&out)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.len() > 1_000_000))
            .expect("a player");
        let held = has(&std::fs::read(&player).unwrap(), "frost_scene/src/read.rs");
        assert_eq!(held, reads, "{name}'s player holds the scene reader: {held}");
        let played = Command::new(&player)
            .args(["--picture-at", "1", "--out"])
            .arg(out.join("one.png"))
            .output()
            .unwrap();
        assert!(played.status.success(), "{name}: {}", String::from_utf8_lossy(&played.stderr));
    }
}

/// A game whose texts name no `Emitter` and no `Burst` ships a player without specks (the
/// `specks` feature): no speck's fragment in a 3D game's, while a 3D game with specks has
/// it; and such a player given a game with specks refuses it as it loads, in words that
/// say what to do (E0607).
#[test]
fn a_game_with_no_specks_ships_none_and_its_player_refuses_a_game_with_them() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_specks");
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let export = |name: &str| {
        let out = folder.join(name);
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(fixtures.join(name).join("game.toml"))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    let (flat, plain, smoky) = (export("2d"), export("room"), export("smoke3d"));
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let (plain_bytes, smoky_bytes) = (std::fs::read(&plain).unwrap(), std::fs::read(&smoky).unwrap());
    assert!(has(&smoky_bytes, "fn speck_fragment("), "a 3D game with specks has their fragment");
    assert!(!has(&plain_bytes, "fn speck_fragment("), "a 3D game with none has not");
    let played = Command::new(&flat)
        .arg(fixtures.join("sparks/game.toml"))
        .args(["--picture-at", "1", "--out"])
        .arg(folder.join("never.png"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&played.stderr);
    assert!(!played.status.success(), "{said}");
    assert!(
        said.contains("E0607: ")
            && said.contains("has specks")
            && said.contains("this player was built without them")
            && said.contains("Export the game again"),
        "{said}"
    );
}

/// A game whose texts name no `Fur` ships a player without it (the `fur` feature), and that
/// player, given a game with fur, refuses it as it loads (E0615).
#[test]
fn a_game_with_no_fur_ships_none_and_its_player_refuses_a_game_with_it() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_fur");
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let [plain, furry] = ["room", "fur"].map(|name| {
        let out = folder.join(name);
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(fixtures.join(name).join("game.toml"))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    });
    let has = |player: &Path| {
        let text = b"fn fur_fragment(";
        std::fs::read(player).unwrap().windows(text.len()).any(|window| window == text)
    };
    assert!(has(&furry), "a game with fur has its fragment");
    assert!(!has(&plain), "a 3D game with none has not");
    let played = Command::new(&plain)
        .arg(fixtures.join("fur/game.toml"))
        .args(["--picture-at", "1", "--out"])
        .arg(folder.join("never.png"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&played.stderr);
    assert!(!played.status.success() && said.contains("E0615: "), "{said}");
}

/// Baked light and a flat mirror are parts a game ships only when its project file asks
/// (`[render] baked`, `[render] mirror`: the `baked` and `mirror` features, which `frost
/// export` turns on from those keys alone): the bake's reader is in `fixtures/bounce`'s player
/// and the mirror's in `fixtures/mirror`'s, neither in a plain 3D game's; and that player,
/// given a game that asks for either, refuses it as it loads, naming the key it does not know.
#[test]
fn baked_light_and_a_mirror_ship_only_with_a_game_that_asks_and_a_player_without_refuses() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_baked_mirror");
    let _ = std::fs::remove_dir_all(&folder);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let export = |name: &str| {
        let out = folder.join(name);
        let exported = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["export", "desktop"])
            .arg(fixtures.join(name).join("game.toml"))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        assert!(exported.status.success(), "{name}: {}", String::from_utf8_lossy(&exported.stderr));
        std::fs::read(out.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))).unwrap()
    };
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let (plain, baked, mirror) = (export("room"), export("bounce"), export("mirror"));
    assert!(
        has(&baked, "fn baked_light(") && !has(&baked, "fn mirrored("),
        "bounce's player: the bake alone"
    );
    assert!(
        has(&mirror, "fn mirrored(") && !has(&mirror, "fn baked_light("),
        "mirror's player: the mirror alone"
    );
    assert!(!has(&plain, "fn baked_light(") && !has(&plain, "fn mirrored("), "a plain 3D game's: neither");
    let player = folder.join("room").join(format!("room{}", std::env::consts::EXE_SUFFIX));
    for (game, key) in [("bounce", "baked"), ("mirror", "mirror")] {
        let played = Command::new(&player)
            .arg(fixtures.join(game).join("game.toml"))
            .args(["--picture-at", "1", "--out"])
            .arg(folder.join("never.png"))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&played.stderr);
        assert!(!played.status.success() && said.contains(key), "{game}: {said}");
    }
}
