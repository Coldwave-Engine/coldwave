//! Counts the recorded fixture projects `frost test` plays, for replay and restore checks.
use std::{fs, path::Path};

/// Every project file with a `replay` under `root`, at any depth, as `frost test` finds
/// them (a feature's opt-in examples below its fixture, sky/physical; the games of a
/// group of fixtures, port/godot-mini-frost). Games in C# count only in a build with C#
/// (the `dotnet` feature): a `frost` without it skips them and does not count them.
pub fn count(root: &Path) -> usize {
    fn csharp(text: &str) -> bool {
        let Some((_, after)) =
            text.split_once("\nscripts").or_else(|| text.strip_prefix("scripts").map(|rest| ("", rest)))
        else {
            return false;
        };
        let list = after.trim_start().strip_prefix('=').and_then(|rest| rest.split_once(']'));
        list.is_some_and(|(list, _)| {
            list.lines().any(|line| line.split('#').next().unwrap_or("").contains(".cs\""))
        })
    }
    fs::read_dir(root)
        .unwrap()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            !name.starts_with('.') && name != "target" && name != "export"
        })
        .map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                return count(&path);
            }
            let recorded = path.extension().is_some_and(|extension| extension == "toml")
                && fs::read_to_string(&path).is_ok_and(|text| {
                    text.lines().any(|line| line.starts_with("replay ="))
                        && (cfg!(feature = "dotnet") || !csharp(&text))
                });
            usize::from(recorded)
        })
        .sum()
}
