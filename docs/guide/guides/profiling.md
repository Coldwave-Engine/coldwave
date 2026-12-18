# Profiling

Find where a step's time goes, and show that your change made the game faster. A game's
recorded run is also its benchmark: the same input plays the same steps every time, so
two measurements of it differ only by the engine and the machine.

::: assumes
A game with a recorded run ([Recorded runs](../concepts/runs.md)).
:::

## `frost bench`

Three ways to run it:

```sh
frost bench game.toml          # the steps, by stage and span
frost bench --draw game.toml   # and the off-screen draw: quads, draw calls
frost bench --json game.toml   # one JSON object, for a program
```

It plays the game's recording and prints the median, the 99th percentile and the worst
milliseconds a step of the whole step, of each stage, and of every span inside them.

| Option | Does |
| --- | --- |
| `--steps N` | Plays N steps; left out, the recording's `replay` steps, or 600 |
| `--draw` | Draws every step off-screen too ([below](#with---draw)) |
| `--json` | One JSON object, for a program |
| `--check` | Holds each game to a time budget ([Budgets](#budgets)) |

The first 30 steps are left out as warm-up. For the
[third-person sample](../../examples/third-person/game.toml):

```text
third-person/game.toml: 240 steps (30 to warm up, not measured), 9684 steps a second ...
  load average 16.94, loaded in 9.2 ms, memory 26.5 MB at most (the process, seen 17 times), scripts 0.44 MB
  at the end: entities 8, bodies 5, joints 0, script_bytes 438128
  slowest: 0.388 ms at step 127: scripts 0.173 ms, of which script main.luau 0.159 ms
  span                            median       p99     worst   (ms a step)
  step                             0.065     0.330     0.379
  input                            0.001     0.010     0.017
  physics                          0.025     0.139     0.168
  scripts                          0.017     0.096     0.173
  animation                        0.015     0.081     0.123
  physics.movers                   0.006     0.042     0.077
  script main.luau                 0.013     0.086     0.159
```

How to read it:

- Read the median to compare: one slow step does not move it.
- The worst names its step, so you can stand at it (`game.seek`) and look.
- The load average is printed because a busy machine's numbers lie: that run's machine
  was at 17, so compare it only with a run made under the same load.
- Several games are each measured in a process of their own.

### With `--draw`

It draws every step off-screen too and adds:

- the renderer's spans (`draw`, `gpu.submit`, `render.build`, ...);
- the quads, the draw calls and the triangles;
- where the device has timestamps, the card's own time as a row (`gpu`, and `gpu PASS`
  for each pass).

Each frame then waits for the graphics card (`gpu.wait`), so `frame` is its whole cost,
the card's work too.

> **Limit.** It does not count allocations.

## Spans

| Spans | Are |
| --- | --- |
| `input`, `ui`, `physics`, `scripts`, `animation`, `layout`, `events` | The stages of a step |
| `physics.solve`, `physics.movers`, `stream`, each script by file, `step()` inside it | The engine's work inside them |

They are timed in every step by every program, so a measurement needs no special build.

## Over the protocol

| Command | Answers |
| --- | --- |
| `profile.steps` | What each step of the last hour took, and the slowest with where their time went ([details](#profilesteps)) |
| `profile.frame {step?}` | The spans and counters of the last frame that drew a picture, or of one step as it was played |
| `profile.frames {from, to}` | The median and the longest, per span, over a range of frames: the number to compare before and after a change |

### `profile.steps`

The slowest steps' time, each stage, each script, down to each engine call a script made,
by the line that made it. `totals` adds a stretch up.

Time is never part of the game: it is in no checksum and no snapshot, and it differs from
run to run. A step played again by a seek is told as it last ran.

## The graphics card's time, and spikes

- **The card's own time, per render pass**, where the device has timestamps (Metal on Apple
  GPUs, Vulkan, Direct3D 12; not WebGL2 or the iPhone simulator). It comes back a few frames
  late, so measuring never makes a frame wait: `profile.frame` and `profile.frames` carry
  `gpu`, `present`, `missed` and `passes`, and `render.passes` has `gpu_ms` beside
  `cpu_ms`. Where there are no timestamps the answer says so and why.
- **More counted every frame**: `triangles` and `triangles.shadow`, `lights.used` and
  `lights.left_out`, and the bytes of textures, buffers and targets asked of the card.
- **Spikes, kept with their cause.** A slow frame keeps the frames round it and one
  sentence saying why: the game's work, the card, a one-off load, the display, or nothing
  in the game. `profile.spikes` lists them (`wait_ms` waits for the next one), and
  `profile.watch` sets what counts as slow.
- **An answer to act on.** `profile.summary` says why frames are slow in a few sentences:
  the bound, then the largest costs by script line or render pass. `frost profile summary
  GAME.toml` prints the same.

It costs about 10 µs a frame, always on (0.06 % of a frame at 60 a second), and an
exported game pays nothing.

## The editor's profiler

The editor shows these same numbers: `profile.steps` is what its timeline draws as a
cost row under the game's steps, and a click on a spike opens that step's tree. An agent
that asks sees the same numbers you do.

## Budgets

You can hold a game to a time budget. `frost bench --check` compares each game's median
with the keys of a `budgets.toml` file, and fails when one is over:

| Key | Default | Is |
| --- | --- | --- |
| `perf.NAME_step_ms` | none | The game's median step, in ms |
| `perf.NAME_draw_ms` | none | The game's median draw, in ms |
| `perf.tolerance_percent` | 10 | How far over a median may be |

A game that no key names is only reported. The engine holds its own
stress games (sprites, bodies, scripted, interface, tilemap, voices) to budgets the same
way.

## Proving a change

1. `frost bench --json game.toml > before.json` on an idle machine.
2. Make the change. `frost test game.toml` must still pass: a faster game that plays
   differently is a different game.
3. `frost bench --json game.toml > after.json`, under the same load, and compare medians.

When you tell someone a change made the game faster, give them the two commands and the
two medians, so they can run it again.

## Agentic optimization

An agent can make your game faster and prove it did not change the game. Every run of a
recorded game is exact, so "before" and "after" are the very same steps: the only
difference left to measure is the speed.

::: ways
::: way Ask your agent
> The market scene drops frames. Make it faster, and keep only changes that leave the game
> the same.
:::
::: way By hand
```sh
frost profile game.toml                      # the verdict, the top three costs and what to try
frost optimize try game.toml --copy faster   # a copy you changed: accepted, rejected or a trade
```
:::
:::

1. **Profile.** `frost profile` (or `profile.summary`) says what bounds the frame (the
   graphics card, the processor or the display) and its largest costs. `profile.flame`
   shows where the scripts' work goes, by line.
2. **Choose a lever.** `optimize.levers` ranks what can lower those costs, each with why
   and how, and whether the pictures stay the same or it is a quality trade.
3. **Change a copy.** `copy.make` gives the agent a copy of the game; yours is not touched.
4. **Ask for the verdict.** `optimize.try` holds the copy to the same game (every checksum
   and every shot as it was) and plays it beside yours on the same recorded steps, in
   alternate rounds: `accepted` is the same game and faster beyond this machine's noise,
   `trade` is faster with changed pictures (yours to decide), `rejected` says why.
5. **Land it, or not.** An accepted change reaches your game only when you say so.

Whether the two runs play the same world at every step, and the scripts' work, counted
rather than timed, are exact on every machine; `frost test` holds a recorded run to that
work too, once `frost test --write` has written it. The time itself is this machine's,
paired step by step, and counts only beyond the spread of the rounds. The whole loop, with
every command, is [the optimize reference](../../reference/optimize.md).
