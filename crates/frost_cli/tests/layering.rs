//! Layering is a test (DISCIPLINE 2 and 14): a crate may depend only on lower layers,
//! and the workspace holds at most sixteen crates.

use std::fs;
use std::path::Path;

const LAYERS: &[(&str, u8)] = &[
    ("frost_core", 0),
    ("frost_platform", 1),
    ("frost_profile", 1),
    ("frost_gfx", 2),
    ("frost_assets", 2),
    ("frost_scene", 2),
    ("frost_script", 2),
    ("frost_render", 3),
    ("frost_physics", 3),
    ("frost_audio", 3),
    ("frost_ui", 3),
    ("frost_anim", 3),
    ("frost_ui", 3),
    ("frost_remote", 4),
    ("frost_cli", 5),
    ("frost_player", 5),
    ("frost_editor", 5),
];

fn layer(name: &str) -> Option<u8> {
    LAYERS.iter().find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// The `frost_*` crates named in the `[dependencies]` table of a manifest.
fn engine_deps(manifest: &str) -> Vec<String> {
    let mut in_deps = false;
    let mut deps = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line == "[dependencies]" || line == "[build-dependencies]";
        } else if in_deps && line.starts_with("frost_") {
            let name = line.split(|c: char| c == '=' || c == '.' || c.is_whitespace()).next().unwrap();
            deps.push(name.to_owned());
        }
    }
    deps
}

#[test]
fn no_crate_depends_sideways_or_up() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut seen = 0;
    for entry in fs::read_dir(crates).unwrap().flatten() {
        let Ok(manifest) = fs::read_to_string(entry.path().join("Cargo.toml")) else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        seen += 1;
        let own = layer(&name).unwrap_or_else(|| {
            panic!("crate `{name}` is not in the layer table. Adding a crate needs a maintainer.")
        });
        for dep in engine_deps(&manifest) {
            let below = layer(&dep).unwrap_or_else(|| panic!("`{name}` depends on unknown crate `{dep}`"));
            assert!(
                below < own,
                "`{name}` (layer {own}) depends on `{dep}` (layer {below}). A crate may depend only on lower layers."
            );
        }
    }
    assert!(seen >= 2, "expected to find the workspace crates in {}", crates.display());
    assert!(seen <= 16, "{seen} crates; the cap is sixteen");
}

#[test]
fn the_dependency_scan_reads_only_dependency_tables() {
    let manifest = "[package]\nname = \"frost_render\"\n[dependencies]\nfrost_gfx = { path = \"../frost_gfx\" }\nfrost_core.workspace = true\nserde = \"1\"\n[dev-dependencies]\nfrost_physics = { path = \"x\" }\n";
    assert_eq!(engine_deps(manifest), ["frost_gfx", "frost_core"]);
}

/// Every `.rs` file under a folder, with its text.
fn sources(folder: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let name = path.to_string_lossy().replace('\\', "/");
            let name = name.rsplit_once("/crates/").map_or(name.clone(), |(_, inside)| inside.to_owned());
            found.push((name, fs::read_to_string(&path).unwrap()));
        }
    }
}

fn all_sources() -> Vec<(String, String)> {
    let mut found = Vec::new();
    sources(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(), &mut found);
    assert!(found.len() > 20, "expected to find the workspace's sources");
    found
}

/// The files a maintainer allowed `unsafe` in: the web's foreign function boundary in
/// the platform crate, and Android's there (the `android_main` the system calls, which its
/// macro writes into the player, the system's log and properties), and an iPhone's there
/// (the messages to UIKit's feedback generators, for haptics), the calls into the WebGPU C file in the graphics crate, the calls
/// into Box2D's C and into Jolt's C++ (built only with its `3d` feature) in the physics
/// crate, the calls into the C file that holds stb_truetype in the render crate, the calls
/// into the C file that holds stb_vorbis in the audio crate, and, in the script crate,
/// the calls into Luau's debugging interface (built only with its `debug` feature, which
/// no shipped game has), the step budget's interrupt callback (every build: the binding's
/// own interrupt wrapper cost a loop turn 40 % of its time), and the calls into the .NET runtime that runs a C# script (built
/// only with its `dotnet` feature, which is off unless a build asks for it). And the web
/// player's exports under their names from before `player_…` (`web/old.rs`, left out of a
/// `neutral` build), which pass the page's pointers on as the new ones do. And, in the assets
/// crate, the calls into the C++ file that holds Basis Universal's transcoder, which reads a
/// game's KTX2 pictures (built only with the `basis` feature). And, in the script crate, the
/// door to a game's C# that Fusion compiled to machine code (`fusion_native.rs`, built only
/// with the `fusion-native` feature): it opens the game's own library and makes one call,
/// with one buffer that safe code owns. And, in the physics crate, the calls into the C++
/// file that holds Recast and Detour, which bake and search a 3D game's navigation mesh
/// (`recast.rs`, built only with the `nav3d` feature), allowed on 6 Dec 2026.
/// And, in the graphics crate, the pictures `frame.show` shares with an editor on macOS
/// (`iosurface.rs`, built only with the `shared` feature, which a player never has),
/// allowed on 7 Dec 2026; it is also the one file outside the platform crate
/// that asks which system it is built for (scripts/verify's `banned`).
const UNSAFE_FILES: [&str; 16] = [
    "frost_assets/src/basis.rs",
    "frost_audio/src/vorbis.rs",
    "frost_gfx/src/browser.rs",
    "frost_gfx/src/iosurface.rs",
    "frost_physics/src/ffi.rs",
    "frost_physics/src/jolt.rs",
    "frost_physics/src/recast.rs",
    "frost_platform/src/android.rs",
    "frost_platform/src/ios.rs",
    "frost_platform/src/web.rs",
    "frost_platform/src/web/old.rs",
    "frost_render/src/ttf.rs",
    "frost_script/src/budget.rs",
    "frost_script/src/debug.rs",
    "frost_script/src/dotnet.rs",
    "frost_script/src/fusion_native.rs",
];

#[test]
fn unsafe_code_is_in_the_files_that_were_allowed_it_and_nowhere_else() {
    // Put together so that this file does not contain what it looks for: the keyword
    // in each place the language allows it, the attribute that exports a symbol, and
    // the attribute that switches the lint off.
    // The attributes that put a name or a section of the program's own choosing into
    // what is linked are found by their names, however they are written (bare, or as
    // the 2024 edition wraps them, in the keyword and brackets). And a block of foreign
    // declarations is one with or without the keyword before it.
    let keyword = ["un", "safe"].concat();
    let marks: Vec<String> = [" {", "{", " fn ", " extern ", " impl ", " trait ", "("]
        .iter()
        .map(|after| format!("{keyword}{after}"))
        .chain([format!("allow({keyword}_code)")])
        .chain(
            ["no_|mangle", "export_|name", "link_|section", "link_|name", "extern \"C\" |{", "extern |{"]
                .map(|mark| mark.replace('|', "")),
        )
        .collect();
    let uses = |text: &str| marks.iter().any(|mark| text.contains(mark));
    let mut with: Vec<_> =
        all_sources().into_iter().filter(|(_, text)| uses(text)).map(|(name, _)| name).collect();
    with.sort();
    assert_eq!(with, UNSAFE_FILES, "files that contain unsafe code");
}

#[test]
fn only_the_crates_with_unsafe_files_loosen_the_lint_and_nothing_else_in_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workspace = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    // The tables as `[lints.rust]` and `[lints.clippy]`, which is how a crate that
    // cannot inherit writes them.
    let table = |manifest: &str, prefix: &str| {
        let mut lines = Vec::new();
        let mut inside = false;
        for line in manifest.lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line.starts_with(prefix);
                if inside {
                    lines.push(line.replacen(prefix, "[lints", 1));
                }
            } else if inside && !line.is_empty() && !line.starts_with('#') {
                lines.push(line.to_owned());
            }
        }
        lines.join("\n")
    };
    let inherited = table(&workspace, "[workspace.lints");
    assert!(inherited.contains("unsafe_code = \"forbid\""), "{inherited}");
    let loosened = inherited.replace("unsafe_code = \"forbid\"", "unsafe_code = \"deny\"");

    let mut seen = 0;
    for entry in fs::read_dir(root.join("crates")).unwrap().flatten() {
        let Ok(manifest) = fs::read_to_string(entry.path().join("Cargo.toml")) else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        seen += 1;
        match UNSAFE_FILES.iter().any(|file| file.starts_with(&format!("{name}/"))) {
            true => assert_eq!(
                table(&manifest, "[lints"),
                loosened,
                "{name}: the workspace's lints, with unsafe_code denied"
            ),
            false => assert_eq!(
                table(&manifest, "[lints"),
                "[lints]\nworkspace = true",
                "{name} inherits the lints"
            ),
        }
    }
    assert!(seen >= 10);
}

#[test]
fn code_that_differs_by_operating_system_is_in_the_platform_crate() {
    // Build scripts read the target from the environment, not from a `cfg`, and the
    // graphics crate's must: its WebGPU backend exists for one target only.
    let word = ["target", "_os"].concat();
    let mut outside: Vec<_> = all_sources()
        .into_iter()
        .filter(|(name, text)| !name.starts_with("frost_platform/") && text.contains(&word))
        .map(|(name, _)| name)
        .collect();
    outside.sort();
    // The one exception, the maintainers' of 7 Dec 2026 (DISCIPLINE.md): the pictures
    // `frame.show` shares are macOS's IOSurfaces, with the graphics crate's texture on each.
    assert_eq!(
        outside,
        ["frost_gfx/src/iosurface.rs"],
        "files outside frost_platform that ask which system this is"
    );
}

/// The crates a world is worked out in, or what bends and hangs from it: with one input
/// they give one world on every machine and in a page.
const WORLDLY: [&str; 8] = [
    "frost_core",
    "frost_assets",
    "frost_scene",
    "frost_script",
    "frost_physics",
    "frost_ui",
    "frost_anim",
    "frost_remote",
];

/// What `f32` and `f64` ask of the machine's own C library, which rounds the last digit as it
/// likes. Not here: `sqrt`, `floor`, `mul_add` and `%`, which every machine rounds the one
/// right way, and `powi`, which multiplies.
const MACHINES_OWN: [&str; 25] = [
    "hypot", "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "powf",
    "cbrt",
];

/// The lines of `text` before its tests that call one of [`MACHINES_OWN`]: `x.sin()` or
/// `f64::sin`. Not Luau's `math.sin` in a script's text, which is `libm`'s, nor a log's `log(Log::`.
fn asks_the_machine(text: &str) -> Vec<(usize, &str)> {
    let calls = |line: &str| {
        MACHINES_OWN.iter().any(|name| {
            let method = format!(".{name}(");
            let on_a_number = |(at, _): (usize, &str)| {
                !line[..at].ends_with("math") && !line[at + method.len()..].starts_with("Log::")
            };
            let named = |of: &str| {
                let path = format!("{of}::{name}");
                line.match_indices(&path).any(|(at, _)| {
                    !line[at + path.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_')
                })
            };
            line.match_indices(&method).any(on_a_number) || named("f32") || named("f64")
        })
    };
    let code = text.split("\nmod tests {").next().unwrap_or_default();
    let lines = code.lines().enumerate().map(|(at, line)| (at + 1, line.trim()));
    lines.filter(|(_, line)| !line.starts_with("//") && calls(line)).collect()
}

#[test]
fn a_world_is_worked_out_with_no_maths_of_the_machine_s_own() {
    let found = "let a = x.hypot(y);\n// x.sin()\nlet b = v.map(f64::exp);\nf(math.sin(1))\nx.cosine()\n\
        #[cfg(test)]\nmod tests {\nx.sin()";
    assert_eq!(asks_the_machine(found), [(1, "let a = x.hypot(y);"), (3, "let b = v.map(f64::exp);")]);

    let worldly = |name: &str| {
        WORLDLY.iter().any(|of| name.starts_with(&format!("{of}/src/"))) && !name.ends_with("tests.rs")
    };
    let mut asking = Vec::new();
    for (name, text) in all_sources().iter().filter(|(name, _)| worldly(name) && !name.contains("/tests/")) {
        asking.extend(asks_the_machine(text).iter().map(|(at, line)| format!("{name}:{at}: {line}")));
    }
    assert!(
        asking.is_empty(),
        "a machine's own maths rounds the last digit its own way, so a world differs natively and in \
         a page. Use `frost_core::math`, or a square root of a sum for `hypot`:\n{}",
        asking.join("\n")
    );
}

#[test]
fn a_path_is_turned_into_text_in_one_place() {
    // A path printed with `display` has the system's separator: a message, a protocol
    // reply and a test then read differently on Windows. `frost_platform::slashed` is the
    // one way a path becomes text that is reported.
    let word = [".disp", "lay()"].concat();
    let mut direct: Vec<_> = all_sources()
        .into_iter()
        .filter(|(name, text)| name.contains("/src/") && text.contains(&word))
        .map(|(name, _)| name)
        .collect();
    direct.sort();
    assert_eq!(direct, [] as [&str; 0], "files that print a path without `slashed`");
}

#[test]
fn the_player_links_no_tools() {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let tree = std::process::Command::new(cargo)
        .args(["tree", "--offline", "-p", "frost_player", "-e", "normal", "--prefix", "none"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap();
    assert!(tree.status.success(), "{}", String::from_utf8_lossy(&tree.stderr));
    let tree = String::from_utf8(tree.stdout).unwrap();
    let crates: Vec<&str> = tree.lines().filter_map(|line| line.split(' ').next()).collect();
    assert!(crates.contains(&"frost_remote") && crates.contains(&"frost_script"), "{tree}");
    for tool in ["png", "serde_json", "frost_cli", "flate2"] {
        assert!(!crates.contains(&tool), "the player links {tool}:\n{tree}");
    }
}

/// The JPEG reader is built with none of its features: with `x86` or `neon` it compiles
/// processor-specific paths (with `unsafe`, and chosen at run time whatever the decoder's
/// options say), and a picture must be the same bytes on every machine and in a page.
/// So no manifest but frost_assets' names the crate, it names it with no feature, and the
/// resolved graph of the whole workspace turns none on.
#[test]
fn the_jpeg_reader_is_built_with_no_features_and_named_by_one_crate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut naming = Vec::new();
    for entry in fs::read_dir(root.join("crates")).unwrap().flatten() {
        let manifest = fs::read_to_string(entry.path().join("Cargo.toml")).unwrap_or_default();
        naming.extend(
            manifest
                .lines()
                .filter(|line| line.starts_with("zune"))
                .map(|line| format!("{}: {line}", entry.file_name().to_string_lossy())),
        );
    }
    assert_eq!(
        naming,
        ["frost_assets: zune-jpeg = { version = \"0.5.15\", default-features = false, optional = true }"]
    );
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let tree = std::process::Command::new(cargo)
        .args(["tree", "--offline", "--workspace", "-e", "features", "-i", "zune-jpeg", "--prefix", "none"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(tree.status.success(), "{}", String::from_utf8_lossy(&tree.stderr));
    let tree = String::from_utf8(tree.stdout).unwrap();
    assert!(tree.starts_with("zune-jpeg v0.5.15"), "{tree}");
    assert!(!tree.contains("zune-jpeg feature"), "a feature of zune-jpeg is on:\n{tree}");
}

/// The frames `profile.frames` sums up are kept by `frost_profile::end_frame` and by
/// nothing else, so a program that never calls it holds no history. The player has no
/// protocol to read one: it must not call it, and nor may what it is made of, but for
/// `--measure` (`frost_player/src/measure.rs`), which a person asks for on its command
/// line and which says the history it keeps.
#[test]
fn only_the_tools_end_a_profiled_frame() {
    let mut ending: Vec<String> = all_sources()
        .into_iter()
        .filter(|(name, text)| {
            // A unit-test file of a tool (`*_tests.rs`) is test code like `tests/`.
            !name.contains("/tests/")
                && !name.ends_with("_tests.rs")
                && text.contains("frost_profile::end_frame()")
        })
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with("frost_profile/"))
        .collect();
    ending.sort();
    // `server.rs` and a copy's thread (`copies/live.rs`) are in the player's own crate
    // graph only with the `protocol` feature, which `the_player_links_no_tools` shows it
    // is built without. The simulation and sky benchmarks are separate example
    // binaries, never part of the player; like `frost bench` (and `frost profile`, a
    // tool as it is), they clear profiling outside their timers.
    assert_eq!(
        ending,
        [
            "frost_cli/src/bench.rs",
            "frost_cli/src/dev.rs",
            "frost_cli/src/profile.rs",
            "frost_player/src/measure.rs",
            "frost_remote/examples/csharp_interop.rs",
            "frost_remote/examples/fusion_bench.rs",
            "frost_remote/src/copies/live.rs",
            "frost_remote/src/server.rs",
            "frost_render/examples/sky_bench.rs"
        ]
    );
    let lib =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_remote/src/lib.rs")).unwrap();
    assert!(lib.contains("#[cfg(feature = \"protocol\")]\nmod server;"));
    assert!(lib.contains("#[cfg(feature = \"protocol\")]\nmod copies;"));

    // The same of the steps `profile.steps` reads: one place begins a profiled step,
    // and only in a build with the protocol.
    let beginning: Vec<(String, String)> = all_sources()
        .into_iter()
        .filter(|(name, text)| !name.contains("/tests/") && text.contains("frost_profile::begin_step("))
        .filter(|(name, _)| !name.starts_with("frost_profile/"))
        .collect();
    let names: Vec<&str> = beginning.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["frost_remote/src/game.rs"]);
    let guarded = "#[cfg(feature = \"protocol\")]\n        frost_profile::begin_step(";
    assert!(beginning[0].1.contains(guarded), "a shipped game would keep a minute of timings");
}

/// `android_main` is found by its name: `frost_platform`'s macro writes it taking the
/// `AndroidApp` of winit's `android-activity`, and that crate calls it with its own. Two
/// versions in the build would be two types under one name and no compile error, so the
/// lock file has one.
#[test]
fn the_build_has_one_android_activity() {
    let lock = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock")).unwrap();
    assert_eq!(lock.matches("name = \"android-activity\"\n").count(), 1);
}
