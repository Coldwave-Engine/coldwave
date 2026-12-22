# Sprites: how many a frame at 60 frames a second

The 2D benchmark: how many moving sprites Coldwave draws in a frame of 16.667 ms, and the
memory that takes, measured so that anyone can run it again here and build the same scene
in another engine (Defold first) to compare. Nothing here is compared yet: no other engine
has been run on this scene.

## The two scenes

- **Bunnymark** (`demos/bunnymark`), the public yardstick 2D engines are measured with:
  each sprite is moved by the game's script every step. What it measures is the script's
  per-sprite work plus the engine's drawing. `columns.luau` is the same game reading and
  writing the four values a sprite moves by as columns (`each` with fields), the fast way
  a Luau script has.
- **Engine-moved sprites** (`stress/sprites`): each sprite slides on a tween of its own
  and no script runs after the scene is made. What it measures is the engine alone: the
  animation and the drawing. `game.toml` has 10,000, `50k.toml` 50,000.

### The scene, to build it elsewhere

- A frame of 960 by 540, cleared to `#101b2b`, drawn with no vertical sync and no cap.
- One picture, `demos/bunnymark/art/bunny.png` (12 by 16, RGBA), each sprite drawn at 24 by
  32 (scale 2) and tinted with one of `#ffd580 #83e8c1 #a8c7ff #ff9eb5 #eee4d0` at random.
  Also two lines of text (a title and the count).
- N sprites, made at once. Each starts at x in [16, 944] and y in [160, 440], with a speed
  of vx in [-250, 250] and vy in [0, 300] pixels a second, y upward.
- A fixed step of 1/60 s. Each step, for every sprite: `vy -= 980 * dt`, `x += vx * dt`,
  `y += vy * dt`; under x = 16 or over x = 944 it turns back (`vx = |vx|` or `-|vx|`);
  under y = 30 it is put at 30 with `vy = -vy * 0.85`, and half the time (a random draw)
  `vy += random * 360`; over y = 448 it falls (`vy = -|vy|`). `demos/bunnymark/main.luau`
  is these rules, 30 lines.
- A frame is one step and one draw of all N, waited for until the device is done.

## How it is measured

`frost bench --draw` plays the game's recorded input (none, for these runs) for a number
of steps after some warm ones, draws each step off-screen at the window's size and waits
for the device (`gpu.wait`), so `frame` is the whole cost of a frame: the step, building
and sending what is drawn, and the device's drawing. It is not a window's presentation;
a window adds the swap. Memory is the process's peak resident size (`ps`) and what the
engine counted on the device (`gpu.texture_bytes`, `gpu.buffer_bytes`, `gpu.target_bytes`):
on Apple silicon `ps` leaves the device's out.

A count holds 60 frames a second when the 99th percentile of its frames is 16.667 ms or
less. The release build is the one to measure:

```sh
cargo build --release -p frost_cli --bin frost
python3 demos/tools/measure.py --frost target/release/frost --build release --demo bunnymark \
  --draw --sizes 5000 10000 20000 40000 --out target/bench/bunnymark.json
python3 demos/tools/measure.py --frost target/release/frost --build release --demo bunnymark \
  --draw --columns --sizes 5000 10000 20000 40000 --out target/bench/bunnymark-columns.json
target/release/frost bench --draw --json --steps 120 --warm 30 stress/sprites/game.toml
target/release/frost bench --draw --json --steps 120 --warm 30 stress/sprites/50k.toml
```

`measure.py` copies the demo for each count (360 steps, the first 30 warm and not measured,
so 330 frames measured), its recording 360 steps with no key pressed so the count stays,
and prints the largest count that held.

### In a browser and on a phone

The same projects, measured where they ship. `measure.py --projects DIR` writes each count's
project into a folder of its own (`DIR/bunnymark-20000/game.toml`; `--columns` too) and
measures nothing:

```sh
python3 demos/tools/measure.py --build release --demo bunnymark \
  --sizes 5000 10000 20000 40000 --projects target/bench/sprites
```

- **Both web players.** `SPRITES_PROJECTS=$PWD/target/bench/sprites FROST_WEB_TESTS=1 cargo
  test -p frost_cli --test web -- --ignored sprites::what_sprites_cost --nocapture` exports
  each with `frost export web` and plays it in headless Chrome, WebGPU and WebGL2, by the
  page's own measure (`frost.frames(330, 1)` after 30 warm, a recorded step a frame:
  docs/web-page.md, "What a frame costs in a page"), and prints a row for each: a frame's
  work on the processor (median and 99th percentile), the time a frame took until the
  graphics card had finished them all (a page has no time of the card's own), and the draw
  calls. A page's clock has a grain of 0.1 ms.
- **A phone.** `scripts/phone-bench target/bench/sprites/bunnymark-*/game.toml` exports each
  for the phones plugged in, starts it with `--measure` (the recording played in real
  time, a frame each refresh) and writes one report: `picture to picture` is the frame
  as a person sees it, paced by the display, and `work` the frame less its waits, which
  says how near a count is to missing a refresh. A count holds 60 frames a second on a
  phone when its `picture to picture` p99 is 16.7 ms or less and no refresh is missed.

The three are not one frame: natively and in a page the frames are drawn one after
another with no display, on a phone each waits for its refresh. Each table says which.

## On this machine

Apple M4 Max (14 cores, 36 GB), macOS 27.2, release build at f87d464f9, 20 Dec 2026. The
machine was busy with other builds: a load average of 60 to 114 on 14 cores during these
runs, so the 99th percentiles below are the machine's more than the engine's, and the
medians are the steadier number. Run it again on a quiet machine before quoting the
first column as the engine's.

| Scene | Sprites | Frame, median / p99 (ms) | Step p99 | Draw p99 | Draw calls | Process memory | Device: pictures and buffers |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| Bunnymark | 5,000 | 5.76 / 6.32 | 4.60 | 0.87 | 3 | 47.9 MB | 0.44 MB |
| Bunnymark | 10,000 | 10.67 / 11.30 | 8.78 | 1.52 | 3 | 53.3 MB | 0.83 MB |
| Bunnymark | 20,000 | 20.81 / 58.64 | 39.19 | 4.68 | 3 | 65.1 MB | 1.62 MB |
| Bunnymark, columns | 10,000 | 6.74 / 27.48 | 11.04 | 7.17 | 3 | 54.3 MB | 0.83 MB |
| Bunnymark, columns | 20,000 | 16.69 / 71.34 | 47.66 | 36.96 | 3 | 67.5 MB | 1.62 MB |
| Engine-moved | 10,000 | 4.32 / 6.76 | 0.60 (median) | 2.80 (median) | 1 | 56.0 MB | |
| Engine-moved | 50,000 | 14.80 / 110.84 | 2.31 (median) | 5.85 (median) | 1 | 107.3 MB | |

What this says: with a script moving every sprite, 10,000 hold 60 frames a second here,
and the script is four fifths of the frame (`scripts` in the step); the drawing of 10,000 is
1.5 ms in one draw call. Moved by the engine, 50,000 fit in a median frame of 14.8 ms, and
their 99th percentile did not hold on this busy machine.

## The same scene in Defold

To compare, build the scene above as a Defold project and measure it the same way; we have
not run it.

- `game.project`: the display 960 by 540, vertical sync off and no frame cap, so a frame
  takes what it costs.
- An atlas with `bunny.png`; a game object with one sprite of it, made by a factory N times
  at the start, each scaled 2 and given its tint (the sprite's `tint`).
- One script that keeps the bunnies' ids and speeds in a Lua table and, in `update(self,
  dt)`, moves every one by the rules above with `go.get_position` and `go.set_position` (a
  fixed `dt` of 1/60 for the motion, as here).
- Measure a release bundle, not the editor's build: record each frame's real time (the
  `dt` `update` is given, with vertical sync and the cap off) for 330 frames after the
  first 30, as ours, and take the median and the 99th percentile; memory as the system
  reports it for the process. Raise N until the 99th percentile passes 16.667 ms.

The two do not measure the same frame, and a comparison must say so beside its numbers.
Ours is drawn off-screen and waited for every frame: it has no presentation (no swap to a
window) and no overlap of the processor's next frame with the device's drawing of this
one. Defold's uncapped frame interval has both: it pays for presenting, and the processor
may run ahead while the device draws. So ours leaves out what presenting costs and
leaves in what overlap would hide. Until both are measured the same way (ours presented
to a window with vertical sync off, or Defold's timed to the device's finishing), compare
the share of the frame each spends in its script and its drawing, not the totals. Lua in
Defold and Luau here are other languages with other costs a call.
