---
name: frost-skeletons
description: Use when building a 2D skeleton, its bones moved by clips of keys, slots, skins, two-bone reach (IK), or a 3D hand, gaze or face.
---

# skeletons

Use when building a 2D skeleton, its bones moved by clips of keys, slots, skins, two-bone reach (IK), or a 3D hand, gaze or face.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Skin` | `of` | text | `""` | The skin, by its name under `[skins]` in the project file. Empty draws nothing |
| `Skin` | `layer` | whole number | 0 | Drawing order, shared with the others |

- **Skins.** `Skin = { of = "arm" }` draws the project's `[skins.arm]`: a picture, points
  on it, and triangles between them. Each point lists the bones that move it, with its place
  in each bone's own units and a `weight` (adding up to 1), and is drawn at the weighted sum
  of where they put it: a point moved by two bones bends the picture smoothly between them.
  Bones are things under things, moved by clips of keys (see Bones), found from the
  thing as a clip finds its own: `hero/upper` for a skin on `hero`, or else `upper`.
  `Opacity`, `Tint` and `Blend` apply. A skin the project has not, or a bone no thing is,
  stops the load with `E0608`.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Reach` | `target` | text | `""` | The thing to reach, by its name (found as a clip's bone is) |
| `Reach` | `bend` | number | 1 | Which way the elbow bends: 0 or more anticlockwise, less than 0 clockwise |
| `Reach` | `weight` | number | 1 | How much of the reach is taken over the clips' pose, 0 to 1: fade it in and out |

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

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Hand` | `of` | text | `""` | The name of the skinned thing whose hand it is |
| `Hand` | `joint` | text | `""` | The hand's joint in its model; the two above it are the arm |
| `Hand` | `mark` | text | `""` | The node under it that lies on the point, such as one in the palm; empty, the joint itself |
| `Hand` | `to` | text | `""` | The name of the thing it holds; empty, `x`, `y`, `z` is a point of the world. One that is not there is refused (`E0574`) as a project loads, unless `weight` is 0, and let go while the game runs (`W0474`) |
| `Hand` | `on` | text | `""` | A joint of that thing's model to hold it by |
| `Hand` | `x` | number | 0 | Where on it, in its own frame (its scale too), across |
| `Hand` | `y` | number | 0 | And up |
| `Hand` | `z` | number | 0 | And in depth |
| `Hand` | `qx` | number | 0 | How the mark is turned on it, a quaternion: `qw = 1` alone, as the thing is turned; all 0, the wrist stays as the pose holds it to the forearm |
| `Hand` | `qy` | number | 0 | The same |
| `Hand` | `qz` | number | 0 | The same |
| `Hand` | `qw` | number | 0 | The same |
| `Hand` | `weight` | number | 1 | How far it goes there; set 0 to let go |
| `Hand` | `ease` | number | 0.15 | Seconds it takes to close from 0 to 1 and to open; 0, at once |
| `Hand` | `elbow` | number | 0 | Degrees the elbow is swung round the line from the shoulder to the hand |
| `Hand` | `stretch` | number | 1 | How many times as long both bones may get for a point out of reach: 1.1 is hardly seen |
| `Hand` | `held` | number | 0 | Written by the engine: how much of `weight` it has closed to |
| `Gaze` | `of` | text | `""` | The skinned thing whose head it is; empty, the thing itself |
| `Gaze` | `to` | text | `""` | The thing it looks at. One that is not there is refused (`E0574`) as a project loads, unless `weight` is 0, and let go while the game runs (`W0474`); empty, `x`, `y`, `z` is a point of the world, or with all three 0 it looks ahead |
| `Gaze` | `on` | text | `""` | A joint of that thing to look at. `E0574` for one it has not |
| `Gaze` | `x` | number | 0 | Where on it, in its own frame, across |
| `Gaze` | `y` | number | 0 | And up |
| `Gaze` | `z` | number | 0 | And in depth |
| `Gaze` | `most` | number | 65 | Degrees it turns to a side at most, and three fifths of it up and down; 0, it only blinks |
| `Gaze` | `turn` | number | 0.6 | The head's share of the way; the eyes do the rest. 0, the eyes alone |
| `Gaze` | `ease` | number | 0.4 | About how many seconds the head takes |
| `Gaze` | `weight` | number | 1 | How much of the turning is done; 0 leaves the pose as it is, and begins no blink |
| `Gaze` | `blink` | number | 4 | About how many seconds from one blink to the next; 0, none. When, and where the eyes wander, is each thing's own chance, the same in a replay: `World.Random` and `math.random` roll what they roll without it |
| `Gaze` | `yaw` | number | 0 | Written by the engine: where the eyes point from the head's pose, in degrees to its left |
| `Gaze` | `pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `head_yaw` | number | 0 | Written by the engine: how much of it the head has done |
| `Gaze` | `head_pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `yaw_speed` | number | 0 | Written by the engine: how fast the head goes |
| `Gaze` | `pitch_speed` | number | 0 | Written by the engine: and up |
| `Gaze` | `off_yaw` | number | 0 | Written by the engine: how far the eyes wander from it |
| `Gaze` | `off_pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `off_for` | number | 0 | Written by the engine: for how many seconds yet |
| `Gaze` | `blinked` | number | 0 | Written by the engine: seconds since the last blink began, less than 0 until the next |
| `Gaze` | `seen` | true or false | false | Written by the engine: whether it has looked a step yet |
| `Gaze` | `aimed` | true or false | false | Written by the engine: whether it looked at a point of the world last step, so that one that goes through 0, 0, 0 is not lost |

