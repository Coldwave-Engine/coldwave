//! The walkthroughs of the docs (`docs/guide/walk/`) are games the engine plays: every part
//! of an example a page includes is there, and every example a page builds comes to its
//! recorded run and its shots, so a step a person follows cannot go stale.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

/// Each `::: include examples/NAME/FILE#REGION` of a walkthrough page: (page, file, region).
fn includes() -> Vec<(String, String, Option<String>)> {
    let mut found = Vec::new();
    let mut pages: Vec<_> =
        fs::read_dir(docs().join("guide/walk")).unwrap().map(|e| e.unwrap().path()).collect();
    pages.sort();
    for page in pages {
        let text = fs::read_to_string(&page).unwrap();
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("::: include ") else { continue };
            let what = rest.split_whitespace().next().unwrap();
            let (file, region) = match what.split_once('#') {
                Some((file, region)) => (file, Some(region.to_owned())),
                None => (what, None),
            };
            found.push((page.display().to_string(), file.to_owned(), region));
        }
    }
    found
}

#[test]
fn every_part_a_walkthrough_includes_is_in_its_example() {
    let found = includes();
    assert!(!found.is_empty(), "the walkthroughs include their examples");
    for (page, file, region) in found {
        assert!(file.starts_with("examples/"), "{page} includes {file}, which no test plays");
        let text =
            fs::read_to_string(docs().join(&file)).unwrap_or_else(|_| panic!("{page}: no file {file}"));
        if let Some(region) = region {
            let opens = text.lines().any(|line| {
                line.split_whitespace()
                    .collect::<Vec<_>>()
                    .windows(2)
                    .any(|w| w == ["region", region.as_str()])
            });
            assert!(opens, "{page}: {file} has no region {region}");
        }
    }
}

#[test]
fn every_walkthrough_game_comes_to_its_recorded_run_and_shots() {
    let mut games: Vec<String> =
        includes().into_iter().map(|(_, file, _)| file.split('/').nth(1).unwrap().to_owned()).collect();
    games.sort();
    games.dedup();
    for game in games {
        let project = docs().join("examples").join(&game).join("game.toml");
        let output = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["test", project.to_str().unwrap()])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{game}: {said}{}", String::from_utf8_lossy(&output.stderr));
        assert!(
            said.contains(": ok: ") && said.contains(" steps to run checksum "),
            "{game} has a recorded run: {said}"
        );
    }
}
