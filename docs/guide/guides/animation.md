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

### Which way a 3D speck faces

`face` says how its square is turned. `"eye"`, the default, faces the camera. `"velocity"`
runs along the way it flies, from where it was `stretch` seconds before to where it is, as
wide as its size: sparks and embers that streak (in 2D too). `"ground"` lies on whatever
surface is under each of its pixels, turned by `turn` about up: across steps, slopes and
rubble, never floating over a dip or cut by a bump, and never on a wall more than a quarter
of its size above or below it. A scorch, a crack or a ring of light on the floor is one
lying speck; a mark that stays, or arrows laid down a path, is a
[`Decal`](../../reference/particles.md). It reads how far ahead each surface is, as
`depth_fade` does, and needs a camera with perspective.

```toml
[scorch]
Transform = {}
Emitter = { rate = 1, life = 4, speed = 0, size = 1.6, size_end = 1.6, image = "effects", frame = "crack", color = 0x000000, add = 0, shade = 0.9, face = "ground" }
```

### How a 3D speck's light is made

High-end effects are mostly one material with a few numbers, not many systems. A 3D speck
has them: `glow` multiplies its light (above 1 it is brighter than white and blooms, in a
graph that draws into `rgba16f`), and its picture can be an effect sheet, whose four
channels are its shape (red), its hot core (green), the order it dissolves in (blue) and a
dark halo (alpha). `core` whitens the hot core, `shade` lays the halo under it so a pale
flame still reads on pale stone, and `erode` to `erode_end` eats it along its dissolve map
over its life, so a flame breaks up from its tip and a flash dies from its middle out.
How solid it is stays `add` (0 covers), and how much is left `fade` or `alphas`. Setting any
of `core`, `shade` or the erode reads the picture as a sheet; the engine's own,
`image = "effects"`, always is, and its frames are shapes drawn by the engine: `disc`,
`flame`, `spark`, `streak`, `ring`, `crack`, `puff`, `burst`. The plain square read as a
sheet is round, hot in its middle and eaten from its rim.

```toml
[flame]
Transform = { y = 0.1 }
Emitter = { rate = 9, life = 0.6, speed = 0.9, spread = 8, size = 0.5, size_end = 0.25, image = "effects", frame = "flame", color = 0xff8a30, color_end = 0xa02000, glow = 2.2, core = 1, shade = 0.5, erode_end = 0.85 }
```

A speck shines by itself: that is right for fire, and wrong for rain, snow, dust and smoke,
which show only the light that falls on them. `lit = 1` gives a speck that: the sky, the sun
and the view's 16 strongest lamps light it, so rain is bright under a street lamp and nearly
gone in the dark between two. Nothing's shadow falls on it. With `fog` on the lamps
(3D rendering, "Lamps in fog") the air round them glows too.

```toml
[rain]
Transform = { y = 9, z = -12, turn = { z = 180 } }
Emitter = { shape = "box", w = 12, h = 46, rate = 5000, life = 0.95, speed = 11, spread = 1.5, face = "velocity", stretch = 0.03, size = 0.012, size_end = 0.012, add = 0.6, lit = 1, color = 0xaeb8c4, color_end = 0xaeb8c4 }
```

### Effects by name

`preset` starts an emitter as one of the engine's effects, drawn from its own sheet with
the numbers above, and anything written beside it changes that one thing:

| Preset | Is |
| --- | --- |
| `fire` | Licking flames with hot cores and a dark halo, eaten from the tip as they rise |
| `embers` | Motes drifting up on the heat, streaked along their flight, cooling to dull red |
| `sparks` | Fast hot streaks that fall and die: a burst from `emit(thing, n)`, or a `rate` |
| `impact` | A strike's flash, white-hot, gone in a fifth of a second: `emit(thing, 1)` |
| `scorch` | A crack burnt into the ground it lies on, dissolving away: `emit(thing, 1)` |
| `dissolve` | A grey puff that swells and breaks up: dust, smoke, a thing vanishing |

An effect is a few of them. A forge fire (`fixtures/forge`):

```toml
[fire]
Transform = { y = 0.6 }
Emitter = { preset = "fire" }

[embers]
Transform = { y = 0.6 }
Emitter = { preset = "embers" }

[sparks]
Transform = { y = 0.5 }
Emitter = { preset = "sparks", rate = 3, speed = 3.5 }
```

A heavy blow (`fixtures/impact`): `impact`, `scorch` and `sparks` emitters where it lands,
and a script that lets them go with the camera's `Shake`:

```lua
emit(find("flash"), 1)
emit(find("scorch"), 1)
emit(find("sparks"), 24)
set(find("camera"), "Shake", "trauma", 0.8)
```

The numbers are for 3D, in metres. A script that writes fields one by one writes `preset`
first; writing it again starts from the preset again. Glow above 1 blooms only in a graph
that draws in `rgba16f`. Measured on an Apple M4 Max at 1920 by 1080, against the same scene
without them: a hall of 100 forge fires (`stress/fires`) costs the card 0.15 to 0.3 ms a
frame in four more draws, and 48 blows at once 0.2 to 0.35 ms in one more.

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

### A whole library, fitted as the model is cooked

A character that arrives with no clips, or with ones you cannot use, takes a library's:
a model file whose clips every body of its kind plays. Write one file beside the model,
named after it:

```toml
# art/guard.rig.toml, beside art/guard.glb
clips = "library.glb"
```

- The cook rewrites every clip of `art/library.glb` for the guard's own joints and keeps
  the result in the cache, so nothing is worked out while the game plays. A clip the model
  has itself wins over the library's of that name. `[poses]` names the clips as if they
  were the model's own.
- Joints are paired by what they are (hips, spine, head, each arm and leg, fingers), which
  the cook guesses from their names and the tree: Mixamo, Unreal's mannequin, Rigify, VRM
  and KayKit names are known. `frost cook art/guard.glb` prints what it took each for, as
  lines you can paste into the rig file and change: `left_hand = "wrist.l"`, `head = ""`
  for a body with none.
- The two may stand differently at rest (arms out or down, joints pointing other ways,
  facing the other way) and have other joints: a twist joint shares its limb's roll, a
  joint the library has not keeps its rest, and one only the library has is passed over.
- The hips travel and the feet are placed by how long the model's legs are beside the
  library's. A `Gait` and a blend by the ground know that ratio, so a walk made at 1.4 m/s
  is in step at 2.1 on legs half as long again, and the feet hold the ground.
  `hands = true` places the hands as the feet are, for a clip that holds something.
- A four-legged body takes a four-legged library the same way (`family = "quadruped"`
  where the guess needs it).
- `frost check` says when the library moves a joint the model has none for (`W0464`), and
  a rig file that names a joint the model has not stops the cook with the guessed roles
  written out (`E0609`). Neither the rig file nor a library that nothing draws goes with an
  export.

The engine's `rigs` fixture has a tall A-posed walker, a stout one with twist joints and
a pony play a T-posed mover's and a dog's clips.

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
