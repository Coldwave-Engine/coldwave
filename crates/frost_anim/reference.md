# Animation

Three components move things without a line of script per step. All are stepped after
the scripts, so what a script decides in a step is on the frame drawn after it.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Clip` | | | | Plays a clip of the project on the entity's `Sprite`, or on its bones |
| `Clip` | `name` | text | `""` | The clip to play, by its name under `[clips]` in the project file. Empty plays nothing |
| `Clip` | `time` | number | 0 | Seconds into the clip. Set it to 0 to start again |
| `Clip` | `speed` | number | 1 | How fast time passes: 0 holds the frame, 2 plays twice as fast. Less than 0 is 0 |
| `Clip` | `frame` | whole number | 0 | The frame showing, counted from 0 (its place in the clip's `frames`). Written by the engine: read it, do not write it |
| `Tween` | | | | Changes one number of an entity to another value over a time |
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
| `Reach` | | | | Turns the two bones above the entity so that it lands on a target: two-bone IK |
| `Reach` | `target` | text | `""` | The thing to reach, by its name (found as a clip's bone is) |
| `Reach` | `bend` | number | 1 | Which way the elbow bends: 0 or more anticlockwise, less than 0 clockwise |
| `Reach` | `weight` | number | 1 | How much of the reach is taken over the clips' pose, 0 to 1: fade it in and out |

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
- **Bones.** A 2D skeleton is things under things: each bone a thing with a `Transform` and
  a `Rotation` under its parent (`Parent = { of = "hero" }`), and what hangs from a bone
  (a `Rect`, a `Sprite`) a thing under it, drawn where the bone puts it. A clip of `keys`
  moves bones: `sway = { keys = [{ bone = "arm", field = "Rotation.angle", at = [0, 0.5, 1],
  to = [-10, 10, -10] }] }`, each key a number field at its times, in a straight line
  between, the clip as long as its last key. `Clip = { name = "sway" }` on the skeleton's
  top thing plays it; its bone `arm` is the thing named `hero/arm` (the player's name, a
  slash, the bone's), or else `arm`, so one clip moves every skeleton with those bones. The
  pose is the bones' fields: the checksum, a snapshot and a recording hold it. A bone no
  thing is stops the load with `E1005`.
- **Reach.** `Reach = { target = "ball" }` on the end of an arm (a hand under the lower
  bone, under the upper) turns the two bones' `Rotation` each step, after the clips, so the
  hand lands on the target, or the arm points straight at it when it is out of reach. The
  bones' lengths are where their children are. `weight` mixes it with the clips' pose,
  the shorter way round. An arm missing a bone, a `Transform` or a `Rotation`, or a target
  no thing is, stops the load with `E1006`.
- **Slots.** A key's `to` may be texts: `{ bone = "hand", field = "Sprite.frame", at = [0, 1],
  to = ["open", "fist"] }` swaps the picture a part of the skeleton shows (a `Sprite`'s
  frame, or a `Skin`'s `of`). A text and a whole number hold each key until the next, with
  no line between, so keys of `Sprite.layer` (or `Order.at`) change the draw order at their
  times.
- **Faces.** A 3D face is a clip, `face.NAME`: `Pose = { clip = "face.smile" }`, or on a thing of
  its own with `Layer = { of = "hero", additive = true, weight = 0.7 }` over the body's clip and
  over other faces, faded by `Pose.fade`. A model with shapes (morph targets; the 12 that weigh most
  are drawn) has one for each (`face.jawOpen`), those its VRM file says, and where they are named as
  face capture names them (`mouthSmileLeft`): smile happy angry sad relaxed surprised aa ih ou ee oh
  blink blinkLeft blinkRight lookUp lookDown lookLeft lookRight. A rig file (`art/hero.rig.toml`)
  says or changes any, with joints too, from rest, along the model's axes: `[faces.smile]`,
  `shapes = { mouthSmileLeft = 1 }`, `bones.jaw = { turn = { x = 4 } }` (degrees),
  `bones.brow_l = { move = { y = 0.004 } }` (metres). `W0473` for a clip or a face the model has not,
  `W0475` for a scene's faces that together weigh more than 12. Two nodes whose shapes have one name
  and one weight at rest share them: they move as one. A head and eyes that look, and blink, are
  `Gaze`.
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

# Scripted joints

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
