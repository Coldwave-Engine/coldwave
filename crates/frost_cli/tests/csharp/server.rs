//! A game in C# where the compiler's server can be neither reached nor started, as in an
//! agent's sandbox: `csc -shared` waits some twenty seconds for one and then compiles alone,
//! so only the first may be told of it (`frost_script/src/csharp/server.rs`).
#![cfg(unix)]

use super::text;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPTS: usize = 10;

/// A game of [`SCRIPTS`] scripts nobody compiled before.
fn game(folder: &Path, run: &str) -> PathBuf {
    let names: Vec<String> = (0..SCRIPTS).map(|at| format!("\"s{at}.cs\"")).collect();
    let game = folder.join("game.toml");
    fs::write(&game, format!("scene = \"s.toml\"\nscripts = [{}]\n", names.join(", "))).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    for at in 0..SCRIPTS {
        let script = format!("// {run} {}\nusing Coldwave;\npublic static class S{at}\n{{\n    public static void Step(float dt, TransformColumns transform) {{ transform.X[0] += {at}f; }}\n}}\n", std::process::id());
        fs::write(folder.join(format!("s{at}.cs")), script).unwrap();
    }
    game
}

/// The .NET of this machine with a `dotnet` that writes down each compile it is asked for:
/// `shared` for one told of a server, `alone` for another.
fn listed(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let said = Command::new("dotnet").arg("--list-runtimes").output().ok()?;
    let said = text(&said.stdout);
    let at = said.lines().find(|line| line.starts_with("Microsoft.NETCore.App "))?;
    let shared = PathBuf::from(at.split_once('[')?.1.trim_end_matches(']'));
    let real = std::env::var_os("DOTNET_ROOT")
        .map_or_else(|| shared.parent().unwrap().parent().unwrap().to_owned(), PathBuf::from);
    let (root, list) = (folder.join("dotnet"), folder.join("compiles.txt"));
    fs::create_dir_all(&root).unwrap();
    for entry in fs::read_dir(&real).ok()?.flatten().filter(|entry| entry.file_name() != "dotnet") {
        symlink(entry.path(), root.join(entry.file_name())).unwrap();
    }
    let program = root.join("dotnet");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *-target:library*) case \"$*\" in *-shared*) echo shared;; *) echo alone;; esac >> '{}';; esac\nexec '{}' \"$@\"\n",
        list.display(),
        real.join("dotnet").display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Some((root, list))
}

#[test]
fn where_no_compile_server_can_be_reached_only_the_first_compile_waits_for_one() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_no_server_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let Some((root, list)) = listed(&folder) else {
        return println!("SKIPPED where_no_compile_server_can_be_reached_only_the_first_compile_waits_for_one: no .NET SDK");
    };
    let frost = |fence: Option<&Path>, run: &str, server: &str| {
        let game = game(&folder, run);
        let _ = fs::remove_file(&list);
        let mut command = match fence {
            Some(fence) => {
                let mut command = Command::new(SANDBOX);
                command.arg("-f").arg(fence).arg(env!("CARGO_BIN_EXE_frost"));
                command
            }
            None => Command::new(env!("CARGO_BIN_EXE_frost")),
        };
        let done = command
            .args(["run", "--headless", "--steps", "1", game.to_str().unwrap()])
            .env("FROST_CACHE", folder.join("cache"))
            .env("DOTNET_ROOT", &root)
            .env("FROST_CSHARP_SERVER", server)
            .output()
            .unwrap();
        assert!(done.status.success(), "{run}: {}{}", text(&done.stdout), text(&done.stderr));
        let list = fs::read_to_string(&list).unwrap_or_default();
        let told = |how: &str| list.lines().filter(|line| *line == how).count();
        (told("shared"), told("alone"))
    };
    const SANDBOX: &str = "/usr/bin/sandbox-exec";

    // The engine's own C# is compiled by the person's own server, which may be running: from
    // then on every compile is the game's.
    frost(None, "first", "");
    // With it running, no compile starts a client.
    assert_eq!(frost(None, "served", ""), (0, 0), "a server answers");

    if !Path::new(SANDBOX).is_file() {
        return println!("SKIPPED the fenced half of where_no_compile_server_can_be_reached_only_the_first_compile_waits_for_one: no {SANDBOX}");
    }
    let fenced = |run: &str, server: &str, denied: &str| {
        let fence = folder.join("fence.sb");
        fs::write(&fence, format!("(version 1)\n(allow default)\n(deny {denied})\n")).unwrap();
        frost(Some(&fence), run, server)
    };
    let name = format!("frost-test-nobody-{}", std::process::id());
    // Where no socket may be opened at all there is nothing to wait for, whether a server
    // runs outside or not.
    assert_eq!(fenced("fenced", &name, "network*"), (0, SCRIPTS), "sockets closed");
    assert_eq!(fenced("outside", "", "network*"), (0, SCRIPTS), "sockets closed, a server outside");
    // Where only the server's own is refused, the first client waits its twenty seconds for
    // the one it starts, and the rest know.
    let at = fs::canonicalize("/tmp").unwrap().join(&name);
    let one = format!("network-bind (literal \"{}\")", at.display());
    assert_eq!(fenced("nobody", &name, &one), (1, SCRIPTS - 1), "a server that cannot open its socket");
}

/// A script another program compiles is waited for, and the wait is said: once, and which.
#[test]
fn a_wait_for_another_program_s_compile_says_which_script_it_waits_for() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_waited_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = game(&folder, "waited");
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let args = ["run", "--headless", "--steps", "1", game.to_str().unwrap()];
    let first = super::frost(&args);
    if text(&first.stderr).contains("C# scripts need the .NET SDK") {
        return println!(
            "SKIPPED a_wait_for_another_program_s_compile_says_which_script_it_waits_for: no .NET SDK"
        );
    }
    assert!(first.status.success(), "{}", text(&first.stderr));
    assert!(!text(&first.stderr).contains("waiting for another"), "{}", text(&first.stderr));
    fs::write(folder.join("s3.cs"), fs::read_to_string(folder.join("s3.cs")).unwrap() + "// again\n")
        .unwrap();
    // This test stands in for the other program.
    let lock = fs::File::open(cache.join("frost-csharp/scripts/s3.cs/lock")).unwrap();
    lock.lock().unwrap();
    let waits = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_CACHE", &cache)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Longer than the two seconds of quiet, with room for a busy machine to start in.
    std::thread::sleep(std::time::Duration::from_secs(8));
    drop(lock);
    let done = waits.wait_with_output().unwrap();
    let said = text(&done.stderr);
    assert!(done.status.success(), "{said}");
    let waited: Vec<&str> = said.lines().filter(|line| line.contains("waiting for another")).collect();
    assert_eq!(waited.len(), 1, "{said}");
    assert!(waited[0].contains("`s3.cs`"), "{said}");
}
