## Example 1

```toml
# Optional: animation clips, which an entity plays with `Clip = { name = "run" }`. A clip
# is `count` frames of `frame` image pixels each, left to right from `at` on `image`
# (left out: the sprite's own picture), or the `frames` of an atlas `image` by name: a
# pattern (`"run_*"`, as a person counts: `run_10` after `run_9`), a range (`"run_5..0"`)
# or a list of names, patterns and ranges. Shown at `fps` a second (left out: 10), in its
# `order` ("forward", "reverse" or "pingpong", there and back; left out: forward). It loops
# unless `loop = false`. `events` are sent as a frame comes up, and `end` when a clip
# that does not loop is over. A clip of `keys` moves a 2D skeleton's bones instead: each key
# a bone's `field` (as "Rotation.angle") at the times `at` (seconds, from 0, growing)
# taking the values `to`, in a straight line between (texts and whole numbers, as a slot's
# "Sprite.frame" and "Sprite.layer", hold each key until the next); it lasts until its last key, and takes
# `loop` and `end` alone. A bone is a thing under the one playing it, named after that one
# and a slash (`hero/arm`) or named as the key says, so one clip moves every skeleton with
# those bones (E1005 names a missing one). See Animation.
[clips]
run = { image = "art/hero.png", frame = [16, 16], at = [0, 16], count = 6, fps = 12, events = [{ frame = 2, name = "footstep" }] }
land = { frame = [16, 16], at = [0, 32], count = 3, loop = false, end = "landed" }
wave = { image = "art/hero.atlas.toml", frames = "wave_*", fps = 8, order = "pingpong" }
sway = { keys = [{ bone = "arm", field = "Rotation.angle", at = [0, 0.5, 1], to = [-10, 10, -10] }] }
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
# sends its events. `phase_by` makes it go round by the ground covered, not by time, so
# feet keep to the ground at any mix and speed, two or four of them: a clip's `speed` is
# the metres a second its feet stand still at as it was made, its stride that times its
# `seconds` (none said: 0, an idle), the mix's stride its clips' weighted (`Pose.stride`),
# and each step the time goes on by the metres a second the field `phase_by` names (either
# way) times the step, over that stride; by time while no clip of the mix goes anywhere.
# `root` names the joint whose way over the ground (across, not up) moves the thing playing
# the clip (root motion: a lunge, a start or a stop that goes as far as it was made to): the
# clip is drawn in place and each step the thing goes as far as the joint went, turned and
# sized as the thing is, a blend's clips by their weights, a fade's two by its share. A
# `Mover` asks for it as its `vx` and `vz` (the physics moves it next step, colliding);
# any other thing's `Transform` moves. E0574 for a model with no joint of that name.
# `from` borrows a clip of another model file (loaded with the game) for every model that
# has none of its name: bound once by joint names (or `[rigs]`), each joint turned in the
# model as the clip's turns from its rest, the hips' move scaled by their height at rest;
# both rigs must stand alike at rest. E0604 for a file with no such clip.
[poses]
walk = { seconds = 1.0, speed = 1.4, events = [{ at = 0.25, name = "step" }, { at = 0.75, name = "step" }] }
run = { seconds = 0.6, speed = 4.0 }
move = { by = "Gait.speed", phase_by = "Gait.speed", clips = { walk = 1.4, run = 4.0 } }
strike = { seconds = 1.5, loop = false, from = "art/library.glb" }
lunge = { seconds = 0.9, loop = false, root = "Hips" }
```

## Example 3

```toml
# Optional: a file clips are borrowed from, and the name each of its joints has in the
# models that borrow them, where they differ.
[rigs]
"art/library.glb" = { pelvis = "Hips", spine_03 = "Torso" }
# A rig file fits a whole library to a model as it is cooked, at no cost while playing:
# `art/hero.rig.toml` beside `art/hero.glb`, saying `clips = "library.glb"` (a path from its
# folder), gives the model every clip of that file it has none of, rewritten for its joints.
# Joints are paired by role, guessed from their names and the tree (Mixamo, Unreal, Rigify,
# VRM, KayKit; two legs or four), or said: `family` ("humanoid", "quadruped"), `root`, `hips`,
# `head`, lists `spine`, `neck`, `tail`, and for `left_` and `right_`: `shoulder`,
# `upper_arm`, `lower_arm`, `hand`, `upper_leg`, `lower_leg`, `foot`, `toes` (a quadruped's
# front legs are its arms), lists `thumb`, `index`, `middle`, `ring`, `little`. "" says a
# model has none; `rig = "shared.rig.toml"` takes roles from a file several models share;
# a library may have a rig file too. The two may rest differently (A or T, other axes,
# another facing) and differ in joints: twist joints share the roll, others keep their rest.
# The hips move and the feet are placed by the ratio of the legs' lengths (`hands = true`:
# the hands too, by the arms'), and a `Gait` and a blend by the ground take such a clip's
# `speed` times that ratio, so longer legs take longer strides and feet do not slide.
# `frost cook FILE.glb` prints the roles of both. E0609 for a rig file that is wrong; W0464
# (`frost check`) for roles the library moves and the model has no joint for.
# A face is a clip too, `face.NAME`: `frost reference skeletons`.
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
# `[poses]` seconds, or a sprite's clip of `[clips]`). Beside a sprite's `Clip` (2D) a state
# plays the clip of `[clips]` it names on the sprite, from its first frame, at its speed,
# with no fade. A field is the thing's, or that of the thing its `Layer` is over: a
# thing with a `Pose` of its own (and acts, if it likes) and a `Layer` lays that pose over
# the joints of the thing `of` names from `from` down, after its pose and before its `Bone`s.
[acts.hero]
start = "move"
any = [{ to = "fall", when = "not Hero.grounded", fade = 0.2 }]
states.move = { go = [{ to = "jump", when = "on jump", fade = 0.1 }] }
states.jump = { clip = "walk", send = "jumped", go = [{ to = "move", when = ["done", "Hero.grounded"], fade = 0.2 }] }
states.fall = { clip = "run", speed = 0.5, go = [{ to = "move", when = "Hero.grounded" }] }
```

