//! The reference is fetched identically from a shell and an editor.
use std::process::Command;

fn reference(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_frost")).arg("reference").args(args).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn default_is_small_and_the_old_reference_is_still_available() {
    let core = reference(&[]);
    assert!(core.contains("frost reference --search"));
    assert!(!core.contains("### Meshes"));
    assert_eq!(reference(&["--all"]), include_str!("../../../docs/scripting.md"));
}

#[test]
fn pages_entries_and_search_are_available_without_a_game() {
    let page = reference(&["sound"]);
    assert!(page.contains("sound.play"));
    let entry = reference(&["sound.play"]);
    assert!(entry.contains("hit.wav"));
    assert!(!entry.contains("| `music.stop"));
    let search = reference(&["--search", "sound.play"]);
    assert!(search.lines().next().unwrap().contains("[sound]"));
    assert_eq!(search, reference(&["--search", "sound.play"]));
}

/// `frost reference csharp.calls`, which docs/csharp.md sends a C# author to: the whole
/// table of what a C# script writes for each Luau call (the r422 release had no such entry).
#[test]
fn the_table_of_csharp_calls_is_an_entry_of_its_own() {
    let table = reference(&["csharp.calls"]);
    assert!(table.starts_with("# csharp.calls\n"), "{table}");
    assert!(table.contains("| Luau | C# |") && table.contains("| `sound.play` |"), "{table}");
    assert!(table.lines().filter(|line| line.starts_with("| `")).count() > 50, "a row a call");
    assert!(include_str!("../../../docs/csharp.md").contains("`frost reference csharp.calls`"));
}

#[test]
fn check_errors_give_a_fetchable_call() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference-check-error");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.toml"), "scene = 'scene.toml'\nscripts = ['main.luau']\n").unwrap();
    std::fs::write(folder.join("scene.toml"), "[hero]\nTransform = {}\nRect = {}\n").unwrap();
    std::fs::write(
        folder.join("main.luau"),
        "function on_scene(name)\nset(find('hero'), 'Rect', 'w', 'wrong')\nend\nfunction step(dt) end\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .arg("check")
        .arg(folder.join("game.toml"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("E0302") && text.contains("main.luau") && text.contains("frost reference set"),
        "{text}"
    );
    assert!(reference(&["set"]).contains("```lua"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn generated_pages_match_and_the_core_example_plays() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let core = reference(&[]);
    assert_eq!(core, std::fs::read_to_string(root.join("docs/reference/core.md")).unwrap());
    for (name, _) in frost_remote::reference::PAGES {
        assert_eq!(
            reference(&[name]),
            std::fs::read_to_string(root.join(format!("docs/reference/{name}.md"))).unwrap(),
            "{name}"
        );
    }
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference-core-example");
    std::fs::create_dir_all(&folder).unwrap();
    let blocks: Vec<_> = core.split("```").skip(1).step_by(2).collect();
    for (file, marker) in
        [("game.toml", "# game.toml"), ("scene.toml", "# scene.toml"), ("main.luau", "-- main.luau")]
    {
        let block = blocks.iter().find(|s| s.contains(marker)).unwrap();
        std::fs::write(folder.join(file), block.split_once('\n').unwrap().1).unwrap();
    }
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "2", "--state"])
        .arg(folder.join("game.toml"))
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(String::from_utf8_lossy(&run.stdout).contains("steps: 2"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn budgets_enforce_the_default_and_every_page_at_the_limit() {
    use frost_remote::reference::{core, read, tokens, PAGES};

    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference-budget-limits");
    std::fs::create_dir_all(&folder).unwrap();
    let core_count = tokens(&core());
    let pages: Vec<_> = PAGES.iter().map(|(name, _)| (*name, tokens(&read(name).unwrap()))).collect();
    let largest = pages.iter().map(|(_, count)| *count).max().unwrap();
    let run = |core_limit, page_limit| {
        std::fs::write(
            folder.join("budgets.toml"),
            format!("[api]\nscript_reference_core_tokens = {core_limit}\nscript_reference_page_tokens = {page_limit}\n"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["budgets", "--root"])
            .arg(&folder)
            .output()
            .unwrap();
        (output.status.success(), String::from_utf8(output.stdout).unwrap())
    };
    let (ok, said) = run(core_count, largest);
    assert!(ok, "{said}");
    for (name, count) in &pages {
        assert!(said.contains(&format!("reference page `{name}` has {count} tokens")), "{said}");
    }
    // Each page must fail independently, including pages smaller than the largest.
    let (ok, said) = run(core_count, 0);
    assert!(!ok, "{said}");
    for (name, count) in &pages {
        assert!(
            said.contains(&format!("FAIL  reference page `{name}` has {count} tokens; the limit is 0.")),
            "{said}"
        );
    }
    let (ok, said) = run(core_count, largest - 1);
    assert!(!ok && said.contains("FAIL  api.script_reference_page_tokens"), "{said}");
    let (ok, said) = run(core_count - 1, largest);
    assert!(!ok && said.contains("FAIL  api.script_reference_core_tokens"), "{said}");
    assert!(!said.contains("FAIL  api.script_reference_page_tokens"), "{said}");
    std::fs::remove_dir_all(folder).unwrap();
}
