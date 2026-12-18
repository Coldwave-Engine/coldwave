# Making this game

Read the `frost-core` skill first, or start with `frost reference`: a small core and an index of pages and call names.
Fetch only what you need: `frost reference drawing`, `frost reference physics`,
`frost reference sound.play`, or `frost reference --search camera follow`.
In the editor use `reference.read {name: "drawing"}` and
`reference.search {words: "camera follow"}`. No engine source is needed.

Edit `game.toml`, scenes and scripts. `frost dev game.toml` plays with reload.
Run `frost check game.toml`, then `frost test game.toml`. Play new behaviour with
`frost run --headless --steps 600 --state --shot 600=shot.png game.toml` and inspect
the picture; `--input run.toml` plays `recording = [ { steps = 90, move_x = 1 },
{ steps = 1, jump = 1 } ]` instead of the game's own. `--state` prints only what the
scripts keep: read any field at a step, and who wrote it, with
`frost blame game.toml --input run.toml --step 600 hero.Transform.y`, or play input
and read the world in one MCP call, `game_try {inputs, read}`. To change the game and prove the change in one call, the MCP tool
`change_prove {says, edits, expect}` plays the edits beside the game on its recording
without writing them, says how the run's ending changed (`outcome`), names every part
that moved (`differs_all`) and gives the next call; write the edits once it passes.
Keep gameplay in components or `state`, not outer locals. Find entities
again in `on_scene` after changing scenes. Never replace kept golden pictures without
the owner's approval. `frost reference state` explains recordings and acceptance.

`frost reference --all` prints the whole reference as one text, every page at once.
`frost reference words` says what each word of the engine means (entity or thing,
recording, run, replay, accept, and the two meanings of player).

The skills and the MCP server are set up for each harness `frost new --agent` or
`frost skills --here --agent` named: Claude Code (`.claude/skills`, `.mcp.json`), Codex
(`.agents/skills`, `.codex/config.toml`, read once the project is trusted) or Cursor
(`.cursor/skills`, `.cursor/mcp.json`). Each server is `frost mcp game.toml`, naming the
`frost` that wrote it by its absolute path. Its reference tools are `reference_read` and
`reference_search` (the protocol's `reference.read` and `reference.search`). Run
`frost skills --here` after upgrading or moving frost or the game: it writes them again
with the new path; edited files are preserved and reported.
