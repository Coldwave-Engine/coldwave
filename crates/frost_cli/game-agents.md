# Making this game

The game's own files say how it works: `game.toml` (scene, scripts, components, input and
the recorded run), its scenes and its scripts. Read them first. For a call you do not know,
`frost reference CALL` or `frost reference --search WORDS` (`frost reference` alone: the
core and the index of pages).

Scale the proof to the change. A small one is done in three steps:

1. Edit the files.
2. `frost check game.toml && frost test game.toml`. The test plays the recorded run and
   names the first value that differs and the line that wrote it. When the change is meant
   to change play, `frost test --write game.toml && frost test game.toml` accepts the new
   run, says what it changed, and plays it again as a test.
3. Play the new behaviour once and read what it did, in one call:
   `printf 'recording = [ { steps = 90, move_x = 1 }, { steps = 1, jump = 1 }, { steps = 60 } ]\n' > "${TMPDIR:-/tmp}/run.toml"`,
   then `frost blame game.toml --input "${TMPDIR:-/tmp}/run.toml" --step 120 hero.Transform.y`
   (a shell loop reads several steps or fields). `frost run --headless --steps 151 --state
   --input "${TMPDIR:-/tmp}/run.toml" game.toml` prints what the scripts keep; `--shot 150=shot.png`
   writes a picture to look at. Over MCP the same is one `game_try {inputs, read}`.

Whether the game can still be won is one more: `frost playtest` (`game_playtest`). The pilot
its project file names plays it from the start, to won, lost or stuck, and where. With no
pilot yet, `frost reference playtest` has one to start from.

A larger change can be proven in one MCP call, `change_prove {says, edits, expect}`: it
plays the edits beside the game, says how the run's ending changed, and names the next call.

Keep gameplay in components or `state`, not in a script's locals. Never replace kept
golden pictures without the owner's approval. After upgrading or moving frost, `frost
skills --here` writes this file, the skills and `.mcp.json` again, keeping edited files.
