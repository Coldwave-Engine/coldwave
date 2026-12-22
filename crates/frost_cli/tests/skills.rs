//! The files a harness actually discovers, installed through the public CLI.
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn frost(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(root).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn installs_identical_skills_and_keeps_a_person_s_harness_files() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-install");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    frost(&root, &["skills", "--out", "one"]);
    frost(&root, &["skills", "--out", "two"]);
    for (path, contents) in frost_remote::reference::skills() {
        assert_eq!(fs::read_to_string(root.join("one").join(&path)).unwrap(), contents);
        assert_eq!(fs::read_to_string(root.join("two").join(&path)).unwrap(), contents);
    }
    assert_eq!(
        fs::read(root.join("one/.frost-skills.json")).unwrap(),
        fs::read(root.join("two/.frost-skills.json")).unwrap()
    );
    fs::write(root.join("game.toml"), "scene = \"scene.toml\"\n").unwrap();
    fs::write(root.join("scene.toml"), "").unwrap();
    fs::write(root.join("AGENTS.md"), "My rules\n").unwrap();
    fs::write(root.join(".mcp.json"), "My servers\n").unwrap();
    let said = frost(&root, &["skills", "--here"]);
    assert!(said.contains("kept ./AGENTS.md"));
    assert!(said.contains("kept ./.mcp.json"));
    assert_eq!(fs::read_to_string(root.join("AGENTS.md")).unwrap(), "My rules\n");
    assert_eq!(fs::read_to_string(root.join(".mcp.json")).unwrap(), "My servers\n");
    // A game starts with the core skill alone; one added stays when installed again.
    assert!(!root.join(".claude/skills/frost-physics").exists());
    frost(&root, &["skills", "add", "frost-physics"]);
    let skill = root.join(".claude/skills/frost-physics/SKILL.md");
    fs::write(&skill, "My physics notes\n").unwrap();
    assert!(frost(&root, &["skills", "--here"]).contains("kept ./.claude/skills/frost-physics/SKILL.md"));
    assert_eq!(fs::read_to_string(skill).unwrap(), "My physics notes\n");
    let core = root.join(".claude/skills/frost-core/SKILL.md");
    fs::write(&core, "My notes\n").unwrap();
    assert!(frost(&root, &["skills", "--here"]).contains("kept ./.claude/skills/frost-core/SKILL.md"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_new_game_s_mcp_registration_runs_and_fetches_pages_calls_and_search() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-mcp");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    frost(&root, &["new", "game", "--template", "blank"]);
    let game = root.join("game");
    let config: Value = serde_json::from_str(&fs::read_to_string(game.join(".mcp.json")).unwrap()).unwrap();
    let server = &config["mcpServers"]["frost"];
    // This `frost` by its absolute path: a harness needs no `frost` on its PATH.
    let exe = fs::canonicalize(env!("CARGO_BIN_EXE_frost")).unwrap();
    assert_eq!(server["command"], frost_platform::slashed(&exe));
    assert_eq!(server["type"], "stdio");
    let args: Vec<_> = server["args"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(args, ["mcp", "game.toml"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&game)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let requests = [
        (
            "initialize",
            json!({"protocolVersion":"2025-11-25", "capabilities":{}, "clientInfo":{"name":"test","version":"1"}}),
        ),
        ("tools/list", json!({})),
        ("tools/call", json!({"name":"reference_read", "arguments":{"name":"physics"}})),
        ("tools/call", json!({"name":"reference_read", "arguments":{"name":"sound.play"}})),
        ("tools/call", json!({"name":"reference_search", "arguments":{"words":"point light"}})),
    ];
    for (id, (method, params)) in requests.iter().enumerate() {
        writeln!(input, "{}", json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params})).unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> =
        String::from_utf8(output.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), requests.len());
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    for name in ["reference_read", "reference_search"] {
        assert!(tools.iter().any(|t| t["name"] == name));
    }
    for (i, text) in [
        (2, frost_remote::reference::read("physics").unwrap()),
        (3, frost_remote::reference::read("sound.play").unwrap()),
        (4, frost_remote::reference::search("point light")),
    ] {
        assert_eq!(replies[i]["result"]["structuredContent"]["text"], text);
    }
    assert!(game.join(".claude/skills/frost-core/SKILL.md").is_file());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn port_skills_install_beside_the_reference_skills_and_carry_their_tools() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-port");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let port = Path::new(env!("CARGO_MANIFEST_DIR")).join("port");
    frost(&root, &["skills", "--port", "--all", "--out", "skills"]);
    for (engine, tool) in [
        ("unity", "unity_scene.py"),
        ("godot", "godot_scene.py"),
        ("defold", "defold_scene.py"),
        ("unreal", "unreal_input.py"),
    ] {
        let dir = root.join("skills").join(format!("port-from-{engine}"));
        let skill = fs::read_to_string(dir.join("SKILL.md")).unwrap();
        assert_eq!(skill, fs::read_to_string(port.join(engine).join("SKILL.md")).unwrap());
        assert!(skill.starts_with(&format!("---\nname: port-from-{engine}\ndescription: Use when ")));
        assert_eq!(
            fs::read_to_string(dir.join(tool)).unwrap(),
            fs::read_to_string(port.join(engine).join(tool)).unwrap()
        );
        for common in
            ["loop.md", "coldwave_scene.py", "port_status.py", "port_expect.py", "models.py", "gltf_scene.py"]
        {
            assert_eq!(
                fs::read_to_string(dir.join(common)).unwrap(),
                fs::read_to_string(port.join("common").join(common)).unwrap()
            );
        }
    }
    // The reference skills keep their own record: installing them retires no port skill.
    frost(&root, &["skills", "--out", "skills"]);
    assert!(root.join("skills/port-from-godot/godot_scene.py").is_file());
    assert!(root.join("skills/frost-core/SKILL.md").is_file());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bad_options_and_here_outside_a_game_write_nothing() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-args");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for args in [
        vec!["skills", "--here"],
        vec!["skills", "--out"],
        vec!["skills", "--here", "--out", "skills"],
        vec!["skills", "--port", "--here"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(&root).args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Usage: frost skills"));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    }
    fs::remove_dir_all(root).unwrap();
}

/// What is shipped to a maker names nothing of the engine's source tree: no file under
/// `crates/`, `docs/`, `fixtures/`, `demos/` or `stress/`, no Rust test file, no `cargo`
/// command. A download has none of them, so such a path leads nowhere. Shipped: every
/// skill `frost skills` and `frost skills --port` write, a game's AGENTS.md, the download's
/// own AGENTS.md and README, and the C# download's csharp.md.
#[test]
fn shipped_text_names_no_path_of_the_source_tree() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-shipped");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    frost(&root, &["skills", "--out", "skills"]);
    frost(&root, &["skills", "--port", "--all", "--out", "port"]);
    let mut shipped: Vec<(String, String)> = Vec::new();
    let mut folders = vec![root.join("skills"), root.join("port")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md") {
                shipped.push((path.display().to_string(), fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["crates/frost_cli/game-agents.md", "crates/frost_cli/release-agents.md", "docs/csharp.md"] {
        shipped.push((file.to_owned(), fs::read_to_string(engine.join(file)).unwrap()));
    }
    let release = fs::read_to_string(engine.join("scripts/release")).unwrap();
    let readme = release.split("README = \"\"\"").nth(1).unwrap().split("\"\"\"").next().unwrap();
    shipped.push(("the release README".to_owned(), readme.to_owned()));
    assert!(shipped.len() > 20, "{}", shipped.len());
    let mut found = Vec::new();
    for (file, text) in &shipped {
        for (number, line) in text.lines().enumerate() {
            let tree = [
                "crates/",
                "docs/",
                "fixtures/",
                "demos/",
                "stress/",
                "cargo build",
                "cargo test",
                "cargo run",
            ];
            let rust_test = line.split("tests/").skip(1).any(|after| {
                after
                    .split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '.'))
                    .next()
                    .is_some_and(|name| name.ends_with(".rs"))
            });
            if tree.iter().any(|path| line.contains(path)) || rust_test {
                found.push(format!("{file}:{}: {line}", number + 1));
            }
        }
    }
    assert!(found.is_empty(), "source-tree paths in shipped text:\n{}", found.join("\n"));
}

#[test]
fn port_detects_one_engine_and_prints_the_next_step() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-detect");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("ProjectSettings")).unwrap();
    fs::write(root.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.0").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&root)
        .args(["skills", "--port"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.ends_with("next: ask your agent \"Port this game to Coldwave\"\n"), "{said}");
    assert!(root.join(".claude/skills/port-from-unity/SKILL.md").is_file());
    for engine in ["godot", "defold", "unreal"] {
        assert!(!root.join(format!(".claude/skills/port-from-{engine}/SKILL.md")).exists());
    }
    fs::remove_file(root.join("ProjectSettings/ProjectVersion.txt")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&root)
        .args(["skills", "--port"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("help: --engine"));
    fs::remove_dir_all(root).unwrap();
}

/// `tools/plugins` is what `frost skills --plugins` writes, file for file: the skills a game
/// gets, as a plugin for Claude Code, Codex and Cursor. Made again by
/// `rm -rf tools/plugins && cargo run -p frost_cli -- skills --plugins tools/plugins`.
#[test]
fn the_plugins_folder_is_what_frost_writes() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("skills-plugins");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    frost(&root, &["skills", "--plugins", "made"]);
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/plugins");
    let (made, kept) = (every_file(&root.join("made")), every_file(&kept));
    let stale: Vec<_> = made
        .symmetric_difference(&kept)
        .map(|(path, _)| path.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(
        stale.is_empty(),
        "tools/plugins is stale; make it again: rm -rf tools/plugins && cargo run -p frost_cli -- skills --plugins tools/plugins\n{}",
        stale.join("\n")
    );
    // The skills are a game's, once, under the plugin's `skills/`.
    for (path, text) in frost_remote::reference::skills() {
        assert!(made.contains(&(format!("coldwave/skills/{path}"), text)), "{path}");
    }
    // Every manifest reads as JSON and names the plugin's folder.
    for file in [
        ".claude-plugin/marketplace.json",
        ".cursor-plugin/marketplace.json",
        ".agents/plugins/marketplace.json",
    ] {
        let (_, text) = made.iter().find(|(path, _)| path == file).unwrap();
        let read: Value = serde_json::from_str(text).unwrap();
        assert_eq!(read["name"], "coldwave");
        assert!(text.contains("\"./coldwave\""), "{file}");
    }
    // A folder that is not empty is refused, and left as it was.
    let refused = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&root)
        .args(["skills", "--plugins", "made"])
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("not empty"));
    fs::remove_dir_all(root).unwrap();
}

/// Every file under `root` with its text, by its path from there.
fn every_file(root: &Path) -> std::collections::BTreeSet<(String, String)> {
    let mut found = std::collections::BTreeSet::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            match entry.path().is_dir() {
                true => folders.push(entry.path()),
                false => {
                    let path = frost_platform::slashed(entry.path().strip_prefix(root).unwrap());
                    found.insert((path, fs::read_to_string(entry.path()).unwrap()));
                }
            }
        }
    }
    found
}
