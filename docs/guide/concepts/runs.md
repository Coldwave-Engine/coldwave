# Steps and recorded runs

Your game plays exactly the same way every time it is given the same input, on every platform
Coldwave tests ([see Status](../status.md)). So one recorded play is a test: when a change makes the game go
another way, `frost test` names the first step that differs, the value that changed and
the line of the script that wrote it.

::: assumes
You have played a template with `frost dev` ([Your first game](../start/first-game.md)).
:::

Three words this page uses throughout. A **step** is one sixtieth of a second of game
time: a game moves one step at a time. A **recorded run** is what was pressed, step by
step, while someone played: the game keeps it as its test. A **checksum** is a 16-digit
fingerprint of the whole game at a step: equal checksums mean equal games.

![The recorded run along the bottom of the editor, where you scrub through it step by step](../../media/editor.png)

@@demo:ballast@@

::: ways
::: way Ask your agent
> Record a run of my game that reaches the second room and keep it as the game's test.
> Then make the hero walk faster, and prove nothing else changed.

The agent plays the game, keeps what was pressed as its recording, and accepts it with
`frost test --write`. Then it makes the change and plays the run again. Any other value
that moves is named with its step and the line that wrote it.
:::
::: way In the editor
::: snippet editor/snippets/runs.md
:::
::: way By hand
```sh
frost test --write game.toml
frost test game.toml
```

The first plays the recording and keeps what it comes to. The second plays it again and
requires the same.
:::
:::

## One rule: fixed steps

A game moves in fixed steps, sixty a second, each exactly 1/60 s of game time, however
fast the machine draws. Each step takes that step's input, runs the engine's stages in
one declared order, and ends with a checksum of the whole world. The same files, the same
seed and the same input give the same world at every step, bit for bit.

| Stage | Does |
| --- | --- |
| input | Takes the step's actions: keys, sticks, the pointer, fingers, or a recording's |
| interface | Menus and controls use the input; pressing one sends its event |
| physics | Bodies move; contacts and sensors send events |
| scripts | Each script's `step(dt)`, in the project's order |
| animation | Clips and tweens write their frames and fields |
| layout | The interface is laid out again, so a menu a script showed appears this step |

Drawing is not a stage. A picture is drawn from the world after a step, as often as the
display asks, and drawing changes nothing.

::: details In the editor: step forward and back
::: snippet editor/snippets/steps.md
:::

## What keeps it the same everywhere

- **Fixed time.** `dt` is always 1/60. A slow frame is dropped, never queued, so lag
  never builds up.
- **Seeded random.** `math.random` starts from the project's `seed`. The same seed plays
  the same game.
- **The same arithmetic.** Machines differ in the last digit of `sin` and its kin, so
  scripts use the engine's own maths functions. Use `math.pow` for a power other than a
  written 2, 3 or 0.5.
- **A declared order.** Stages and scripts run in the order above. Events arrive in a
  fixed order, and physics steps the same on one thread or eight.

[What works today](../status.md) lists the machines this is measured on.

## The checksum

`frost run --headless --steps 600 game.toml` prints two checksums of 16 hex digits. The
**world checksum** sums the world after the last step; equal checksums mean equal worlds.
The **run checksum** sums every world on the way, and a test holds that one.

The world is every thing's components, every script's `state`, the physics' own state
and the random generator. It is not the picture, the sound, how long a step took, or a
script's `local` variables.

## What to keep where

What your game is lives in the world or in `state`. `state` holds plain data only:
numbers, text, true or false, and tables of those.

A `local` at the top of a script is a cache. The checksum does not cover it, a reload
empties it, and a world put back by a rewind or a test does not bring it back. Keep there
only what you can build again from the world and `state`, and empty it in `on_restore()`,
which the engine calls after a world is put back. `frost test --restore` finds a script
that breaks this rule: it puts the game back at each checkpoint and plays on, once on the
same input and once after a stretch of other input.

Input is read by action (`input.get("move")`), never by device, so a key, a pad, a finger
and a recording all drive the same game.

## A recording

A recording is what was pressed, step by step: a list of stretches, each held for its
`steps`. An action left out of a stretch is at rest. The basics game waits half a second,
moves right for two seconds and left for half a second:

```toml
[input]
recording = [
    { steps = 30 },
    { steps = 120, move_x = 1 },
    { steps = 30, move_x = -1 },
]
```

::: details The whole project file
::: include examples/basics/game.toml

A long recording can go in a file of its own (`recording = "run.toml"`). Players never
read it, and exports leave it out.
:::

## The recorded run is the test

`frost test --write` plays the recording and writes what the run comes to into the
project file: `replay`, with the run checksum, and checkpoints along the way. From then
on, `frost test` plays the run again and requires the same.

When the game goes another way, the test finds the first step that differs, the value
that differs, and the line that last wrote it. Here the coin in the basics game was made
worth 6 instead of 5:

```text
$ frost test basics
basics/game.toml: FAILED: at step 0 coin.Coin.value is 6 and was 5; last written by scene scene.toml:12. That is the first step that differs from the game as accepted (by `frost test --write`); changed since then: scene.toml.
tested 1 game: 1 failed
```

A game with no recorded run never counts as a pass: `frost test` says `no recorded run`.
More tests go under `tests/`, each a copy of the project file with its own recording, and
`frost test FOLDER` runs them all.

Many runs of one game, a thousand speedruns say, need no copies of the project file: keep
each as a recording's own file with what its run comes to beside it, all in one folder,
and play them against the game as it is now:

```text
$ frost test game.toml --recordings runs --write
written 3 recordings against game.toml: each written
$ frost test game.toml --recordings runs
runs/right.toml: FAILED: at step 41 hero.Transform.x is 30.0 and was 31.0; last written by script walk.luau:5 in step. That is the first step that differs from the game as committed (the repository's last commit 7c6935b); changed since then: walk.luau. If the change is meant, `frost test game.toml --recordings runs --write` writes the new checksums.
tested 3 recordings against game.toml: 1 failed (runs/right.toml)
```

Each file holds `recording = [...]` and the `replay` and `checkpoints` `--write` writes;
one that has none yet starts from `replay = { steps = 600, checksum = "0000000000000000" }`.
The recordings play up to six at once. Only the first that fails is told its step, value
and line; the last line names the others.

## Shots

`shots = [{ name = "walk", step = 140 }]` names frames the game is judged by: the picture
after that step of the recorded run, kept as `shots/walk.png`. `frost test` takes each
picture again and compares. A machine with no graphics adapter skips shots and says so.

::: details In the editor
::: snippet editor/snippets/shots.md
:::

## When a change is meant

A change that alters how the run goes fails its test, as it should. Look at the game and
its shots. When the new behaviour is right, accept it with `frost test --write`. A kept
shot is compared, never replaced on its own: `frost check --shots --write-shots` keeps new
pictures once you have looked at them.

To be sure a change did only what you meant, say so: `frost test --says PART@STEP` fails
if anything else moved, or if it moved earlier. It needs the game in git.

After a change to the rules the old recording may press into a wall, and says nothing of
whether the game can still be won. `frost playtest` does: a pilot, a small script beside
the game, looks before each step and plays the game as it is now, to won, lost or stuck.
What it pressed is a recording you can keep as the new run
([playtest](../../reference/playtest.md)).

An agent works the same way. It reads the running game, changes it while it plays, and
plays the recorded run again. It shows you the first step that differs and holds the
change to what it said before it asks you to accept. The
[prove a change](../../agents/recipes/prove-a-change.md) recipe is that path, step by step.

The same recording also tells you who wrote a value at a step (`frost blame`, see
[debugging](../guides/debugging.md)) and how long each step takes (`frost bench`, see
[profiling](../guides/profiling.md)).

## How you know it worked

The basics game's recorded run comes to one checksum, every time, on every platform Coldwave tests ([see Status](../status.md)):

```text
basics/game.toml: ok: 180 steps to run checksum 4dc3795c2a4e1351
```

After a change you accept with `frost test --write`, the same test says `ok` with the new
checksum.

## Where next

- [Play, pause, step and go back](../../editor/play.md): record and scrub runs in the editor.
- [Debugging](../guides/debugging.md): rewind to any step and ask who wrote a value.
- [Multiplayer](../guides/networking.md): peers send only their input, and roll back.
- [Prove a change](../../agents/recipes/prove-a-change.md): an agent's change, from the
  request to the proof.
- [State reference](../../reference/state.md): `replay`, recordings and shots, every field.
