//! The physics crate's own programs built for the web and run by Node: the same
//! WebAssembly a browser runs, with no page. Each prints what it came to, and the web
//! build has to print what the native build prints.
//!
//! But for the last, which needs Node alone, these tests run only when asked for, with
//! `FROST_WEB_TESTS=1`, as the browser tests in `web.rs` do: they need `emcc` on `PATH` and
//! the `wasm32-unknown-emscripten` Rust target. Node is the SDK's own (`EMSDK_NODE`, which
//! its environment sets) or the one on `PATH`. Without the variable each test prints
//! `SKIPPED` and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether the web tests were asked for. Prints the line a skipped test ends on.
fn web_allowed(test: &str) -> bool {
    let allowed = std::env::var_os("FROST_WEB_TESTS").is_some_and(|value| value == "1");
    if !allowed {
        println!("SKIPPED {test}: it needs the Emscripten SDK; set FROST_WEB_TESTS=1 to run it");
    }
    allowed
}

/// Builds an example of `frost_physics` with `features`, natively (`None`) or for a target,
/// and gives the folder it is in. Kept from run to run, as the players' build folders
/// are: cargo knows what is stale.
fn example(name: &str, features: &str, target: Option<&str>) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("web_node").join(target.unwrap_or("native"));
    let mut cargo = Command::new("cargo");
    cargo.current_dir(&root).args(["build", "-q", "-p", "frost_physics", "--example", name]);
    if !features.is_empty() {
        cargo.args(["--features", features]);
    }
    cargo.arg("--target-dir").arg(&folder).args(target.iter().flat_map(|target| ["--target", target]));
    let built = cargo.output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    target.map_or(folder.clone(), |target| folder.join(target)).join("debug/examples")
}

/// What a program printed; it must end well.
fn said(mut program: Command) -> String {
    let ran = program.output().expect("the program starts");
    let (out, err) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    assert!(ran.status.success(), "it failed, or a step differed after a restore: {out}{err}");
    out.into_owned()
}

/// What the example prints natively and built for the web, in that order.
fn natively_and_on_the_web(name: &str, features: &str) -> (String, String) {
    let native = said(Command::new(example(name, features, None).join(name)));
    let mut node = Command::new(std::env::var_os("EMSDK_NODE").unwrap_or_else(|| "node".into()));
    node.arg(example(name, features, Some("wasm32-unknown-emscripten")).join(format!("{name}.js")));
    (native, said(node))
}

/// A snapshot holds Box2D's image of itself, the bytes of its structures as the
/// compiler laid them out, which is another layout for the web (4-byte pointers). The
/// `kept` example of `frost_physics` keeps a falling pile and a sleeping one, plays on,
/// puts each back and plays again; it stops with status 1 when a step differs, and
/// prints every step's checksum folded into a line. Built for the web, it has to put back
/// exactly, and print the lines the native build prints.
#[test]
fn a_simulation_kept_and_put_back_goes_on_the_same_in_the_web_build_as_natively() {
    if !web_allowed("a_simulation_kept_and_put_back_goes_on_the_same_in_the_web_build_as_natively") {
        return;
    }
    let (native, web) = natively_and_on_the_web("kept", "");
    assert!(
        native.starts_with("awake: kept at step 120, ") && native.contains("\nasleep: kept at step "),
        "{native}"
    );
    assert!(native.contains(" with 0 bodies awake, "), "the pile slept before it was kept: {native}");
    assert_eq!(web, native, "the web build and the native build, step for step");
}

/// Jolt is built with its cross-platform determinism on (`frost_physics/build.rs`). The
/// `fall` example drops 640 boxes of three sizes, each turned, into a pit in 3D and
/// prints every step's world checksum of 600 folded into a line: the web build has to
/// print the native build's line, so the two agree on every step of a pile that tumbles,
/// stacks and goes to sleep.
#[test]
fn boxes_falling_in_3d_land_the_same_in_the_web_build_as_natively() {
    if !web_allowed("boxes_falling_in_3d_land_the_same_in_the_web_build_as_natively") {
        return;
    }
    let (native, web) = natively_and_on_the_web("fall", "3d");
    assert!(native.starts_with("fall: 640 boxes, 600 steps come to "), "{native}");
    assert_eq!(web, native, "the web build and the native build, step for step");
}

/// Recast and Detour are built so that a navigation mesh and a path are the same bits on
/// every machine (`frost_physics/build.rs`, `src/recast.cpp`). The `mesh` example bakes a
/// level of slopes, stairs, ledges and storeys, asks for 320 paths and prints one line:
/// a sum of every byte of the mesh, of each stage of its bake, and of every path. The
/// web build has to print the native build's line. With `FROST_X64_TESTS=1` on an Apple
/// arm64 machine with Rosetta and the `x86_64-apple-darwin` Rust target, so has a build
/// for x86-64.
#[test]
fn a_navigation_mesh_and_its_paths_are_the_same_in_the_web_build_and_on_x64_as_natively() {
    if !web_allowed("a_navigation_mesh_and_its_paths_are_the_same_in_the_web_build_and_on_x64_as_natively") {
        return;
    }
    let (native, web) = natively_and_on_the_web("mesh", "nav3d");
    assert!(
        native.starts_with("mesh: ") && native.contains(" tiles, ") && native.lines().count() == 1,
        "{native}"
    );
    assert_eq!(web, native, "the web build and the native build, byte for byte");
    if std::env::var_os("FROST_X64_TESTS").is_some_and(|value| value == "1") {
        let x64 = said(Command::new(example("mesh", "nav3d", Some("x86_64-apple-darwin")).join("mesh")));
        assert_eq!(x64, native, "the x86-64 build and the native build, byte for byte");
    } else {
        println!("SKIPPED the x86-64 build: set FROST_X64_TESTS=1 to run it under Rosetta");
    }
}

/// A mesh collider and convex hulls are made by Jolt from corners Rust hands it, and the
/// questions a script asks of them (a box, a ball and a capsule moved and placed, a line)
/// are answered by Jolt too, all with its cross-platform determinism. The `quarry` example
/// drops 108 rocks (hulls, turned, scaled and some mirrored) into a bowl (a mesh), asks
/// every fifth step, and prints every step's checksum and every answer folded into a line.
/// Built for the web, and for x86-64 when asked, it has to print what the native build
/// prints.
#[test]
fn rocks_in_a_mesh_bowl_and_the_questions_asked_of_them_are_the_same_in_the_web_build_and_on_x64_as_natively()
{
    let test = "rocks_in_a_mesh_bowl_and_the_questions_asked_of_them_are_the_same_in_the_web_build_and_on_x64_as_natively";
    if !web_allowed(test) {
        return;
    }
    let (native, web) = natively_and_on_the_web("quarry", "3d");
    assert!(
        native.starts_with("quarry: 108 rocks, 480 steps come to ") && native.lines().count() == 1,
        "{native}"
    );
    assert_eq!(web, native, "the web build and the native build, byte for byte");
    if std::env::var_os("FROST_X64_TESTS").is_some_and(|value| value == "1") {
        let x64 = said(Command::new(example("quarry", "3d", Some("x86_64-apple-darwin")).join("quarry")));
        assert_eq!(x64, native, "the x86-64 build and the native build, byte for byte");
    } else {
        println!("SKIPPED the x86-64 build: set FROST_X64_TESTS=1 to run it under Rosetta");
    }
}

/// The order of a page's download, with nothing exported: Node runs the page's own scripts
/// against a made-up line (`tests/page/loading.mjs`, whose top says how). The first scene's
/// files, the player and its script are asked for at once, a file that can wait only after
/// the player's last byte, and a line that is slow or lost ends in a game or in the page's
/// own words. It needs Node alone, so it runs wherever that is on `PATH`.
#[test]
fn a_page_fetches_its_player_and_first_files_at_once_and_a_later_file_after_them() {
    use frost_platform::{web_page, Loader, Sizes, WebPage};
    use std::io::Write;
    let program = std::env::var_os("EMSDK_NODE").unwrap_or_else(|| "node".into());
    if Command::new(&program).arg("--version").output().is_err() {
        println!("SKIPPED: there is no Node on PATH");
        return;
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("page");
    let gzipped = |bytes: &[u8]| {
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(bytes).and_then(|()| packed.finish()).unwrap()
    };
    let write = |name: &str, bytes: &[u8]| -> u64 {
        std::fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
        std::fs::write(folder.join(name), bytes).unwrap();
        bytes.len() as u64
    };
    // Bytes gzip cannot make smaller, so that a pack comes in as many chunks as it has.
    let noise =
        |count: u32| (1..=count).map(|at| (at.wrapping_mul(2_654_435_761) >> 13) as u8).collect::<Vec<u8>>();
    let pack = |files: &[(&str, u32)]| {
        let files: Vec<_> = files.iter().map(|(name, size)| (name.to_string(), noise(*size))).collect();
        gzipped(&frost_assets::pack::write_plain(&files))
    };
    // The game's pack in two pieces, a pack of two files that can wait, and a player's file
    // that gzip makes smaller.
    let first = pack(&[("game.toml", 200)]);
    let (one, two) = first.split_at(150);
    let program_bytes = [0; 1000];
    let mut rest = write("game/game.pack", one) + write("game/game.2.pack", two);
    write("game/later.1.pack", &pack(&[("art/far #3.png", 90), ("far.wav", 240)]));
    write("game/art/far #3.png", &noise(90));
    rest += write("gl/frost_player.js", &noise(100));
    let program_size = write("gl/frost_player.wasm", &program_bytes);
    let sizes = Sizes {
        program: program_size,
        gzipped: write("gl/frost_player.wasm.gz", &gzipped(&program_bytes)),
        rest,
    };
    let (files, cut) = (["game.pack".to_owned()], [("game.pack".to_owned(), 2)]);
    let page = WebPage {
        title: "Test",
        project: "game.pack",
        files: &files,
        cut: &cut,
        frame: (320, 180),
        loader: Some(Loader { title: None, accent: 0xd3e5ee, own: None, still: false }),
        sizes: [sizes; 2],
        ..WebPage::default()
    };
    let later = [("later.1.pack".to_owned(), 2)];
    write("plain.html", web_page(&page).as_bytes());
    write("later.html", web_page(&WebPage { later: &later, ..page.clone() }).as_bytes());
    // The same game written loose, its picture under a name an address escapes.
    write("game/game.toml", &noise(200));
    let (files, later) = (["game.toml".to_owned()], [("art/far #3.png".to_owned(), 1)]);
    let loose = WebPage { project: "game.toml", files: &files, cut: &[], later: &later, ..page };
    write("loose.html", web_page(&loose).as_bytes());
    let mut node = Command::new(program);
    node.arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/page/loading.mjs")).arg(folder);
    print!("{}", said(node));
}
