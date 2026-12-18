//! `frost skills --plugins DIR`: the reference skills a game gets, as one plugin each
//! harness that has plugins installs, in a folder that is a marketplace for all three.
//! The engine keeps its output in `tools/plugins`, held to this by a test.
//!
//! One plugin folder, `coldwave/`, with the skills once under `skills/`, and a manifest for
//! each reader, as their makers document them (read 17 Dec 2026):
//!
//! - `coldwave/plugin.json`: the Agent Plugin standard's manifest, which Codex reads as a
//!   portable plugin and Cursor as an Agent Plugin (developers.openai.com/plugins/build/plugins;
//!   cursor.com/docs/plugins, now served as Grok Build's pages).
//! - `coldwave/.claude-plugin/plugin.json`: Claude Code's (code.claude.com/docs/en/plugins-reference).
//!   No `version`, so an update reaches people without one being raised.
//!
//! And the marketplace each reads at the folder's top: `.claude-plugin/marketplace.json`
//! (Claude Code), `.agents/plugins/marketplace.json` (Codex) and
//! `.cursor-plugin/marketplace.json` (Cursor).
//!
//! The plugin carries no MCP server: that is a game's, written into the game by
//! `frost skills --here --agent` with the `frost` that serves it.
use super::*;
use serde_json::{json, Value};

const NAME: &str = "coldwave";
const ABOUT: &str =
    "Make, play, test and export Coldwave games with frost: the engine's reference as skills.";

fn pretty(value: Value) -> String {
    serde_json::to_string_pretty(&value).expect("JSON values serialize") + "\n"
}

/// Every file of the marketplace folder, by its path in it.
pub(super) fn files() -> Files {
    let mut files: Files = frost_remote::reference::skills()
        .into_iter()
        .map(|(path, text)| (format!("{NAME}/skills/{path}"), text))
        .collect();
    let author = json!({"name": "The Coldwave maintainers"});
    files.insert(
        format!("{NAME}/plugin.json"),
        pretty(json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
            "name": NAME,
            "description": ABOUT,
            "version": env!("CARGO_PKG_VERSION"),
            "author": author,
            "homepage": "https://coldwave.sh",
        })),
    );
    files.insert(
        format!("{NAME}/.claude-plugin/plugin.json"),
        pretty(
            json!({"name": NAME, "description": ABOUT, "author": author, "homepage": "https://coldwave.sh"}),
        ),
    );
    let entry = json!({"name": NAME, "source": format!("./{NAME}"), "description": ABOUT});
    files.insert(
        ".claude-plugin/marketplace.json".into(),
        pretty(json!({"name": NAME, "description": ABOUT, "owner": author, "plugins": [entry]})),
    );
    files.insert(
        ".cursor-plugin/marketplace.json".into(),
        pretty(json!({"name": NAME, "owner": author, "plugins": [entry]})),
    );
    files.insert(
        ".agents/plugins/marketplace.json".into(),
        pretty(json!({
            "name": NAME,
            "interface": {"displayName": "Coldwave"},
            "plugins": [{
                "name": NAME,
                "source": {"source": "local", "path": format!("./{NAME}")},
                "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"},
                "category": "Productivity",
            }],
        })),
    );
    files.insert("README.md".into(), include_str!("plugins.md").into());
    files
}

/// Writes the marketplace into `root`, which must be empty or not there yet: a folder that
/// held an older one is removed first, so no retired skill stays behind.
pub(super) fn write(root: &Path) -> Result<(), RunError> {
    if fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(failed(root, "the output folder is a link; choose a real folder"));
    }
    if fs::read_dir(root).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(failed(root, "the output folder is not empty; remove it or choose an empty one"));
    }
    for (name, text) in files() {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| failed(&path, e))?;
        fs::write(&path, text).map_err(|e| failed(&path, e))?;
    }
    println!("wrote the {NAME} plugin for Claude Code, Codex and Cursor in {}", slashed(root));
    Ok(())
}
