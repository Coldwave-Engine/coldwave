//! `frost new --agent` and `frost skills --here --agent` for each harness: the exact files
//! it reads, and an MCP server that starts as its file says and answers `initialize`.
//! No model and no harness is run: each file is read as its harness's documentation says.
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn frost(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(root).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn folder(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

/// Every file under `root`, by its path from there.
fn every_file(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            match entry.path().is_dir() {
                true => folders.push(entry.path()),
                false => {
                    found.insert(frost_platform::slashed(entry.path().strip_prefix(root).unwrap()));
                }
            }
        }
    }
    found
}

/// The files a game set up for `skills` and `mcp` has beyond its template's.
fn harness_files(skills: &[&str], mcp: &[&str]) -> BTreeSet<String> {
    let mut files: BTreeSet<String> = ["AGENTS.md", ".frost-skills.json"].map(str::to_owned).into();
    for folder in skills {
        files.extend(
            // A game starts with the core skill alone (`frost skills add NAME` adds another).
            frost_remote::reference::skills()
                .into_iter()
                .filter(|(path, _)| path.starts_with("frost-core/"))
                .map(|(path, _)| format!("{folder}/{path}")),
        );
    }
    files.extend(mcp.iter().map(|path| (*path).to_owned()));
    files
}

/// The server a harness's MCP file names: its command and arguments, as the harness reads them.
fn server(game: &Path, file: &str) -> (String, Vec<String>) {
    let text = fs::read_to_string(game.join(file)).unwrap();
    let exe = frost_platform::slashed(&fs::canonicalize(env!("CARGO_BIN_EXE_frost")).unwrap());
    let quoted = serde_json::to_string(&exe).unwrap();
    if file.ends_with(".toml") {
        // Codex's `[mcp_servers.NAME]` table, as frost writes it whole.
        let expected = format!(
            "# The game's MCP server, written by `frost skills --here --agent codex`.\n[mcp_servers.frost]\ncommand = {quoted}\nargs = [\"mcp\", \"game.toml\"]\n"
        );
        assert_eq!(text, expected);
        return (exe, vec!["mcp".into(), "game.toml".into()]);
    }
    let read: Value = serde_json::from_str(&text).unwrap();
    let frost = &read["mcpServers"]["frost"];
    assert_eq!(read["mcpServers"].as_object().unwrap().len(), 1, "{text}");
    assert_eq!(frost["type"], "stdio");
    assert_eq!(frost["command"], exe.as_str());
    // Cursor's `${workspaceFolder}` is the folder that holds `.cursor`: the game's.
    let args = frost["args"].as_array().unwrap().iter();
    let args =
        args.map(|arg| arg.as_str().unwrap().replace("${workspaceFolder}", &frost_platform::slashed(game)));
    (exe, args.collect())
}

/// Starts the server as the harness would, in the game's folder, and asks `initialize`.
fn answers_initialize(game: &Path, (command, args): (String, Vec<String>)) {
    let mut child = Command::new(command)
        .current_dir(game)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}});
    writeln!(input, "{}", json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": hello}))
        .unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let reply: Value =
        serde_json::from_str(String::from_utf8(output.stdout).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(reply["id"], 0);
    assert!(reply["result"]["serverInfo"]["name"].is_string(), "{reply}");
    assert!(reply["result"]["capabilities"]["tools"].is_object(), "{reply}");
}

#[test]
fn each_harness_gets_exactly_its_files_and_a_server_that_answers() {
    let root = folder("harnesses-new");
    let blank = every_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/blank"));
    for (agent, skills, mcp) in [
        ("claude", ".claude/skills", ".mcp.json"),
        ("codex", ".agents/skills", ".codex/config.toml"),
        ("cursor", ".cursor/skills", ".cursor/mcp.json"),
    ] {
        frost(&root, &["new", agent, "--template", "blank", "--agent", agent, "--no-git"]);
        let game = root.join(agent);
        let made = every_file(&game);
        let ours: BTreeSet<_> = made
            .iter()
            .filter(|path| !blank.contains(*path) && !path.starts_with(".frost/"))
            .cloned()
            .collect();
        assert_eq!(ours, harness_files(&[skills], &[mcp]), "{agent}");
        for (path, text) in
            frost_remote::reference::skills().into_iter().filter(|(path, _)| path.starts_with("frost-core/"))
        {
            assert_eq!(fs::read_to_string(game.join(skills).join(&path)).unwrap(), text, "{agent}: {path}");
        }
        answers_initialize(&game, server(&game, mcp));
        // Asked again, nothing changes.
        let again = frost(&game, &["skills", "--here", "--agent", agent]);
        assert!(
            !again.lines().any(|line| line.starts_with("wrote") || line.starts_with("updated")),
            "{again}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_second_harness_is_added_beside_the_first_and_both_stay_current() {
    let root = folder("harnesses-here");
    frost(&root, &["new", "game", "--template", "blank", "--no-git"]);
    let game = root.join("game");
    let said = frost(&game, &["skills", "--here", "--agent", "cursor"]);
    assert!(said.contains("wrote ./.cursor/mcp.json"), "{said}");
    let files = every_file(&game);
    for path in harness_files(&[".claude/skills", ".cursor/skills"], &[".mcp.json", ".cursor/mcp.json"]) {
        assert!(files.contains(&path), "{path}");
    }
    assert!(!files.iter().any(|path| path.starts_with(".agents/") || path.starts_with(".codex/")));
    // Plain --here keeps both; a skill added goes to both folders.
    let said = frost(&game, &["skills", "--here"]);
    assert!(!said.contains("removed"), "{said}");
    frost(&game, &["skills", "remove", "frost-physics", "--json"]);
    for folder in [".claude/skills", ".cursor/skills"] {
        assert!(!game.join(folder).join("frost-physics/SKILL.md").exists(), "{folder}");
    }
    frost(&game, &["skills", "add", "frost-physics", "--json"]);
    for folder in [".claude/skills", ".cursor/skills"] {
        assert!(game.join(folder).join("frost-physics/SKILL.md").is_file(), "{folder}");
    }
    answers_initialize(&game, server(&game, ".cursor/mcp.json"));
    // A harness with no skill left is still the game's: its MCP file says so.
    for name in ["frost-core", "frost-physics"] {
        frost(&game, &["skills", "remove", name]);
    }
    let said = frost(&game, &["skills", "--here"]);
    assert!(!said.contains("removed"), "{said}");
    assert!(
        game.join(".cursor/mcp.json").is_file() && game.join(".cursor/skills/frost-core/SKILL.md").is_file()
    );
    let bad = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&game)
        .args(["skills", "--here", "--agent", "vim"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("write claude, codex or cursor"));
    fs::remove_dir_all(root).unwrap();
}

/// A static file server for one test: the files under `root` by their paths, 404 for the
/// rest. Answers until the test's process ends.
#[cfg(unix)]
fn serve(root: PathBuf) -> String {
    use std::io::{BufRead, BufReader};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(&stream);
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            while reader.read_line(&mut String::new()).is_ok_and(|n| n > 2) {}
            let path = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
            let file = root.join(&path);
            let (status, body) = match fs::read(&file).ok().filter(|_| !path.contains("..") && file.is_file())
            {
                Some(body) => ("200 OK", body),
                None => ("404 Not Found", b"not found".to_vec()),
            };
            let mut stream = &stream;
            let head =
                format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        }
    });
    address
}

/// `tools/install/install.sh --agent NAME GAME` against a static server on this machine:
/// nothing published is refused with its reason, then a stand-in download (this `frost`
/// with its sha256 beside it) is installed and the game made for the harness; run again,
/// it installs nothing and sets the game up for a second harness. With `--csharp --yes` it
/// asks nothing and has that `frost` install the part `csharp` from a release's folder on
/// this machine (`frost_cli`'s `parts.rs`), after which `frost` still answers.
#[cfg(unix)] // The installer is a shell script, for macOS and Linux.
#[test]
fn the_installer_fetches_checks_installs_and_sets_a_game_up() {
    let root = folder("harnesses-install");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/install/install.sh");
    let (site, work, home) = (root.join("site"), root.join("work"), root.join("home/.coldwave"));
    fs::create_dir_all(&site).unwrap();
    fs::create_dir_all(&work).unwrap();
    let address = serve(site.clone());
    let install = |args: &[&str]| {
        Command::new("sh")
            .arg(&script)
            .args(args)
            .current_dir(&work)
            .env("COLDWAVE_FROM", &address)
            .env("COLDWAVE_HOME", &home)
            .env("COLDWAVE_NO_PROFILE", "1")
            .env("HOME", root.join("home"))
            .env("FROST_PARTS_FROM", format!("file://{}", frost_platform::slashed(&root.join("parts"))))
            .output()
            .unwrap()
    };
    let said = install(&["--agent", "codex", "game"]);
    let told = String::from_utf8_lossy(&said.stderr);
    assert!(!said.status.success());
    assert!(told.contains("is not there (HTTP 404): no Coldwave download is published at"), "{told}");
    assert!(!home.exists() && fs::read_dir(&work).unwrap().count() == 0);
    // The stand-in download: this frost and SHA256SUMS in one folder, as scripts/release packs it.
    let uname = |flag| String::from_utf8(Command::new("uname").arg(flag).output().unwrap().stdout).unwrap();
    let system = match (uname("-s").trim(), uname("-m").trim()) {
        ("Darwin", "arm64") => "macos-arm64",
        ("Darwin", _) => "macos-x64",
        (_, "x86_64") => "linux-x64",
        _ => "linux-arm64",
    };
    let name = format!("coldwave-0.0.0-test-{system}");
    let packed = root.join("packed").join(&name);
    fs::create_dir_all(&packed).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_frost"), packed.join("frost")).unwrap();
    fs::write(packed.join("SHA256SUMS"), "").unwrap();
    let releases = site.join("releases/0.0.0-test");
    fs::create_dir_all(&releases).unwrap();
    let archive = releases.join(format!("{name}.tar.gz"));
    let tar =
        Command::new("tar").arg("-czf").arg(&archive).arg(&name).current_dir(root.join("packed")).status();
    assert!(tar.unwrap().success());
    let sum = frost_assets::sha256::sha256(&fs::read(&archive).unwrap()).replace("sha256:", "");
    fs::write(releases.join(format!("{name}.tar.gz.sha256")), format!("{sum}  {name}.tar.gz\n")).unwrap();
    fs::write(site.join("releases/latest.txt"), "0.0.0-test\n").unwrap();
    let said = install(&["--agent", "codex", "game"]);
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    assert_eq!(fs::read_to_string(home.join(".installed")).unwrap(), format!("{name}.tar.gz\n"));
    let game = work.join("game");
    let installed = frost_platform::slashed(&fs::canonicalize(home.join("frost")).unwrap());
    assert!(fs::read_to_string(game.join(".codex/config.toml"))
        .unwrap()
        .contains(&serde_json::to_string(&installed).unwrap()));
    assert!(game.join(".agents/skills/frost-core/SKILL.md").is_file());
    let said = install(&["--agent", "claude", "game"]);
    let out = String::from_utf8_lossy(&said.stdout);
    assert!(
        said.status.success() && out.contains("already, the newest") && out.contains("wrote ./.mcp.json"),
        "{out}"
    );
    assert!(
        game.join(".codex/config.toml").is_file()
            && game.join(".claude/skills/frost-core/SKILL.md").is_file()
    );
    // The part: the same stand-in under the name this frost's own version gives its
    // download with C#, its players' stamp saying it was built from this frost's source.
    let version = Command::new(home.join("frost")).arg("--version").output().unwrap().stdout;
    let version = String::from_utf8(version).unwrap();
    let words: Vec<&str> = version.split_whitespace().collect();
    let part = format!("coldwave-{}-{}-{system}-csharp", words[1], words[2]);
    let source = version.split("source ").nth(1).unwrap().split(')').next().unwrap();
    let packed = root.join("packed").join(&part);
    fs::create_dir_all(packed.join("players")).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_frost"), packed.join("frost")).unwrap();
    fs::write(packed.join("players/source.txt"), format!("{source}\n")).unwrap();
    fs::create_dir_all(root.join("parts")).unwrap();
    let archive = root.join("parts").join(format!("{part}.tar.gz"));
    let tar =
        Command::new("tar").arg("-czf").arg(&archive).arg(&part).current_dir(root.join("packed")).status();
    assert!(tar.unwrap().success());
    let sum = frost_assets::sha256::sha256(&fs::read(&archive).unwrap()).replace("sha256:", "");
    fs::write(root.join("parts").join(format!("{part}.tar.gz.sha256")), format!("{sum}  {part}.tar.gz\n"))
        .unwrap();
    let said = install(&["--csharp", "--yes"]);
    let out = String::from_utf8_lossy(&said.stdout);
    assert!(said.status.success(), "{out}{}", String::from_utf8_lossy(&said.stderr));
    // A frost that compiles C# itself is the part already and fetches nothing.
    let fetched = root.join("home/.coldwave/parts/csharp").join(&part).join("frost");
    assert!(out.contains("csharp is here already: this frost") || fetched.is_file(), "{out}");
    // The part's frost here is a plain one: it runs the command itself, never handing on.
    let after =
        Command::new(home.join("frost")).arg("--version").env("HOME", root.join("home")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&after.stdout), version);
    fs::remove_dir_all(root).unwrap();
}
