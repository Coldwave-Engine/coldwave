//! A `frost` with a `players` folder beside it exports by copying: no checkout, no
//! `cargo`, no Emscripten SDK. The players here are stand-ins, a few bytes each: what
//! is tested is which files an export takes and when it refuses to.

use std::env::consts::EXE_SUFFIX as EXE;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;

// Each draws 3D (`3d`), as every player of a download does (scripts/release, PARTS).
const DESKTOP: &str = "wgpu,render,3d,script,physics,audio,ogg,anim,ui,fonts,pads,specks";
const GPU: &str = "webgpu,render,3d,script,physics,webaudio,ogg,anim,ui,fonts,specks";
const GL: &str = "wgpu,render,3d,script,physics,webaudio,ogg,anim,ui,fonts,specks";
// The players for a 3D game with physics: the same parts, with 3D physics in place of 2D.
const DESKTOP3D: &str = "wgpu,render,3d,script,physics3d,audio,ogg,anim,ui,fonts,pads,specks";
const GPU3D: &str = "webgpu,render,3d,script,physics3d,webaudio,ogg,anim,ui,fonts,specks";
const GL3D: &str = "wgpu,render,3d,script,physics3d,webaudio,ogg,anim,ui,fonts,specks";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The source number of the `frost` under test, as `frost --version` prints it.
fn source() -> String {
    let said = Command::new(env!("CARGO_BIN_EXE_frost")).arg("--version").output().unwrap();
    let said = text(&said.stdout);
    // `frost 0.0.1 r59 (commit X, source NUMBER)`, then ` +csharp` and the like.
    let number = said.split("source ").nth(1).unwrap().split(')').next().unwrap();
    assert!(number.len() == 16 && said.starts_with("frost "), "{said}");
    number.to_owned()
}

/// A folder as a download unpacks: a copy of `frost` and `players/` beside it, with the
/// stamp `stamp`. Returns the folder.
fn download(name: &str, stamp: &str) -> PathBuf {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("players").join(name);
    let _ = fs::remove_dir_all(&home);
    for kind in ["desktop", "gpu", "gl", "desktop3d", "gpu3d", "gl3d"] {
        fs::create_dir_all(home.join("players").join(kind)).unwrap();
    }
    fs::copy(env!("CARGO_BIN_EXE_frost"), home.join("frost")).unwrap();
    fs::write(home.join("players/source.txt"), stamp).unwrap();
    fs::write(home.join(format!("players/desktop/frost_player{EXE}")), "the desktop player").unwrap();
    fs::write(home.join(format!("players/desktop3d/frost_player{EXE}")), "the desktop3d player").unwrap();
    for kind in ["gpu", "gl", "gpu3d", "gl3d"] {
        fs::write(home.join("players").join(kind).join("frost_player.js"), format!("// {kind}")).unwrap();
        fs::write(home.join("players").join(kind).join("frost_player.wasm"), format!("wasm {kind}")).unwrap();
    }
    home
}

/// A file of the game an export wrote into `out`, by its name under `game/`: read from the
/// sealed pack there (the default), or from the file itself when the export wrote it loose.
fn shipped(out: &Path, name: &str) -> Option<Vec<u8>> {
    match frost_remote::Pack::open(&out.join("game/game.pack")) {
        Ok(pack) => pack.read(name).ok(),
        Err(_) => fs::read(out.join("game").join(name)).ok(),
    }
}

/// Runs the downloaded `frost` with a `PATH` that holds nothing: no `cargo`, no `emcc`,
/// no `git`. Its build folder is an empty one of its own: in the checkout's, a player
/// another test built from this source is kept (`tests/net_export.rs` builds Pong's),
/// and an export that needs a build would copy that one and build nothing.
fn export(home: &Path, target: &str, game: &Path, more: &[&str]) -> (Output, PathBuf) {
    let out = home.join(format!("out-{target}"));
    let _ = fs::remove_dir_all(&out);
    let done = Command::new(home.join("frost"))
        .env("PATH", home.join("nothing"))
        .env("CARGO_TARGET_DIR", home.join("target"))
        .args(["export", target, "--verbose"])
        .arg(game)
        .arg("--out")
        .arg(&out)
        .args(more)
        .output()
        .unwrap();
    (done, out)
}

#[test]
fn players_beside_frost_are_copied_and_nothing_is_built() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("copied", &stamp);

    let (done, out) = export(&home, "desktop", &fixture("pong"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    // The player is named by the project's `title`, "Pong": `pong` finds it only on a
    // disk that takes both cases for one name, as a Mac's does and Linux's does not.
    assert_eq!(fs::read_to_string(out.join(format!("Pong{EXE}"))).unwrap(), "the desktop player");
    assert!(shipped(&out, "game.toml").is_some());
    let said = text(&done.stderr);
    assert!(said.contains("using the desktop player that came with frost"), "{said}");
    assert!(!said.contains("building"), "{said}");

    let (done, out) = export(&home, "web", &fixture("physics"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu");
    assert_eq!(fs::read_to_string(out.join("gl/frost_player.js")).unwrap(), "// gl");
    assert!(out.join("index.html").is_file() && out.join("game").is_dir());
    assert!(text(&done.stdout).contains("gl/frost_player.wasm"), "the sizes are printed as ever");
    // Then what the game's own files cost, as `frost check --costs` says it.
    let said = text(&done.stdout);
    assert!(said.contains("\nthe game's files are ") && said.contains(" largest with gzip:\n"), "{said}");
    // What the release scripts read of `--verbose` (scripts/release, scripts/site_facts,
    // scripts/release_*.py): held here, so a release cannot lose them unseen.
    let told = text(&done.stderr);
    for kind in ["gpu", "gl"] {
        let line = told
            .lines()
            .find(|line| line.starts_with(&format!("using the {kind} player")))
            .unwrap_or_default();
        assert!(line.contains(": nothing is built (") && line.contains(", with "), "{kind}: {told}");
    }
    assert!(
        said.contains("a browser with WebGPU downloads ")
            && said.contains("a browser without it (WebGL2) downloads "),
        "{said}"
    );
    assert!(said.lines().any(|line| line.contains(" downloads ") && line.ends_with(" with gzip:")), "{said}");
    let (desktop, _) = export(&home, "desktop", &fixture("pong"), &[]);
    let listed = text(&desktop.stdout);
    assert!(
        listed.lines().any(|line| line.starts_with("the folder is ") && line.ends_with(" bytes:")),
        "{listed}"
    );
    // Without `--verbose` (as `export` here always asks), the export is one line: what
    // was made, where and what a browser downloads; the players taken are not told.
    let quiet = out.with_file_name("out-quiet");
    let done = Command::new(home.join("frost"))
        .env("PATH", home.join("nothing"))
        .env("CARGO_TARGET_DIR", home.join("target"))
        .args(["export", "web"])
        .arg(fixture("physics"))
        .arg("--out")
        .arg(&quiet)
        .output()
        .unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stdout);
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(
        said.contains(" to ")
            && said.contains(": a web page a browser downloads in ")
            && said.contains(" where it has no WebGPU)"),
        "{said}"
    );
    let told = text(&done.stderr);
    assert!(
        !told.contains("using the ") && told.ends_with(&format!("next: frost play {}\n", slashed(&quiet))),
        "{told}"
    );

    // `--slim` asks for a build, and a build needs the source: here it is where this
    // `frost` was built, but nothing to build with is on PATH.
    let (done, _) = export(&home, "desktop", &fixture("pong"), &["--slim"]);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("E0512") && said.contains("cargo did not start"), "{said}");
}

#[test]
fn an_export_with_players_beside_frost_lists_the_libraries_the_release_listed_for_them() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("licensed", &stamp);
    // What `scripts/release` leaves: each library's texts in `licences/`, and beside each
    // player the names of the ones in it.
    for (library, said, file, text) in [
        (
            "toml-1.2.2",
            "toml 1.2.2\nlicence: MIT OR Apache-2.0\nsource: https://example.org/toml\n",
            "LICENSE-MIT",
            "MIT, by toml",
        ),
        (
            "wgpu-30.0.2",
            "wgpu 30.0.2\nlicence: MIT OR Apache-2.0\nsource: https://example.org/wgpu\n",
            "LICENSE.MIT",
            "MIT, by wgpu",
        ),
        (
            "cpal-0.18.2",
            "cpal 0.18.2\nlicence: Apache-2.0\nsource: https://example.org/cpal\n",
            "LICENSE",
            "Apache, the text",
        ),
        ("box2d-in-frost_physics", "Box2D\n", "LICENSE", "MIT, by Erin Catto"),
        ("serde_json-1.0.0", "serde_json 1.0.0\nlicence: MIT\n", "LICENSE-MIT", "in frost and in no player"),
    ] {
        let folder = home.join("licences").join(library);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("licence.txt"), said).unwrap();
        fs::write(folder.join(file), text).unwrap();
    }
    let list = |kind: &str, libraries: &str| {
        fs::write(home.join("players").join(kind).join("licences.txt"), libraries)
    };
    list("desktop", "box2d-in-frost_physics\ncpal-0.18.2\ntoml-1.2.2\nwgpu-30.0.2\n").unwrap();
    list("gpu", "box2d-in-frost_physics\ntoml-1.2.2\n").unwrap();

    // The desktop: the file beside the game, with what the player has and nothing else.
    let (done, out) = export(&home, "desktop", &fixture("pong"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = fs::read_to_string(out.join("licences.txt")).unwrap();
    assert!(
        said.contains("\n5 libraries\n\nBox2D\n  texts: 3 (LICENSE)\n\nThe Rust standard library\n"),
        "{said}"
    );
    // The engine's own licence and NOTICE first, as the game ships its player.
    assert!(said.contains("======== text 1 ========\n\nColdwave License\n"), "{said}");
    assert!(said.contains("MIT, by wgpu") && said.contains("Apache, the text"), "{said}");
    assert!(!said.contains("serde_json") && !said.contains("in no player"), "{said}");
    assert!(text(&done.stdout).contains("\n  licences.txt "), "{}", text(&done.stdout));

    // The web, where one of the two players came with no list: no file, and it is said,
    // since a list of one player would read as the list of both.
    let (done, out) = export(&home, "web", &fixture("physics"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(!out.join("licences.txt").exists());
    let warned = text(&done.stderr);
    assert!(
        warned.contains("warning: the gl player in ")
            && warned.contains("came with no list of its libraries"),
        "{warned}"
    );
    // With both: one file beside the page, a library of one player marked, and nothing
    // more for a browser to download.
    list("gl", "box2d-in-frost_physics\ntoml-1.2.2\nwgpu-30.0.2\n").unwrap();
    let (done, out) = export(&home, "web", &fixture("physics"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = fs::read_to_string(out.join("licences.txt")).unwrap();
    assert!(
        said.contains("\n7 libraries\n") && said.contains("This export has 2 players (gpu, gl)"),
        "{said}"
    );
    assert!(said.contains("\nwgpu 30.0.2\n  licence: MIT OR Apache-2.0\n  source: https://example.org/wgpu\n  in: gl only\n"), "{said}");
    assert!(
        !said.contains("cpal")
            && !said.contains(
                "toml 1.2.2\n  licence: MIT OR Apache-2.0\n  source: https://example.org/toml\n  in:"
            ),
        "{said}"
    );
    assert!(
        text(&done.stderr).contains("licences.txt: the licences of the 7 libraries in the two players"),
        "{}",
        text(&done.stderr)
    );
    assert!(!text(&done.stdout).contains("licences.txt"), "no browser downloads it: {}", text(&done.stdout));
    assert!(!fs::read_to_string(out.join("index.html")).unwrap().contains("licences.txt"));
}

#[test]
fn players_of_another_source_are_refused_and_taken_when_told_to() {
    let home = download("skew", &format!("0123456789abcdef\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n"));
    let (done, out) = export(&home, "desktop", &fixture("pong"), &[]);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("E0517: the players in "), "{said}");
    assert!(said.contains("0123456789abcdef") && said.contains(&source()), "both numbers: {said}");
    assert!(!out.exists(), "a refused export writes nothing");

    let (done, out) = export(&home, "desktop", &fixture("pong"), &["--any-engine"]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(text(&done.stderr).contains("warning: E0517"), "it still says so");
    assert!(out.join(format!("Pong{EXE}")).is_file());
}

#[test]
fn the_player_with_the_fewest_parts_that_has_what_the_game_uses_is_taken() {
    // A download with lighter players beside those with every part: one with no script
    // host, one with Luau and fewer parts than every one.
    let stamp = format!(
        "{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\ndesktop-lite wgpu,render\ngpu-lite webgpu,render\ngl-lite wgpu,render\ndesktop-luau wgpu,render,script,anim,specks\ngpu-luau webgpu,render,script,anim,physics\ngl-luau wgpu,render,script,anim,physics\n",
        source()
    );
    let home = download("lighter", &stamp);
    for kind in ["desktop-lite", "desktop-luau"] {
        fs::create_dir_all(home.join("players").join(kind)).unwrap();
        let player = home.join(format!("players/{kind}/frost_player{EXE}"));
        fs::write(player, format!("the {kind} player")).unwrap();
    }
    for kind in ["gpu-lite", "gl-lite", "gpu-luau", "gl-luau"] {
        fs::create_dir_all(home.join("players").join(kind)).unwrap();
        fs::write(home.join("players").join(kind).join("frost_player.js"), format!("// {kind}")).unwrap();
        fs::write(home.join("players").join(kind).join("frost_player.wasm"), format!("wasm {kind}")).unwrap();
    }
    // The empty game uses only drawing: the player with no script host.
    let (done, out) = export(&home, "desktop", &fixture("empty").with_file_name("scene.toml"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("empty{EXE}"))).unwrap(), "the desktop-lite player");
    let said = text(&done.stderr);
    assert!(said.contains("using the desktop player that came with frost"), "{said}");
    assert!(said.contains("(desktop-lite, with wgpu,render: the fewest parts of those that have what the game uses, wgpu,render)"), "{said}");
    // A game with a script and animation: the lighter player with Luau.
    let (done, out) = export(&home, "desktop", &fixture("2d"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("2d{EXE}"))).unwrap(), "the desktop-luau player");
    let (done, out) = export(&home, "web", &fixture("physics"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu-luau");
    assert_eq!(fs::read_to_string(out.join("gl/frost_player.js")).unwrap(), "// gl-luau");
    // A game with sound is in no lighter player: the one with every part.
    let (done, out) = export(&home, "desktop", &fixture("pong"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("Pong{EXE}"))).unwrap(), "the desktop player");
    let said = text(&done.stderr);
    assert!(said.contains("(desktop, with "), "{said}");
}

#[test]
fn a_player_without_a_part_the_game_uses_is_refused_by_name() {
    let stamp = format!("{}\ndesktop wgpu,render,script,anim,specks\ngpu {GPU}\n", source());
    let home = download("lacking", &stamp);
    let (done, _) = export(&home, "desktop", &fixture("physics"), &[]);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(
        said.contains(
            "E0518: this game uses 2D physics, and the desktop player that came with frost does not have it"
        ),
        "what is missing, in plain words first: {said}"
    );
    assert!(said.contains("it was built without physics"), "{said}");
    // The web has two players, and one of them is not listed at all.
    let (done, _) = export(&home, "web", &fixture("pong"), &[]);
    let said = text(&done.stderr);
    assert!(said.contains("E0518: there is no gl player in ") && said.contains("source.txt"), "{said}");
}

#[test]
fn a_3d_game_with_physics_is_exported_with_the_3d_players_and_refused_by_players_without_3d_physics() {
    let stamp = format!(
        "{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\ndesktop3d {DESKTOP3D}\ngpu3d {GPU3D}\ngl3d {GL3D}\n",
        source()
    );
    let home = download("3d", &stamp);
    // The car: a 3D game (`space = "3d"`) with a [physics] table.
    let (done, out) = export(&home, "web", &fixture("wheels"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu3d");
    assert_eq!(fs::read_to_string(out.join("gl/frost_player.js")).unwrap(), "// gl3d");
    let said = text(&done.stderr);
    assert!(said.contains("using the gpu player for 3D physics that came with frost"), "{said}");
    let (done, out) = export(&home, "desktop", &fixture("wheels"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("wheels{EXE}"))).unwrap(), "the desktop3d player");
    // A 2D game, and a 3D game with no physics, keep the players they had.
    let (done, out) = export(&home, "web", &fixture("physics"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu");
    let (done, out) = export(&home, "desktop", &fixture("placed"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("placed{EXE}"))).unwrap(), "the desktop player");

    // The players of r191, which have 2D physics only: the car is refused, by what it uses.
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("2d-only", &stamp);
    for target in ["web", "desktop"] {
        let (done, out) = export(&home, target, &fixture("wheels"), &[]);
        assert!(!done.status.success() && !out.exists(), "{}", text(&done.stderr));
        let said = text(&done.stderr);
        let kind = if target == "web" { "gpu" } else { "desktop" };
        assert!(
            said.contains(&format!(
                "E0518: this game uses 3D physics, and the {kind} player that came with frost does not have it"
            )),
            "{said}"
        );
        assert!(said.contains("it was built without physics3d"), "{said}");
    }
}

/// Stand-in players with the reader of KTX2 pictures, as their own download holds them:
/// the folder `players-ktx2` under `at`, each player with the list of its libraries.
fn ktx2_players(at: &Path) -> PathBuf {
    let folder = at.join("players-ktx2");
    let stamp =
        format!("{}\ndesktop-ktx2 {DESKTOP},basis\ngpu-ktx2 {GPU},basis\ngl-ktx2 {GL},basis\n", source());
    for kind in ["desktop", "gpu", "gl"] {
        let player = folder.join(format!("{kind}-ktx2"));
        fs::create_dir_all(&player).unwrap();
        fs::write(player.join(format!("frost_player{EXE}")), format!("the {kind}-ktx2 player")).unwrap();
        fs::write(player.join("frost_player.js"), format!("// {kind}-ktx2")).unwrap();
        fs::write(player.join("frost_player.wasm"), format!("wasm {kind}-ktx2")).unwrap();
        fs::write(player.join("licences.txt"), "basis-in-frost_assets\ntoml-1.2.2\n").unwrap();
    }
    fs::write(folder.join("source.txt"), stamp).unwrap();
    folder
}

/// A stand-in download whose players have no reader of KTX2 pictures, with the licences
/// of both sets, and beside it (in `served`) the archive of those that have, which
/// `players/ktx2.txt` names with its sum. Returns the download and `served`.
fn download_without_ktx2(name: &str) -> (PathBuf, PathBuf) {
    let home = download(name, &format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source()));
    for (library, said, text) in [
        ("toml-1.2.2", "toml 1.2.2\nlicence: MIT\n", "MIT, by toml"),
        ("basis-in-frost_assets", "Basis Universal and Zstandard\n", "Apache, by Binomial"),
    ] {
        let folder = home.join("licences").join(library);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("licence.txt"), said).unwrap();
        fs::write(folder.join("LICENSE"), text).unwrap();
    }
    for kind in ["desktop", "gpu", "gl"] {
        fs::write(home.join("players").join(kind).join("licences.txt"), "toml-1.2.2\n").unwrap();
    }
    let served = home.join("served");
    ktx2_players(&served);
    let archive = "coldwave-players-ktx2.tar.gz";
    let packed = Command::new("tar").current_dir(&served).args(["-czf", archive, "players-ktx2"]).status();
    assert!(packed.unwrap().success());
    fs::remove_dir_all(served.join("players-ktx2")).unwrap();
    let sum = frost_assets::sha256::sha256(&fs::read(served.join(archive)).unwrap());
    // As a release is packed today: the name and the sum, and no address.
    let pin = format!("{archive}\n{}\n", sum.trim_start_matches("sha256:"));
    fs::write(home.join("players/ktx2.txt"), pin).unwrap();
    (home, served)
}

/// [`export`], with a cache of the download's own and `tar` on `PATH` (and no `cargo`),
/// told where the players with the reader are served from.
fn export_fetching(home: &Path, target: &str, game: &Path, more: &[&str], from: &Path) -> (Output, PathBuf) {
    let out = home.join(format!("out-{target}"));
    let _ = fs::remove_dir_all(&out);
    let done = Command::new(home.join("frost"))
        .env("PATH", "/usr/bin:/bin")
        .env("CARGO_TARGET_DIR", home.join("target"))
        .env("FROST_CACHE", home.join("cache"))
        .env("FROST_KTX2_PLAYERS_FROM", from)
        .args(["export", target, "--verbose"])
        .arg(game)
        .arg("--out")
        .arg(&out)
        .args(more)
        .output()
        .unwrap();
    (done, out)
}

#[test]
fn a_game_with_ktx2_pictures_is_told_of_the_players_that_read_them_and_fetches_them_once_when_asked() {
    let packed = fixture("packed");
    let (home, served) = download_without_ktx2("ktx2-fetch");

    // Not here, and nowhere named to fetch from: the two ways that work, asked or not.
    let (done, out) = export(&home, "desktop", &packed, &[]);
    assert!(!done.status.success() && !out.exists());
    let said = text(&done.stderr);
    assert!(
        said.contains("E0554: this game shows KTX2 pictures, and the players that read them are a download of their own, coldwave-players-ktx2.tar.gz, which is not here, and this build names no place to fetch it from. Unpack it beside `frost`; or set FROST_KTX2_PLAYERS_FROM to a folder or an address that holds it and export again with `--fetch`"),
        "{said}"
    );
    assert!(
        said.contains("`use = \"plain\"` under `[pictures]`")
            && said.trim_end().ends_with("Nothing was fetched.")
    );
    let (done, out) = export(&home, "desktop", &packed, &["--fetch"]);
    assert!(!done.status.success() && !out.exists());
    let said = text(&done.stderr);
    assert!(
        said.contains("E0554: the players that read KTX2 pictures (coldwave-players-ktx2.tar.gz) were not fetched: this build names no place to fetch it from, and FROST_KTX2_PLAYERS_FROM names none. Get the file and unpack it beside `frost`; or set FROST_KTX2_PLAYERS_FROM"),
        "{said}"
    );

    // A place named, and not asked for: one error with the command, the other way, and no fetch.
    let (done, out) = export_fetching(&home, "desktop", &packed, &[], &served);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(
        said.contains("E0554: this game shows KTX2 pictures, and the players that read them are a download of their own, coldwave-players-ktx2.tar.gz, which is not here. Export again with `--fetch` to get it once from "),
        "{said}"
    );
    assert!(
        said.contains("or unpack it beside `frost`") && said.contains("`use = \"plain\"` under `[pictures]`")
    );
    assert!(said.trim_end().ends_with("Nothing was fetched.") && !home.join("cache/players-ktx2").exists());
    assert!(!out.exists(), "a refused export writes nothing");

    // Asked for: fetched from the folder into the cache, and the export is of those players.
    let (done, out) = export_fetching(&home, "desktop", &packed, &["--fetch"], &served);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stderr);
    assert!(
        said.contains("fetched coldwave-players-ktx2.tar.gz (") && said.contains("into frost's cache"),
        "{said}"
    );
    assert!(said.contains("using the desktop player for KTX2 pictures that came with frost"), "{said}");
    assert!(said.contains("nothing is built"), "{said}");
    assert_eq!(fs::read_to_string(out.join(format!("packed{EXE}"))).unwrap(), "the desktop-ktx2 player");
    assert!(shipped(&out, "art/crate.ktx2").is_some());
    let licences = fs::read_to_string(out.join("licences.txt")).unwrap();
    assert!(
        licences.contains("Basis Universal and Zstandard") && licences.contains("Apache, by Binomial"),
        "{licences}"
    );
    let said = text(&done.stdout);
    assert!(
        said.contains("\npictures: 2 of 2 pictures in blocks (KTX2): 10,976 bytes of graphics memory, 43,688 with plain pictures\n"),
        "{said}"
    );

    // Every later export finds them in the cache: nothing is fetched, though the folder
    // they came from is gone and nothing was asked.
    fs::remove_dir_all(&served).unwrap();
    let (done, out) = export_fetching(&home, "web", &packed.with_file_name("sprite.toml"), &[], &served);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(!text(&done.stderr).contains("fetched"), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu-ktx2");
    assert_eq!(fs::read_to_string(out.join("gl/frost_player.js")).unwrap(), "// gl-ktx2");
    // A sprite's `.ktx2` picture is held as its blocks (CHANGES.md: 2D pictures in blocks).
    let said = text(&done.stdout);
    assert!(
        said.contains("\npictures: 1 of 1 picture in blocks (KTX2): 4,096 bytes of graphics memory, 16,384 with plain pictures\n"),
        "{said}"
    );

    // A file that is not the one the download names is not taken, and it says so.
    let (other, served) = download_without_ktx2("ktx2-other");
    let pin = fs::read_to_string(other.join("players/ktx2.txt")).unwrap();
    let sum = pin.lines().nth(1).unwrap();
    fs::write(other.join("players/ktx2.txt"), pin.replace(sum, &"0".repeat(64))).unwrap();
    let (done, _) = export_fetching(&other, "desktop", &packed, &["--fetch"], &served);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("E0554: the players that read KTX2 pictures (coldwave-players-ktx2.tar.gz) were not fetched from "), "{said}");
    assert!(
        said.contains("is not the one this frost was released with")
            && said.contains("FROST_KTX2_PLAYERS_FROM"),
        "{said}"
    );
    assert!(!other.join("cache/players-ktx2").join(source()).exists(), "nothing of it is kept");
    // A release that names an address says it, where the person names no other.
    let pin = fs::read_to_string(other.join("players/ktx2.txt")).unwrap();
    fs::write(other.join("players/ktx2.txt"), format!("{pin}https://example.invalid/releases\n")).unwrap();
    let (done, _) = export(&other, "desktop", &packed, &[]);
    let said = text(&done.stderr);
    assert!(
        said.contains("`--fetch` to get it once from https://example.invalid/releases into frost's cache"),
        "{said}"
    );
}

#[test]
fn players_for_ktx2_pictures_unpacked_beside_frost_are_taken_and_a_game_that_asks_for_plain_ones_needs_none()
{
    let packed = fixture("packed");
    let plain = packed.with_file_name("plain.toml");
    let ktx2_in = |folder: &Path| {
        let mut found = Vec::new();
        let mut folders = vec![folder.to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.path()) {
                match entry.is_dir() {
                    true => folders.push(entry),
                    false if fs::read(&entry).unwrap().windows(7).any(|bytes| bytes == b"\xabKTX 20") => {
                        found.push(entry)
                    }
                    false => {}
                }
            }
        }
        found
    };

    // The same box asking for plain pictures, from a download with no players for KTX2
    // anywhere: the players every other game takes, the PNG, and nothing of KTX2 in what
    // is exported. With `PATH` empty and nowhere to fetch from.
    let (home, served) = download_without_ktx2("ktx2-plain");
    fs::remove_dir_all(&served).unwrap();
    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &plain, &[]);
        assert!(done.status.success(), "{}", text(&done.stderr));
        let said = text(&done.stderr);
        assert!(said.contains("nothing is built") && !said.contains("KTX2"), "{target}: {said}");
        let player = match target {
            "desktop" => fs::read_to_string(out.join(format!("packed{EXE}"))).unwrap(),
            _ => fs::read_to_string(out.join("gl/frost_player.wasm")).unwrap(),
        };
        assert_eq!(player, if target == "desktop" { "the desktop player" } else { "wasm gl" });
        assert!(shipped(&out, "art/crate.png").is_some() && shipped(&out, "art/both.gltf.vmsh").is_some());
        assert_eq!(ktx2_in(&out), Vec::<PathBuf>::new(), "{target}");
        let licences = fs::read_to_string(out.join("licences.txt")).unwrap();
        assert!(!licences.contains("Basis Universal"), "{target}: no reader, no licence of it: {licences}");
        assert!(
            text(&done.stdout).contains("\npictures: 1, none in blocks: 16,384 bytes of graphics memory\n")
        );
        // A pack names the project file `game.toml` on every target.
        let project = String::from_utf8(shipped(&out, "game.toml").unwrap()).unwrap();
        assert!(project.contains("use = \"plain\""));
    }

    // The players for KTX2 unpacked beside `frost`: taken, with nothing fetched or built.
    ktx2_players(&home);
    let (done, out) = export(&home, "web", &packed, &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    let said = text(&done.stderr);
    assert!(
        said.contains("using the gl player for KTX2 pictures that came with frost, in ")
            && !said.contains("fetched"),
        "{said}"
    );
    assert!(said.contains("/players-ktx2: nothing is built"), "{said}");
    assert_eq!(fs::read_to_string(out.join("gpu/frost_player.wasm")).unwrap(), "wasm gpu-ktx2");
    assert!(fs::read_to_string(out.join("licences.txt")).unwrap().contains("Basis Universal and Zstandard"));
    // And still the plain players for the game that asks for plain pictures.
    let (done, out) = export(&home, "desktop", &plain, &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert_eq!(fs::read_to_string(out.join(format!("packed{EXE}"))).unwrap(), "the desktop player");

    // A download from before any of this (no `ktx2.txt`): what the game uses, and both ways on.
    let old = download("ktx2-old", &format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source()));
    let (done, _) = export(&old, "desktop", &packed, &[]);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("E0518: this game uses KTX2 pictures, and the desktop player"), "{said}");
    assert!(
        said.contains("Download `frost` again") && said.contains("`use = \"plain\"` under `[pictures]`"),
        "{said}"
    );
}

#[test]
fn templates_beside_frost_are_the_ones_frost_new_copies() {
    let home = download("templates", "");
    // One template, and not one the checkout has: what is listed is what is beside.
    let template = home.join("templates/only-here");
    fs::create_dir_all(template.join("stills")).unwrap();
    fs::write(template.join("template.toml"), "about = \"A game found beside frost\"\n").unwrap();
    fs::write(template.join("game.toml"), "scene = \"scene.toml\"\n").unwrap();
    fs::write(template.join("scene.toml"), "").unwrap();
    fs::write(template.join("stills/shot.png"), "left by a bot").unwrap();
    let new = |name: &str, template: &str| {
        let folder = home.join(name);
        let done = Command::new(home.join("frost"))
            .env("PATH", home.join("nothing"))
            .arg("new")
            .arg(&folder)
            .args(["--template", template])
            .output()
            .unwrap();
        (done, folder)
    };
    let (done, game) = new("mine", "only-here");
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(game.join("game.toml").is_file() && game.join("scene.toml").is_file());
    assert!(!game.join("template.toml").exists() && !game.join("stills").exists());

    let (done, game) = new("other", "pong");
    assert!(!done.status.success() && !game.exists());
    let said = text(&done.stderr);
    assert!(said.contains("E0515: there is no template `pong`"), "{said}");
    assert!(said.contains("only-here   A game found beside frost"), "{said}");
    assert!(!said.contains("platformer"), "the checkout's are not mixed in: {said}");
    let list = |home: &Path| Command::new(home.join("frost")).args(["new", "--list"]).output().unwrap();
    let listed = list(&home);
    assert_eq!(
        (listed.status.code(), text(&listed.stdout)),
        (Some(0), "only-here\tA game found beside frost\n".to_owned())
    );

    // A `templates` folder with none in it lists nothing, and says where they belong.
    fs::remove_dir_all(&template).unwrap();
    let listed = list(&home);
    let said = text(&listed.stderr);
    assert_eq!((listed.status.code(), listed.stdout.is_empty()), (Some(2), true), "{said}");
    assert!(said.starts_with("frost new: E0519: no templates were found in "), "{said}");
    // And what to do about a `frost` copied away from its folder: a link, which it follows.
    assert!(
        said.contains("a `frost` copied out of its download's folder finds neither")
            && said.contains("ln -s "),
        "{said}"
    );
    let (done, game) = new("third", "only-here");
    assert!(text(&done.stderr).starts_with("frost new: E0519: ") && !game.exists(), "{}", text(&done.stderr));
}

#[test]
fn export_writes_credits_from_source_notes_and_warns_of_a_file_with_no_licence() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("credits", &stamp);
    // Pong, with two of its sounds kept from services (one with a licence, one with only
    // the service's terms saved) and one brought in with neither.
    let game = home.join("pong");
    fs::create_dir_all(game.join("sounds")).unwrap();
    let pong = fixture("pong");
    let from = pong.parent().unwrap();
    for name in ["game.toml", "court.toml", "pong.luau"] {
        fs::copy(from.join(name), game.join(name)).unwrap();
    }
    for sound in fs::read_dir(from.join("sounds")).unwrap().flatten() {
        fs::copy(sound.path(), game.join("sounds").join(sound.file_name())).unwrap();
    }
    let note = "service = \"sfx\"\nmodel = \"blip-2\"\nthrough = \"mcp\"\nasked = \"a paddle hit\"\nlicence = \"CC0-1.0\"\n";
    fs::write(game.join("sounds/hit.wav.from.toml"), note).unwrap();
    let note = "service = \"sfx\"\nasked = \"a crowd that cheers\"\n";
    fs::write(game.join("sounds/win.wav.from.toml"), note).unwrap();
    fs::write(game.join("sounds/win.wav.terms.txt"), "Yours to use in games.").unwrap();
    fs::write(game.join("sounds/wall.wav.from.toml"), "by = \"brought\"\nfrom = \"a jam's pack\"\n").unwrap();

    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &game.join("game.toml"), &[]);
        assert!(done.status.success(), "the export goes on: {}", text(&done.stderr));
        let said = text(&done.stderr);
        assert!(said.contains("frost export: warning: W1410 sounds/wall.wav: its note says it was brought from \"a jam's pack\", and names no licence and no terms are saved beside it."), "{said}");
        assert!(!said.contains("W1410 sounds/hit.wav") && !said.contains("W1410 sounds/win.wav"), "{said}");
        let credits = fs::read_to_string(out.join("credits.txt")).unwrap();
        assert!(credits.contains("sounds/hit.wav\n  made with sfx, model blip-2, through MCP\n  asked: \"a paddle hit\"\n  licence: CC0-1.0\n"), "{credits}");
        assert!(credits.contains("sounds/win.wav\n  made with sfx\n  asked: \"a crowd that cheers\"\n  terms: sounds/win.wav.terms.txt (no licence named)\n"), "{credits}");
        assert!(
            credits.contains("sounds/wall.wav\n  brought from \"a jam's pack\"; no licence given\n"),
            "{credits}"
        );
        assert!(!credits.contains("point.wav"), "a file with no note is not credited: {credits}");
        // The notes and the terms stay out of the game itself: it loads neither.
        assert!(
            shipped(&out, "sounds/hit.wav.from.toml").is_none()
                && shipped(&out, "sounds/win.wav.terms.txt").is_none()
                && !out.join("game/sounds/hit.wav.from.toml").exists()
        );
    }

    // `[export] credits = "full"`: each note and the terms go along, beside their files,
    // and are still no part of what a browser downloads.
    let project = fs::read_to_string(game.join("game.toml")).unwrap();
    fs::write(game.join("game.toml"), project + "\n[export]\ncredits = \"full\"\n").unwrap();
    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &game.join("game.toml"), &[]);
        assert!(done.status.success(), "{}", text(&done.stderr));
        for kept in ["hit.wav.from.toml", "win.wav.from.toml", "win.wav.terms.txt", "wall.wav.from.toml"] {
            let copied = fs::read(out.join("game/sounds").join(kept)).unwrap();
            assert_eq!(copied, fs::read(game.join("sounds").join(kept)).unwrap(), "{kept} as it is");
        }
        assert!(out.join("credits.txt").is_file());
        let said = text(&done.stdout);
        match target {
            // The desktop export lists every file it wrote.
            "desktop" => assert!(said.contains("game/sounds/win.wav.terms.txt"), "{said}"),
            _ => assert!(!said.contains(".from.toml") && !said.contains(".terms.txt"), "{said}"),
        }
    }
}

#[test]
fn an_export_ships_each_model_cooked_and_not_the_model() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("models", &stamp);
    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &fixture("room"), &[]);
        assert!(done.status.success(), "{}", text(&done.stderr));
        for model in ["room", "crate", "pillar"] {
            assert!(
                shipped(&out, &format!("art/{model}.gltf")).is_none(),
                "no model file: a player cannot read glTF"
            );
            let cooked = shipped(&out, &format!("art/{model}.gltf.vmsh")).unwrap();
            let model = frost_assets::Model::from_bytes(&cooked).unwrap();
            assert!(!model.meshes.is_empty());
        }
        if target == "web" {
            // In the pack the page fetches.
            let page = fs::read_to_string(out.join("index.html")).unwrap();
            assert!(
                page.contains("game.pack") && !page.contains("art/crate.gltf"),
                "the page fetches the pack"
            );
        }
    }
}

#[test]
fn an_export_ships_a_model_only_the_models_list_names_cooked() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("listed", &stamp);
    // A 3D game with no Mesh in its scene: the crate is in the project file's list, for a
    // script to spawn.
    let game = home.join("listed");
    fs::create_dir_all(game.join("art")).unwrap();
    let room = fixture("room");
    fs::copy(room.parent().unwrap().join("art/crate.gltf"), game.join("art/crate.gltf")).unwrap();
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n";
    fs::write(game.join("game.toml"), project).unwrap();
    fs::write(game.join("s.toml"), "[camera]\nTransform = { z = 3 }\nCamera = {}\n").unwrap();
    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &game.join("game.toml"), &[]);
        assert!(done.status.success(), "{}", text(&done.stderr));
        assert!(shipped(&out, "art/crate.gltf").is_none());
        let cooked = shipped(&out, "art/crate.gltf.vmsh").unwrap();
        assert!(!frost_assets::Model::from_bytes(&cooked).unwrap().meshes.is_empty());
    }
}

#[test]
fn an_export_ships_each_atlas_cooked_and_not_its_pictures() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("atlases", &stamp);
    for target in ["desktop", "web"] {
        let (done, out) = export(&home, target, &fixture("atlas"), &[]);
        assert!(done.status.success(), "{}", text(&done.stderr));
        for atlas in ["hero", "coins"] {
            assert!(shipped(&out, &format!("art/{atlas}.atlas.toml")).is_none(), "no atlas file");
            let cooked = shipped(&out, &format!("art/{atlas}.atlas.toml.vatl")).unwrap();
            assert!(!frost_assets::Atlas::from_bytes(&cooked).unwrap().frames.is_empty());
        }
        assert!(shipped(&out, "art/hero/run_0.png").is_none(), "a packed picture goes only inside its atlas");
        assert!(shipped(&out, "art/hero/run_2.png").is_some(), "one a sprite names alone goes too");
    }
}

/// A .glb of one triangle whose material shows, as its base colour, a picture `width` by 2
/// inside the file.
fn signboard(width: u32) -> Vec<u8> {
    let mut picture = Vec::new();
    let mut encoder = png::Encoder::new(&mut picture, width, 2);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200, 120, 40, 255].repeat(width as usize * 2))
        .unwrap();
    let mut bin: Vec<u8> = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let at = bin.len();
    bin.extend(&picture);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let json = format!(
        r#"{{"asset": {{"version": "2.0"}}, "buffers": [{{"byteLength": {total}}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}, {{"buffer": 0, "byteOffset": 36, "byteLength": 24}}, {{"buffer": 0, "byteOffset": {at}, "byteLength": {length}}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}}, {{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"}}],
        "images": [{{"bufferView": 2, "mimeType": "image/png"}}], "textures": [{{"source": 0}}],
        "materials": [{{"pbrMetallicRoughness": {{"baseColorTexture": {{"index": 0}}}}}}],
        "meshes": [{{"name": "sign", "primitives": [{{"attributes": {{"POSITION": 0, "TEXCOORD_0": 1}}, "material": 0}}]}}]}}"#,
        total = bin.len(),
        length = picture.len()
    );
    let mut text = json.into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let mut file = b"glTF".to_vec();
    for word in [2, (12 + 8 + text.len() + 8 + bin.len()) as u32, text.len() as u32, 0x4e4f_534a] {
        file.extend(word.to_le_bytes());
    }
    file.extend(text);
    file.extend((bin.len() as u32).to_le_bytes());
    file.extend(0x004e_4942u32.to_le_bytes());
    file.extend(bin);
    file
}

#[test]
fn a_web_export_says_which_pictures_it_cooks_smaller() {
    let stamp = format!("{}\ndesktop {DESKTOP}\ngpu {GPU}\ngl {GL}\n", source());
    let home = download("web-cap", &stamp);
    let game = home.join("sign");
    fs::create_dir_all(game.join("art")).unwrap();
    fs::write(game.join("game.toml"), "space = \"3d\"\nscene = \"s.toml\"\n").unwrap();
    fs::write(game.join("s.toml"), "[camera]\nTransform = { z = 3 }\nCamera = {}\n[sign]\nTransform = {}\nMesh = { file = \"art/sign.glb\" }\n").unwrap();
    fs::write(game.join("art/sign.glb"), signboard(2100)).unwrap();
    let (done, out) = export(&home, "web", &game.join("game.toml"), &[]);
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(
        text(&done.stderr).contains("frost export: warning: W0455 art/sign.glb: its picture 0 is 2100 by 2 pixels: drawn at 1050 by 1 on the web"),
        "{}",
        text(&done.stderr)
    );
    let cooked = shipped(&out, "art/sign.glb.vmsh").unwrap();
    let shipped = frost_assets::Model::from_bytes(&cooked).unwrap();
    let picture = frost_assets::Texture::from_bytes(&shipped.images[0].cooked).unwrap();
    assert_eq!((picture.width, picture.height), (1050, 1), "halved until it fits");
    let (desktop, _) = export(&home, "desktop", &game.join("game.toml"), &[]);
    assert!(!text(&desktop.stderr).contains("W0455"), "a desktop export draws it whole");
}

/// A page does not compile a game's WGSL with no device before its first picture, as a
/// game loaded natively does (`E0456`): the export does, so a material that does not
/// compile is refused at its file and line before any player is copied or built.
#[test]
fn a_web_export_refuses_a_material_that_does_not_compile_at_its_file_and_line() {
    let stamp = format!("{}\ndesktop {DESKTOP3D}\ngpu {GPU3D}\ngl {GL3D}\n", source());
    let home = download("material", &stamp);
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            match entry.path().is_dir() {
                true => copy(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    let game = home.join("bend");
    copy(fixture("bend").parent().unwrap(), &game);
    let sea = fs::read_to_string(game.join("sea.wgsl")).unwrap();
    assert!(sea.contains("let band"), "the fixture is as this test knows it");
    fs::write(game.join("sea.wgsl"), sea.replacen("let band", "let band = ;\n    let bnd", 1)).unwrap();
    let (done, out) = export(&home, "web", &game.join("game.toml"), &[]);
    assert!(!done.status.success());
    let said = text(&done.stderr);
    assert!(said.contains("E0456") && said.contains("sea.wgsl line 4: expected expression"), "{said}");
    assert!(!out.join("gl").exists(), "no player was copied");
}

/// `scripts/site_facts --ven PATH` finds the program by a relative path too, though its
/// measures run it from folders of their own: here a stand-in that prints nothing and writes
/// the one recording the hero's sums are read from, named from the folder it is run in.
#[cfg(unix)] // The stand-ins are shell scripts.
#[test]
fn site_facts_takes_its_program_by_a_relative_path() {
    let here = Path::new(env!("CARGO_TARGET_TMPDIR")).join("site_facts");
    let _ = fs::remove_dir_all(&here);
    fs::create_dir_all(here.join("bin")).unwrap();
    let ven = here.join("bin/ven");
    let stand_in = "#!/bin/sh\nfor arg; do [ \"$last\" = --record ] && echo '{\"sync\":1,\"f\":720,\"checksum\":\"00\"}' > \"$arg\"; last=$arg; done\nexit 0\n";
    fs::write(&ven, stand_in).unwrap();
    Command::new("chmod").arg("+x").arg(&ven).status().unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/site_facts");
    let done = Command::new("python3")
        .args(["-I", "-B"])
        .arg(&script)
        .args(["--ven", "bin/ven", "--no-bench", "--out", "facts.json"])
        .current_dir(&here)
        .output()
        .unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(fs::read_to_string(here.join("facts.json")).unwrap().contains("\"story\""));

    // A C# frost whose web export says no sizes (no .NET web packages) is refused in words,
    // and nothing is written, with --keep too: the facts once lost the C# web sizes so.
    // Its stand-in makes the game `new` is asked for and says nothing else.
    fs::remove_file(here.join("facts.json")).unwrap();
    let sharp = here.join("bin/sharp");
    fs::write(
        &sharp,
        "#!/bin/sh\n[ \"$1\" = new ] && mkdir -p \"$2\" && echo 'scripts = []' > \"$2/game.toml\"\nexit 0\n",
    )
    .unwrap();
    Command::new("chmod").arg("+x").arg(&sharp).status().unwrap();
    let done = Command::new("python3")
        .args(["-I", "-B"])
        .arg(&script)
        .args([
            "--ven",
            "bin/ven",
            "--ven-csharp",
            "bin/sharp",
            "--no-bench",
            "--keep",
            "--out",
            "facts.json",
        ])
        .current_dir(&here)
        .output()
        .unwrap();
    let said = text(&done.stderr);
    assert!(!done.status.success(), "{said}");
    assert!(
        said.contains("C# web measurement is empty") && said.contains("FROST_CSHARP_WEB_PACKAGES"),
        "{said}"
    );
    assert!(!here.join("facts.json").exists(), "nothing written");
    fs::remove_dir_all(&here).unwrap();
}

/// `scripts/site_facts --stale` fails on facts that lack one a page under docs/ asks for,
/// whatever engine they were measured from: here the checked-in facts with no C# web sizes.
#[test]
fn site_facts_stale_fails_on_a_fact_a_page_asks_for_and_lacks() {
    let here = Path::new(env!("CARGO_TARGET_TMPDIR")).join("site_facts_stale");
    let _ = fs::remove_dir_all(&here);
    fs::create_dir_all(&here).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut facts: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("docs/site/facts.json")).unwrap()).unwrap();
    facts["csharp_web"] = serde_json::json!({});
    fs::write(here.join("facts.json"), facts.to_string()).unwrap();
    let done = Command::new("python3")
        .args(["-I", "-B"])
        .arg(root.join("scripts/site_facts"))
        .args(["--stale", "--out"])
        .arg(here.join("facts.json"))
        .output()
        .unwrap();
    let said = text(&done.stdout);
    assert!(!done.status.success(), "{said}");
    assert!(said.contains("docs/guide/status.md: csharp_web.webgpu.gzip"), "{said}");
    fs::remove_dir_all(&here).unwrap();
}
