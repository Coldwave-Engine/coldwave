//! The players a download carries against what `frost export` can ask of them. A part the
//! release's lists forgot is a game a downloaded `frost` refuses (E0518) while every test
//! from a checkout, which builds players as asked, passes: so it was with `screens`,
//! `pixel`, `order` and `masks` until 15 Dec 2026. The lists are read from
//! `scripts/release` itself (`scripts/release_lists.py`), and what an export can ask for from
//! `frost_player`'s features.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_remote::Session;

use super::features;
use crate::players::{plainly, Shipped};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every feature of `frost_player`: what an export can ask a player to have.
fn askable() -> BTreeSet<String> {
    let manifest = std::fs::read_to_string(root().join("crates/frost_player/Cargo.toml")).unwrap();
    let table = manifest.split("\n[features]\n").nth(1).unwrap().split("\n[").next().unwrap();
    let names = table.lines().filter_map(|line| line.split_once(" = [").map(|(name, _)| name.trim()));
    names.filter(|name| *name != "default").map(str::to_owned).collect()
}

/// The features of `frost_script` that need Luau. A player with no Luau that asks for one has
/// Luau built in again, and its licences: 0.5.4's `page` did, and only the release's last
/// proof, an hour in, saw it.
fn of_luau() -> BTreeSet<String> {
    let manifest = std::fs::read_to_string(root().join("crates/frost_script/Cargo.toml")).unwrap();
    let table = manifest.split("\n[features]\n").nth(1).unwrap().split("\n[").next().unwrap();
    let lists = table.lines().filter_map(|line| line.split_once(" = ["));
    lists
        .filter(|(name, has)| *name != "default" && has.contains("\"luau\""))
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// A player of the release: the list it is in, its name, its parts, whether it is a browser's.
struct Listed {
    list: String,
    name: String,
    parts: BTreeSet<String>,
    web: bool,
}

/// What `scripts/release_lists.py` prints: the players `scripts/release` builds, read from
/// its lists alone, the gate's one reader of them too.
fn read_lists(python: &Path, folder: &Path, env: &[(&str, &Path)]) -> String {
    let script = root().canonicalize().unwrap().join("scripts/release_lists.py");
    // `-B`: no byte code, so the reading writes nothing anywhere.
    let mut command = Command::new(python);
    command.args(["-I", "-B"]).arg(script).current_dir(folder);
    for (name, value) in env {
        command.env(name, value);
    }
    let done = command.output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8(done.stdout).unwrap()
}

/// The Python on PATH, by its whole path.
fn python() -> PathBuf {
    let done =
        Command::new("python3").args(["-I", "-c", "import sys; print(sys.executable)"]).output().unwrap();
    PathBuf::from(String::from_utf8(done.stdout).unwrap().trim())
}

/// The players `scripts/release` builds.
fn release() -> Vec<Listed> {
    read_lists(&python(), &root(), &[])
        .lines()
        .map(|line| {
            let words: Vec<&str> = line.split(' ').collect();
            Listed {
                list: words[0].to_owned(),
                name: words[1].to_owned(),
                parts: words[2].split(',').map(str::to_owned).collect(),
                web: words[3] == "wasm32-unknown-emscripten",
            }
        })
        .collect()
}

/// Reading the lists runs nothing of the release but its lists: in an empty folder, with no
/// PATH and a home folder that cannot be written, the lists come back and no file appears
/// there, in the home folder or beside the scripts.
#[test]
fn the_release_s_lists_are_read_with_nothing_run_or_written() {
    let folder = frost_platform::test_folder().join(format!("frost-release-lists-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let (work, home, empty) = (folder.join("work"), folder.join("home"), folder.join("empty"));
    for made in [&work, &home, &empty] {
        std::fs::create_dir_all(made).unwrap();
    }
    let listing = |at: &Path| {
        let mut names: Vec<_> =
            std::fs::read_dir(at).unwrap().flatten().map(|entry| entry.file_name()).collect();
        names.sort();
        names
    };
    let scripts = root().canonicalize().unwrap().join("scripts");
    let before = listing(&scripts);
    let open = std::fs::metadata(&home).unwrap().permissions();
    let mut locked = open.clone();
    locked.set_readonly(true);
    std::fs::set_permissions(&home, locked).unwrap();
    let said = read_lists(&python(), &work, &[("PATH", &empty), ("HOME", &home)]);
    std::fs::set_permissions(&home, open).unwrap();
    assert!(said.lines().any(|line| line.starts_with("PHONE_PLAYERS android ")), "{said}");
    assert_eq!(said.lines().count(), release().len());
    assert!(listing(&work).is_empty() && listing(&home).is_empty(), "the reading wrote a file");
    assert_eq!(listing(&scripts), before, "the reading wrote beside the scripts");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Whether a player of a download with every part, `name`, must have `part`. Every part not
/// named here every such player has, so a feature added to `frost_player` is in the
/// download unless this says why not.
fn owed(name: &str, web: bool, part: &str) -> bool {
    let three = name.contains("3d");
    match part {
        // The graphics and the sound of where it plays.
        "webgpu" => name.starts_with("gpu"),
        "wgpu" => !name.starts_with("gpu"),
        "webaudio" => web,
        "audio" => !web,
        // A browser reads gamepads itself; Fusion's modules run in one. It plays with others
        // through a relay alone, which few games name: a player each for them (`-net`).
        "net" | "relayed" => !web || name.ends_with("-net"),
        "pads" => !web,
        "fusion" => web,
        // 2D physics, or 3D physics with its navigation (`PARTS3D`): a player each.
        "physics" => !three,
        "physics3d" | "nav3d" => three,
        "threads" => name.ends_with("-threads"),
        // Players of their own: those with the reader of KTX2 pictures (held below), and
        // the download with C# (`csharp_players`).
        "basis" | "csharp" | "csweb" | "fusion-native" => false,
        // Never in a download: a test's flags, and the build with no names in it
        // (`--player-name`), which is built from a checkout.
        "net-test" | "neutral" => false,
        _ => true,
    }
}

#[test]
fn every_part_an_export_can_ask_for_is_in_the_players_a_download_carries() {
    let askable = askable();
    let players = release();
    let twin = |name: &str| players.iter().find(|player| player.list == "PLAYERS" && player.name == name);
    let full = ["PLAYERS", "THREADED_PLAYERS", "NET_PLAYERS", "PHONE_PLAYERS"];
    for player in &players {
        let unknown: Vec<_> = player.parts.difference(&askable).collect();
        assert!(unknown.is_empty(), "the {} player has parts frost_player has not: {unknown:?}", player.name);
        let Listed { list, name, parts, web } = player;
        if full.contains(&list.as_str()) {
            let owed: BTreeSet<String> =
                askable.iter().filter(|part| owed(name, *web, part)).cloned().collect();
            let lacks: Vec<_> = owed.difference(parts).collect();
            let more: Vec<_> = parts.difference(&owed).collect();
            assert!(
                lacks.is_empty() && more.is_empty(),
                "scripts/release's {name} player ({list}) lacks {lacks:?} and has {more:?} beyond what it owes: add a part `frost export` can ask for to PARTS, or say in `owed` why this player goes without it"
            );
        } else if list == "KTX2_PLAYERS" {
            let base =
                twin(name.trim_end_matches("-ktx2")).expect("a player with every part for each with KTX2");
            let with: BTreeSet<String> = base.parts.iter().cloned().chain(["basis".to_owned()]).collect();
            assert_eq!(*parts, with, "{name} is {} and the reader of KTX2 pictures", base.name);
        } else if list.ends_with("CSHARP_WEB_PLAYERS") {
            // A browser's player for C# is its kind's with every part (or with the reader of
            // KTX2 pictures) and the door to a .NET runtime; its twin with no Luau, the same
            // without `script` and what needs Luau, which a game in C# alone never asks for. The
            // lighter one is that of its kind's lighter player with Luau (`gpu-luau`).
            let lighter = name.strip_suffix("cs-lite").map(|kind| format!("{kind}-luau"));
            let (base, luau) =
                name.strip_suffix("-noluau").map_or((name.as_str(), lighter.is_none()), |base| (base, false));
            let kind = lighter.as_deref().or_else(|| base.strip_suffix("cs"));
            let kind = kind.expect("a player for C# in a browser ends in `cs`");
            let base = players.iter().find(|player| player.name == kind && player.list.ends_with("PLAYERS"));
            let base = base.expect("a browser's player for each for C#");
            let mut with: BTreeSet<String> =
                base.parts.iter().cloned().chain(["csweb".to_owned(), "fusion".to_owned()]).collect();
            if !luau {
                let needs = of_luau();
                assert!(needs.contains("page"), "{needs:?}");
                with.retain(|part| part != "script" && !needs.contains(part));
            }
            assert_eq!(
                *parts,
                with,
                "{name} is {} and the door to .NET{}",
                base.name,
                if luau { "" } else { ", no Luau" }
            );
        } else {
            // A lighter player is lighter: nothing its kind's player with every part has not.
            let base = name.trim_end_matches("-lite").trim_end_matches("-luau");
            let base = twin(base).expect("a player with every part for each lighter one");
            let more: Vec<_> = parts.difference(&base.parts).collect();
            assert!(more.is_empty(), "{name} has {more:?}, which {} has not", base.name);
        }
        // What a download's player has, E0518 names in words when it is missing.
        for part in parts {
            assert_ne!(plainly(part), part, "the part {part} has no words in players.rs's `plainly`");
        }
    }
}

/// A maker's view of the same: every fixture game not in C# (those go to the download with
/// C#), exported for a desktop, both browsers and, on threads, the threaded pages, finds a
/// player in a download whose `players/` is the release's.
#[test]
fn every_fixture_exports_from_the_players_a_download_carries() {
    let folder = frost_platform::test_folder().join(format!("frost-release-players-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let lines: Vec<String> = release()
        .iter()
        .map(|player| {
            format!("{} {}", player.name, player.parts.iter().cloned().collect::<Vec<_>>().join(","))
        })
        .collect();
    std::fs::write(folder.join("source.txt"), format!("0011223344556677\n{}\n", lines.join("\n"))).unwrap();
    let shipped = Shipped::read(&folder).unwrap();
    let fixtures = root().join("fixtures");
    let mut games: Vec<PathBuf> = std::fs::read_dir(&fixtures)
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("game.toml"))
        .filter(|project| project.is_file())
        .collect();
    games.push(fixtures.join("space/threads.toml"));
    // The lit yard with shadows: the one fixture whose scenes give a thing an `Occluder`; and
    // with normal maps, the one whose pictures have them.
    games.push(fixtures.join("lights2d/shadows.toml"));
    games.push(fixtures.join("lights2d/normals.toml"));
    // Quality that adapts: the tiers game that asks for it.
    games.push(fixtures.join("tiers/adapt.toml"));
    // Played through a relay, in a browser too.
    games.push(fixtures.join("duel/link.toml"));
    let mut asked = BTreeSet::new();
    for project in games {
        let session = Session::load(&project).unwrap();
        if session.scripts().iter().any(|script| script.ends_with(".cs")) {
            continue;
        }
        let threaded = session.uses_3d_physics() && session.physics_threads() > 0;
        let mut kinds = vec![("desktop", "wgpu", false), ("gpu", "webgpu", true), ("gl", "wgpu", true)];
        if threaded {
            kinds.extend([("gpu-threads", "webgpu,threads", true), ("gl-threads", "wgpu,threads", true)]);
        }
        for (kind, backend, web) in kinds {
            let wanted = features(&session, backend, web);
            asked.extend(wanted.split(',').map(str::to_owned));
            if let Err(error) = shipped.kind(kind, &wanted) {
                panic!(
                    "{}, exported for {kind} ({wanted}), from a download: {error}",
                    frost_platform::slashed(&project)
                );
            }
        }
    }
    // The fixtures reach the parts a download once lacked.
    for part in [
        "screens",
        "pixel",
        "order",
        "masks",
        "terrain",
        "aseprite",
        "jpeg",
        "lights2d",
        "shadows2d",
        "normals2d",
        "baked",
        "mirror",
        "adapt",
        "page",
        "reader",
        "threads",
    ] {
        // (`timings` is asked by an export's `--timings`, or a project's `[export] timings`,
        // which no fixture writes: `a_build_with_timings_is_asked_for_by_its_key_or_the_flag`.)
        assert!(asked.contains(part), "no fixture asks for {part}: {asked:?}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_build_with_timings_is_asked_for_by_its_key_or_the_flag() {
    let folder = frost_platform::test_folder().join(format!("frost-timings-features-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("scene.toml"), "").unwrap();
    let game = |extra: &str| {
        let project = folder.join("game.toml");
        std::fs::write(&project, format!("scene = \"scene.toml\"\n{extra}")).unwrap();
        Session::load(&project).unwrap()
    };
    assert!(!features(&game(""), "wgpu", false).contains("timings"));
    assert!(features(&game("[export]\ntimings = true\n"), "wgpu", false).ends_with(",timings"));
    assert!(!features(&game("[export]\ntimings = false\n"), "webgpu", true).contains("timings"));
    let mut asked = game("");
    asked.show_timings();
    assert!(features(&asked, "webgpu", true).contains(",timings"), "--timings");
    std::fs::remove_dir_all(&folder).unwrap();
}
