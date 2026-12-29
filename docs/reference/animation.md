# animation

Use when animating sprites or models, playing clips and poses, tweening fields or handling animation events.

| In a script | Does |
| --- | --- |
| `bone(entity, "joint")` | World x, y, z, qx, qy, qz, qw of a unique model node, including this step's writes, without drawing; E0574 for a missing/ambiguous joint or invalid rig. See Bone |
| `tween(entity, "Transform", "x", to, seconds, { ease = "out_quad" })` | Takes one number field of an entity from what it is to `to` over `seconds`, a little each step, and returns the tween (an entity: `despawn` it to stop). Options: `ease`, `from`, `loop` (`"restart"`, `"pingpong"`), `done` (an event sent when it ends). See Animation |

## Animation

Three components move things without a line of script per step. All are stepped after
the scripts, so what a script decides in a step is on the frame drawn after it.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Clip` | `name` | text | `""` | The clip to play, by its name under `[clips]` in the project file. Empty plays nothing |
| `Clip` | `time` | number | 0 | Seconds into the clip. Set it to 0 to start again |
| `Clip` | `speed` | number | 1 | How fast time passes: 0 holds the frame, 2 plays twice as fast. Less than 0 is 0 |
| `Clip` | `frame` | whole number | 0 | The frame showing, counted from 0 (its place in the clip's `frames`). Written by the engine: read it, do not write it |
| `Tween` | `slot` | whole number | 0 | With `generation`, the entity whose field changes. `tween()` fills both |
| `Tween` | `generation` | whole number | 0 | See `slot` |
| `Tween` | `component` | text | `""` | The component that holds the field |
| `Tween` | `field` | text | `""` | The field: a number or a whole number (which gets the nearest) |
| `Tween` | `from` | number | 0 | The value it starts from |
| `Tween` | `to` | number | 0 | The value it ends on, exactly |
| `Tween` | `time` | number | 0 | Seconds since it began |
| `Tween` | `seconds` | number | 1 | How long it takes. 0 or less is at once |
| `Tween` | `ease` | text | `"linear"` | How it gets there: see Easings |
| `Tween` | `loop` | text | `""` | `""` once, `"restart"` from the start again for ever, `"pingpong"` there and back for ever |
| `Tween` | `done` | text | `""` | The event sent, about the changed entity, when it ends. Empty sends none |

- **Clips.** A clip is a run of frames on one picture, equal cells from left to right,
  declared once in the project file:
  `run = { image = "art/hero.png", frame = [16, 16], at = [0, 16], count = 6, fps = 12 }`.
  An entity with a `Sprite` and `Clip = { name = "run" }` shows it: the engine writes the
  sprite's `src_x`, `src_y`, `src_w`, `src_h` (and its `image`, when the clip names one)
  each step. Or it is frames of an atlas by name, and the engine writes the sprite's
  `frame`: `walk = { image = "art/hero.atlas.toml", frames = "walk_*", fps = 12 }`, where
  `frames` is a pattern (in counting order), a range (`"walk_7..0"`) or a list of them;
  one the atlas has not stops the load with `E0453`. `order = "reverse"` plays it
  backwards, `"pingpong"` there and back (each end once). A clip loops unless it says
  `loop = false`; then it stays on its last frame (the first, there and back). To change clip, set `name` and set `time` to 0; setting only `name` carries on
  from the same moment, which is how a run and a run-with-sword stay in step. A name
  that is no clip stops the step with `E1001`.

- **States.** `Acts = { name = "hero" }` beside the `Clip` lets the project's
  `[acts.hero]` choose the clip instead of a script: each state plays the clip of its name
  (or its `clip`), and goes to another when a transition's conditions hold, a field
  (`Hero.vx != 0`), an event about the entity this step (`on jump`) or its clip played to
  its end once (`done`), checked each step before the clips play. The state is in the
  world (`Acts.state`), so a recording replays it (the project page's `[acts]`).

- **Clip events.** A clip may send events as frames come up:
  `events = [{ frame = 2, name = "footstep" }]` sends `footstep` about the entity, with
  the frame as its value, each time frame 2 comes up. `end = "landed"` on a clip that
  does not loop sends `landed` once, when its last frame has had its time. Scripts read
  them with `events("footstep")` in the next step, since animation runs after scripts.

- **Tweens.** A tween changes one number of one entity from a value to another over a
  time. Start one with `tween(entity, "Transform", "x", 200, 0.5, { ease = "out_quad" })`
  (see the script API). It is an entity of its own with a `Tween`, so an entity can have
  several at once, they are in the checksum, and `despawn` on what `tween` returned
  stops one. When it ends it writes `to`, sends its `done` event if it names one, and
  is gone. A tween whose entity is gone goes too. Two tweens on one field both write,
  and the later-made one wins.

- **Easings.** `linear`, `in_quad`, `out_quad`, `in_out_quad`, `in_cubic`, `out_cubic`,
  `in_out_cubic`, `out_back` (past the end, then back) and `out_bounce`. `in` starts
  slow, `out` ends slow. Another name stops the step with `E1002`.

### Scripted joints

A 3D `Bone` overrides a model node after clip blending, or its rest without `Pose`.
Ordinary `set` writes it in Luau and C#; removing it restores clip/rest. Overrides are
world components: checksum, snapshots and replay keep them. `bone(thing, "hand")`
reads the world pose; `world.bone` reads it over the protocol. `Parent.joint` attaches
a tool using its Transform as the socket offset. Unevenly scaled turns have Parent's
usual shear limitation.

Things with overrides or joint attachments advance their model clips before scripts;
their clip events are therefore readable then. They draw the exact pose before shadows,
without crowd rounding or rest-box culling. First adding one during a step holds its
clip clock until the next step. Other clips retain their normal stage. Reads see all
writes made so far; later scripts, tweens, Spin or Follow can still move things.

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

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Parent` | `joint` | text | `""` | Local to this model node of `of`; empty keeps ordinary parenting. E0574 for a missing or ambiguous joint as a project loads; later it hangs from `of` itself (`W0474`). Uses the current pose, including Bone overrides |
| `Bone` | `of` | text | `""` | Skinned thing's name. One override entity per joint; give it Parent.of too to despawn it with that thing |
| `Bone` | `joint` | text | `""` | Unique model node name, including unweighted sockets; duplicates or matrix-only nodes are refused (E0574) as a project loads. While a game runs, a part that names a thing or joint not there never stops it: it is left out until it is, and `game.info` warns (`W0474`) |
| `Bone` | `qx` | number | 0 | Absolute local quaternion x; finite components, nonzero quaternion, normalised when sampled |
| `Bone` | `qy` | number | 0 | Quaternion y |
| `Bone` | `qz` | number | 0 | Quaternion z |
| `Bone` | `qw` | number | 1 | Quaternion w |
| `Bone` | `translation` | true or false | false | Override local translation too; otherwise keep the clip/rest translation |
| `Bone` | `x` | number | 0 | Absolute local translation x, metres; finite |
| `Bone` | `y` | number | 0 | Translation y |
| `Bone` | `z` | number | 0 | Translation z |
| `Spin` | `rate` | number | 0 | Degrees a second, anticlockwise seen from the end of its axis. In 2D it turns `Rotation.angle`, kept from 0 to 360 |
| `Spin` | `axis_x` | number | 0 | In 3D, the axis it turns about, in its own frame: x |
| `Spin` | `axis_y` | number | 0 | Its y |
| `Spin` | `axis_z` | number | 1 | Its z: about its own z, the way a 2D thing turns |
| `Pose` | `clip` | text | `""` | The clip, by its name in the model (`assets.picture` lists them). Set it to play another: `set(thing, "Pose", "clip", "run")`, read it to know which plays. Empty, or a name the model has not, is the rest |
| `Pose` | `time` | number | 0 | Seconds into the clip. Set it to 0 to start again; left, a new clip goes on from the same moment. A clip that ends where it began goes round (each joint within a millimetre, two degrees and a thousandth of its size; `[poses]` `loop` says otherwise), any other holds its end, in the picture and in the joints `bone` reads and a `Parent.joint` hangs from alike |
| `Pose` | `speed` | number | 1 | How fast its time passes: 0 holds it. Less than 0 is 0 |
| `Pose` | `fade` | number | 0 | Seconds a change of clip mixes the pose it was in into the new one; 0 changes at once |
| `Pose` | `from` | text | `""` | Written by the engine: the clip a fade is from, empty when none runs |
| `Pose` | `from_time` | number | 0 | Written by the engine: that clip's time, going on under the fade |
| `Pose` | `blend` | number | 1 | Written by the engine: how far the fade has gone, 1 done |
| `Pose` | `was` | text | `""` | Written by the engine: the clip it played last step, which a change is seen against |
| `Pose` | `under` | text | `""` | Written by the engine: what a fade that another cut short still shows, under the clip `from`: a line a clip, the oldest first, of how much the next covers it, its time past `from_time`, and its name. Empty where a fade is let end |
| `Pose` | `then` | number | 0 | Written by the engine: the time it ended the last step at, which a fade starts from |
| `Pose` | `x` | number | 0 | Where in the blend its `clip` names it is: what the blend's `by` names, copied each step, or a script's |
| `Pose` | `y` | number | 0 | And the second number, for a blend by two |
| `Pose` | `stride` | number | 0 | Written by the engine for a blend with `phase_by`: the metres of ground a round of its mix covers, its clips' `speed` times `seconds` weighted |
| `Gait` | `idle` | text | `"idle"` | The clip below `walk_at` |
| `Gait` | `walk` | text | `"walk"` | The clip from `walk_at` |
| `Gait` | `run` | text | `"run"` | The clip from `run_at` |
| `Gait` | `walk_at` | number | 0.3 | Metres a second from which it walks |
| `Gait` | `run_at` | number | 3 | Metres a second from which it runs |
| `Gait` | `walk_speed` | number | 1.4 | Metres a second the walk clip was made to go at |
| `Gait` | `run_speed` | number | 4 | Metres a second the run clip was made to go at |
| `Gait` | `fade` | number | 0.2 | Seconds each change of clip fades over |
| `Gait` | `x` | number | 0 | Written by the engine: where it was last step, across |
| `Gait` | `z` | number | 0 | Written by the engine: and in depth |
| `Gait` | `seen` | true or false | false | Written by the engine: whether it has been seen a step yet |
| `Gait` | `speed` | number | 0 | Written by the engine: metres a second it went over the ground this step |
| `Foot` | `of` | text | `""` | The name of the posed thing whose foot it is |
| `Foot` | `joint` | text | `""` | The foot's joint in its model; the two above it are the leg |
| `Foot` | `weight` | number | 1 | How far the leg is bent to where the foot is put: 0 leaves the clips' pose, 1 is all the way |
| `Foot` | `lock` | true or false | true | Whether the foot is held where it touched down; false only puts it on the ground |
| `Foot` | `contact` | number | 0.12 | Metres over the thing's floor under which the clips have the foot on the ground |
| `Foot` | `still` | number | 0.6 | Metres a second under which a foot on the ground stands; faster, the clips are dragging it. For feet to stand while the body turns on the spot, more than the turn carries them at: 3.7 at 420 degrees a second, half a metre out |
| `Foot` | `hold` | number | 0.3 | Metres the body may leave a held foot behind before it is let go (a turn on the spot, a cut). Still held down by the clips, it steps after the body: lifted a quarter of this at most, it stands again where they put it |
| `Foot` | `ease` | number | 0.15 | How soon a foot let go goes back to where the clips put it: each step it closes the step's share of these seconds of what it is still off by |
| `Foot` | `drop` | number | 0.3 | Metres the body may be lowered so this foot reaches ground under the floor |
| `Foot` | `x` | number | 0 | Written by the engine: where the foot is put, across |
| `Foot` | `y` | number | 0 | Written by the engine: and up |
| `Foot` | `z` | number | 0 | Written by the engine: and in depth |
| `Foot` | `nx` | number | 0 | Written by the engine: the ground's up there, across |
| `Foot` | `ny` | number | 1 | Written by the engine: and up |
| `Foot` | `nz` | number | 0 | Written by the engine: and in depth |
| `Foot` | `cx` | number | 0 | Written by the engine: where the clips put it on the ground this step, across |
| `Foot` | `cy` | number | 0 | Written by the engine: and up |
| `Foot` | `cz` | number | 0 | Written by the engine: and in depth |
| `Foot` | `planted` | true or false | false | Written by the engine: whether it is held where it touched down |
| `Foot` | `seen` | true or false | false | Written by the engine: whether it has been seen a step yet |
| `Foot` | `stepping` | true or false | false | Written by the engine: whether it is stepping after a body that left it behind |
| `Acts` | `name` | text | `""` | Which `[acts.NAME]` it plays |
| `Acts` | `state` | text | `""` | The state it is in, written by the engine; write it to go there at once |
| `Acts` | `was` | text | `""` | Written by the engine: the state it was in last step |
| `Acts` | `since` | number | 0 | Written by the engine: seconds in this state |
| `Layer` | `of` | text | `""` | The thing's name; give the layer `Parent.of` too to despawn it with that thing |
| `Layer` | `from` | text | `""` | The joint it starts at: that joint and all under it (E0574 if the model has none). Empty: every joint |
| `Layer` | `weight` | number | 1 | How much of it is laid over |
| `Layer` | `additive` | true or false | false | Add the clip's change from its first moment (a breath, a recoil), not its pose |

