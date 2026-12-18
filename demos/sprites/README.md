# Sprites: the reference scene for sprite throughput

`tuning.count` critters bounce about a 960 by 540 frame: each a 16 by 16 picture whose
edge is half see-through, drawn at 32 by 32, with gravity, bounces off the four sides and a
seeded random kick off the floor. The pictures are made by `art/make.py` (Python's standard
library alone). Anyone can rebuild the scene in another engine from this page: the rules
are the twenty lines of `step` in `main.luau`, the pictures are in `art/`.

```sh
frost dev demos/sprites/game.toml
frost bench --draw --set tuning.count=20000 demos/sprites/game.toml
python3 demos/sprites/measure.py --frost target/release/frost
python3 demos/sprites/measure.py --frost target/release/frost --search --variants one
python3 demos/sprites/measure.py --frost target/release/frost --search --web --variants one
```

The other tuning values pick the variant `measure.py` names:

| Variant | Tuning | What it adds |
| --- | --- | --- |
| one | (none) | every critter from one page; a Luau script moves them a whole column at a time |
| pages | `pages = 4` | from four pages taken round in turn: the same pixels, four pictures to bind |
| see | `see = 1` | every critter half see-through (`Opacity`) |
| layers | `layers = 4`, `ysort = 1` | four layers taken round in turn, each ordered by height |
| scalar | `scalar.toml` | the same moves with a call for each field read and written (8 a critter) |
| still | `still = 1` | nothing moves: what drawing costs when nothing changed |
| tween | `tween = 1` | moved by the engine's tweens, with no script after they are made |

A step's script has a budget of calls (E0305), so the critters are made 20,000 a step; a
measurement warms up past that. The gate plays 200 for 120 steps (`frost test demos`).

## Method

What is counted holds on a busy machine; what is timed does not.

- **Instructions retired** by the process (`/usr/bin/time -l`), by difference: `frost
  bench` of 330 steps less one of 90, over the 240 between, so that starting and loading
  cancel. Without `--draw` that is the step (the script and the world); with it, the step
  and the drawing (the batch built, packed, put on the card and handed to it, the driver's
  own work in the process included). Per sprite is that over the count.
- **Counters** from `frost bench --draw`: quads, draw calls, the instance bytes packed for
  the card each frame.
- **Times**, `frost bench --draw`'s medians: the step, the batch built (`render.build`), the
  rest of the processor's side of a frame (`gpu.submit`) and the card's own time by its
  timestamps (`gpu`). The frame is drawn off-screen and waited for.
- **Sprites at a steady 60** (`--search`): natively, the largest count whose 99th
  percentile of `frame.overlapped` (the larger of the processor's part of a frame and the
  card's, as a window overlaps them) is within 16.667 ms; in a page, by each player in
  headless Chrome with a profile of its own and a canvas of 960 by 540, the largest whose
  median time from one shown frame to the next is within 17.0 ms and whose 99th percentile
  is within 25 ms. Doubled from 1,000 until a count misses, then halved between to 2 %.
- Every time is printed with the 1-minute load as it began; above 4 it is **not quiet**
  and is not a valid time.

## Results, 14 December 2026

Apple M4 Max (Mac16,5), 14 cores, macOS 27.2.1; `frost` built `--release` from that day's
source; the frame drawn off-screen by wgpu on Metal. The machine was building other work the
whole day (1-minute load 17 to 160), so **no time below is valid** and none is printed;
the instruction counts hold at any load (repeated runs agree within 1 %). Sprites at a
steady 60 are not stated for the same reason: run `--search` on a quiet machine.

Instructions a sprite (a step; a frame drawn), at 20,000 sprites:

| Variant | Step, before | Step, now | Drawing, before | Drawing, now | Draw calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| one (Luau columns) | 9,264 | 8,340 | 2,442 | 2,180 | 2 |
| pages (4 pages in turn) | 9,254 | 8,336 | 7,513 | 7,303 | 20,001 |
| see (half see-through) | 9,255 | 8,328 | 2,499 | 2,295 | 2 |
| layers (4, by height) | 9,251 | 8,327 | 2,695 | 2,470 | 2 |
| scalar (Luau, 8 calls) | 18,418 | 18,426 at 50,000 | 2,401 | 2,158 at 50,000 | 2 |
| still | 1 | 1 | 614 | 198 | 2 |
| tween (no script) | 1,054 | 1,054 | 2,401 | 2,183 | 2 |
| C# under .NET (`csharp.toml`) | | 56 | | 2,188 | 2 |
| C# as Fusion's machine code | | 119 | | 2,176 | 2 |

Where the engine is slow, plainly:

- **Luau.** A sprite moved by Luau costs 8,300 instructions a step with whole columns and
  18,400 with a call a field, against 56 under .NET and 119 in Fusion's code. Most of the
  Luau figure is the interpreter running the loop (its library calls are counted calls, so
  that a recorded game's work is the same everywhere) and the transfer of the columns
  (`each` makes a list of 20,000 numbers a step through the binding's guarded calls, about
  1,800 instructions a thing).
- **Luau's budget.** A run of a script may make a million loop turns and calls (E0305); a
  column read or written counts one a thing. The column script therefore moves at most
  about 55,000 sprites a step, the scalar one about 110,000.
- **Several pictures.** Sprites from several pages taken round in turn cost one draw call
  each (7,300 instructions a sprite drawn, three times one page): the order is kept, and a
  draw binds one picture.
- **Drawing** costs about 2,200 instructions a moving sprite a frame (the batch built, packed
  into 44 bytes, compared with the last frame's and put on the card); a frame where nothing
  moved still packs and compares every sprite (198).
