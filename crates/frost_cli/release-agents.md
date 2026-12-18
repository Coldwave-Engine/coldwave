# Coldwave: this folder is the toolchain

This folder is `frost`, the players it exports games with (`players/`) and the
templates games start from (`templates/`). It is not a game: make one, and work
inside it.

    ./frost doctor          is this machine ready (PATH, quarantine, .NET for C#)
    ./frost new mygame      a game to start from (`./frost new --list` names the templates)
    cd mygame

The game's folder has its own `AGENTS.md`, its skills in `.claude/skills/`, and
`.mcp.json`, which starts this `frost` by its absolute path as an MCP server for the
game. Read that `AGENTS.md` next. `./frost reference` is the scripting reference;
`./frost help` lists the commands a game is made with; `./frost reference words`
says what each word of the engine means.

Keep this folder together: `frost` reads `players/` and `templates/` from beside itself
(a link to `frost` is followed; a copy is not).
