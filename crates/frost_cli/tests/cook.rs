//! `frost cook`: every fixture cooks to the same bytes in two caches, and a second cook
//! into one cache cooks nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cook").join(name);
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Every blob in a cache folder, by its name, with its bytes: in its folders, not the
/// `importers` file beside them.
fn blobs(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut blobs = Vec::new();
    for shelf in fs::read_dir(folder).into_iter().flatten().flatten().filter(|shelf| shelf.path().is_dir()) {
        for blob in fs::read_dir(shelf.path()).unwrap().flatten() {
            blobs.push((blob.file_name().to_string_lossy().into_owned(), fs::read(blob.path()).unwrap()));
        }
    }
    blobs.sort();
    blobs
}

#[test]
fn every_fixture_cooks_to_the_same_bytes_in_two_caches_and_a_second_cook_cooks_nothing() {
    let (one, two) = (scratch("one"), scratch("two"));
    let mut games: Vec<PathBuf> =
        fs::read_dir(fixtures()).unwrap().flatten().map(|entry| entry.path().join("game.toml")).collect();
    games.retain(|game| game.is_file());
    games.sort();
    assert!(games.len() > 10, "{games:?}");
    for game in &games {
        let game = game.to_str().unwrap();
        for cache in [&one, &two] {
            let done = frost(&["cook", game, "--cache", cache.to_str().unwrap()]);
            assert!(done.status.success(), "{game}: {}", text(&done.stderr));
        }
        let again = frost(&["cook", game, "--cache", one.to_str().unwrap()]);
        let said = text(&again.stdout);
        assert!(said.lines().next().unwrap().contains(": 0 cooked, "), "{game}: {said}");
    }
    let (first, second) = (blobs(&one), blobs(&two));
    assert!(first.len() > 20, "the fixtures' pictures: {}", first.len());
    assert!(first == second, "two caches, the same keys and the same bytes");
}

#[test]
fn check_cooks_again_in_an_empty_cache_and_the_profile_is_part_of_the_key() {
    let cache = scratch("check");
    let game = fixtures().join("ballast/game.toml");
    let game = game.to_str().unwrap();
    let done = frost(&["cook", game, "--cache", cache.to_str().unwrap(), "--check"]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stdout);
    assert!(said.contains("cooked again in an empty cache: the same bytes for 7 of 7"), "{said}");
    assert!(said.contains("read as written: 12 sounds, 7 scripts and scenes"), "{said}");
    let web = frost(&["cook", game, "--cache", cache.to_str().unwrap(), "--profile", "web"]);
    assert!(text(&web.stdout).contains(": 7 cooked, 0 already in the cache"), "{}", text(&web.stdout));
}

#[test]
fn a_bad_command_line_or_nowhere_to_keep_the_cache_says_so() {
    let wrong = frost(&["cook", "a.toml", "--profile", "console"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(text(&wrong.stderr).contains("E0501: `--profile` is `desktop` or `web`."));
    let game = fixtures().join("ballast/game.toml");
    let homeless = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["cook", game.to_str().unwrap()])
        .env_remove("HOME")
        .env_remove("FROST_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("LOCALAPPDATA")
        .env_remove("USERPROFILE")
        .output()
        .unwrap();
    assert_eq!(homeless.status.code(), Some(2));
    assert!(text(&homeless.stderr).starts_with("frost cook: E0525: there is no folder to keep the cache in"));
}

#[test]
fn a_game_reads_its_pictures_through_the_cache_with_the_same_frames_and_checksums() {
    let folder = scratch("run");
    fs::create_dir_all(&folder).unwrap();
    let cache = folder.join("cache");
    let game = fixtures().join("platformer/game.toml");
    let run = |cache: &str, shot: &str| {
        let shot = folder.join(shot);
        let done = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args([
                "run",
                "--headless",
                "--steps",
                "600",
                "--shot",
                shot.to_str().unwrap(),
                game.to_str().unwrap(),
            ])
            .env("FROST_CACHE", cache)
            .output()
            .unwrap();
        let said = text(&done.stderr);
        if said.contains("E0201") {
            return None;
        }
        assert!(done.status.success(), "{said}");
        Some((text(&done.stdout), fs::read(&shot).unwrap()))
    };
    let stamps = |folder: &Path| {
        let mut stamps: Vec<_> = blobs(folder).into_iter().map(|(name, _)| name).collect();
        let shelves =
            fs::read_dir(folder).into_iter().flatten().flatten().filter(|shelf| shelf.path().is_dir());
        stamps.extend(shelves.flat_map(|shelf| {
            fs::read_dir(shelf.path())
                .unwrap()
                .flatten()
                .map(|blob| format!("{:?}", blob.metadata().unwrap().modified().unwrap()))
        }));
        stamps
    };
    let Some((decoded, decoded_shot)) = run("off", "off.png") else {
        eprintln!(
            "SKIPPED a_game_reads_its_pictures_through_the_cache: this machine has no graphics adapter"
        );
        return;
    };
    assert!(!cache.exists());
    let (cooked, cooked_shot) = run(cache.to_str().unwrap(), "first.png").unwrap();
    let kept = stamps(&cache);
    assert!(!kept.is_empty(), "the first load cooks the pictures into the cache");
    let (again, again_shot) = run(cache.to_str().unwrap(), "again.png").unwrap();
    assert_eq!(stamps(&cache), kept, "the second load cooks nothing: no blob is written again");
    assert_eq!((&cooked, &again), (&decoded, &decoded), "the same checksums");
    assert!(cooked_shot == decoded_shot && again_shot == decoded_shot, "the same frame, byte for byte");
}

#[test]
fn a_test_run_keeps_its_cache_in_the_build_folder_and_writes_nothing_where_the_system_keeps_caches() {
    // `.cargo/config.toml` names it for every `cargo test`, `cargo run` and `scripts/verify`
    // (`target/frost-cache`), unless the person running them named another.
    let chosen =
        std::env::var_os("FROST_CACHE").map(PathBuf::from).expect("cargo sets FROST_CACHE for tests");
    // The system's own folder, as an installed `frost` would use it: only looked at, never written.
    let env =
        |name: &str| (name != "FROST_CACHE").then(|| std::env::var_os(name).map(PathBuf::from)).flatten();
    let Some(system) = frost_assets::Cache::folder_for(std::env::consts::OS, env) else { return };
    assert_ne!(chosen, system, "a test run's cache is not the system's");
    let listing = |folder: &Path| {
        let mut names: Vec<String> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|shelf| fs::read_dir(shelf.path()).into_iter().flatten().flatten())
            .map(|blob| blob.path().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let before = (system.exists(), listing(&system));
    let game = fixtures().join("sprites/game.toml");
    let done = frost(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!((system.exists(), listing(&system)), before, "nothing was written into {}", system.display());
}

#[test]
fn one_file_cooks_alone_and_says_what_it_became() {
    let folder = scratch("single");
    fs::create_dir_all(&folder).unwrap();
    let cache = folder.join("cache");
    let cache = cache.to_str().unwrap();
    let picture = fixtures().join("ballast/art/hold.png");
    let done = frost(&["cook", picture.to_str().unwrap(), "--cache", cache]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(
        text(&done.stdout).contains("\n  a texture of 480 by 270 pixels, one level\n"),
        "{}",
        text(&done.stdout)
    );

    // A triangle, as the smallest .gltf with its buffer inside.
    let model = triangle([0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    let file = folder.join("sail.gltf");
    fs::write(&file, model).unwrap();
    let done = frost(&["cook", file.to_str().unwrap(), "--cache", cache]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stdout);
    assert!(
        said.contains("\n  sail 0: 3 vertices with normals; triangles by level 1; error 0.0000; 0 with no area left out\n"),
        "{said}"
    );
    let again = frost(&["cook", file.to_str().unwrap(), "--cache", cache]);
    assert!(text(&again.stdout).contains(", from the cache in "), "{}", text(&again.stdout));

    // Two corners at one place: the only triangle has no area, and the cook refuses it.
    let flat = folder.join("flat.gltf");
    fs::write(&flat, triangle([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0])).unwrap();
    let done = frost(&["cook", flat.to_str().unwrap(), "--cache", cache]);
    assert_eq!(done.status.code(), Some(2), "{}", text(&done.stdout));
    assert!(
        text(&done.stderr).contains("E0527: ")
            && text(&done.stderr).contains("every triangle of part 0 of mesh \"sail\" (1 of them)"),
        "{}",
        text(&done.stderr)
    );

    let broken = folder.join("broken.glb");
    fs::write(&broken, "{}").unwrap();
    let done = frost(&["cook", broken.to_str().unwrap(), "--cache", cache]);
    assert_eq!(done.status.code(), Some(2));
    assert!(
        text(&done.stderr).contains("E0526: ")
            && text(&done.stderr).contains("cannot be cooked: it is glTF version")
    );
}

/// The smallest .gltf with its buffer inside: one mesh, "sail", of the triangle `corners`.
fn triangle(corners: [f32; 9]) -> String {
    let mut bin = Vec::new();
    for value in corners {
        bin.extend(value.to_le_bytes());
    }
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut base64 = String::new();
    for three in bin.chunks(3) {
        let group =
            three.iter().enumerate().fold(0u32, |sum, (at, byte)| sum | u32::from(*byte) << (16 - 8 * at));
        for at in 0..4 {
            base64.push(if at <= three.len() {
                letters[(group >> (18 - 6 * at) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    format!(
        r#"{{"asset": {{"version": "2.0"}}, "buffers": [{{"byteLength": 36, "uri": "data:application/octet-stream;base64,{base64}"}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}], "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}}],
        "meshes": [{{"name": "sail", "primitives": [{{"attributes": {{"POSITION": 0}}}}]}}]}}"#
    )
}

#[test]
fn an_atlas_cooks_alone_and_check_says_what_its_patterns_matched() {
    let folder = scratch("atlas");
    let cache = folder.to_str().unwrap();
    let atlas = fixtures().join("atlas/art/hero.atlas.toml");
    let done = frost(&["cook", atlas.to_str().unwrap(), "--cache", cache]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stdout);
    assert!(said.contains("\n  an atlas of 5 frames on a page of "), "{said}");
    assert!(said.contains("\n  frame run_2: 12 by 16 at "), "{said}");
    let checked = frost(&["check", fixtures().join("atlas/game.toml").to_str().unwrap()]);
    assert!(checked.status.success(), "{}", text(&checked.stdout));
    let said = text(&checked.stdout);
    assert!(
        said.contains("hero.atlas.toml: \"hero/*.png\" matches 5: hero/idle.png, hero/run_0.png, hero/run_1.png, hero/run_2.png, hero/run_3.png\n"),
        "{said}"
    );
}

#[test]
fn a_shape_cooks_alone_says_what_it_became_and_is_drawn_from_four_sides_with_no_game() {
    let folder = scratch("shape");
    fs::create_dir_all(&folder).unwrap();
    let cache = folder.join("cache");
    let cache = cache.to_str().unwrap();
    let fox = fixtures().join("sculpt/art/fox.shape.toml");
    let stills = folder.join("fox.png");
    let done =
        frost(&["cook", fox.to_str().unwrap(), "--cache", cache, "--stills", stills.to_str().unwrap()]);
    let (said, error) = (text(&done.stdout), text(&done.stderr));
    for line in [
        "  fox.rig.toml: 3 clips from dog.gltf, fitted by these roles:\n",
        "\n  a shape of 20 parts: rump, barrel, chest, ",
        "\n  4,000 triangles of the 4,000 asked for, meshed at a detail of 0.008 m\n",
        "\n  bounds: -0.143 0.001 -0.770 to 0.143 ",
        "\n  bones: Rump, Chest, Neck, Head, Tail.01, Tail.02, HindLeg.01.L, HindLeg.01.R, ",
        "\n  sockets: mouth\n",
        "triangles by level 4,000 / 2,000 / 1,000;",
    ] {
        assert!(said.contains(line), "{line:?} is not in:\n{said}");
    }
    // The pictures need a graphics adapter; the cook does not.
    if error.contains("E0201") {
        println!("SKIPPED the stills: this machine has no graphics adapter");
    } else {
        assert!(done.status.success(), "{error}");
        assert!(said.contains("(2048 by 512: front, side, top, three-quarter, left to right)\n"), "{said}");
        let png = fs::read(&stills).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!((&png[16..20], &png[20..24]), (&2048u32.to_be_bytes()[..], &512u32.to_be_bytes()[..]));
    }

    // A shape that is wrong is refused with its code, its line and what to write.
    let wrong = folder.join("wrong.shape.toml");
    fs::write(&wrong, "[part.a]\nbox = [1, 1, 1]\ncolour = 0xff0000\n").unwrap();
    let done = frost(&["cook", wrong.to_str().unwrap(), "--cache", cache]);
    assert!(!done.status.success());
    let error = text(&done.stderr);
    assert!(
        error.contains("E0610") && error.contains("line 3") && error.contains("Did you mean `color`?"),
        "{error}"
    );
    // And stills are a model's.
    let picture = fixtures().join("ballast/art/hold.png");
    let done =
        frost(&["cook", picture.to_str().unwrap(), "--cache", cache, "--stills", stills.to_str().unwrap()]);
    assert!(text(&done.stderr).contains("`--stills` draws a model"), "{}", text(&done.stderr));
}
