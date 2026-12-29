//! A game in C# and the compiler's server (`frost_script/src/csharp/server.rs`): one that can be
//! neither reached nor started, as in an agent's sandbox, where `csc -shared` waits some twenty
//! seconds and then compiles alone, so only the first may be told of it; one that ends in the
//! middle of a compile; one that lives and does nothing; and what must not end one, for others
//! compile with it.
#![cfg(unix)]

use super::text;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const SCRIPTS: usize = 10;

/// The compiler's server of a name of this test's own, ended with the test, failed or not: it
/// would live ten idle minutes otherwise. By its process, found by that name.
pub(super) struct Server(pub(super) String);

impl Server {
    pub(super) fn new(what: &str) -> Self {
        Self(format!("frost-test-{what}-{}", std::process::id()))
    }

    fn process(&self) -> Option<u32> {
        let listed = Command::new("ps").args(["-Awwo", "pid=,command="]).output().unwrap();
        let named = format!("-pipename:{}", self.0);
        let listed = text(&listed.stdout);
        let ours =
            listed.lines().find(|line| line.contains("VBCSCompiler") && line.trim_end().ends_with(&named));
        ours?.split_whitespace().next()?.parse().ok()
    }

    fn signal(&self, signal: &str) -> Option<u32> {
        let process = self.process()?;
        let _ = Command::new("kill").args([signal, &process.to_string()]).output();
        Some(process)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.signal("-KILL");
    }
}

/// A game of `scripts` scripts nobody compiled before, `whose` number 3 is `whose3.cs`: two
/// tests that share a cache would wait for each other's script of one name.
fn game(folder: &Path, scripts: usize, whose: &str, run: &str) -> PathBuf {
    let names: Vec<String> = (0..scripts).map(|at| format!("\"{whose}{at}.cs\"")).collect();
    let game = folder.join("game.toml");
    fs::write(&game, format!("scene = \"s.toml\"\nscripts = [{}]\n", names.join(", "))).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    for at in 0..scripts {
        let script = format!("// {run} {}\nusing Coldwave;\npublic static class S{at}\n{{\n    public static void Step(float dt, TransformColumns transform) {{ transform.X[0] += {at}f; }}\n}}\n", std::process::id());
        fs::write(folder.join(format!("{whose}{at}.cs")), script).unwrap();
    }
    game
}

/// The .NET of this machine with a `dotnet` that writes down each compile it is asked for in
/// the file `$FROST_TEST_COMPILES`: `shared` for one told of a server, `alone` for another;
/// and which server that was beside it, in `.server`.
/// One for all tests here, at the same place in every run: what is compiled is kept by the
/// compiler's path too.
fn listing() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    let made = || {
        let said = Command::new("dotnet").arg("--list-runtimes").output().ok()?;
        let said = text(&said.stdout);
        let at = said.lines().find(|line| line.starts_with("Microsoft.NETCore.App "))?;
        let shared = PathBuf::from(at.split_once('[')?.1.trim_end_matches(']'));
        let real = std::env::var_os("DOTNET_ROOT")
            .map_or_else(|| shared.parent().unwrap().parent().unwrap().to_owned(), PathBuf::from);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_listing_dotnet");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for entry in fs::read_dir(&real).ok()?.flatten().filter(|entry| entry.file_name() != "dotnet") {
            symlink(entry.path(), root.join(entry.file_name())).unwrap();
        }
        let program = root.join("dotnet");
        let script = format!(
            "#!/bin/sh\ncase \"$*\" in *-target:library*) case \"$*\" in *-shared*) said=\"$*\"; said=\"${{said#*-shared:}}\"; echo \"${{said%% *}}\" > \"$FROST_TEST_COMPILES.server\"; echo shared;; *) echo alone;; esac >> \"$FROST_TEST_COMPILES\";; esac\nexec '{}' \"$@\"\n",
            real.join("dotnet").display()
        );
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Some(root)
    };
    ROOT.get_or_init(made).as_deref()
}

/// How many compiles `list` has that started a client told of the server, and how many that
/// started a compiler alone.
fn compiles(list: &Path) -> (usize, usize) {
    let list = fs::read_to_string(list).unwrap_or_default();
    let told = |how: &str| list.lines().filter(|line| *line == how).count();
    (told("shared"), told("alone"))
}

#[test]
fn where_no_compile_server_can_be_reached_only_the_first_compile_waits_for_one() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_no_server_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let list = folder.join("compiles.txt");
    let Some(root) = listing() else {
        return println!("SKIPPED where_no_compile_server_can_be_reached_only_the_first_compile_waits_for_one: no .NET SDK");
    };
    // One that waits and two that know of it: each costs a compiler of its own.
    const FEW: usize = 3;
    let frost = |fence: Option<&Path>, run: &str, server: &str| {
        let game = game(&folder, FEW, "fence", run);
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
            .env("DOTNET_ROOT", root)
            .env("FROST_TEST_COMPILES", &list)
            .env("FROST_CSHARP_SERVER", server)
            .output()
            .unwrap();
        let said = text(&done.stderr);
        assert!(done.status.success(), "{run}: {}{said}", text(&done.stdout));
        let lost = said.lines().filter(|line| line.contains("server ended as soon as it was started"));
        let (shared, alone) = compiles(&list);
        (shared, alone, lost.count())
    };
    const SANDBOX: &str = "/usr/bin/sandbox-exec";

    // The engine's own C# is compiled by the person's own server, which may be running: from
    // then on every compile is the game's.
    frost(None, "first", "");
    // With it running, no compile starts a client.
    assert_eq!(frost(None, "served", ""), (0, 0, 0), "a server answers");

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
    assert_eq!(fenced("fenced", &name, "network*"), (0, FEW, 0), "sockets closed");
    assert_eq!(fenced("outside", "", "network*"), (0, FEW, 0), "sockets closed, a server outside");
    // Where only the server's own is refused, the first client waits its twenty seconds for
    // the one it starts, and the rest know; and the person is told, once.
    let at = fs::canonicalize("/tmp").unwrap().join(&name);
    let one = format!("network-bind (literal \"{}\")", at.display());
    assert_eq!(fenced("nobody", &name, &one), (1, FEW - 1, 1), "a server that cannot open its socket");
}

/// A game of [`SCRIPTS`] new scripts, whose compiles are written down, with `server` running
/// and warm: what the tests below do something to. None where there is no .NET SDK.
struct Asking {
    what: &'static str,
    folder: PathBuf,
    root: &'static Path,
    server: Server,
}

impl Asking {
    fn new(what: &'static str) -> Option<Self> {
        Self::of(what, Server::new(what))
    }

    fn of(what: &'static str, server: Server) -> Option<Self> {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_{what}_csharp"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let asking = Self { what, folder, root: listing()?, server };
        let first = asking.frost("first").output().unwrap();
        assert!(first.status.success(), "{}", text(&first.stderr));
        Some(asking)
    }

    /// `frost` on the game as `run` has it, with its compiles written down from here on.
    fn frost(&self, run: &str) -> Command {
        let game = game(&self.folder, SCRIPTS, self.what, run);
        let _ = fs::remove_file(self.list());
        let mut frost = Command::new(env!("CARGO_BIN_EXE_frost"));
        frost
            .args(["run", "--headless", "--steps", "1", game.to_str().unwrap()])
            .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
            .env("DOTNET_ROOT", self.root)
            .env("FROST_TEST_COMPILES", self.list())
            .env("FROST_CSHARP_SERVER", &self.server.0)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        frost
    }

    fn list(&self) -> PathBuf {
        self.folder.join("compiles.txt")
    }
}

/// A server of a short name ended at its first connection (.NET 11 on macOS) and one of a long
/// name could not listen, so that every script started a compiler alone: `frost` gives such a
/// one another name, and it answers the next game.
#[test]
fn a_server_answers_by_a_name_of_five_letters_and_by_one_of_a_hundred_and_twenty() {
    let process = std::process::id();
    for (what, name) in [("short", format!("{:05}", process % 100_000)), ("long", format!("{process:0>120}"))]
    {
        let Some(mut asking) = Asking::of(what, Server(name)) else {
            return println!(
                "SKIPPED a_server_answers_by_a_name_of_five_letters_and_by_one_of_a_hundred_and_twenty: no .NET SDK"
            );
        };
        asking.server.0 =
            fs::read_to_string(asking.folder.join("compiles.txt.server")).unwrap().trim().to_owned();
        let first = asking.server.process().expect("the first game started the server, and it lives");
        let done = asking.frost("again").output().unwrap();
        assert!(done.status.success(), "{}", text(&done.stderr));
        assert_eq!(compiles(&asking.list()), (0, 0), "{what}: it answered each compile");
        assert_eq!(asking.server.process(), Some(first), "{what}");
    }
}

/// A server that lives and does nothing (here stopped, as a stuck one is) held every game that
/// asked it for ever: nothing closes the connection. The game ends it, says which process that
/// was, once, and starts another, which the next game finds.
#[test]
fn a_server_that_lives_and_does_nothing_is_ended_named_and_followed_by_the_next() {
    let Some(asking) = Asking::new("stands") else {
        return println!(
            "SKIPPED a_server_that_lives_and_does_nothing_is_ended_named_and_followed_by_the_next: no .NET SDK"
        );
    };
    let stands = asking.server.signal("-STOP").expect("the first game started the server");
    let done = asking.frost("again").env("FROST_CSHARP_QUIET", "3").output().unwrap();
    let said = text(&done.stderr);
    assert!(done.status.success(), "{said}");
    let named = format!("frost: the C# compiler's server (process {stands}) did nothing for 3 seconds");
    // And that the game waits, by then.
    for once in [&named, "frost: compiling the game's C# (`"] {
        assert_eq!(said.lines().filter(|line| line.starts_with(once)).count(), 1, "{once}: {said}");
    }
    let (shared, alone) = compiles(&asking.list());
    assert!(shared >= 1 && alone == 0, "{shared} told of a server, {alone} alone: {said}");
    let next = asking.server.process().expect("the game started another");
    assert_ne!(next, stands);
    let done = asking.frost("the next game").output().unwrap();
    let said = text(&done.stderr);
    assert!(done.status.success() && !said.contains("the C# compiler's server"), "{said}");
    assert_eq!((compiles(&asking.list()).1, asking.server.process()), (0, Some(next)));
}

/// A server that ends while it compiles for a game (another of its clients left, or it was
/// ended) costs the compiles it had: one client starts the next server, and nothing waits.
#[test]
fn a_server_that_ends_in_the_middle_of_a_compile_is_followed_by_the_next() {
    let Some(asking) = Asking::new("ends") else {
        return println!(
            "SKIPPED a_server_that_ends_in_the_middle_of_a_compile_is_followed_by_the_next: no .NET SDK"
        );
    };
    // Stopped first, so that whatever it is asked is still unanswered when it ends. Whether the
    // game has asked by then is the machine's to say, and all the same to what is held here.
    let first = asking.server.signal("-STOP").expect("the first game started the server");
    let game = asking.frost("again").spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(asking.server.signal("-KILL"), Some(first));
    let done = game.wait_with_output().unwrap();
    assert!(done.status.success(), "{}", text(&done.stderr));
    let (shared, alone) = compiles(&asking.list());
    assert!(shared >= 1 && alone == 0, "{shared} told of a server, {alone} alone: {}", text(&done.stderr));
    assert!(asking.server.process().is_some_and(|next| next != first), "the next server runs");
}

/// Ctrl-C, a closed terminal and an agent's harness end a game with its whole process group.
/// The server the game started is everybody's, and in none of that.
#[test]
fn a_game_ended_with_its_process_group_leaves_everybody_their_server() {
    use std::os::unix::process::CommandExt;
    let Some(asking) = Asking::new("group") else {
        return println!(
            "SKIPPED a_game_ended_with_its_process_group_leaves_everybody_their_server: no .NET SDK"
        );
    };
    // The first game's server ended, so that the next is started by one leading a group.
    asking.server.signal("-KILL").expect("the first game started the server");
    let mut game = asking.frost("again").process_group(0).spawn().unwrap();
    let ended = game.wait().unwrap();
    assert!(ended.success(), "{ended}");
    let server = asking.server.process().expect("the game started the next server");
    let _ = Command::new("kill").args(["-KILL", "--", &format!("-{}", game.id())]).output();
    assert_eq!(asking.server.process(), Some(server));
}

/// `frost dev` warms the compiler once a game is on the screen, and a save ends that. It did so
/// by killing the client, at which the server ends for everybody and the save finds none.
#[test]
fn a_save_while_the_compiler_is_warmed_leaves_everybody_their_server() {
    const NAME: &str = "a_save_while_the_compiler_is_warmed_leaves_everybody_their_server";
    if Command::new("dotnet").arg("--version").output().is_err() {
        return println!("SKIPPED {NAME}: no .NET SDK");
    }
    // Again in a process of its own, which is told the server's name as it starts.
    let Ok(name) = std::env::var("FROST_TEST_WARMED") else {
        let server = Server::new("warmed");
        let done = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("server::{NAME}")])
            .env("FROST_TEST_WARMED", &server.0)
            .env("FROST_CSHARP_SERVER", &server.0)
            .output()
            .unwrap();
        return assert!(done.status.success(), "{}{}", text(&done.stdout), text(&done.stderr));
    };
    let server = std::mem::ManuallyDrop::new(Server(name));
    let text = |run: &str| {
        format!(
            "// {run} {}\npublic static class Warmed {{ public static void Step(float dt) {{ }} }}\n",
            std::process::id()
        )
    };
    let mut host = frost_script::CsharpHost::new();
    host.load("warmed.cs", &text("loaded")).unwrap();
    host.settle(&mut frost_core::World::new()).unwrap();
    let first = server.process().expect("the script was compiled by a server");
    frost_script::CsharpHost::warm_compiler();
    // Its first compile written, the warming comes to its second, whose client writes this as it
    // starts. The server stopped then, that compile is under way for as long as it is.
    let base = std::env::var_os("FROST_CACHE").map_or_else(std::env::temp_dir, PathBuf::from);
    let folder = base.join(format!("frost-csharp/warm/{}", std::process::id()));
    let (written, said) = (folder.join("script.dll"), folder.join("script.txt"));
    let began = std::time::Instant::now();
    let until = |there: &Path| {
        while !there.is_file() {
            assert!(began.elapsed().as_secs() < 300, "nothing is warmed");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    until(&written);
    let _ = fs::remove_file(&said);
    until(&said);
    server.signal("-STOP").unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(1));
            server.signal("-CONT")
        });
        host.reload("warmed.cs", &text("saved")).unwrap();
    });
    host.reload("warmed.cs", &text("saved again")).unwrap();
    assert_eq!(server.process(), Some(first));
}

/// Two versions of a game with one cache, as two worktrees or two agents have: loaded by turns,
/// each script of each is compiled once.
#[test]
fn two_versions_of_a_game_loaded_by_turns_compile_each_script_once() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_versions_csharp");
    let _ = fs::remove_dir_all(&folder);
    let cache = folder.join("cache");
    let games = ["one", "two"].map(|version| {
        let folder = folder.join(version);
        fs::create_dir_all(&folder).unwrap();
        game(&folder, SCRIPTS, "version", version)
    });
    // Each compile writes in the folder of its key: what is there, and when each was written,
    // is every compile there was.
    let made = || {
        let folders = fs::read_dir(cache.join("frost-csharp/scripts/making")).unwrap();
        let when = |folder: PathBuf| (folder.metadata().unwrap().modified().unwrap(), folder);
        let mut made: Vec<_> = folders.map(|folder| when(folder.unwrap().path())).collect();
        made.sort();
        made
    };
    let mut first = Vec::new();
    for turn in 0..10 {
        let done = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["run", "--headless", "--steps", "1", games[turn % 2].to_str().unwrap()])
            .env("FROST_CACHE", &cache)
            .output()
            .unwrap();
        let said = text(&done.stderr);
        if said.contains("C# scripts need the .NET SDK") {
            return println!(
                "SKIPPED two_versions_of_a_game_loaded_by_turns_compile_each_script_once: no .NET SDK"
            );
        }
        assert!(done.status.success(), "{said}");
        if turn == 1 {
            first = made();
            assert_eq!(first.len(), 2 * SCRIPTS);
        }
    }
    assert_eq!(made(), first, "nothing was compiled again");
}

/// A script another program compiles is waited for, and the wait is said: once, and which.
#[test]
fn a_wait_for_another_program_s_compile_says_which_script_it_waits_for() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_waited_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = game(&folder, SCRIPTS, "waited", "first");
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let args = ["run", "--headless", "--steps", "1", game.to_str().unwrap()];
    let first = super::frost(&args);
    if text(&first.stderr).contains("C# scripts need the .NET SDK") {
        return println!(
            "SKIPPED a_wait_for_another_program_s_compile_says_which_script_it_waits_for: no .NET SDK"
        );
    }
    assert!(first.status.success(), "{}", text(&first.stderr));
    // Another test may have this cache's engine library compiled just then: a script is meant.
    let waited = |said: &str| -> Vec<String> {
        let waits =
            said.lines().filter(|line| line.contains("waiting for another `frost` that compiles `waited"));
        waits.map(str::to_owned).collect()
    };
    assert!(waited(&text(&first.stderr)).is_empty(), "{}", text(&first.stderr));
    // This test stands in for the other program, in the middle of the same compile.
    let source = fs::read_to_string(folder.join("waited3.cs")).unwrap();
    let scripts = cache.join("frost-csharp/scripts");
    let mut making = fs::read_dir(scripts.join("making")).unwrap().map(|entry| entry.unwrap().path());
    let of_this = |entry: &PathBuf| {
        fs::read_to_string(entry.join("source/waited3.cs")).is_ok_and(|copy| copy == source)
    };
    let making = making.find(of_this).expect("the first run compiled it");
    let lock = fs::File::open(making.join("lock")).unwrap();
    lock.lock().unwrap();
    fs::remove_dir_all(scripts.join("kept").join(making.file_name().unwrap())).unwrap();
    let mut waits = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_CACHE", &cache)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Held until the wait is said, however long a busy machine takes to come to it.
    let mut lines = BufReader::new(waits.stderr.take().unwrap()).lines().map(Result::unwrap);
    let mut said = String::new();
    while waited(&said).is_empty() {
        said += &(lines.next().unwrap_or_else(|| panic!("it ended with no word of a wait: {said}")) + "\n");
    }
    drop(lock);
    lines.for_each(|line| said += &(line + "\n"));
    assert!(waits.wait().unwrap().success(), "{said}");
    let waited = waited(&said);
    assert_eq!(waited.len(), 1, "{said}");
    assert!(waited[0].contains("`waited3.cs`"), "{said}");
}
