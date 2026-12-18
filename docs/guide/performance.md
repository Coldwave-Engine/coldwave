# Performance

How fast the engine runs a game, measured on scenes in its own repository, and the films
made with it.

A **frame** is a step and its picture, waited for on the graphics card; a **step** is the
simulation alone (scripts, physics, animation and interface). A frame under 16.7 ms holds
60 frames a second. `frost bench --draw` measures your own game the same way: it plays the
recorded input, draws every step off-screen and prints the median frame after 30 steps of
warming up, with the machine's load beside it, because a busy machine's numbers lie.

## The numbers

Measured on {{facts:perf.machine}} with {{facts:perf.build}}: each scene three
times, the median of the three runs' medians. The load is the machine's 1-minute load
average as each run started.

| scene | frame, 960x540 | frame, 1920x1080 | step | load |
| --- | --- | --- | --- | --- |
| Meshes | {{facts:perf.scenes.meshes.frame_ms|ms}} | {{facts:perf.scenes.meshes-1080.frame_ms|ms}} | {{facts:perf.scenes.meshes.step_ms|ms}} | {{facts:perf.scenes.meshes.load}}, {{facts:perf.scenes.meshes-1080.load}} |
| Office | {{facts:perf.scenes.office.frame_ms|ms}} | {{facts:perf.scenes.office-1080.frame_ms|ms}} | {{facts:perf.scenes.office.step_ms|ms}} | {{facts:perf.scenes.office.load}}, {{facts:perf.scenes.office-1080.load}} |
| Figures | {{facts:perf.scenes.figures.frame_ms|ms}} | - | {{facts:perf.scenes.figures.step_ms|ms}} | {{facts:perf.scenes.figures.load}} |
| Bodies | {{facts:perf.scenes.bodies.frame_ms|ms}} | - | {{facts:perf.scenes.bodies.step_ms|ms}} | {{facts:perf.scenes.bodies.load}} |
| A whole game | {{facts:perf.scenes.game.frame_ms|ms}} | - | {{facts:perf.scenes.game.step_ms|ms}} | {{facts:perf.scenes.game.load}} |
| Sprites | {{facts:perf.scenes.sprites.frame_ms|ms}} | - | {{facts:perf.scenes.sprites.step_ms|ms}} | {{facts:perf.scenes.sprites.load}} |
| Tilemap | {{facts:perf.scenes.tilemap.frame_ms|ms}} | - | {{facts:perf.scenes.tilemap.step_ms|ms}} | {{facts:perf.scenes.tilemap.load}} |
| Interface | {{facts:perf.scenes.interface.frame_ms|ms}} | - | {{facts:perf.scenes.interface.step_ms|ms}} | {{facts:perf.scenes.interface.load}} |
| Bunnymark | {{facts:perf.scenes.bunnymark.frame_ms|ms}} | - | {{facts:perf.scenes.bunnymark.step_ms|ms}} | {{facts:perf.scenes.bunnymark.load}} |
| Boids | {{facts:perf.scenes.boids.frame_ms|ms}} | - | {{facts:perf.scenes.boids.step_ms|ms}} | {{facts:perf.scenes.boids.load}} |
| Pyramid | {{facts:perf.scenes.pyramid.frame_ms|ms}} | {{facts:perf.scenes.pyramid-1080.frame_ms|ms}} | {{facts:perf.scenes.pyramid.step_ms|ms}} | {{facts:perf.scenes.pyramid.load}}, {{facts:perf.scenes.pyramid-1080.load}} |
| Embers | {{facts:perf.scenes.embers.frame_ms|ms}} | {{facts:perf.scenes.embers-1080.frame_ms|ms}} | {{facts:perf.scenes.embers.step_ms|ms}} | {{facts:perf.scenes.embers.load}}, {{facts:perf.scenes.embers-1080.load}} |
| Cinder | {{facts:perf.scenes.platformer.frame_ms|ms}} | - | {{facts:perf.scenes.platformer.step_ms|ms}} | {{facts:perf.scenes.platformer.load}} |
| Crowd | {{facts:perf.scenes.crowd.frame_ms|ms}} | - | {{facts:perf.scenes.crowd.step_ms|ms}} | {{facts:perf.scenes.crowd.load}} |

At 1920x1080 the scene is the same game with its `[window] size` set so.

### Start to the first frame

From the command to the first picture written (`frost run --headless --steps 1 --shot`),
the median of five: cold with an empty cook cache, warm with the cache the cold run left.

| game | cold | warm | load |
| --- | --- | --- | --- |
| The empty game | {{facts:perf.starts.empty.cold_ms}} ms | {{facts:perf.starts.empty.warm_ms}} ms | {{facts:perf.starts.empty.load}} |
| Cinder | {{facts:perf.starts.platformer.cold_ms}} ms | {{facts:perf.starts.platformer.warm_ms}} ms | {{facts:perf.starts.platformer.load}} |
| Embers | {{facts:perf.starts.embers.cold_ms}} ms | {{facts:perf.starts.embers.warm_ms}} ms | {{facts:perf.starts.embers.load}} |

## The stress scenes

Each is a game that `frost test` plays to its recorded checksum, filmed by the engine.

@@demo:stress-meshes@@

**Meshes**: 3,000 models on a grid under eight lamps, half of them swayed by a material
the script feeds each step, and a circling camera: the renderer's instanced draws.

@@demo:stress-office@@

**Office**: 300 of the engine's figure typing, sitting, waving and walking, each from a
moment of its own: posing every figure that shows.

@@demo:stress-bodies@@

**Bodies**: 5,000 boxes dropped in a hundred piles and 500 hinges in ten hanging chains:
the physics, most of all while the piles settle.

@@demo:stress-game@@

**A whole game**: 2,000 sprites, 300 bodies, 200 units a script drives, 100 interface
nodes and a 256 by 64 tilemap under a panning camera: a whole step when no one system is
pushed to its limit.

@@demo:bunnymark@@

**Bunnymark**: sprites moved by Luau under the bunnymark's rules, all in one batch.

@@demo:pyramid@@

**Pyramid**: a pyramid of boxes struck by a ball, stacked and resting in Jolt.

## The films on the front page

Each is the engine playing a recorded run, drawn frame by frame, and the number is what
was in its world. They are on the [showcase](showcase.md). The front page's own film is cut from
the showcase's [five places](showcase.md#five-places), which the engine drew frame by frame,
not in real time.

- **Night City**: a city at night, built from one seed every time it loads: 87,329 things.
- **Keep**: a stone keep brought down by a wrecking ball, in Jolt: 1,893 bodies.
- **Murmur**: a flock over the sea, each bird steered by its neighbours, in C#: 30,000
  birds.
- **The wood**: a valley from the air, 9,000 trees, a column of 300 soldiers and a herd of
  60 horses, made by a script as the game loads.

The first three were drawn by an earlier build from scenes made for the front page; those
scenes are not in the repository, so they are not measured here. The wood is a film, not a
measurement. It is a [sample](../examples/farm-woods/game.toml) with a recorded run and
pictures that `frost test` holds, like the other demos on the [showcase](showcase.md):
[a day](../examples/farm-day/game.toml), [ink](../examples/farm-ink/game.toml),
[the camp](../examples/farm-camp/game.toml) and
[Meadow hop](../examples/meadow-hop/game.toml), whose atlas in blocks takes 1.6 MB of
graphics memory against 6.3 MB as plain pictures (`frost check --costs`). Their models and
pictures are by Quaternius and Kenney: see the [credits](credits.md).

## Quality that adapts

A game that names tiers to step through (`[tiers] adapt`, [the display page](../display.md#adapting-to-the-card))
is drawn with fewer pixels and then in its lower tiers while the graphics card is behind,
and back when it catches up. One run, on 17 Dec 2026, an Apple M4 Max with its 120 Hz
built-in screen, **at a load of 31 to 52 on a machine busy with other builds: unfit to
claim, kept to show the steps**:

- The game: `stress/avenue` with 128 houses in place of 64 (a street twice as long), a
  window of 1600 by 900 points (3200 by 1800 pixels), and two tiers, `medium` (`msaa = 1`,
  `ao = false`) and `low` (also `scale = 0.5`, no bloom, no shadows, 16 lights), with
  `adapt = ["medium", "low"]`; its models copied beside it (an export takes only what is in
  the game's folder), exported for the desktop and played live for 80 seconds. The camera
  walks the street for about 32 seconds and then out past its end.
- In the street the frames came 25 to 29 ms apart against 16.7 due, 0.1 ms of each the
  processor's. The pixels stepped first (to 1,440,000, half each way), then the tier to
  `medium`, where frames kept their pace (8.3 ms, the screen's refresh). Three times it
  stepped back up after the wait and, some seconds on, down again as the street ahead
  grew heavier: six moves in some 30 seconds.
- Past the street's end the game was drawn as it asks again, and later its pixels came
  back (to 3,240,000, three quarters each way). The world was the same throughout: no step
  reads the tier.

What the lines said, in order (`frost_player:` left off):

```text
the 3D scene is drawn with at most 1440000 pixels
drawn in tier `medium`: the frames came 29.2 ms apart against 16.7 ms due, 0.1 ms of each the processor's: the card is behind
drawn as the game asks: the frames kept their pace, 8.3 ms apart against 16.7 ms due
drawn in tier `medium`: the frames came 24.9 ms apart against 16.7 ms due, 0.1 ms of each the processor's: the card is behind
drawn as the game asks: the frames kept their pace, 8.3 ms apart against 16.7 ms due
drawn in tier `medium`: the frames came 29.1 ms apart against 16.7 ms due, 0.1 ms of each the processor's: the card is behind
drawn as the game asks: the frames kept their pace, 8.3 ms apart against 16.7 ms due
the 3D scene is drawn with at most 3240000 pixels
```

Not measured yet: a phone and a page (the same code is in their players; neither was run).

## What is not fast yet

- **3D physics past a few thousand bodies.** The cost of a step rises steeply: boxes in a
  pit took 0.84 ms at 2,000 bodies and 36.8 ms at 16,000.
- **Memory for skinned characters**: about 2.4 MB each.
- **Memory for joints**: 16,000 chain links took 1,345 MB.
