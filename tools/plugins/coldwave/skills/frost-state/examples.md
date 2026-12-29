## Example 1

```toml
# Optional: the frames the game is judged by. Each is the picture after `step` fixed
# steps of the recorded input, kept as `shots/NAME.png` beside this file; a name is
# letters, digits, `-` and `_`. `frost check --shots` takes them again and says which
# changed. `frost test --write` takes a shot's first picture when none is kept; a kept
# one that changed it leaves, writing the frame now beside it as `shots/NAME.new.png`,
# and fails: `frost test --write --accept-shots` or `frost check --shots --write-shots`
# writes over it, the game maker's yes. With `player = 1` a shot is what player 1 sees
# (`For`). With `overlay = "physics"` a shot has every collider, joint and contact
# drawn over it (as `frame.capture` draws them, and `frost run --overlay physics` at any `--size`): a
# picture of what collides. In a 3D game, each collider as the lines of its shape.
shots = [{ name = "title", step = 60 }, { name = "mid-level", step = 1960 }]
# Optional: what the recorded game comes to. `frost test` plays the recording for `steps`
# steps and requires this checksum: 16 hex digits that sum the whole run, the world
# before the first step and after every one. `frost test --write` writes it, and beside
# it `checkpoints`: the same sum at every 256th step and at each step a scene started
# (none, `[]`, for a run under 256 steps in one scene), so a test that fails says
# between which two the game first went another way. Write
# neither by hand. With no `checkpoints`, `checksum` is the world's own after the last
# step, as `frost run` prints it: all an older project says, and all it is held to.
# `engine`, which it writes too, is the engine that played it.
# Left out: the game has no recorded run, and `frost test` says so (`no recorded run`,
# `state: "no_replay"` with `--json`): it has not passed, and nothing failed.
replay = { steps = 3509, checksum = "89573f90dd5c32f7" }
checkpoints = [[256, "0f5c1d2e3a4b5c6d"], [512, "7e8f9a0b1c2d3e4f"]]
# Optional: the scripts' work on the way, [step, loop turns and calls since the game
# loaded] at each checkpoint and at the end, the same on every machine. `frost test` holds
# the run to it: work that differs while every checksum holds fails, at the first step
# that differs and the lines whose work changed. `frost test --write` writes it; write
# it not by hand. Left out: the run's work is held to nothing.
work = [[256, 21504], [512, 43008]]
```

## Example 2

```toml
[input]
actions = ["move_x", "jump"]   # the names scripts read input by
players = 2                    # how many players have input, 1 to 16. Left out: 1
# Optional recorded input. Each stretch lasts `steps` fixed steps and holds the listed
# actions at the given values, from -1 to 1; an action left out is at rest (0).
# `player` says whose input it is; left out, player 0. Each player's stretches are
# played in the order written, one after another, from step 0, alongside the other
# players'. After a player's last stretch that player's actions are at rest.
# To replay binding hints, player = { id = 0, device = "pad" } selects pad labels;
# a numeric or omitted player selects keyboard labels. The last device stays held.
# `captured = true` in that table: the device held the player's pointer captured.
# `person = false` there: nobody played the player, as an online seat no one has
# (`input.person`); left out, player 0 and each player a key, a finger or the pointer is
# bound to has a person, and no other.
# `input.history` returns a played session in exactly this form.
recording = [
    { steps = 20 },
    { steps = 55, move_x = 1.0 },
    { steps = 2, move_x = 1.0, jump = 1.0 },
    { player = 1, steps = 77, move_x = -1.0 },
]
# Optional: the saves the recording starts from, each slot with its table.
saves = { profile = { best = 120 } }
# Optional: the frame the recording was made in, when that is not `[window] size` (a game
# that fills, played on a phone): it is replayed in that frame, and `input.history` writes
# it. Left out: `[window] size`.
frame = [1060, 540]
# Optional: the frame's safe insets the recording was made with (left, right, top,
# bottom, in its units; `frame.safe()`), written by a run under a phone's notch and
# `frost run --safe`. Left out: none.
safe = [62, 62, 0, 21]
# Optional: what the system said to the run, at the steps that read it; input.history
# writes these too. Step numbers start at 1, in order; several events may share a step.
# "away" and "back": focus or visibility lost and back. "reshaped": a phone turned, with
# the frame's safe insets from that step on (`safe`, as above). "memory": the system
# warned that memory is low. "pad_came" and "pad_gone": a gamepad came to a player's seat
# or went from it (`player`, from 0). "page": the web page of a player said `name` with the
# value `said` (`events("page")`); "token" with `{ user, owned }` is what a relay says of a
# player's connect token.
activity = [{ step = 10, event = "away" }, { step = 20, event = "back" }, { step = 30, event = "reshaped", safe = [0, 62, 0, 21] }, { step = 40, event = "pad_gone", player = 0 }, { step = 50, event = "page", player = 0, name = "colour", said = { hue = 3 } }]
# Optional: script reloads, each after the steps run before it, with the script's new
# code; input.history writes these, and a replay swaps the code in before the next step.
reloads = [{ step = 120, script = "main.luau", source = "function step(dt) end" }]
# Or the name of a file that holds those keys and nothing else, as `input.history`
# returns it: recording = "run.toml". It is read when the game is first stepped on
# its recording (`frost run`, a test) and by `frost check`; a window or a web page plays
# live input and never reads it, and an export does not copy it.
```

