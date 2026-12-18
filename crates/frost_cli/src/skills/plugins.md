# The Coldwave plugin

The skills `frost new` puts in a game (the engine's reference: making, playing, testing
and exporting a game with `frost`), as a plugin for Claude Code, Codex and Cursor. This
folder is a marketplace each of the three reads. `frost skills --plugins DIR` writes it;
do not edit it by hand.

The plugin holds skills only. They run `frost`, which is not in it: install Coldwave and
put `frost` on your PATH first. A game's MCP server is the game's own: `frost new NAME
--agent claude|codex|cursor` writes it into a new game, and `frost skills --here --agent
NAME` into an existing one, naming the `frost` that serves it.

From the folder that holds this one:

| Harness | Install |
| --- | --- |
| Claude Code | `claude plugin marketplace add ./plugins`, then `claude plugin install coldwave@coldwave` |
| Codex | `codex plugin marketplace add ./plugins`, then `/plugins` in Codex and install `coldwave` |
| Cursor | copy `coldwave/` to `~/.cursor/plugins/local/coldwave`, then **Developer: Reload Window** |

Write the folder's own name for `plugins` where it has another.
