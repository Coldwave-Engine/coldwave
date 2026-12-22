//! The harnesses `frost new --agent` and `frost skills --here --agent` set a game up for,
//! each with the files that harness reads, as its makers document them (read 17 Dec 2026):
//!
//! - Claude Code: skills in `.claude/skills`, the project's MCP servers in `.mcp.json`
//!   (code.claude.com/docs/en/skills, code.claude.com/docs/en/mcp).
//! - Codex: skills in `.agents/skills`, the project's MCP servers in `.codex/config.toml`,
//!   read once the person trusts the project (learn.chatgpt.com/docs/build-skills,
//!   learn.chatgpt.com/docs/extend/mcp).
//! - Cursor: skills in `.cursor/skills`, the project's MCP servers in `.cursor/mcp.json`,
//!   where `${workspaceFolder}` is the folder holding `.cursor`
//!   (cursor.com/docs/context/skills and /mcp, now served as Grok Build's pages).
//!
//! All three read `AGENTS.md`. Each server is this `frost` by its absolute path, so a harness
//! needs no `frost` on its PATH.

use super::Files;

/// One harness: its name on the command line, its name for people, where it finds skills,
/// and its MCP file with what goes in it for the `frost` at `command` (a JSON string).
pub(crate) struct Agent {
    pub(crate) name: &'static str,
    pub(crate) title: &'static str,
    pub(crate) skills: &'static str,
    pub(crate) mcp: &'static str,
    server: fn(&str) -> String,
}

pub(crate) const AGENTS: [Agent; 3] = [
    Agent {
        name: "claude",
        title: "Claude Code",
        skills: ".claude/skills",
        mcp: ".mcp.json",
        server: claude,
    },
    Agent {
        name: "codex",
        title: "Codex",
        skills: ".agents/skills",
        mcp: ".codex/config.toml",
        server: codex,
    },
    Agent {
        name: "cursor",
        title: "Cursor",
        skills: ".cursor/skills",
        mcp: ".cursor/mcp.json",
        server: cursor,
    },
];

/// The harness a game is set up for when none is named: what `frost new` always wrote.
pub(crate) const DEFAULT: &Agent = &AGENTS[0];

fn claude(command: &str) -> String {
    format!(
        "{{\n  \"mcpServers\": {{\n    \"frost\": {{\n      \"type\": \"stdio\",\n      \"command\": {command},\n      \"args\": [\"mcp\", \"game.toml\"]\n    }}\n  }}\n}}\n"
    )
}

/// TOML's basic string takes JSON's escapes, so the quoted path is the same text.
fn codex(command: &str) -> String {
    format!(
        "# The game's MCP server, written by `frost skills --here --agent codex`.\n[mcp_servers.frost]\ncommand = {command}\nargs = [\"mcp\", \"game.toml\"]\n"
    )
}

fn cursor(command: &str) -> String {
    format!(
        "{{\n  \"mcpServers\": {{\n    \"frost\": {{\n      \"type\": \"stdio\",\n      \"command\": {command},\n      \"args\": [\"mcp\", \"${{workspaceFolder}}/game.toml\"]\n    }}\n  }}\n}}\n"
    )
}

/// This `frost` by its absolute path, quoted. Moving `frost` or the game: `frost skills
/// --here` writes it again, unless it was edited.
fn command() -> String {
    let exe = crate::parts::started();
    let command = exe.as_deref().map_or_else(|| "frost".to_owned(), frost_platform::slashed);
    serde_json::to_string(&command).unwrap_or_else(|_| "\"frost\"".into())
}

impl Agent {
    /// The harness named `name`.
    pub(crate) fn named(name: &str) -> Option<&'static Agent> {
        AGENTS.iter().find(|agent| agent.name == name)
    }

    /// The names, for a message: `claude, codex or cursor`.
    pub(crate) fn names() -> String {
        let names: Vec<_> = AGENTS.iter().map(|agent| agent.name).collect();
        format!("{} or {}", names[..names.len() - 1].join(", "), names[names.len() - 1])
    }

    /// What this harness's MCP file holds for this `frost`.
    pub(crate) fn server(&self) -> String {
        (self.server)(&command())
    }

    /// The game's files for this harness: its MCP file and, under its skills folder, the
    /// core skill and each other skill `record` holds there. Every skill's name and
    /// description is listed to the model in every request it makes, so a game starts
    /// with the one that indexes the rest; each other skill is a page of `frost reference`.
    pub(crate) fn files(&self, record: &Files) -> Files {
        let kept = |path: &str| {
            let folder = format!("{}/{}/", self.skills, path.split('/').next().unwrap_or_default());
            folder.ends_with("/frost-core/") || record.keys().any(|had| had.starts_with(&folder))
        };
        let mut files: Files = frost_remote::reference::skills()
            .into_iter()
            .filter(|(path, _)| kept(path))
            .map(|(path, text)| (format!("{}/{path}", self.skills), text))
            .collect();
        files.insert(self.mcp.into(), self.server());
        files
    }

    /// The harnesses a game's installation record holds files for, skills or MCP file, in
    /// [`AGENTS`]' order: one whose skills were all removed is still set up by its MCP file.
    pub(crate) fn installed(record: &Files) -> Vec<&'static Agent> {
        let holds =
            |agent: &Agent, path: &str| path == agent.mcp || path.starts_with(&format!("{}/", agent.skills));
        AGENTS.iter().filter(|agent| record.keys().any(|path| holds(agent, path))).collect()
    }
}
