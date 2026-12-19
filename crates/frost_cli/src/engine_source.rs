// One number for the engine's source as it is on disk: what a player is built from.
// `build.rs` takes it when `frost` is built and `frost export` takes it again before it
// builds a player, so a `frost` that is older or newer than the checkout beside it is
// found out. This file is part of both programs (`build.rs` includes it), and of
// `frost_assets`' build script, which takes the same number of the cook's own source.

/// What a player is built from: the parts of the checkout [`engine_source`] folds.
pub(crate) const ENGINE: &[&str] = &["Cargo.toml", "Cargo.lock", "crates"];

/// What a walk of the source leaves out wherever it is: a crate's tests (no build reads
/// one), and what the repository ignores in any folder (`.gitignore`'s rules with no `/`
/// before their name), which a build or a tool makes beside the source: build output, a
/// package manager's folders, Python's byte code (the gate's `port` stage leaves it under
/// `crates/frost_cli/port/`), Finder's notes. Folders by name, files by name or ending.
pub(crate) fn left_out(name: &std::ffi::OsStr, folder: bool) -> bool {
    let name = name.to_string_lossy();
    match folder {
        true => matches!(&*name, "tests" | "target" | "node_modules" | "dist" | "__pycache__"),
        false => name == ".DS_Store" || name == "relay.env" || name.ends_with(".pyc"),
    }
}

/// [`source_number`] of the [`ENGINE`].
pub(crate) fn engine_source(root: &std::path::Path) -> Option<u64> {
    source_number(root, ENGINE)
}

/// Folds every file of `parts` (files and folders under `root`; of a folder, every file
/// in it but what [`left_out`] names) into one number, by path and content, in path
/// order. `None` when the source is not there to read.
pub(crate) fn source_number(root: &std::path::Path, parts: &[&str]) -> Option<u64> {
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for part in parts {
        let path = root.join(part);
        match path.is_dir() {
            true => folders.push(path),
            false => files.push(path),
        }
    }
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).ok()?.flatten() {
            let path = entry.path();
            let is_folder = path.is_dir();
            match is_folder {
                _ if left_out(&entry.file_name(), is_folder) => {}
                true => folders.push(path),
                false => files.push(path),
            }
        }
    }
    files.sort();
    // FNV-1a, 64 bits: the same fold on every machine, and no dependency to build it.
    let mut sum: u64 = 0xcbf2_9ce4_8422_2325;
    let mut fold = |bytes: &[u8]| {
        for byte in bytes {
            sum = (sum ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for file in &files {
        let name = file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/");
        fold(name.as_bytes());
        fold(&std::fs::read(file).ok()?);
    }
    Some(sum)
}

/// The paths to watch for [`source_number`] of `parts` to be taken again when its answer
/// may have changed, as few as say it: a folder with nothing [`left_out`] anywhere in it
/// whole (whoever watches a folder watches all that is in it), and of a folder that has
/// one each file and each such folder beside it. So a changed test, which the number does
/// not fold, asks for nothing; a file changed, added to or taken from a folder watched
/// whole does. What it cannot say: a file added right beside a `tests` folder (a crate's
/// top folder is one such place) is seen when the next watched file changes, and until
/// then `frost export` refuses to build from a source this `frost` is not of (`E0517`).
/// Only the build scripts ask.
#[allow(dead_code)]
pub(crate) fn source_watch(root: &std::path::Path, parts: &[&str]) -> Vec<std::path::PathBuf> {
    // Whether `folder` is watched whole by its parent; when not, its parts are in `watch`.
    fn look(folder: &std::path::Path, watch: &mut Vec<std::path::PathBuf>) -> bool {
        let (mut whole, mut parts) = (true, Vec::new());
        let mut entries: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let is_folder = path.is_dir();
            match is_folder {
                _ if left_out(&entry.file_name(), is_folder) => whole = false,
                true => {
                    let mut inside = Vec::new();
                    match look(&path, &mut inside) {
                        true => parts.push(path),
                        false => {
                            whole = false;
                            parts.extend(inside);
                        }
                    }
                }
                false => parts.push(path),
            }
        }
        if !whole {
            watch.extend(parts);
        }
        whole
    }
    let mut watch = Vec::new();
    for part in parts {
        let path = root.join(part);
        if !path.is_dir() || look(&path, &mut watch) {
            watch.push(path);
        }
    }
    watch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_watched_is_what_the_number_folds_and_no_test() {
        let root = frost_platform::test_folder().join(format!("frost-engine-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let files = [
            "Cargo.toml",
            "Cargo.lock",
            "crates/frost_core/Cargo.toml",
            "crates/frost_core/src/lib.rs",
            "crates/frost_core/src/deep/time.rs",
            "crates/frost_core/tests/world.rs",
            "crates/frost_core/target/built",
            "crates/frost_remote/build.rs",
            "crates/frost_remote/src/lib.rs",
            "crates/frost_remote/src/net/link.rs",
            "crates/frost_remote/src/net/tests/gone.rs",
            "crates/frost_remote/src/parts/swap.rs",
        ];
        for file in files {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), file).unwrap();
        }
        let watch = source_watch(&root, ENGINE);
        let said: Vec<String> = watch
            .iter()
            .map(|path| path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        // A folder with no test in it is one path; beside a `tests` folder, each file is.
        assert_eq!(
            said,
            [
                "Cargo.toml",
                "Cargo.lock",
                "crates/frost_core/Cargo.toml",
                "crates/frost_core/src",
                "crates/frost_remote/build.rs",
                "crates/frost_remote/src/lib.rs",
                "crates/frost_remote/src/net/link.rs",
                "crates/frost_remote/src/parts",
            ]
        );
        // Every file the number folds is watched, and so a change to it is another number
        // in the next build; a test or a build folder is under no watched path.
        let watched = |file: &str| watch.iter().any(|path| root.join(file).starts_with(path));
        let folded = |file: &str| !file.contains("/tests/") && !file.contains("/target/");
        for file in files {
            assert_eq!(watched(file), folded(file), "{file}");
            let before = engine_source(&root).unwrap();
            std::fs::write(root.join(file), "changed").unwrap();
            assert_eq!(engine_source(&root).unwrap() != before, folded(file), "{file}");
        }
        // With no `tests` anywhere, the crates' folder is one path.
        std::fs::remove_dir_all(root.join("crates/frost_core/tests")).unwrap();
        std::fs::remove_dir_all(root.join("crates/frost_core/target")).unwrap();
        std::fs::remove_dir_all(root.join("crates/frost_remote/src/net/tests")).unwrap();
        assert_eq!(
            source_watch(&root, ENGINE),
            [root.join("Cargo.toml"), root.join("Cargo.lock"), root.join("crates")]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_a_tool_leaves_beside_the_source_is_not_the_source() {
        let root = frost_platform::test_folder().join(format!("frost-engine-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |file: &str, text: &str| {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), text).unwrap();
        };
        write("Cargo.toml", "[workspace]");
        write("Cargo.lock", "");
        write("crates/frost_cli/port/common/port_status.py", "print(1)");
        write("crates/frost_cli/src/main.rs", "fn main() {}");
        let (number, watch) = (engine_source(&root).unwrap(), source_watch(&root, ENGINE));
        // What the gate's `port` stage leaves (Python's byte code), and Finder's note.
        write("crates/frost_cli/port/common/__pycache__/port_status.cpython-313.pyc", "byte code");
        write("crates/frost_cli/port/common/port_status.pyc", "byte code");
        write("crates/frost_cli/src/.DS_Store", "finder");
        assert_eq!(engine_source(&root).unwrap(), number);
        // Watched file by file beside it, so writing byte code builds nothing again.
        let watched = source_watch(&root, ENGINE);
        assert_ne!(watched, watch);
        assert!(watched.iter().all(|path| !path.to_string_lossy().contains("__pycache__")));
        assert!(watched.iter().any(|path| path.ends_with("port/common/port_status.py")));
        // A real change to the source is still another number.
        write("crates/frost_cli/port/common/port_status.py", "print(2)");
        assert_ne!(engine_source(&root).unwrap(), number);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Every rule of the repository's `.gitignore` that ignores a name in any folder is
    /// one [`left_out`] leaves out, so a new one there is added here too.
    #[test]
    fn what_the_repository_ignores_anywhere_is_left_out() {
        let ignore =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.gitignore")).unwrap();
        let rules: Vec<&str> =
            ignore.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
        let anywhere: Vec<&str> =
            rules.iter().filter(|rule| !rule.trim_end_matches('/').contains('/')).copied().collect();
        assert!(anywhere.contains(&"__pycache__/"), "{rules:?}");
        for rule in anywhere {
            let (name, folder) = (rule.trim_end_matches('/'), rule.ends_with('/'));
            assert!(left_out(std::ffi::OsStr::new(name), folder), "{rule} is ignored by the repository");
        }
    }
}
