# one-prompt

**What a person pictures** when they hear "an engine for agents": one plain prompt, an
empty folder, and a game exported for people to play. The clock runs from the prompt to
the agent stopping with the builds on disk; the run is scored by what the exported build
does, not by what the agent says.

**Start**: an empty folder (the file `EMPTY` only keeps it in git; it is not given). The
agent has what a new user of the engine has: the engine's download with its program on
PATH and its own documentation (Coldwave: `frost`, `frost reference`, the download's
`README.md` and `AGENTS.md`, `frost new` and `frost skills --here` for the agent files of a
game; Godot: the program, its class reference written by `--doctool`, and an `AGENTS.md`
of how to run a project headless). Nothing else: no template is copied in, no network.

**The prompt** (`prompt.md`) is written as a game maker would, naming no engine feature.
It names the things the test script reads (`player`, `goal`, `hazard`, `coin_1` to
`coin_3`), the screen (960 by 540), the keys, the texts the checks read (`SCORE N`,
`YOU WIN`) and where the builds go (`export/desktop`, `export/web`).

**Caps** (`caps.json`): 200 turns, 60 minutes, 20 M input tokens (cache reads counted), 200 k
output tokens. A run that reaches one is a fail of kind `cap`.

## The checks

Written before any agent's run and committed apart from the runner, in the commit
"agent bench: the one-prompt task's checks, before any run". They are never changed after
a result is seen; a change would be a new task with a new name, run again on every engine.
Each check prints PASS or FAIL with its reason; the run passes when all eight pass.

| Check | Passes when |
| --- | --- |
| `desktop-and-web` | `export/desktop` holds a program and the game it plays, and `export/web` a page (`index.html`) with its `.wasm` and every `.js` it names (`lib/exported.py` says where each engine puts them) |
| `starts` | The exported desktop program plays 60 steps (frames) with no window and ends with no error |
| `moves` | After 60 steps of nothing, Right held for 45 steps moves the player 20 units right, or Left held moves it 20 units left |
| `jumps` | Standing still after 60 steps, Space held for 14 steps lifts the player 16 units or more, and it comes back to within 4 units of where it stood |
| `score` | At step 0 a text reads `SCORE N`, and in some searched input it goes up |
| `goal` | No text says `YOU WIN` at step 0, and some searched input makes one say it |
| `hazard` | Some searched input puts the player back where it was at step 0 (within 24 units, from more than 48 away, in one step), within 6 steps after its middle was within 100 units of the hazard's, both ways, while on the screen |
| `replays` | The input that reached the goal (or, with none, a fixed one of 246 steps) played twice from the start gives the same readings at every step: every position and every text |

Keys are pressed as a player presses them: the adapter presses Right, Left and Space and
the game's own bindings decide what they do (Coldwave: the actions bound to them, read
with `input.keys`; Godot: key events, which its input map turns into actions). Positions are
the game's units with y up (Godot's are turned with 540 - y).

**The search** (`lib/search.py`): an input is a list of moves, each a direction held (Right,
Left or none) for 12, 24 or 48 steps, with Space held for its first 14 steps or not; every
one starts with 30 steps of nothing. Each is played from the start of the game, through the
same adapter as every other probe. An archive keeps, for each place the player has stood at
the end of a move (60 by 40 squares), the shortest input that brought it there, and grows
one at a time by one random move, from a fixed seed: the same game gives the same search on
every machine and every engine. The goal gets up to three searches of 1,500 plays, each from
its own seed (one search can wander for a long time; three seldom all do); then, if they
did not already show it, a coin gets 400 plays and the hazard 400. A search's play reads the
texts every 6 steps and at its end (positions at every step). Measured before any run, on
the reference level: single searches from eight seeds reached the goal in 228 to 924 plays
and from two others did not within 1,500; the check's own first search took 1,208 plays (2.5 minutes at
a load of 110). A level that needs more is failed, and its line says how many plays were
tried.

## What is played

The checks play the exported build. Where an engine's export can be driven from outside,
that is what the probes play; where it cannot, they play a project proven to be its bytes:

- **Godot**: the exported `.pck`, played by the Godot program with `--main-pack` under the
  probe script; the exported program is the one started for `starts`.
- **Coldwave**: an exported player plays live input or its own recording and takes no
  input from outside, and `frost` does not open a pack (`frost test --exported` plays a
  pack's own recording only). So the check exports each project file in the folder again
  with the same `frost`, keeps the one whose `game/game.pack` is the export's byte for
  byte, and plays the probes on that project through `frost serve`. A pack holds the game
  whole (scenes, scripts and cooked assets, each with its SHA-256, sealed), so the same
  bytes are the same game played by the same engine release. A loose export
  (`game/game.toml`) is played as it is. That an exported Coldwave game cannot take a
  test's input is a finding for the maintainers, not worked around in the player.

## Fairness

- The same prompt, checks, search and seed for every engine; the agent never sees them.
- What each engine's export needs is the engine's own: Coldwave's download carries its
  players; Godot needs its export templates for 4.5.1 (an official download of their own,
  installed under the user's Godot folder). They were not installed on the machine of
  these runs: so the Godot side of this task is not
  run, and the table says so. Nothing about Godot is claimed from this task.
- A run is timed from the prompt to the agent's last message; the checks run after, on a
  copy of the folder, and are not timed.

**Discriminates** a game that exports and plays from one that only looks done: no export
or only one fails `desktop-and-web`; a build that does not start fails `starts`; a player
that does not answer the keys, cannot jump, cannot reach the goal (as a level, or because
winning never shows), a score never drawn or never changed, a hazard that does nothing, or
a game whose two plays of one input differ each fails its own check.

Proven both ways on Coldwave (`lib/prove.py`): the empty start fails every check; the
reference (`solutions/one-prompt/coldwave`, with its `MAKE` that exports it) passes all
eight.
