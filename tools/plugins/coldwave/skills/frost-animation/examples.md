## Example 1

```toml
# Optional: animation clips, which an entity plays with `Clip = { name = "run" }`. A clip
# is `count` frames of `frame` image pixels each, left to right from `at` on `image`
# (left out: the sprite's own picture), or the `frames` of an atlas `image` by name: a
# pattern (`"run_*"`, as a person counts: `run_10` after `run_9`), a range (`"run_5..0"`)
# or a list of names, patterns and ranges. Shown at `fps` a second (left out: 10), in its
# `order` ("forward", "reverse" or "pingpong", there and back; left out: forward). It loops
# unless `loop = false`. `events` are sent as a frame comes up, and `end` when a clip
# that does not loop is over. See Animation.
[clips]
run = { image = "art/hero.png", frame = [16, 16], at = [0, 16], count = 6, fps = 12, events = [{ frame = 2, name = "footstep" }] }
land = { frame = [16, 16], at = [0, 32], count = 3, loop = false, end = "landed" }
wave = { image = "art/hero.atlas.toml", frames = "wave_*", fps = 8, order = "pingpong" }
```

## Example 2

```toml
# Optional: what a model's clip sends as a 3D thing's `Pose` plays it, by the clip's name:
# each event's name and the moment of the clip it is sent at (`at`, in seconds), about the
# thing, with the moment as its value; read by scripts in the next step with
# `events("step")`, in Luau and C# alike (a script plays a sound on it). `seconds` is the
# clip's length in the model (`assets.picture` lists it), and `loop` whether it goes round
# (left out: true; one that does not sends nothing once it holds its end), in every model
# the game loads with a clip of that name, whatever the cook found: a model's clip goes
# round when each joint ends within a millimetre, two degrees and a thousandth of its size
# of where it began, and is bent so it ends there exactly (no tick as it starts again). A game that loads a model whose clip of that name lasts another length
# is refused (E0486). `frost check` says (W0461) of a clip a `Pose` plays that holds its end
# though it nearly goes round (no joint off by more than ten times that), which joint and
# how far: a cycle exported a little off, which a line here has go round.
# An entry with `clips` is a blend a `Pose.clip` may name: its clips placed at one number or
# two, mixed by where `Pose.x` (and `y`) falls among them (linear between neighbours; over
# any layout in two), each at the same part of its own length so feet stay in step, every
# one said here with its `seconds`. `by` names the fields copied into `Pose.x` and `y` each
# step (left out: a script writes them). A blend's `time` counts rounds; its heaviest clip
# sends its events.
# `from` borrows a clip of another model file (loaded with the game) for every model that
# has none of its name: bound once by joint names (or `[rigs]`), each joint turned in the
# model as the clip's turns from its rest, the hips' move scaled by their height at rest;
# both rigs must stand alike at rest. E0604 for a file with no such clip.
[poses]
walk = { seconds = 1.0, events = [{ at = 0.25, name = "step" }, { at = 0.75, name = "step" }] }
run = { seconds = 0.6 }
move = { by = "Gait.speed", clips = { walk = 1.4, run = 4.0 } }
strike = { seconds = 1.5, loop = false, from = "art/library.glb" }
```

## Example 3

```toml
# Optional: a file clips are borrowed from, and the name each of its joints has in the
# models that borrow them, where they differ.
[rigs]
"art/library.glb" = { pelvis = "Hips", spine_03 = "Torso" }
```

## Example 4

```toml
# Optional: a thing's acts, which `Acts.name` names: each state a clip or blend (`clip`, the
# state's name when left out; "" nothing, for a layer) at `speed`, entered from its start,
# `send` an event about the thing as it is. Each step after the scripts, a thing takes the
# first transition whose conditions all hold, of `any` (to another state) then its state's
# `go`, and fades over its `fade`. A condition: `Comp.field` (true, not 0), `not Comp.field`,
# `Comp.field > 2` (`< <= > >= == !=`, or text in quotes), `on jump` (an event about the
# thing this step: a trigger), `done` (the clip has played to its end once; needs its
# `[poses]` seconds). A field is the thing's, or that of the thing its `Layer` is over: a
# thing with a `Pose` of its own (and acts, if it likes) and a `Layer` lays that pose over
# the joints of the thing `of` names from `from` down, after its pose and before its `Bone`s.
[acts.hero]
start = "move"
any = [{ to = "fall", when = "not Hero.grounded", fade = 0.2 }]
states.move = { go = [{ to = "jump", when = "on jump", fade = 0.1 }] }
states.jump = { clip = "walk", send = "jumped", go = [{ to = "move", when = ["done", "Hero.grounded"], fade = 0.2 }] }
states.fall = { clip = "run", speed = 0.5, go = [{ to = "move", when = "Hero.grounded" }] }
```

