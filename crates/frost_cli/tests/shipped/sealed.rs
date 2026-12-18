//! The sealed pack (`frost_assets::pack`): an export is the player and `game/game.pack`,
//! which plays as the game's own files play under `frost run`; `--files loose` writes the
//! same bytes as files; and a pack changed by a byte is refused before anything is played.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

/// Every file under `folder`, by its path from there with `/` between the parts.
fn walk(folder: &Path) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    let mut left = vec![folder.to_owned()];
    while let Some(at) = left.pop() {
        for entry in std::fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                left.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_string_lossy().replace('\\', "/");
                found.insert(name, path);
            }
        }
    }
    found
}

/// Exports `game` for this desktop into `out`, with its recording, `files` written as said.
fn export(game: &Path, out: &Path, files: &str) {
    let _ = std::fs::remove_dir_all(out);
    let exported = frost()
        .args(["export", "desktop"])
        .arg(game)
        .args(["--out", out.to_str().unwrap(), "--recording", "--files", files])
        .output()
        .unwrap();
    assert!(exported.status.success(), "{}: {}", game.display(), String::from_utf8_lossy(&exported.stderr));
}

/// The player in an export: the one file beside `game/` that is no text.
fn player(out: &Path) -> PathBuf {
    let mut programs = std::fs::read_dir(out)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_none_or(|ending| ending != "txt"));
    let program = programs.next().expect("a player");
    assert!(programs.next().is_none(), "one player in {}", out.display());
    program
}

/// The value after `name` on the first line of `text` that has it.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.split_once(name).map(|(_, value)| value.trim()))
}

/// Every template, exported as a shipped game is (sealed, the default): the export holds no
/// project file, scene, script or source note, only the pack, and the player plays the pack to
/// the run checksum `frost run` gives the game's own files, at the end of its recording. The
/// same export with `--files loose` writes the pack's every file as it is, byte for byte, and
/// everything else the same. Then one byte of a pack changed: the player refuses it (E0803),
/// naming the pack, and plays nothing.
#[test]
fn every_template_exported_sealed_plays_to_frost_run_s_checksum_and_loose_is_the_pack_s_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shipped_sealed");
    let mut templates: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("template.toml").is_file())
        .collect();
    templates.sort();
    assert!(templates.len() >= 8, "{templates:?}");
    let mut drew = true;
    for template in &templates {
        let name = template.file_name().unwrap().to_string_lossy().into_owned();
        let game = template.join("game.toml");
        let (sealed, loose) = (folder.join(&name).join("sealed"), folder.join(&name).join("loose"));
        export(&game, &sealed, "pack");
        export(&game, &loose, "loose");

        // No text of the game's in a sealed export: credits and licences alone.
        let files = walk(&sealed);
        let texts: Vec<&String> = files
            .keys()
            .filter(|path| [".toml", ".luau", ".from.toml"].iter().any(|end| path.ends_with(end)))
            .collect();
        assert!(texts.is_empty(), "{name}: {texts:?}");
        let pack = frost_remote::Pack::open(&sealed.join("game/game.pack")).unwrap();

        // Loose is the pack's files, as they are, and everything else as it is sealed.
        let unpacked = walk(&loose);
        let mut inside: Vec<&str> = pack.list().map(|(file, _)| file).collect();
        inside.sort();
        let mut written: Vec<&str> = unpacked.keys().filter_map(|path| path.strip_prefix("game/")).collect();
        written.sort();
        assert_eq!(inside, written, "{name}: the pack's files are the loose export's");
        for file in &inside {
            let as_file = std::fs::read(&unpacked[&format!("game/{file}")]).unwrap();
            assert!(pack.read(file).unwrap() == as_file, "{name}: {file} differs from the pack's");
        }
        for (path, file) in files.iter().filter(|(path, _)| !path.starts_with("game/")) {
            assert!(
                std::fs::read(file).unwrap() == std::fs::read(&unpacked[path]).unwrap(),
                "{name}: {path}"
            );
        }

        // The player plays the pack to `frost run`'s checksum.
        let session = frost_remote::Session::load(&game).unwrap();
        let steps = session.replay().map_or(600, |replay| replay.steps).to_string();
        let run = frost().args(["run", "--headless", "--steps", &steps]).arg(&game).output().unwrap();
        assert!(run.status.success(), "{name}: {}", String::from_utf8_lossy(&run.stderr));
        let run = String::from_utf8_lossy(&run.stdout).into_owned();
        let picture = folder.join(&name).join("picture.png");
        let played = Command::new(player(&sealed))
            .args(["--picture-at", &steps, "--out", picture.to_str().unwrap()])
            .output()
            .unwrap();
        let said =
            String::from_utf8_lossy(&played.stdout).into_owned() + &String::from_utf8_lossy(&played.stderr);
        if said.contains("E0201") {
            drew = false;
            continue;
        }
        assert!(played.status.success(), "{name}: {said}");
        assert!(said.contains(&format!("wrote step {steps} to")), "{name}: {said}");
        assert_eq!(after(&said, "run checksum "), after(&run, "run checksum:"), "{name}: {said}\n{run}");
    }
    if !drew {
        eprintln!("SKIPPED the players' checksums: no graphics adapter");
    }

    // One byte changed in Pong's pack: refused, naming it, before anything is played.
    let pong = folder.join("pong/sealed");
    let pack = pong.join("game/game.pack");
    let mut bytes = std::fs::read(&pack).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&pack, bytes).unwrap();
    let played =
        Command::new(player(&pong)).args(["--picture-at", "1", "--out", "/dev/null"]).output().unwrap();
    let said = String::from_utf8_lossy(&played.stderr).into_owned();
    assert!(!played.status.success(), "{said}");
    assert!(
        said.contains("E0803: ") && said.contains("game/game.pack is not the game as it was exported"),
        "{said}"
    );
    assert!(said.contains("Install the game again"), "{said}");
    assert!(!String::from_utf8_lossy(&played.stdout).contains("loaded"), "nothing of it was loaded");
}
