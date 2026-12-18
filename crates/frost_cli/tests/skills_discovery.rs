//! Skill browsing, single installs, old records and undo through the public CLI.
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn frost(root: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(root).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}
fn root(name: &str) -> std::path::PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}
fn list(root: &Path, port: bool) -> Value {
    let mut args = vec!["skills", "--list", "--json", "--out", "skills"];
    if port {
        args.push("--port");
    }
    serde_json::from_str(&frost(root, &args)).unwrap()
}
fn status(rows: &Value, name: &str) -> String {
    rows.as_array().unwrap().iter().find(|r| r["name"] == name).unwrap()["status"].as_str().unwrap().into()
}
#[test]
fn list_add_upgrade_and_remove_preserve_other_skills_edits_and_deletions() {
    let root = root("skills-discovery");
    assert_eq!(status(&list(&root, false), "frost-core"), "new");
    assert!(!root.join("skills").exists(), "list writes nothing");
    let add = |name| -> Value {
        serde_json::from_str(&frost(&root, &["skills", "add", name, "--out", "skills", "--json"])).unwrap()
    };
    assert!(!add("frost-core")["written"].as_array().unwrap().is_empty());
    assert_eq!(add("frost-core"), json!({"written":[], "kept":[]}));
    add("frost-physics");
    let manifest = root.join("skills/.frost-skills.json");
    let saved: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(saved["version"], frost_remote::reference::skill_version());
    // An old flat manifest and an unchanged old file are eligible for upgrading.
    let mut old = saved["files"].clone();
    old["frost-core/SKILL.md"] = json!("old engine text");
    fs::write(root.join("skills/frost-core/SKILL.md"), "old engine text").unwrap();
    fs::write(&manifest, old.to_string()).unwrap();
    assert_eq!(status(&list(&root, false), "frost-core"), "newer");
    add("frost-core");
    assert_eq!(status(&list(&root, false), "frost-core"), "same");
    assert!(root.join("skills/frost-physics/SKILL.md").is_file());
    fs::write(root.join("skills/frost-core/SKILL.md"), "my notes").unwrap();
    assert_eq!(status(&list(&root, false), "frost-core"), "edited");
    assert_eq!(add("frost-core")["kept"], json!(["frost-core/SKILL.md"]));
    let removed: Value =
        serde_json::from_str(&frost(&root, &["skills", "remove", "frost-core", "--out", "skills", "--json"]))
            .unwrap();
    assert_eq!(removed["kept"], json!(["frost-core/SKILL.md"]));
    assert_eq!(fs::read_to_string(root.join("skills/frost-core/SKILL.md")).unwrap(), "my notes");
    frost(&root, &["skills", "remove", "frost-physics", "--out", "skills"]);
    assert!(!root.join("skills/frost-physics/SKILL.md").exists());
    assert_eq!(status(&list(&root, false), "frost-physics"), "new");
    add("frost-physics");
    fs::remove_file(root.join("skills/frost-physics/SKILL.md")).unwrap();
    assert_eq!(status(&list(&root, false), "frost-physics"), "edited");
    assert!(!add("frost-physics")["kept"].as_array().unwrap().is_empty());
    assert!(!root.join("skills/frost-physics/SKILL.md").exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn port_companions_are_listed_installed_and_removed_independently() {
    let root = root("skills-port-discovery");
    assert_eq!(list(&root, true).as_array().unwrap().len(), 4);
    frost(&root, &["skills", "add", "port-from-godot", "--port", "--out", "skills", "--json"]);
    assert_eq!(status(&list(&root, true), "port-from-godot"), "same");
    assert!(!root.join("skills/port-from-unity").exists());
    fs::write(root.join("skills/port-from-godot/godot_scene.py"), "personal converter").unwrap();
    let removed: Value = serde_json::from_str(&frost(
        &root,
        &["skills", "remove", "port-from-godot", "--port", "--out", "skills", "--json"],
    ))
    .unwrap();
    assert_eq!(removed["kept"], json!(["port-from-godot/godot_scene.py"]));
    assert!(!root.join("skills/port-from-godot/SKILL.md").exists());
    assert_eq!(
        fs::read_to_string(root.join("skills/port-from-godot/godot_scene.py")).unwrap(),
        "personal converter"
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn a_games_root_record_is_used_by_default() {
    let root = root("skills-here-discovery");
    fs::write(root.join("game.toml"), "").unwrap();
    frost(&root, &["skills", "--here"]);
    let rows: Value = serde_json::from_str(&frost(&root, &["skills", "--list", "--json"])).unwrap();
    assert_eq!(status(&rows, "frost-core"), "same");
    let agents = fs::read(root.join("AGENTS.md")).unwrap();
    frost(&root, &["skills", "remove", "frost-core"]);
    assert!(!root.join(".claude/skills/frost-core/SKILL.md").exists());
    frost(&root, &["skills", "add", "frost-core"]);
    assert!(root.join(".claude/skills/frost-core/SKILL.md").is_file());
    assert_eq!(agents, fs::read(root.join("AGENTS.md")).unwrap());
    assert!(!root.join(".claude/skills/.frost-skills.json").exists());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn search_is_ranked_and_index_contains_exact_bundled_files_and_hashes() {
    let root = root("skills-index-discovery");
    let result = frost(&root, &["skills", "search", "frost-physics"]);
    assert!(result.starts_with("frost-physics:"));
    assert!(frost(&root, &["skills", "search", "godot"]).contains("port-from-godot:"));
    frost(&root, &["skills", "--index", "site"]);
    let bytes = fs::read(root.join("site/index.json")).unwrap();
    let rows: Value = serde_json::from_slice(&bytes).unwrap();
    let catalog: Vec<_> = frost_remote::reference::skill_catalog(false)
        .into_iter()
        .chain(frost_remote::reference::skill_catalog(true))
        .collect();
    assert_eq!(rows.as_array().unwrap().len(), catalog.len());
    for skill in catalog {
        let row = rows.as_array().unwrap().iter().find(|r| r["name"] == skill.name).unwrap();
        let path = format!("{}/SKILL.md", skill.name);
        assert_eq!(row["url"], format!("https://coldwave.sh/skills/{path}"));
        assert_eq!(row["version"], frost_remote::reference::skill_version());
        assert_eq!(row["sha256"], frost_assets::sha256::sha256(skill.files[&path].as_bytes()));
        for (file, text) in skill.files {
            assert_eq!(fs::read_to_string(root.join("site").join(file)).unwrap(), text);
        }
    }
    frost(&root, &["skills", "--index", "site"]);
    assert_eq!(bytes, fs::read(root.join("site/index.json")).unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_requests_and_corrupt_records_never_change_installed_files() {
    let root = root("skills-invalid-discovery");
    for args in [
        vec!["skills", "add", "../frost-core", "--out", "skills"],
        vec!["skills", "add", "frost-core", "--list"],
        vec!["skills", "--index", "site", "--port"],
        vec!["skills", "--list", "--out"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(&root).args(args).output().unwrap();
        assert!(!out.status.success());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    }
    frost(&root, &["skills", "add", "frost-core", "--out", "skills"]);
    let skill = root.join("skills/frost-core/SKILL.md");
    let before = fs::read(&skill).unwrap();
    fs::write(root.join("skills/.frost-skills.json"), "not json").unwrap();
    for action in ["add", "remove"] {
        let out = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(&root)
            .args(["skills", action, "frost-core", "--out", "skills"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(before, fs::read(&skill).unwrap());
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_retired_skill_can_be_removed_using_its_old_record() {
    let root = root("skills-retired-discovery");
    fs::create_dir_all(root.join("skills/retired-skill")).unwrap();
    fs::write(root.join("skills/retired-skill/SKILL.md"), "old instructions").unwrap();
    fs::write(
        root.join("skills/.frost-skills.json"),
        json!({"retired-skill/SKILL.md":"old instructions"}).to_string(),
    )
    .unwrap();
    frost(&root, &["skills", "remove", "retired-skill", "--out", "skills"]);
    assert!(!root.join("skills/retired-skill/SKILL.md").exists());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn removal_keeps_links_and_never_touches_their_targets() {
    use std::os::unix::fs::symlink;
    let root = root("skills-links-discovery");
    frost(&root, &["skills", "add", "frost-core", "--out", "skills"]);
    let skill = root.join("skills/frost-core/SKILL.md");
    let target = root.join("personal.md");
    fs::rename(&skill, &target).unwrap();
    let bytes = fs::read(&target).unwrap();
    symlink(&target, &skill).unwrap();
    assert_eq!(status(&list(&root, false), "frost-core"), "edited");
    let result: Value =
        serde_json::from_str(&frost(&root, &["skills", "remove", "frost-core", "--out", "skills", "--json"]))
            .unwrap();
    assert_eq!(result["kept"], json!(["frost-core/SKILL.md"]));
    assert!(fs::symlink_metadata(&skill).unwrap().file_type().is_symlink());
    assert_eq!(fs::read(target).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn detected_port_and_discovery_share_the_versioned_record() {
    let root = root("skills-detected-discovery");
    fs::write(root.join("project.godot"), "").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(&root)
        .args(["skills", "--port", "--out", "skills"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("next:"));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "next: ask your agent \"Port this game to Coldwave\"\n"
    );
    let rows = list(&root, true);
    for engine in ["unity", "godot", "defold", "unreal"] {
        assert_eq!(
            status(&rows, &format!("port-from-{engine}")),
            if engine == "godot" { "same" } else { "new" }
        );
    }
    let record: Value =
        serde_json::from_slice(&fs::read(root.join("skills/.frost-port-skills.json")).unwrap()).unwrap();
    assert_eq!(record["version"], frost_remote::reference::skill_version());
    frost(&root, &["skills", "remove", "port-from-godot", "--port", "--out", "skills", "--json"]);
    assert_eq!(status(&list(&root, true), "port-from-godot"), "new");
    frost(&root, &["skills", "--port", "--all", "--out", "skills"]);
    let rows = list(&root, true);
    for row in rows.as_array().unwrap() {
        assert_eq!(row["status"], "same");
    }
    fs::remove_dir_all(root).unwrap();
}
