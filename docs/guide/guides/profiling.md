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
by the line that made it. `totals` adds a stretch up, and tells each Luau function what it
took itself, without the functions and engine calls it made. Luau's garbage collector is a
span of its own, `collect`, so no function is told its time. Its bytes are not measured.

What a function took itself is worked out from short stretches timed in every 1,024th unit
of the scripts' work, so it needs a few hundred steps to be right, and a page, whose clock
is too coarse, has none.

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
- **Whose time it was, in a word.** Each spike says `game`, `collector` (Luau's garbage) or
  `machine`. On a busy machine a slow frame's own numbers often cannot tell: `frost profile
  summary` plays its step again, and work that is the game's is there again.
- **An answer to act on.** `profile.summary` says why frames are slow in a few sentences:
  the bound, then the largest costs by script line or render pass. `frost profile summary
  GAME.toml` prints the same. With no graphics adapter, as in an agent's sandbox, it plays the
  steps without drawing, names what the scripts cost and says that drawing was not measured.

It costs about 10 µs a frame on an Apple M4 Max, always on (0.06 % at 60 a second), and an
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

## On a phone

What your game's frames take on a phone: shown on the screen while you play, and measured on
the game's recorded run. We have not measured a real phone yet: every number below is the
iPhone simulator's. `scripts/phone-bench`, which measures every phone plugged in and
writes one report, is in the engine's source, not in the download. You need the phone set up
for development, as [Ship your game](ship.md) says.

> **Note.** A simulator or an emulator draws with the Mac's graphics card, or with a
> rasterizer in software, under its own clock. Its numbers say nothing about a phone. Use
> one only to try the commands.

### What you get

| | How | Shows |
| --- | --- | --- |
| On the screen | `--timings` at the game's start | Picture to picture and the step's time (now, median and most over two seconds), steps and draw calls, at the bottom in the middle |
| A measured run | `--measure` at the game's start | The recording played in real time, then the whole run's median, 99th percentile and worst: picture to picture, the processor's work, the graphics card's time where the phone has timestamps, and the same for each stage (`step`, `scripts`, `physics`, `render.frame`...), the slowest frames with why, and the world's checksum |
| One report | `scripts/phone-bench GAME.toml` | Every phone plugged in, measured, in `phone-bench.md` and `phone-bench.json` |

The timings are drawn only in a build that has them: one exported with `--timings`, or
any export from a download (its players carry every part). They are never in a store
build unless the project asks (`[export] timings`), and never in a checksum or a picture
the engine takes. `--measure` needs the recording in the app: export with `--recording`.

### An iPhone

Once per Mac:

1. In Xcode, open Settings > Accounts and add your Apple ID. A free one signs for your
   own phone.
2. Plug the phone in and tap **Trust**.
3. On the phone, turn on Settings > Privacy & Security > Developer Mode, and restart it.
4. Check the Mac sees it:

   ```sh
   frost doctor --ios
   ```

   It prints `ok   signing     a code signing identity is in the keychain (which is not
   shown)` where it printed `warn signing     no code signing identity` before. Then run
   `frost devices`. It lists the phone and whether it is reached and Developer Mode is on.

Then, for each game:

```sh
frost export ios game.toml --device --recording --timings --out build/ios
```

Its last lines are `symbols: NAME.app.dSYM (...)` and `exported game.toml to build/ios`.
The line before them says the build shows its frame times: a build to measure with, not
one to ship.

```sh
frost play build/ios/NAME.app -- --measure
```

It signs and installs the app (`installed on ...; started`), plays the recording, and
prints the player's lines. Wait for the last one:

```text
frost_player: measured the whole recording, steps 1 to 3509: 7306 frames, 7306 pictures, 18 refreshes missed
frost_player:   picture to picture 4.30 ms median, 22.11 p99, 29.42 worst
frost_player:   work 1.23 ms median, 16.21 p99, 563.44 worst (the frame less its waits for the display and the graphics card)
frost_player:   graphics card: not timed on this device
frost_player:   draw calls ...
frost_player:   by stage, over the frames each ran in:
frost_player:   stage render.frame 3.86 ms median, 21.53 p99, 27.04 worst
frost_player:   stage step 0.19 ms median, 0.62 p99, 2.09 worst
frost_player:   stage scripts 0.18 ms median, 0.58 p99, 2.04 worst
...
frost_player: measured to step 3509 checksum 81beadcef02f82f2
```

These lines are Cinder's in the iOS simulator, so they say nothing about a phone. A
phone with timestamps prints `graphics card M ms median, P p99, W worst` where the
simulator says it is not timed.

To play with the timings on the screen and no measuring, run `frost play
build/ios/NAME.app`. An app exported without `--timings` from a download shows them with
`frost play build/ios/NAME.app -- --timings`.

### An Android phone

Once per phone:

1. Open Settings > About phone and tap **Build number** seven times.
2. In Developer options, turn on **USB debugging**.
3. Plug the phone in, and on the phone press **Allow**.
4. Check the Mac sees it:

   ```sh
   frost devices
   ```

   It prints the phone by its name and Android (`Pixel 8 (Android 15)   USB   ready`).

Then, for each game:

```sh
frost export android game.toml --recording --timings --out build/android
frost play build/android/NAME.apk
```

The export prints `the app's id is ID`, which the next commands use. `frost play`
prints `installing on ...` and `playing on ...`, with the timings on the screen. To
measure, set the app's arguments, start it and read its log:

```sh
adb shell setprop debug.frost.args.ID "'--measure'"
adb shell am start -n ID/com.google.androidgamesdk.GameActivity
adb logcat -v raw -s frost_player:I
```

The log shows the same lines as the iPhone's, and ends with `measured to step N checksum
...`. Then press Ctrl-C and take the arguments away, so that the next start is a
person's:

```sh
adb shell setprop debug.frost.args.ID "''"
```

The same property with `"'--timings'"` shows the timings in a build exported without
`--timings` from a download.

The numbers come back through the log because a phone's app folder cannot be read from
the Mac without root.

### Both phones in one go

With an iPhone and an Android phone plugged in and set up as above:

```sh
scripts/phone-bench game.toml
```

It prints one line a phone and game, and at its end:

```text
phone-bench: 2 to measure on: MODEL (iOS VERSION), MODEL (Android VERSION)
phone-bench: game.toml on MODEL (iOS VERSION)
phone-bench:   FRAMES frames, picture to picture MEDIAN / P99 / WORST ms, work ... ms, graphics card ...
...
phone-bench: wrote phone-bench.md and phone-bench.json
```

In the iOS simulator (`--simulator`, below) Cinder's line was `7306 frames, picture to
picture 4.30 / 22.11 / 29.42 ms, work 1.23 / 16.21 / 563.44 ms, graphics card not timed`.

For each game, `phone-bench.md` has a table of the phones and a list of the stages for
each phone. `phone-bench.json` has the same numbers for a program to read. Phones are
named by their model and system, never by their name, serial or id.

Several games can be named, as `scripts/phone-bench fixtures/platformer/game.toml
fixtures/embers/game.toml`. `--only ios` or `--only android` measures one kind of phone.
`--out FILE.md` puts the report elsewhere. `--frost FROST` names the `frost` to export
with.

`--simulator` and `--emulator` add the booted simulator and a running emulator. These
are for trying the script; it neither boots nor starts them. It exits with status 2 when
no phone is ready, and says what to do on each phone.

### Reading the numbers

- **Picture to picture** is what a person sees. On a 60 Hz screen 16.7 ms is every
  refresh, and on a 120 Hz screen 8.3. Missed refreshes are counted.
- **Work** is the frame less its waits for the display and the graphics card. It is
  how near the game is to missing a refresh when the display sets the pace. Its worst
  is usually the first frame, which builds the pipelines.
- **Graphics card** is the card's own time from its timestamps. iPhones and most
  Android phones have them. The simulator, WebGL2 and some Android GPUs do not.
- **By stage** gives the spans the profiler takes in every program, on the phone. `frost
  bench` and `frost profile summary` give the same names on the Mac, so a stage that is
  slow on the phone can be found and fixed on the Mac
  ([`frost bench`](#frost-bench)) and measured on the phone again.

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
