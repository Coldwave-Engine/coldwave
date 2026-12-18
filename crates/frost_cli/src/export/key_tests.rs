use std::fs;

use super::*;

/// A checkout in small: the top's four files, two crates and a change log.
fn checkout(name: &str) -> PathBuf {
    let root = frost_platform::test_folder().join(format!("frost-key-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (file, text) in [
        ("Cargo.toml", "[workspace]"),
        ("Cargo.lock", "version = 4"),
        ("rust-toolchain.toml", "[toolchain]"),
        (".cargo/config.toml", "[env]"),
        ("CHANGES.md", "- **one**"),
        ("crates/frost_core/src/lib.rs", "pub mod time;"),
        ("crates/frost_core/src/time.rs", "pub const STEP: u32 = 60;"),
        ("crates/frost_core/tests/world.rs", "#[test] fn holds() {}"),
        ("crates/frost_remote/build.rs", "fn main() {}"),
        ("crates/frost_remote/src/lib.rs", "pub mod game;"),
        ("crates/frost_physics/src/lib.rs", "pub mod sim;"),
        ("docs/export.md", "# Export"),
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

const SAID: [&str; 2] = ["rustc 1.99.1", "command build --profile ship --features wgpu,render"];

fn key(root: &Path, crates: &[&str], said: &[&str]) -> String {
    let crates: Vec<String> = crates.iter().map(|name| (*name).to_owned()).collect();
    let said: Vec<String> = said.iter().map(|word| (*word).to_owned()).collect();
    Key::fold(root, &crates, &said).unwrap().as_str().to_owned()
}

#[test]
fn a_changed_input_is_another_key_and_what_the_build_does_not_read_is_the_same_one() {
    let root = checkout("inputs");
    let crates = ["frost_core", "frost_remote"];
    let first = key(&root, &crates, &SAID);
    assert_eq!(first.len(), 32);
    assert_eq!(first, key(&root, &crates, &SAID), "the same inputs are the same key");
    let mut seen = vec![first.clone()];
    let mut differs = |what: &str, now: String| {
        assert!(!seen.contains(&now), "{what} must give a key no other inputs gave");
        seen.push(now);
    };

    // One line of one source file of a crate the player is built from: the gate's own case.
    let time = root.join("crates/frost_core/src/time.rs");
    fs::write(&time, "pub const STEP: u32 = 50;").unwrap();
    differs("a changed source file", key(&root, &crates, &SAID));
    // A file of the same bytes under another name, and a new one.
    fs::rename(&time, root.join("crates/frost_core/src/clock.rs")).unwrap();
    differs("a renamed file", key(&root, &crates, &SAID));
    fs::write(root.join("crates/frost_core/src/new.rs"), "").unwrap();
    differs("a new file, even an empty one", key(&root, &crates, &SAID));
    // A build script, each of the top's files, and what a crate reads outside its folder.
    for file in ["crates/frost_remote/build.rs", "CHANGES.md"].into_iter().chain(ROOT) {
        fs::write(root.join(file), format!("changed {file}")).unwrap();
        differs(file, key(&root, &crates, &SAID));
    }
    // The command (its features, profile and target are words of it), a tool, a variable.
    differs(
        "other features",
        key(&root, &crates, &[SAID[0], "command build --profile ship --features wgpu"]),
    );
    differs("another compiler", key(&root, &crates, &["rustc 1.99.2", SAID[1]]));
    differs("a variable", key(&root, &crates, &[SAID[0], SAID[1], "has RUSTFLAGS=-g"]));
    // One more crate in the player's graph.
    differs("another crate built in", key(&root, &["frost_core", "frost_physics", "frost_remote"], &SAID));

    // What no build of this player reads leaves its key as it is: a crate outside its
    // graph, a test, a document, a build folder.
    let before = key(&root, &crates, &SAID);
    fs::write(root.join("crates/frost_physics/src/lib.rs"), "pub mod other;").unwrap();
    fs::write(root.join("crates/frost_core/tests/world.rs"), "#[test] fn other() {}").unwrap();
    fs::write(root.join("docs/export.md"), "# Other").unwrap();
    fs::create_dir_all(root.join("crates/frost_core/target")).unwrap();
    fs::write(root.join("crates/frost_core/target/built"), "").unwrap();
    assert_eq!(before, key(&root, &crates, &SAID));
    // The change log is `frost_remote`'s to read: without that crate it is not an input.
    let without = key(&root, &["frost_core"], &SAID);
    fs::write(root.join("CHANGES.md"), "- **two**").unwrap();
    assert_eq!(without, key(&root, &["frost_core"], &SAID));
    // A key holds while its files are as they were folded, and no longer once one changed:
    // what a build made across such a change is not kept under it.
    let made = Key::fold(&root, &["frost_core".to_owned()], &[]).unwrap();
    assert!(made.holds());
    fs::write(root.join("crates/frost_core/src/lib.rs"), "pub mod clock;").unwrap();
    assert!(!made.holds());
    // A crate that is not there is no key at all.
    let missing: Vec<String> = vec!["frost_gone".to_owned()];
    assert!(Key::fold(&root, &missing, &[]).is_err());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_player_built_from_a_file_its_key_does_not_hold_is_not_kept() {
    let root = checkout("covers");
    let crates = vec!["frost_core".to_owned(), "frost_remote".to_owned()];
    let key = Key::fold(&root, &crates, &[]).unwrap();
    let folder = root.join("target/players/gl");
    let run = folder.join("ship/build/frost_remote-0123");
    fs::create_dir_all(run.join("out")).unwrap();
    fs::write(run.join("out/owned.rs"), "").unwrap();
    let depfile = folder.join("frost_player.d");
    let at = |file: &str| root.join(file).to_string_lossy().replace(' ', "\\ ");
    let names = |files: &[&str]| {
        let listed: Vec<String> = files.iter().map(|file| at(file)).collect();
        fs::write(&depfile, format!("{}: {}\n", at("target/players/gl/frost_player"), listed.join(" ")))
            .unwrap();
    };
    let ran = |asked: &str| {
        fs::write(run.join("output"), asked).unwrap();
        let package = format!("path+file://{}#0.0.1", root.join("crates/frost_remote").to_string_lossy());
        let message = serde_json::json!({"reason": "build-script-executed", "package_id": package, "out_dir": run.join("out")});
        let other = serde_json::json!({"reason": "build-script-executed", "package_id": "registry+https://github.com/rust-lang/crates.io-index#cc@1.2.0", "out_dir": "/nowhere/out"});
        format!("{{\"reason\":\"compiler-artifact\"}}\n{message}\n{other}\n")
    };

    // What the key folded, and what the build made in its own folder: kept.
    let own = [
        "crates/frost_core/src/lib.rs",
        "crates/frost_remote/src/lib.rs",
        "target/players/gl/ship/build/frost_remote-0123/out/owned.rs",
    ];
    names(&own);
    let watched = ran(
        "cargo:rerun-if-changed=build.rs\ncargo::rerun-if-changed=../../CHANGES.md\ncargo:rustc-cfg=owned\n",
    );
    assert_eq!(key.covers(&depfile, &watched, &folder), Ok(()));

    // A source file of a crate the key does not hold, a document, a test, a file outside
    // the checkout: each is named, and the player is not kept.
    let outside = frost_platform::test_folder().join(format!("frost-key-outside-{}.rs", std::process::id()));
    fs::write(&outside, "").unwrap();
    let outside_text = outside.to_string_lossy().into_owned();
    for file in ["crates/frost_physics/src/lib.rs", "docs/export.md", "crates/frost_core/tests/world.rs"] {
        names(&[own[0], file]);
        let said = key.covers(&depfile, &watched, &folder).unwrap_err();
        assert!(said.ends_with(file), "{said}");
    }
    fs::write(&depfile, format!("{}: {} {outside_text}\n", at("x"), at(own[0]))).unwrap();
    assert!(key.covers(&depfile, &watched, &folder).is_err());
    fs::remove_file(&outside).unwrap();

    // The same for what a build script watches: a document, a folder with a test in it,
    // and, when it names nothing, its whole crate (which has none here, and is held).
    names(&own);
    let said =
        key.covers(&depfile, &ran("cargo:rerun-if-changed=../../docs/export.md\n"), &folder).unwrap_err();
    assert!(said.ends_with("docs/export.md"), "{said}");
    let said = key.covers(&depfile, &ran("cargo:rerun-if-changed=../frost_core\n"), &folder).unwrap_err();
    assert!(said.ends_with("crates/frost_core"), "{said}");
    assert_eq!(key.covers(&depfile, &ran("cargo:rerun-if-changed=src\n"), &folder), Ok(()));
    assert_eq!(key.covers(&depfile, &ran("cargo:rustc-cfg=owned\n"), &folder), Ok(()));

    // A threaded player compiles Rust's own library again, whose build scripts watch files
    // in the compiler's folder: those are the compiler's, held by its version in the key,
    // and kept; until the key knows that folder, they are outside the checkout and are not.
    let sysroot = frost_platform::test_folder().join(format!("frost-key-sysroot-{}", std::process::id()));
    let std_run = folder.join("ship/build/std-0123");
    fs::create_dir_all(sysroot.join("lib/rustlib/src/rust/library/std")).unwrap();
    fs::write(sysroot.join("lib/rustlib/src/rust/library/std/build.rs"), "").unwrap();
    fs::create_dir_all(std_run.join("out")).unwrap();
    fs::write(std_run.join("output"), "cargo:rerun-if-changed=build.rs\n").unwrap();
    let library = sysroot.join("lib/rustlib/src/rust/library/std");
    let package = format!("path+file://{}#std@0.0.0", library.to_string_lossy());
    let std_said = serde_json::json!({"reason": "build-script-executed", "package_id": package, "out_dir": std_run.join("out")});
    let with_std = format!("{watched}{std_said}\n");
    assert!(key.covers(&depfile, &with_std, &folder).unwrap_err().ends_with("std/build.rs"));
    let knows = Key { sysroot: Some(real(&sysroot)), ..Key::fold(&root, &crates, &[]).unwrap() };
    assert_eq!(knows.covers(&depfile, &with_std, &folder), Ok(()));
    // Knowing the compiler's folder covers nothing else: a document is still named.
    let said =
        knows.covers(&depfile, &ran("cargo:rerun-if-changed=../../docs/export.md\n"), &folder).unwrap_err();
    assert!(said.ends_with("docs/export.md"), "{said}");
    fs::remove_dir_all(&sysroot).unwrap();
    names(&own);

    // A build that left no account of itself is not kept either.
    fs::remove_file(&depfile).unwrap();
    assert!(key.covers(&depfile, &watched, &folder).is_err());
    fs::remove_file(run.join("output")).unwrap();
    names(&own);
    assert!(key.covers(&depfile, &watched, &folder).is_err());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_dep_info_file_s_paths_are_read_with_their_spaces() {
    let folder = frost_platform::test_folder().join(format!("frost-key-depfile-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let depfile = folder.join("frost_player.d");
    fs::write(&depfile, "/a\\ b/frost_player: /a\\ b/src/main.rs /c/lib.rs  /d\\ e\\ f.rs\n").unwrap();
    let read = sources(&depfile).unwrap();
    assert_eq!(read, ["/a b/src/main.rs", "/c/lib.rs", "/d e f.rs"].map(PathBuf::from));
    fs::write(&depfile, "\n").unwrap();
    assert!(sources(&depfile).is_err());
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_variable_that_holds_what_the_checkout_sets_it_to_is_not_another_key() {
    let config = "# Luau\n[env]\nLUAU_CXXFLAGS = \"-ffp-contract=off -DVEN_LUAU_FLAGS=2\"\nFROST_CACHE = { value = \"target/frost-cache\", relative = true }\n[build]\nCC = \"gcc\"\n";
    assert!(set_by(config, "LUAU_CXXFLAGS", "-ffp-contract=off -DVEN_LUAU_FLAGS=2"));
    // Another value, another variable, and a key of another table are said.
    assert!(!set_by(config, "LUAU_CXXFLAGS", "-ffp-contract=off"));
    assert!(!set_by(config, "CXXFLAGS", "-ffp-contract=off -DVEN_LUAU_FLAGS=2"));
    assert!(!set_by(config, "CC", "gcc"));
    assert!(!set_by("", "CC", "gcc"));
}
