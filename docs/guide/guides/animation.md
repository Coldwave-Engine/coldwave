# Animation and posing

Make things move without writing a line of script for each step: clips that play frames
of a sheet, tweens, specks from an emitter, and in 3D a model's own clips and the states
of a character that acts.

| Tool | Moves |
| --- | --- |
| [Clips](#clips) | Frames of a sheet, on a sprite |
| [Tweens](#tweens) | One number, somewhere over a time |
| [Specks](#specks) | Many small pictures from an emitter |
| [Spin](#spinning) | A thing, at a steady rate |
| [Poses](#3d-models-poses) and [acts](#3d-characters-that-act) | A 3D model, by its own clips |

All of it is world state, so a recording, a seek and a checksum see it. Every field is in
the [animation reference](../../reference/animation.md).

@@demo:scrap-boss@@

Animation runs after the scripts in each step. What a script decides is on the frame
drawn after that step, and an event the animation sends (a clip's footstep, a tween's
`done`) is read by scripts in the next step.

## The sample

The [clips sample](../../examples/clips/game.toml) walks a sprite across and back with a
tween, plays its walk clip, puffs dust at each footstep the clip sends, and fades a
banner in halfway:

::: include examples/clips/game.toml

::: include examples/clips/scene.toml

::: include examples/clips/walk.luau
::: include examples/clips-cs/walk.cs

## Clips

A clip is a run of equal frames on one picture, left to right, declared once under
`[clips]` in the project file:

| Key | Is |
| --- | --- |
| `frame` | A frame's size in pixels |
| `at` | Where the first frame is |
| `count` | How many frames |
| `fps` | How fast |
| `loop` | `false` holds the last frame; left out, the clip loops |
| `end` | An event sent once when a clip with `loop = false` is over (`end = "landed"`) |
| `events` | `[{ frame = 1, name = "footstep" }]` sends an event about the thing each time that frame comes up |

A thing with a `Sprite` and `Clip = { name = "walk" }` plays it: the engine writes the
sprite's `src_*` (and its `image`, when the clip names one) every step. The `Clip` part:

| Field | Default | Does |
| --- | --- | --- |
| `name` | `""` | The clip to play |
| `time` | 0 | Seconds into the clip |
| `speed` | 1 | 0 holds the frame, 2 plays twice as fast |
| `frame` | 0 | The frame showing. The engine's to write: read it, do not write it |

To change clip, set `name` and set `time` to 0. Setting only `name` carries on from the
same moment, which keeps a run and a run-with-sword in step.

### From Aseprite

Save the figure from Aseprite into the game's folder and name the file as the sprite's
picture. Each tag is a clip called by the file and the tag, with no line in the project
file:

```toml
[hero]
Transform = { x = 120, y = 40 }
Sprite = { image = "art/hero.aseprite", frame = "0" }
Clip = { name = "hero/walk" }
```

Frames are named by their number from 0; each plays for its own duration, a tag's
direction and repeat count as Aseprite plays them; a slice with a pivot stands every frame
it covers on `Transform` by that point. Save the file and the game shows it at once. The
rules are in [Atlases](../../atlases.md#aseprite-files); `fixtures/aseprite` is the sample.

## Tweens

This call takes one number field from what it is to 280 over two and a half seconds:

```lua
tween(entity, "Transform", "x", 280, 2.5, { ease = "in_out_quad" })
```

Its options:

| Option | Values | Default | Does |
| --- | --- | --- | --- |
| `ease` | `linear`, `in_quad`, `out_quad`, `in_out_quad`, `in_cubic`, `out_cubic`, `in_out_cubic`, `out_back`, `out_bounce` | `linear` | How it gets there |
| `from` | a number | the field's value | Where it starts |
| `loop` | `"restart"`, `"pingpong"` | none | Goes for ever |
| `done` | an event's name | none | Sent when it ends |

- A tween is a thing of its own: `tween` returns it and `despawn` stops it.
- When it ends it writes `to` exactly and is gone.
- Of two tweens on one field, the later one wins.

> **Limit.** A tween cannot move the `Transform` of an interface node the engine places
> (`E1306`): tween its `Anchor.dx`, `Scale` or `Opacity` instead.

## Specks

An `Emitter` describes specks: how long they live, how fast and how widely they leave,
their gravity, size and colour from start to end, whether they add light or cover.

- `emit(entity, n)` lets `n` of them go and returns a `Burst`, the one thing that holds
  them all, so a thousand specks are not a thousand things.
- `rate` lets them go by itself, that many a second.
- The `seed` picks directions and speeds, so equal seeds emit equal patterns and a run
  replays the same dust.

> **Limit.** At most 16,384 are alive at once (`E0560`).

What 2D makers know from other engines' particle effects is all fields of the one part:

- **Shape.** `shape = "circle"`, `"ring"`, `"box"` or `"line"`, sized by `w` and `h`:
  a circle or a ring sends its specks out from its middle.
- **Over their life.** `sizes`, `colors`, `alphas` and `speeds` are curves, keys spread
  evenly from start to end: `sizes = "2 6 0"` grows then shrinks.
- **Pushed and turned.** `gravity` falls, `drag` slows, `radial` pushes out from the
  emitter (below 0 pulls in) and `vortex` swirls about it, in degrees a second.
- **Pictures.** `image` (and `frame` of an atlas) draws each speck as a picture, tinted
  by its colour; `clip` plays one of the project's clips over each speck's life, and
  `cells_across` and `cells_down` play a sheet of cells once over it, in 2D and 3D alike;
  `turn` and `spin` turn it; `trail` draws where it was, a ribbon fading to its tail.

In 3D a speck faces the camera and is drawn after the meshes, unlit. Smoke and dust
that cover (`add = 0`) are drawn farthest first so the nearer hides the farther, and
`soft = 1` rounds a speck with a faded rim. Where a speck passes into the floor or a wall
it would cut a hard line there; `depth_fade = 0.5` fades it out over the last half unit
before the surface behind it instead, so smoke meets the ground softly. The game then
draws how far ahead each surface is once a frame (as ambient occlusion and outlines do),
which costs the card a little more: give it to the emitters that need it. Specks of one
picture, and plain ones beside them, are one instanced draw (`fixtures/soft3d`,
`stress/specks`).

A spark that slows, grows then shrinks, and spins:

```toml
[sparks]
Transform = { x = 100, y = 96 }
Emitter = { life = 0.6, speed = 150, drag = 4, image = "art/spark.png", sizes = "6 8 0", spin = 540 }
```

None of this is stepped: each speck is worked out from its burst's seed and age, so a
seek, a replay or a browser draws the same specks, and drawing them writes nothing
(`fixtures/hitsparks`).

## Spinning

`Spin = { rate = 90 }` turns a thing at a steady rate with no script, in degrees a second:

- in 2D, its `Rotation.angle`;
- in 3D, about its own axis (`axis_x`, `axis_y`, `axis_z`; left out, its own z).

## 3D models: poses

A glTF model's own clips play with `Pose = { clip = "walk" }` beside its `Mesh`:

| Field | Default | Does |
| --- | --- | --- |
| `clip` | `""` | The clip; set it to play another |
| `time` | 0 | Seconds into the clip; 0 starts again |
| `speed` | 1 | 0 holds it |
| `fade` | 0 | Seconds over which the pose it was in mixes into the new one |

`[poses]` in the project file declares events a model's clip sends at moments of it, read
by scripts in the next step.

`Gait` picks the clip for a walking thing by how fast it goes over the ground, each played
at the speed it was made for, with a fade between:

| Clip | Plays | Default |
| --- | --- | --- |
| `idle` | below `walk_at` metres a second | `walk_at = 0.3` |
| `walk` | from `walk_at` | |
| `run` | from `run_at` | `run_at = 3` |

A script can turn one joint of a posed model itself: a `Bone = { of = "hero", joint =
"head", qx, qy, qz, qw }` thing overrides that node after the clip, and `bone(thing,
"hand")` reads where a joint is in the world. `Parent = { of = "hero", joint = "hand" }`
holds a sword in the hand. The engine's own `pose` example has an arm,
a held box and a light at its tip.

## 3D characters that act

A character that stands, walks, runs, jumps and swings a sword needs no script that plays a
clip. Its states are written once in the project, and the engine steps them after the
scripts; the script only moves the character and says what it does.

```toml
[components.Hero]
swinging = false

[poses]
idle = { seconds = 3.375 }
walking = { seconds = 1.2917 }
run = { seconds = 0.875 }
jump = { seconds = 1.25, loop = false }
move = { by = "Gait.speed", clips = { idle = 0, walking = 1.25, run = 4.0 } }

[acts.knight]
start = "move"
states.move = { go = [{ to = "jump", when = "on jump", fade = 0.15 }] }
states.jump = { send = "jumped", go = [{ to = "move", when = "done", fade = 0.3 }] }
```

- **Blends.** `move` is a blend: the knight's speed (`Gait.speed`, which a `Gait` beside
  `Acts` measures) places it between two clips, mixed in step so the feet stay together.
  With two numbers (`by = ["Aim.side", "Aim.ahead"]`, `clips = { idle = [0, 0], left =
  [-1, 0], ... }`) it strafes. `Pose.clip = "move"` plays a blend without acts too.
- **Acts.** `Acts = { name = "knight" }` beside the `Pose` plays `[acts.knight]`. Each step
  the first transition whose conditions hold is taken, faded over its `fade`: a field
  (`Hero.hp <= 0`, `not Hero.grounded`), an event about the thing this step (`on jump`,
  which `send("jump", knight)` fires once), or `done`. `any` transitions are tried from
  every state first. `Acts.state` says where it is; writing it goes there at once.
- **Layers.** A second thing with a `Pose`, `Layer = { of = "knight", from = "Torso" }`
  and acts of its own lays a sword swing over the knight from the torso up while it walks;
  a state with `clip = ""` lays nothing, and the swing fades in and out. `additive = true`
  adds a clip's change instead (a breath, a recoil).

Every choice is in the world, so a recording replays it exactly and a checksum covers it.
The engine's `act` fixture is the knight doing all of this.

### Another model's clips

A model can play another model's clips. This line under `[poses]` gives every model with
no `strike` of its own the Ranger's:

```toml
strike = { seconds = 1.5, from = "art/Ranger.glb" }
```

- It is bound once as the game loads to the joints of the same names, or to the names
  `[rigs]` maps (`"art/Ranger.glb" = { pelvis = "Hips" }`).
- Each joint is turned in the model as the clip's is from its rest, so a taller character
  or one whose joints point other ways plays it alike, as long as both stand alike at
  rest.
- The engine's `retarget` fixture has a woodsman and a knight play a ranger's strike.

### How a pose is drawn

A posed model is bent on the graphics device:

- The joints are worked out on the CPU once a pose, and the vertex stage bends the
  model's own meshes by them, in the picture and in every shadow map, on every backend.
- Every thing on one model is one instanced draw a part, so a crowd of one model costs
  little more than one figure.
- It is drawing, never simulation: checksums do not change.

> **Not yet.** Hiding a model's node.

## Checks

```sh
frost check game.toml
frost run --headless --steps 180 --state game.toml  # state: {"walk.luau":{"steps":15}}
frost test game.toml
```

`--state` prints what the script counted: fifteen footsteps in three seconds of a clip
that sends two every four frames at ten frames a second, back and forth.
