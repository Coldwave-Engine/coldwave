## Read, drive and inspect

`frost dev game.toml` plays and exposes a local protocol port. `frost serve game.toml`
serves JSON-RPC, one object per line on standard input/output; `frost mcp game.toml`
serves the same catalogue as MCP tools. Join an editor's session with
`frost mcp --join-file PATH`. A planning hand can read documentation without changing
its game. Use the join file the editor supplies; tokens belong to that session.

`frost protocol` lists commands; `frost protocol world.get` describes one.
`frost reference protocol.world.get` fetches the same declaration. Inside the editor:
`reference.read {name: "protocol.world.get"}`. Script names and protocol names can
differ: `get` is a script call, `protocol.world.get` is the protocol declaration.

Start with `game.info`, `world.entities`, `world.components`, `world.get` and
`script.state`. `input.set` holds actions and `game.step` advances; `game.seek`
replays the project's recording. `frame.capture` takes a picture; `frame.at` picks
what is there. `game.check` checks files; `game.playtest` says whether the game can still
be won: its pilot plays it from the start to won, lost or stuck (`frost reference playtest`).
`game.snapshot` and `game.restore` support trials.
`blame.on`, `blame.value` and `profile.steps` explain writes and time;
`blame.input` says where a key or a press that did nothing went.
`profile.summary` says why frames are slow (the bound, the largest costs by script line
or render pass, the graphics card's time per pass); `profile.spikes` lists slow frames
with their causes, and with `wait_ms` waits for the next one. `fusion.inspect {script?,
method?}` says why a game's C# is slow: each loop four rows at a time or one, why, and
`next`, the change that widens it; each engine call by line with its measured cost.
Fetch each declaration before using it: required fields, trust and limits are there.

To change the game and prove it in one ask, use `change.prove {says, edits, expect?}`:
the edits are played beside the game on its recording, nothing is written, and the
answer leads with how the run's ending changed, names every part that moved
(`differs_all`) and ends with the ask to make next. Write the edits once it passes.

## Bundled skills

`skills.search {query, limit?}` ranks names, descriptions and section headings across
reference and port skills; every word must match. `limit` is 1–10 (default 5), further
capped to fit 4 KB; `total` counts all matches. Refine the query for other results.
`skills.get {name, page?}` reads a skill in pages under 4 KB: `page` starts at 0,
`pages` is the count, and `file` names the file whose exact `text` this page holds.
Read every page and concatenate text per file to recover SKILL.md and its companions.
Both are reads, available to planning hands, and change no game state.

In a shell: `frost skills search physics`, `frost skills --list --json`,
`frost skills add frost-physics --json`, or `frost skills remove frost-physics --json`.
Use `--port` for port installs/lists and `--out DIR` for another skill folder.
`frost skills --index DIR` writes a static index and all bundled files for publication.

## Command names

