# Seeing every agent's work at once: the Stage

Agents who work in copies each have a game of their own. The Stage is one more world,
which shows the changes of all of them at once, before any lands. Nobody holds it, and
nobody waits for it: save a file in a copy, and the next command that names the Stage
finds it there.

Make a game with these two files and run `frost serve game.toml`:

```toml
# game.toml
scene = "s.toml"
```

```toml
# s.toml
[ball]
Transform = { x = 0, y = 0 }
Rect = { w = 64, h = 64 }
```

Send each request as one line on standard input, and read its reply before the next:

```json
{"jsonrpc":"2.0","id":1,"method":"copy.make","params":{"name":"x"}}
{"jsonrpc":"2.0","id":2,"method":"copy.make","params":{"name":"y"}}
```

In the `s.toml` of the first folder change `w` to 80; in the second's change `h` to 20, and
`w` to 90. Then ask the Stage for the ball, as you would ask any copy:

```json
{"jsonrpc":"2.0","id":3,"method":"world.get","params":{"copy":"stage","entity":"ball","component":"Rect"}}
{"jsonrpc":"2.0","id":4,"method":"copy.stage","params":{}}
```

The ball has `h` 20 and, both being found by one look, the `w` of the copy whose name comes
later: 90. Saved one after another with an ask between, the later save's shows. `copy.stage`
gives the three edits in the order they came, each with its copy, the place (`{file, thing,
part, field}`, or `{file, function}` in a script), what was done and the new text. `under`
says that both copies changed `ball.Rect.w` and whose shows.

- Two copies that change different fields, different functions of a script, or different
  lines of one function are both on the Stage.
- A change the game does not load with, or fails one of its next steps with, is in `waits`
  with the reason. Everybody else's changes show. It joins once it is mended.
- The Stage plays on: a save does not put it back to its first step, and a thing added or
  taken away comes and goes in the running game. `on_scene` does not run again for it. A
  change that cannot be made so starts the game again and plays it to the step it stood at.
- `frame.capture`, `game.step`, `world.query` and every other command that reads or plays
  the game work on it. One that writes files is refused (`E0615`): send it to a copy.
- Poll with `copy.stage {"after": N}`, `N` being the last answer's `n`. An `n` below it
  means the Stage was made again: read from the start.

It lands nothing. When a copy lands or is dropped, its edits leave the Stage; what it
landed is in the game's files, which the Stage shows too.

To watch it, run `python3 demos/stage/five.py` in a checkout with a built `frost`: five
scripted hands build one camp at once, and the page it prints shows the Stage with the name
of the last hand on each thing. With `--open` it scripts nothing and prints five folders to
work in; `--open GAME --hands a,b` does so for a game of yours, on a copy of it.

## A copy that follows it

Make a copy with `follow`, and what the others change comes into its folder too:

```json
{"jsonrpc":"2.0","id":5,"method":"copy.make","params":{"name":"z","follow":true}}
{"jsonrpc":"2.0","id":6,"method":"world.get","params":{"copy":"z","entity":"ball","component":"Rect"}}
```

The `s.toml` in the folder of `z` has `h = 20` and `w = 90`, and so has its game. Others' saves
come in before each command sent to `z`, and its game goes on from its step.

- Its folder shows what the Stage shows, in the things `z` made too. When `z` and another change
  one field, the later one shows in both folders. The one whose change went under is told by
  `copy.events` (`over`: `place`, `by`, `yours`, `theirs`) and still lands its own.
- Read a file again before you change it: others may have changed it since your last command.
  When you save one whole from a text you read earlier, however long ago, their changes stay and
  come back into the file, and `copy.events` tells you of each place (`kept`). To take one back
  on purpose, read that event, then save the old text again.
- A file that breaks off in the middle is told to no one until it is saved whole: `copy.stage`
  has it under `waits`.
- A change that waits on the Stage does not come: a script that does not load stops only the
  copy it was saved in.
- `copy.list`, `change.test` and `copy.land` hold the changes of `z` alone. When `z` changed
  a line that another copy made and has not landed, its landing is refused (`E0477`): land
  the other one first.

# Undoing one agent's landing

`project.undo {"landing": 1}` reverses landing 1 while retaining later independent
edits. The landing must belong to this session and its original change must still
be among the latest 64 journal changes. `copy.landed` lists landing numbers;
they are distinct from journal change numbers.

The inverse uses the same field and line merging as a landing. It is played against
the original landing's `says` before anything is written. A later edit to the same
field, or an inverse that moves an unsaid part, is refused with `E0470` and a reason.
Resolve the conflict or undo the dependent change first. The resulting game's replay
sums and changed shots are accepted together. A game with shots needs a graphics
adapter; its inverse is refused when the picture check cannot run.

A shot the landing added leaves with its entry in the project file: its picture is
removed from `shots/`, and comes back if the inverse is itself undone. `copy.landed`
and `copy.diff` go on answering `undone: true` for the rest of the session, also after
the inverse has left the 64-change journal. The inverse is merged in `.frost/undo-landing`,
which is removed when the request ends, whether it wrote or refused.

For a headless example, make a game with these files:

```toml
# game.toml
scene = "s.toml"
replay = { steps = 20, checksum = "0000000000000000" }
```

```toml
# s.toml
[ball]
Transform = { x = 0, y = 0 }
```

Run `frost test --write game.toml`, then `frost serve game.toml`. Send each JSON-RPC
request as one line on standard input and read its reply before sending the next:

```json
{"jsonrpc":"2.0","id":1,"method":"copy.make","params":{"name":"x"}}
```

In the returned folder's `s.toml`, change `x` to 10, then send:

```json
{"jsonrpc":"2.0","id":2,"method":"copy.land","params":{"copy":"x","says":["ball.Transform.x"]}}
{"jsonrpc":"2.0","id":3,"method":"copy.make","params":{"name":"y"}}
```

In that second folder's `s.toml`, keep `x = 10` and change `y` to 20. Send:

```json
{"jsonrpc":"2.0","id":4,"method":"copy.land","params":{"copy":"y","says":["ball.Transform.y"]}}
{"jsonrpc":"2.0","id":5,"method":"project.undo","params":{"landing":1}}
```

The game's `s.toml` now has `x = 0, y = 20`, and `frost test game.toml` passes.
The undo reply's `change` is a new inverse change. Ordinary `project.undo` takes
that inverse back, restoring `x = 10, y = 20`; `project.redo` applies it again.
`copy.diff {"landing": 1}` and `copy.landed` report whether landing 1 is undone.
The integration test `unlanding` runs this sequence without a socket or GPU.

## Comparing changes that fail together

After testing each copy alone, ask the same test with the other changes underneath:

```json
{"jsonrpc":"2.0","id":6,"method":"change.test","params":{"copy":"thud","with":[{"copy":"lip"}],"says":[]}}
```

For a first differing component field, `differs` still names `step`, `entity`,
`component`, `field`, `value`, `was` and `writer`. `was` is the reference run's
value. The added `differs.comparison` gives the columns directly:

| Field | Meaning |
| --- | --- |
| `window` | Always 5: the differing step plus up to four preceding steps. |
| `from`, `to` | `max(0, differs.step - 4)` and `differs.step`, inclusive. |
| `alone` | One run per `hands` entry, in the same order (`with`, then the tested change). Each has `copy` and `who`, or `folder`. |
| `together` | The combined run that failed the test. |
| `extra_steps` | The number of attempted simulation steps replayed for all comparison columns. |

Each run has `present`, `value`, `writer`, `samples`, and `error`. Its top-level
value and writer are at `to`. `samples` contains at most five
`{step, present, value, writer}` records in step order. Values use the same JSON
scalar types as `world.get`; writers are the structured objects from `blame.value`,
including script callers, or null when unknown. These are observations after each
completed step; step 0 is after loading and scene initialization.

`present: false` means the named thing, component or field does not exist at that
step; its value and writer are null. This is distinct from a present field with a
null JSON value. If an alone cannot load or reach the differing step, has no replay, or its own
replay ends before that step, its `error`
explains why, `samples` is empty, and `present`, `value` and `writer` are null.
The original together failure remains the answer.

Each `with` alone applies only that change over `before` when supplied, otherwise
over the served game. The final hand uses the served game plus `folder`. Each uses its own
recording, including its own tuning and script state. It is not a prefix of the
`with` stack. These values do not assert that an alone passes: use that copy's own
`change.test` verdict. Files saved since that verdict are read afresh, as in every
change test. `who` names the copy's hand; `writer` names the scene, script or system
that last wrote the value in that run.

A passing test keeps no field snapshots and enables no writer tracking. Only after
finding a component-field difference does the comparison load each returned run,
one at a time, and replay to `to` with writer tracking. It samples only the reported
field, at steps `max(0, to - 4)` through `to`; no pictures are taken. Each alone and
together is played once. For two changes this costs `3 * to` extra steps; for H
hands it costs at most `(H + 1) * to`, counted in `extra_steps` (failed attempts
count too). With one `with` and no `before` the test's reference is the same game as
that change alone; it is played again like every other column.

Comparison storage is bounded by five field samples plus the final value/writer
per returned run: at most `6 * (H + 1)` field records, independent of recording
length and the number of fields in the world. Values and writer strings retain
their own sizes. One replay session is live at a time, with the engine's existing
bounded writer history per field; no whole-world field frames are retained.
Nothing is cached across requests. The added work is included in `ms`; comparison
data contains no clock times.

There is no comparison for a passing test, a failure without a component-field
path (such as a script-state or entity-list difference), or a request without
`with`. No picture is added to the answer.

In the editor's lip/thud example both alone tests pass. At step 76, `player.Player.vy`
is 590 in lip alone, 590 in thud alone and 586 together. The window is steps 72–76;
steps 72–75 hold 0 in all three runs. Lip's writer is `demo.luau:51` in `move`, called
from line 70; thud and together use line 52, called from line 71. The comparison
reports `extra_steps: 228`. `crates/frost_cli/tests/change_values.rs` supplies a second
headless example whose alone values differ (10, 20 and 30 together), ensuring the
columns cannot accidentally reuse the reference.
