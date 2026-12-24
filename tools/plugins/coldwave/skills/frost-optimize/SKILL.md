---
name: frost-optimize
description: Use when making a game faster or lighter on graphics memory (KTX2 pictures), profiling it, or keeping only the changes proved the same game and faster.
---

# optimize

Use when making a game faster or lighter on graphics memory (KTX2 pictures), profiling it, or keeping only the changes proved the same game and faster.

## The loop

Every step of a game is deterministic, so a change can be proved to keep the game the
same and to make it faster. Only the engine's verdict counts: never report a speed-up
that `optimize.try` did not give.

1. **Profile.** Play the game (`game.step`, or `frost dev`) and ask `profile.summary`:
   what bounds the frame (`gpu`, `cpu`, `vsync`) and the largest costs, each at its
   script line or render pass. `profile.flame` shows where the scripts' work goes, by
   line; `profile.spikes` the frames much slower than the rest, and whose time each was:
   `game`, `collector` (Luau's garbage) or `machine`, which is no work of yours. On a busy
   machine ask `frost profile summary GAME.toml`: it plays the slow steps again to tell.
2. **Choose a lever.** `optimize.levers` ranks what can lower what the profile shows,
   each with `why`, `how` and `picture`: `same` (the pictures cannot change) or `trade`
   (a quality trade).
3. **Change a copy.** `copy.make {name}`, then edit the files under
   `.frost/copies/NAME/`. The person's game is never touched.
4. **Ask for the verdict.** `optimize.try {copy: NAME}`: `change.test` holds the copy to
   the same game (or to what `says` names, `PART@STEP`), every shot as it was, and
   `profile.ab` plays the copy beside the game on the same recorded steps, the scripts'
   work exactly and time as pairs. `accepted`: the same game and faster. `trade`: faster,
   pictures changed: ask the game's maker. `rejected`: with why. With `metric: "work"` faster
   means less script work, exact on every machine.
5. **Report or drop.** An accepted change is reported with `optimize.try`'s `text`; it is
   landed (`copy.land`) only when the person asks. A rejected copy is dropped
   (`copy.drop`). Stop when the frame meets its budget, or after three rejected tries in
   a row.

## What a verdict means

- `ab.identical` true: both play the same world at every step; time differences are the
  code's, never the content's.
- `ab.timed.quartiles` both under 1: faster beyond this machine's noise. Within them:
  not proved; play more `rounds`, or ask by `work`.
- `test.line`: the first difference where nothing was said, with the line that wrote it.

`frost test` holds a recorded run to its scripts' work too, once `frost test --write`
has written `work`: work that changes while every checksum holds fails at the step and
the line.

## Graphics memory

A game that takes too much graphics memory (a phone or a browser ends it; `profile.summary`
counts `gpu.texture_bytes`) is almost always its pictures: RGBA takes 4 bytes a pixel (a
model's a third more for its levels), so one 4096 picture is 85 MB, and a 2D game's 154
backgrounds and sheets were 227 MB on a phone.

1. **Measure.** `frost check --costs game.toml` (and the end of `frost export`) prints
   `pictures: 3 of 12 pictures in blocks (KTX2): N bytes of graphics memory, M with plain
   pictures`; `--json` and `assets.pictures` give each picture with `gpu_bytes`,
   `gpu_bytes_plain` and `gpu_bytes_blocks`. Worked out from the files; no device needed.
2. **Pack the models.** A KTX2 picture (Basis Universal) is held in the device's own
   blocks: a quarter of the memory, and usually a smaller download. gltfpack (from
   meshoptimizer) writes them: `gltfpack -i art/hull.glb -o art/hull.packed.glb -cc -tc`,
   then name its output in place of the model (Draco is not read). A picture whose sides are not multiples of 4 is RGBA.
3. **A 2D game's pictures are cooked into blocks** unless `[pictures] sprites = "plain"`:
   every sprite's and tilemap's picture of 256 by 256 pixels or more and every atlas
   (with `sprites = "blocks"`, every picture) is cooked into a KTX2 file of
   blocks (`frost run` and the editor draw what ships). Where blocks change a picture visibly
   (under 40 dB with `filter = "linear"`, any pixel past 8 levels with "nearest": pixel art)
   it keeps its pixels, and so does one `plain` names, one a lit game draws with its normal
   map and one a scene's `Repeat` runs past a side of that is no multiple of 4; `ktx2` forces
   one in (a `Repeat` past such a side of it is refused, `E0557`). The line says how many
   were kept.
4. **Check and export.** `frost check --costs` again, then `frost test`: no checksum
   moves, the pictures differ a little by device, as blocks do. `frost export` takes a
   player with the KTX2 reader by itself; for a downloaded `frost` those players are a
   download of their own, and `E0554` says how to get it (`frost reference export`).

Blocks are a quality trade. To ship the plain pictures instead, for the whole game or one
file, set `[pictures]` in the project file (`frost reference project`): `use = "plain"`
shows the PNG or JPEG a texture also names, exports no `.ktx2` and no reader.
`E0538`: a KTX2 file that cannot be read; `E0539`: plain asked and there is no plain one;
`E0554`: the players that read KTX2 are not here yet.

## At the terminal

`frost profile [GAME.toml]` prints three costs and levers, then the verdict; `next:` goes to stderr;
`--json` gives the same within 4 KB. `--target desktop|phone|web` selects 14/11/14 ms at
p99, 60 Hz; `--budget-ms` overrides it. It draws the recording; GPU timing needs timestamps.
`frost optimize try [GAME.toml]` compares HEAD (or `--against accepted`), or `--copy NAME`
the current game. It calls `optimize.try`, prints median time change and quartiles, same
world and picture evidence, then the verdict; `next:` goes to stderr. Exit: accepted 0, rejected 1, trade 2.
`--steps`, `--rounds`, `--draw`, `--metric time|work` and `--json` pass through.

After an edit, `frost prove` reports each recording here against its accepted run or
HEAD, naming the baseline, ending, differing parts, writers and changed shots. No says:
report; `--says PART,...`: gate. `--json` is bounded to 4 KB and marks a shortened report.
`frost review` accepts, rejects or skips pending shot images, writing only on accept.
`frost land` accepts the run and shots then commits; `--undo` reverts that commit with a
clean tree. `--copy NAME` (or running inside a copy) uses `copy.land` instead. Details:
`frost help profile`, `frost help prove`.

## What a call of the engine costs in Fusion

`fusion.inspect` answers each call of the engine a C# script makes with its `instructions` from
this table, measured on 2026-12-16 (`measured_on`; release `frost`, a step of 100 calls less a
step of none); every other call is "not measured". A made text that changes every step: 2,184.

| call | how | what | Fusion | .NET ahead of time |
| --- | --- | --- | ---: | ---: |
| `World.Get` | key | a number, read by its site's key | 290 | 123 |
| `World.Set` | number | a number, written down by the module | 532 | 645 |
| `World.Set` | text | a text the step made, the same as the step before | 1526 | 1687 |
| `World.Set` | written | a text written in the code | 2865 | 2242 |
| `World.Find` | written | a name written in the code | 635 | 1724 |
| `World.Find` | made | a name the step made | 1591 | 1907 |
