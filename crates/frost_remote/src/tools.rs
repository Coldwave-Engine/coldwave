//! Which tools an MCP client is listed. Every command of the catalogue is an MCP tool,
//! and listing all of them cost a client about 90 KB of descriptions before its first
//! call (108 tools, about 22,000 tokens, in a client that does not defer tools). A client
//! is listed the core of the loop at first, [`CORE`], about an eighth of that; `tools.more`
//! opens a group (the part of a command's name before its dot) for its connection, and
//! `frost mcp --tools all` lists every tool from the start. Any tool can be called
//! whether it is listed or not.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};

use crate::catalogue::CATALOGUE;
use crate::error::RemoteError;

/// The commands every MCP client is listed: the loop of making a change and proving it.
/// What `game.try` does in one call (`input.set`, `game.step`, a read) and what
/// `change.prove` does (`change.test`, copies) is not listed beside it: a model listed both
/// takes the many calls, and a client that does not defer tools carries every listed tool's
/// schema in every request. Going to a recorded step (`game.seek`), a field's series and
/// profiling are not the loop of a change; `tools.more` opens any of them.
pub const CORE: &[&str] = &[
    "reference.read",
    "reference.search",
    "tools.more",
    "game.info",
    "game.check",
    "game.try",
    "game.playtest",
    "world.query",
    "world.get",
    "frame.capture",
    "change.prove",
];

static EVERY: AtomicBool = AtomicBool::new(false);

/// Lists every tool to every MCP client of this process (`frost mcp --tools all`).
pub fn list_every_tool() {
    EVERY.store(true, Ordering::Relaxed);
}

/// The group of a command: its name's part before the dot; `setup` for a command with
/// no dot (`doctor`).
pub(crate) fn group(command: &str) -> &str {
    match command.split_once('.') {
        Some((group, _)) => group,
        None => "setup",
    }
}

/// Whether the command is listed to a connection that opened `opened`.
pub(crate) fn listed(command: &str, opened: &std::collections::BTreeSet<String>) -> bool {
    EVERY.load(Ordering::Relaxed)
        || CORE.contains(&command)
        || opened.contains("all")
        || opened.contains(group(command))
}

/// `tools.more`: the group's tools, or the groups there are when it is none of them.
pub(crate) fn more(asked: &str) -> Result<Value, RemoteError> {
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    for command in CATALOGUE {
        *groups.entry(group(command.name)).or_default() += 1;
    }
    if asked != "all" && !groups.contains_key(asked) {
        let known: Vec<String> = groups.iter().map(|(group, count)| format!("{group} ({count})")).collect();
        return Err(RemoteError::BadParams {
            command: "tools.more".into(),
            problem: format!(
                "\"group\" is \"{asked}\", which is no group. The groups: {}, or all.",
                known.join(", ")
            ),
        });
    }
    let tools: Vec<String> = CATALOGUE
        .iter()
        .filter(|command| asked == "all" || group(command.name) == asked)
        .map(|command| command.name.replace('.', "_"))
        .collect();
    Ok(json!({"group": asked, "tools": tools, "groups": groups}))
}
