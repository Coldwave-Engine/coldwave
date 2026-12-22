//! Installs generated harness files, keeping the bytes last written as the update base.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path};

use crate::run::RunError;

mod port;
use frost_platform::slashed;

mod agents;
mod discovery;
mod manifest;
mod plugins;
pub(crate) use agents::{Agent, DEFAULT as DEFAULT_AGENT};

pub(crate) const HELP: &str = "Discovery: --list --json [--port] [--out DIR]; search WORDS; add NAME [--json]; remove NAME [--json]; --index DIR. Add/remove accept --port and --out DIR.\n--plugins DIR writes the reference skills as a plugin for Claude Code, Codex and Cursor, in an empty folder that is a marketplace for each.\nUsage: frost skills [--out DIR | --here [--agent claude|codex|cursor] | --port [--all | --engine ENGINE] [--out DIR]]\n\nWrites reference skills to DIR (default: .claude/skills).\n--here installs, beside game.toml, AGENTS.md and the core skill and MCP file of each harness\nthe game is set up for (Claude Code when none is): .claude/skills and .mcp.json;\nevery other skill is a reference page (`frost reference PAGE`), and one added with\n`frost skills add NAME` stays;\n--agent codex adds .agents/skills and .codex/config.toml; --agent cursor adds\n.cursor/skills and .cursor/mcp.json.\n--port detects Unity, Godot, Defold or Unreal and writes its port skill.\n--all writes all four; --engine selects one when detection is ambiguous.\nFor a port: run it in that game's project (Codex: --port --out .agents/skills).\nUpdates only files equal to the previous installation; reports preserved edits.\nKeep .frost-skills.json (.frost-port-skills.json) with the generated files so later\nversions can compare them.";
const USAGE: &str = "Usage: frost skills [--out DIR | --here [--agent claude|codex|cursor] | --port [--all | --engine ENGINE] [--out DIR]]";
const MANIFEST: &str = ".frost-skills.json";
const PORT_MANIFEST: &str = ".frost-port-skills.json";

pub(crate) type Files = BTreeMap<String, String>;

/// The reference skills alone, as `frost skills --out DIR` writes them.
pub(crate) fn files() -> Files {
    frost_remote::reference::skills().into_iter().collect()
}

/// A game's harness files for `agents`: each one's skills and MCP file, and `AGENTS.md`,
/// which all of them read. `record` is what the game's installation record holds: a
/// skill beyond the core that it holds (`frost skills add NAME`) stays.
pub(crate) fn game_files(agents: &[&Agent], record: &Files) -> Files {
    let mut files: Files = agents.iter().flat_map(|agent| agent.files(record)).collect();
    files.insert("AGENTS.md".into(), include_str!("../game-agents.md").into());
    files
}

/// The harnesses a game in `root` is set up for, with `asked` added: those its record
/// holds skills for, or the default when it holds none. Setting a game up for one harness
/// never takes another's files away.
pub(crate) fn agents_of(root: &Path, asked: Option<&'static Agent>) -> Vec<&'static Agent> {
    let mut agents = recorded(root).map(|record| Agent::installed(&record)).unwrap_or_default();
    match asked {
        Some(agent) if !agents.iter().any(|had| had.name == agent.name) => agents.push(agent),
        None if agents.is_empty() => agents.push(agents::DEFAULT),
        _ => (),
    }
    agents
}

pub(crate) fn port_files() -> Files {
    frost_remote::reference::port_skills()
}

fn failed(path: &Path, reason: impl ToString) -> RunError {
    RunError::Write { path: path.to_owned(), reason: reason.to_string() }
}

/// Refuse links and non-directory parents; a generated file never follows a link
/// into somebody else's files. Manifest paths are data, not trusted paths.
fn regular(root: &Path, relative: &str) -> bool {
    if fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_symlink()) {
        return false;
    }
    let mut path = root.to_owned();
    let parts: Vec<_> = Path::new(relative).components().collect();
    for (i, part) in parts.iter().enumerate() {
        if !matches!(part, Component::Normal(_)) {
            return false;
        }
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => return false,
            Ok(meta) if i + 1 < parts.len() && !meta.is_dir() => return false,
            Ok(meta) if i + 1 == parts.len() && !meta.is_file() => return false,
            Ok(_) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return false,
        }
    }
    !parts.is_empty()
}

fn install(root: &Path, wanted: Files) -> Result<usize, RunError> {
    install_as(root, wanted, MANIFEST, true)
}

/// Each set of generated files keeps its own record, so installing one never retires the
/// other. A file written, updated or left unchanged is named only when `verbose` (`frost new`
/// leaves them out of its summary); a file kept or removed is always named.
fn install_as(root: &Path, wanted: Files, record: &str, verbose: bool) -> Result<usize, RunError> {
    apply(root, wanted, record, verbose, false, None).map(|result| result.written.len() - result.removed)
}

fn apply(
    root: &Path,
    wanted: Files,
    record: &str,
    verbose: bool,
    quiet: bool,
    scope: Option<&str>,
) -> Result<discovery::Outcome, RunError> {
    if fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(failed(root, "the output folder is a link; choose a real folder"));
    }
    fs::create_dir_all(root).map_err(|e| failed(root, e))?;
    let manifest = root.join(record);
    if !regular(root, record) {
        return Err(failed(
            &manifest,
            "the installation record is not a regular file; choose another output folder",
        ));
    }
    let mut previous = manifest::read(root, record)?;
    let mut result = discovery::Outcome::default();
    // Retired generated files are removed only if still exactly ours.
    for (name, old) in previous.clone() {
        if wanted.contains_key(&name) || scope.is_some_and(|s| !name.starts_with(s)) {
            continue;
        }
        let path = root.join(&name);
        if regular(root, &name) && fs::read(&path).is_ok_and(|bytes| bytes == old.as_bytes()) {
            fs::remove_file(&path).map_err(|e| failed(&path, e))?;
            previous.remove(&name);
            result.removed += 1;
            result.written.push(name.clone());
            if !quiet {
                println!("removed {} (retired generated file)", slashed(&path));
            }
        } else {
            result.kept.push(name.clone());
            if !quiet {
                println!("kept {} (edited or deleted)", slashed(&path));
            }
        }
    }
    for (name, text) in wanted {
        let path = root.join(&name);
        if !regular(root, &name) {
            result.kept.push(name.clone());
            if !quiet {
                println!("kept {} (link or non-file path)", slashed(&path));
            }
            continue;
        }
        let existing = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(failed(&path, e)),
        };
        if existing.as_deref() == Some(text.as_bytes()) {
            previous.insert(name, text);
            if verbose {
                println!("unchanged {}", slashed(&path));
            }
            continue;
        }
        let safe = match (existing.as_deref(), previous.get(&name)) {
            (None, None) => true,
            (Some(bytes), Some(old)) => bytes == old.as_bytes(),
            _ => false,
        };
        if !safe {
            result.kept.push(name.clone());
            if !quiet {
                println!("kept {} (edited, deleted or not previously generated)", slashed(&path));
            }
            continue;
        }
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| failed(&path, e))?;
        fs::write(&path, &text).map_err(|e| failed(&path, e))?;
        if verbose {
            println!("{} {}", if existing.is_some() { "updated" } else { "wrote" }, slashed(&path));
        }
        result.written.push(name.clone());
        previous.insert(name, text);
    }
    manifest::write(root, record, &previous)?;
    Ok(result)
}

/// What `frost skills --here` would do in `root` now, worked out without writing.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Pending {
    /// Whether a previous installation is recorded there.
    pub(crate) installed: bool,
    /// Files it would write or update.
    pub(crate) writes: usize,
    /// Retired files it would remove.
    pub(crate) removes: usize,
    /// Files it would keep, being edited, deleted, links or not its own.
    pub(crate) kept: usize,
    /// Files already as this frost writes them.
    pub(crate) current: usize,
}

/// The installation record in `root`, when there is one that reads.
fn recorded(root: &Path) -> Option<Files> {
    if !root.join(MANIFEST).is_file() {
        return None;
    }
    manifest::read(root, MANIFEST).ok()
}

/// What `frost skills --here` would do in the game's folder `root`, by the same rules as
/// [`install_as`], reading only: `frost doctor` says it.
pub(crate) fn pending(root: &Path) -> Pending {
    let previous = recorded(root);
    let mut pending = Pending { installed: previous.is_some(), ..Pending::default() };
    let previous = previous.unwrap_or_default();
    let wanted = game_files(&agents_of(root, None), &previous);
    for (name, old) in &previous {
        if wanted.contains_key(name) || !regular(root, name) {
            continue;
        }
        match fs::read(root.join(name)).is_ok_and(|bytes| bytes == old.as_bytes()) {
            true => pending.removes += 1,
            false => pending.kept += 1,
        }
    }
    for (name, text) in &wanted {
        if !regular(root, name) {
            pending.kept += 1;
            continue;
        }
        let existing = fs::read(root.join(name)).ok();
        if existing.as_deref() == Some(text.as_bytes()) {
            pending.current += 1;
            continue;
        }
        let safe = match (existing.as_deref(), previous.get(name)) {
            (None, None) => true,
            (Some(bytes), Some(old)) => bytes == old.as_bytes(),
            _ => false,
        };
        match safe {
            true => pending.writes += 1,
            false => pending.kept += 1,
        }
    }
    pending
}

/// Whether the file `name` in `root` is as `frost skills` last wrote it there (and so
/// would be written again), or there is no record to say.
pub(crate) fn installed_as_written(root: &Path, name: &str) -> bool {
    let Some(previous) = recorded(root) else { return true };
    match (previous.get(name), fs::read(root.join(name))) {
        (Some(old), Ok(bytes)) => bytes == old.as_bytes(),
        _ => false,
    }
}

/// Harness installation for a new game and `--here` is exactly the same operation: the
/// files of every harness the game is set up for, `agent` among them (see [`agents_of`]).
/// `verbose`: name each file as it is written.
pub(crate) fn game(root: &Path, agent: Option<&'static Agent>, verbose: bool) -> Result<usize, RunError> {
    let wanted = game_files(&agents_of(root, agent), &recorded(root).unwrap_or_default());
    install_as(root, wanted, MANIFEST, verbose)
}

/// The harness `--agent NAME` names.
pub(crate) fn agent_named(name: Option<&String>, usage: &'static str) -> Result<&'static Agent, RunError> {
    let name =
        name.ok_or_else(|| RunError::Usage(format!("`--agent` needs {} after it.", Agent::names()), usage))?;
    Agent::named(name).ok_or_else(|| {
        RunError::Usage(
            format!("`--agent {name}` is not a harness frost sets up: write {}.", Agent::names()),
            usage,
        )
    })
}

pub(crate) fn skills(args: &[String]) -> Result<(), RunError> {
    if discovery::handles(args) {
        return discovery::run(args);
    }
    match args {
        [] => install(Path::new(".claude/skills"), files()).map(|_| ()),
        [flag, rest @ ..] if flag == "--port" => port::run(rest),
        [flag, dir] if flag == "--plugins" && !dir.starts_with('-') => plugins::write(Path::new(dir)),
        [flag, dir] if flag == "--out" && !dir.starts_with('-') => {
            install(Path::new(dir), files()).map(|_| ())
        }
        [flag, rest @ ..]
            if flag == "--here" && (rest.is_empty() || rest[0] == "--agent" && rest.len() <= 2) =>
        {
            let agent = match rest {
                [] => None,
                [_, name @ ..] => Some(agent_named(name.first(), USAGE)?),
            };
            if !Path::new("game.toml").is_file() {
                return Err(RunError::Usage(
                    "Run `frost skills --here` in the folder containing game.toml.".into(),
                    USAGE,
                ));
            }
            game(Path::new("."), agent, true).map(|_| ())
        }
        [flag] if flag == "--help" => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(RunError::Usage("Choose an output folder or --here, not both.".into(), USAGE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrades_compare_previous_bytes_and_preserve_edits_deletions_and_unknown_files() {
        let root = frost_platform::test_folder().join(format!("frost-skills-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let version = |value: &str| {
            ["same", "edited", "deleted", "retired", "retired-edited"]
                .map(|p| (format!("{p}/SKILL.md"), value.to_owned()))
                .into_iter()
                .collect()
        };
        install(&root, version("old")).unwrap();
        fs::write(root.join("edited/SKILL.md"), "my changes").unwrap();
        fs::write(root.join("retired-edited/SKILL.md"), "keep retired notes").unwrap();
        fs::remove_file(root.join("deleted/SKILL.md")).unwrap();
        fs::write(root.join("personal"), "my file").unwrap();
        let mut next = version("new");
        next.remove("retired/SKILL.md");
        next.remove("retired-edited/SKILL.md");
        next.insert("personal".into(), "generated".into());
        install(&root, next.clone()).unwrap();
        assert_eq!(fs::read_to_string(root.join("same/SKILL.md")).unwrap(), "new");
        assert_eq!(fs::read_to_string(root.join("edited/SKILL.md")).unwrap(), "my changes");
        assert!(!root.join("deleted/SKILL.md").exists());
        assert!(!root.join("retired/SKILL.md").exists());
        assert_eq!(fs::read_to_string(root.join("retired-edited/SKILL.md")).unwrap(), "keep retired notes");
        assert_eq!(fs::read_to_string(root.join("personal")).unwrap(), "my file");
        let manifest = fs::read(root.join(MANIFEST)).unwrap();
        install(&root, next).unwrap();
        assert_eq!(manifest, fs::read(root.join(MANIFEST)).unwrap());
        fs::write(root.join(MANIFEST), "broken").unwrap();
        assert!(install(&root, version("later")).is_err());
        assert_eq!(fs::read_to_string(root.join("same/SKILL.md")).unwrap(), "new");
        fs::remove_dir_all(root).unwrap();
    }
}
