# The project file

`game.toml` is everything about a game that is not a scene or a script. Every key, with
what it means:

```toml
# Paths are relative to the folder the project file is in.
scene = "demo.toml"            # required: the scene to load
space = "2d"                   # or "3d" for a 3D game (see 3D). Left out: "2d"
# Where the game is played: its defaults for what this file leaves out (anything written
# wins). "desktop" (left out): letterbox. "phone": fill. "web": fill, and meant for a
# browser as with [web]. "handheld": fill, landscape. Every game gets touch controls made from its actions (see [input]);
# `frost check` says in one line what the profile gave.
profile = "phone"
scripts = ["demo.luau"]        # Luau scripts, stepped in this order
# A saved test (a copy of a project file with its own recording) says which game it tests:
# `frost test --write` writes it. It plays nothing differently. Left out: the folder's game.toml.
# test_of = "game.toml"
# Optional: more scenes, which a script starts with scene.load("level2.toml"). `scene`
# itself can be loaded the same way, to start it again.
scenes = ["level2.toml"]
# Optional: the game's own card for a script's error, a scene like the others. An exported
# game shows it in place of its scene when a step fails, a `Text` with `source = "error"`
# saying the error; a tap, click, key or pad button starts the game again, saves kept.
# frost run, test and dev stop at the error. Left out: the exported game pauses there.
# fatal = "fatal.toml"
# What the game's saves are kept under on a player's machine: 1 to 64 of a to z, digits,
# `-`, `_` and `.`. Changing it orphans players' saves. Left out: an export warns
# and uses the folder's name.
id = "com.example.demo"
# A scene file may begin with `include = ["common.toml"]`: it starts with those
# scenes' entities (paths from this folder), then adds its own. A name written in
# both is an error (E0106), and an included scene includes nothing itself (E0426).

# Optional: Luau files the scripts share. A script takes one in by the path written
# here: local kit = library("lib/kit.luau").
libraries = ["lib/kit.luau"]
# Optional: TOML files of values the scripts read, a level or a list of waves, each as
# a new plain table: local level = data("levels/one.toml"). Read when the game loads;
# a change starts the game again. A date, or an integer past 2^53, is E0408.
data = ["levels/one.toml"]
title = "Night Signal"         # optional: the game's name, on its window, tab and exported program
seed = 0                       # where `math.random` starts: 0 to 4294967295. Left out: 0
# Pictures (PNG or JPEG files) to load besides those the scene's sprites name: the ones only
# a script puts in a `Sprite.image`. A sprite can show loaded pictures only.
images = ["art/coin.png"]
# Models (.glb, .gltf) only a script puts in a `Mesh.file`, loaded with the game.
models = ["kit/drum.glb"]

# Optional: the sounds scripts play, each a WAV or Ogg Vorbis file named by its path
# from this file. A script names a sound by the same path: sound.play("sfx/hit.wav").
# With [web], a sound over 3 minutes is a warning (W0437): a browser holds it whole,
# 21 MB a stereo minute.
sounds = ["sfx/hit.wav", "music/theme.ogg"]

# Optional: the frames the game is judged by. Each is the picture after `step` fixed
# steps of the recorded input, kept as `shots/NAME.png` beside this file; a name is
# letters, digits, `-` and `_`. `frost check --shots` takes them again and says which
# changed. `frost test --write` takes a shot's first picture when none is kept; a kept
# one that changed it leaves, writing the frame now beside it as `shots/NAME.new.png`,
# and fails: `frost test --write --accept-shots` or `frost check --shots --write-shots`
# writes over it, the game maker's yes. With `player = 1` a shot is what player 1 sees
# (`For`). With `overlay = "physics"` a shot has every collider, joint and contact
# drawn over it (as `frame.capture` draws them, and `frost run --overlay physics` at any `--size`): a
# picture of what collides. In a 3D game, each collider as the lines of its shape.
shots = [{ name = "title", step = 60 }, { name = "mid-level", step = 1960 }]
# Optional: what the recorded game comes to. `frost test` plays the recording for `steps`
# steps and requires this checksum: 16 hex digits that sum the whole run, the world
# before the first step and after every one. `frost test --write` writes it, and beside
# it `checkpoints`: the same sum at every 256th step and at each step a scene started
# (none, `[]`, for a run under 256 steps in one scene), so a test that fails says
# between which two the game first went another way. Write
# neither by hand. With no `checkpoints`, `checksum` is the world's own after the last
# step, as `frost run` prints it: all an older project says, and all it is held to.
# `engine`, which it writes too, is the engine that played it.
# Left out: the game has no recorded run, and `frost test` says so (`no recorded run`,
# `state: "no_replay"` with `--json`): it has not passed, and nothing failed.
replay = { steps = 3509, checksum = "89573f90dd5c32f7" }
checkpoints = [[256, "0f5c1d2e3a4b5c6d"], [512, "7e8f9a0b1c2d3e4f"]]
# Optional: the scripts' work on the way, [step, loop turns and calls since the game
# loaded] at each checkpoint and at the end, the same on every machine. `frost test` holds
# the run to it: work that differs while every checksum holds fails, at the first step
# that differs and the lines whose work changed. `frost test --write` writes it; write
# it not by hand. Left out: the run's work is held to nothing.
work = [[256, 21504], [512, 43008]]

# Optional: whether the game can still be won. `frost playtest` (`game.playtest`) plays the
# game from its start and answers won, lost or stuck by this table. A condition is what
# `game.step`'s `until` takes: `{ field = "Component.field", op, value, entity }`,
# `{ state = "key", op, value, script }`, `{ event = "NAME" }` or `{ scene = "FILE" }`; `op`
# is one of = != < <= > >= and = when left out, `entity` and `script` any when left out.
# `frost check` holds the table and the pilot to the game. An export has neither.
[playtest]
# Who plays: a Luau script, for a game in C# too, that reads the game from beside it and
# holds its inputs. Left out: the project's recording plays, which goes on as it was made
# whatever the game does now.
pilot = "pilot.luau"
# What winning is. One that holds before the first step is E0613, and so is a `lose`.
win = { field = "Game.mode", value = "won" }
# What losing is. Left out: the game cannot be lost. A step that does both is lost.
lose = { field = "Game.mode", value = "over" }
# What getting on is: at most 8 values, each a condition with no `op` and no `value`. Name
# those that move only when the game does. Left out: a play is never said to be stuck.
progress = [{ field = "Game.level" }, { field = "Game.score" }]
# After how many steps with no change to any of `progress` the game is stuck. Left out: 1800.
stuck = 1800
# The most steps of a play, 36000 at most and when left out.
steps = 36000

# Optional: the numbers the game is tuned by. A script reads `tuning.jump`; a name the
# project does not have is an error in a script, not nil, and a script cannot write one.
# An entry is a number, or a table with `value` and any of `min` and `max` (a value set
# outside them is E0435), `step` (how far apart the values worth trying are) and `about`
# (one line: what it changes). A switch is an entry of 0 and 1 with `about`.
# `frost run --set jump=300` (and `frost test` and `frost bench` with `--set`) and the
# protocol's `tuning.set` change one without touching a file; `frost check --tuning`
# lists them. A value set stays set
# through a reset and a seek, which load the game with it in place, so a script that
# copies it as it loads (`local JUMP = tuning.jump`) reads the one set; set while the game
# runs, it reaches such a copy at the next load. The values are not in the checksum; what
# they change in the world is. `input.history` and a run's `--record` list every one set;
# a picture taken says those not at their default in its PNG text `frost set`.
# `frost run --compare NAME=VALUE` plays the run again with one flipped and writes each
# `--shot` as both frames and where they differ, saying whether the checksum moved.
[tuning]
jump = { value = 280, min = 100, max = 500, step = 20 }
gravity = 900
soft_shadows = { value = 0, min = 0, max = 1, step = 1, about = "the soft sun shadows (1) or the hard ones (0)" }

# Optional: names for the drawing layers. A layer is a whole number (the `layer` of a
# `Rect`, `Sprite`, `Text`, `Tilemap`, `Shape` or `Emitter`); a name is a way to write
# one: a scene may say `layer = "actors"` for `layer = 3`, and the game is the same
# game, checksum and all. A number has one name (E0408); a name no layer has is E0108.
# Scripts write the number. `game.info` lists them for an editor.
[layers]
backdrop = 0
actors = 3

# The game's own components: a name and its fields with their defaults. The default
# fixes the field's type, as in a scene: 0.0 is a number, 0 a whole number, true or
# false a boolean, "" a string. For f64/u32 see Numbers; wrappers also fit `value`. `{ color = 0xRRGGBB }` is a whole number that an
# editor shows as a colour. `{ entity = "" }` is a string that names an entity: an editor picks one, and `frost check` warns of a scene where it names none (W0436). `{ value = 0.5, min = 0, max = 1, step = 0.1 }` is a number with the
# range it is meant to stay in (`step` is optional): an editor makes it a slider and
# `frost check` warns of a scene that leaves it (W0427); a script may write any value. The engine declares its own (`Transform`, `Sprite` and the rest of this page); a scene's word that is none of a field's (`Mesh.blend = "alpha"`) is `W0428`.
# An editor shows the `#` lines above a component, or a field under
# `[components.Player]`; nothing checks them.
[components]
Player = { vy = 0.0, grounded = false, glow = { color = 0xffec27 }, health = { value = 3, min = 0, max = 5 } }
Note = {}

# Optional: text styles, which a text is written in with `Font = { style = "body" }`
# beside its `Text`. A style is a size in pixels (4 to 200) and one to eight TrueType or
# OpenType files; each character is drawn from the first that has it. The files ship
# with the game. Left out: every text is in the built-in pixel font. `field` (1 to 16)
# keeps the style's glyphs as distance fields reaching that many pixels: sharp at any
# size, and such a text can have an `Outline` and a soft `Shadow`. A field style drawn
# larger than its size (`[ui] fit`, a phone's pixels) keeps its fields as many times finer,
# up to 128 pixels to the em, and sets its letters (kerned by the font) on those finer
# pixels: a small style is whole and evenly spaced drawn large. `slant` leans each
# letter's top right by that part of its height (-1 to 1; 0.2 an italic), `spacing` adds
# ems between letters (-0.5 to 2) and `line` sets baselines that many times the font's
# apart (0.5 to 4). A text in a style reads markup (`<color=ffcc00>`, `<size=1.5>`,
# `<style=italic>`, `<icon=coin.png>`, `</>`). See Text.
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }
title = { files = ["fonts/Inter.ttf"], size = 64, field = 8 }
italic = { files = ["fonts/Inter.ttf"], size = 24, slant = 0.2, spacing = 0.05, line = 1.4 }

# Optional: terrains, each a tileset picture's set: a character of a map that draws the
# picture, not in the map's legend, is a terrain, and draws the tile the cells round it
# call for. One set a picture, at most 8 terrains a set. A mistake in its keys is refused
# at its line, and `frost check` names an arrangement a map has and no key has (W1206).
# See Terrains under Tilemaps.
[terrains]

# One set: its name, then its picture, its match and its keys.
[terrains.shore]
image = "art/shore.png"   # the tileset picture, as maps name it in `image`
match = "corners"         # "corners" (16 tiles, on the points between cells), "sides" (16) or "both" (47)
# `keys`: the picture drawn again in characters, a block a cell in its own layout, blocks one
# space apart and block rows one empty line apart: a corner set's block its tile's four
# corners, each a terrain or `.`; a "sides" or "both" set's 3 by 3, the middle the terrain and
# each neighbour it or `.`; `--` (or `---`) a cell that is no terrain tile.
keys = """
ss sw ws ww
ss ss ss ss
"""

# Optional: the actions that drive the game's menus and controls, each one of the
# `actions` under `[input]`, and each optional. `x` and `y` are axes that move the
# focus (and a slider), `accept` uses the node with the focus, `back` goes back out of
# a menu, and `press` is the pointer's button; the pointer's place is
# `[input] pointer`'s. Each player's drive the nodes `For` them, player 0's all others too. The game may play with the same actions. `[ui.theme]` gives the colours (0xRRGGBB) a usable node takes: `normal`,
# `focus`, `pressed`, `off` and `locked`; one left out is not written. `start` names
# the node a menu opens on, if it is shown then; left out, the highest. Only a game with this table, or with a `Node` in a scene, has the
# interface's components. See Interface.
[ui]
# fit = 720 # Optional design height: screen-space drawing scales with the frame.
x = "move_x"
accept = "jump"
start = "play"

[ui.theme]
focus = 0xf2a53b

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

# Optional: 2D skins, which a `Skin` draws: a picture bent by a skeleton's bones. Each point
# is a place `at` on the `image` (in pixels) and the `bones` that move it: each bone's name,
# the point's place in its units (`x` along it, `y` across; left out: 0) and its `weight`
# (left out: 1), the weights adding up to 1. `triangles` are three points each, by their
# place among the points from 0. See Skeletons.
[skins.arm]
image = "art/arm.png"
points = [
    { at = [0, 0], bones = [{ bone = "upper", y = 8 }] },
    { at = [0, 8], bones = [{ bone = "upper", y = -8 }] },
    { at = [24, 0], bones = [{ bone = "upper", x = 48, y = 8, weight = 0.5 }, { bone = "lower", x = 24, y = 8, weight = 0.5 }] },
]
triangles = [0, 1, 2]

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

# Optional: levels of detail and the far cut, the picture's alone (no checksum moves). A
# model `x.glb` with `x.lod1.glb` and `x.lod2.glb` beside it (either may be left out: the
# nearest present is drawn) is drawn at level 1 below the first of `sizes` (parts of the
# picture's height, by the longest side of its box at rest, however it lies or is looked
# at) and level 2 below the second (left out: 0.25 and 0.08). Nothing pops and nothing stays
# half faded: past a size by `band` (a part of it; left out 0.10; 0 changes level at once) a
# thing goes to the other level in a quarter of a second, the two drawn through one screen
# door, and back only as far past it the other way; shadows and ambient occlusion draw both
# whole. A shot or a `frame.capture` has each thing whole, by its size alone. Nothing farther
# than `far` metres from the eye is drawn, nor its shadow, nor what it holds (0, or left out:
# no cut): it goes out through the door as well.
# `shadows` true: each of the sun's shadow maps draws a scatter's models at the level their
# size as a part of that map's asks for, by `sizes`, in place of the picture's level. A
# tree beside the eye is then its lowest level in a far cascade, whose pixels are metres
# wide, and a sun's shadows over a forest cost a fraction of their triangles, for more
# draws on the processor: for a game the card bounds. A shadow's edge is that level's
# (left out or false: the picture's level in every map). A `Ground`'s squares are drawn into
# each map as finely as its pixels ask for, too.
# A rigged level must have its model's joints (E0491); `frost check` says (W0462) of a level
# painted with other materials than its model, and (W0469) of a file called like a level
# that is never read (`gun-far.glb`, `gun.lod3.glb`).
# `impostor`: under what part of the picture's height a model of many triangles is drawn from
# pictures the cook makes of it (`frost reference ground`, Far pictures; 0: never).
# `ground`: how many pixels of the picture a coarser square of a `Ground` may move its
# surface (left out: 0.5). At 1 a rough land has up to a quarter fewer triangles.
[lods]
sizes = [0.25, 0.08]
far = 120
band = 0.10
impostor = 0.05
ground = 0.5

# Optional: which picture is shown where there are two of one. A model's texture may name a
# KTX2 picture (KHR_texture_basisu) and a plain one (PNG or JPEG). `use = "ktx2"`, or the
# table left out: the KTX2 one, held in the device's blocks, a quarter of the graphics
# memory. `use = "plain"`: the plain one, the pixels as drawn; no `.ktx2` file is loaded or
# exported and the player carries no reader for them. `plain` and `ktx2` say it for one
# file whatever `use` says: a model, or a sprite's `.ktx2` picture. A KTX2 picture with no
# plain one, where plain is asked, is E0539: give it one, or name its file in `ktx2`.
# `frost export` and `frost check --costs` say what the pictures take either way.
[pictures]
use = "plain"
ktx2 = ["art/hull.glb"]
# Optional: "blocks" cooks every sprite's and tilemap's picture and every atlas into a KTX2
# file of blocks, made into the device's own as the game loads (ASTC, BC7, ETC2): a quarter
# of the graphics memory. Kept as its pixels: a picture blocks would change visibly (40 dB
# with `filter = "linear"`, 8 levels with "nearest", which keeps pixel art crisp), one
# `plain` names, one a lit game draws with its normal map, a light's cookie or a sky, and
# one a scene's `Repeat` runs past a side of that is no multiple of 4 pixels; `ktx2` makes
# one into blocks whatever they change (a `Repeat` past such a side of it is then `E0557`,
# as is one a script adds). Left out: the same, but a picture under 256 by 256 pixels keeps
# its pixels, so a game of small pictures ships no KTX2 reader. "plain": every picture's
# pixels. A `.ktx2` picture is always held as its blocks.
# sprites = "plain"
# Optional. "blocks" cooks each PNG or
# JPEG picture inside a model into a KTX2 file of blocks with every level (a colour in sRGB;
# a normal map, metal and roughness, occlusion as linear data), made into the device's own as
# the game loads: a quarter of the graphics memory. Kept as its pixels: a picture blocks
# would change past 40 dB, one whose side is no multiple of 4 pixels, and every picture of a
# model `plain` names (or all with `use = "plain"`); a web or phone export ships a JPEG so
# kept as the JPEG it is, and any other, or one over 2048 on a side, as a PNG. Each is held
# to it by what it is: a colour at 40 dB, a normal map within 2 degrees on average, other
# data at 36 dB. "small": the same, but its colour pictures in ETC1S, a fifth of the bytes
# to download or less and visibly blockier (smudged 4 by 4 squares on flat colour; held at
# 30 dB). Left out: "plain".
# models = "blocks"

# Optional: which compiler an export takes C# to. Left out: .NET (Fusion's speed is still
# to be measured). `fusion = "native"`: Fusion's code, with no .NET in the game, for a
# game Fusion compiles whole (every method of every script: `frost check` says), and on a
# desktop a mixed game's marked `[FusionCompile]` scripts; `FROST_FUSION_NATIVE=1` for one
# export. `fusion = "dotnet"`: .NET for every export, the web too; `FROST_FUSION_NATIVE=0`.
# `web`: how a web export makes C# that .NET runs in the page. Left out:
# compiled ahead of time when .NET's tools for WebAssembly are here (`--fetch` gets them),
# interpreted otherwise. "interpreted" always interprets (as `FROST_CSHARP_AOT=0`), "ahead"
# is an error without the tools (as `FROST_CSHARP_AOT=1`), "simd" is "ahead" with .NET's
# code for WebAssembly's SIMD kept (0.3 MB more with gzip).
[csharp]
fusion = "native"
web = "interpreted"

# Optional: the picture. Left out: 960 by 540 and 0x15171c. A window may be any size: the
# frame keeps its shape, with the background beside it. A recording says the frame it was
# made in (`[input] frame`), so it comes to the same checksum anywhere.
[window]
# Optional: the most pictures drawn a second, 1 to 240; left out, or 0, as many as the
# display shows. Steps stay 60 a second; no run with no window and no checksum changes.
# A script reads and asks it with `frame.fps`. A phone shows a game at most 60 a second
# unless this asks for more, up to 120.
fps = 30
# Optional: false shows a picture as soon as it is drawn, with no wait for the display
# (the cap, if any, then paces them). Left out: true. A browser tab always waits.
vsync = true
# The frame in pixels, each side from 1 to 4096; one world unit is one pixel, the origin
# is the bottom-left corner, x grows to the right and y grows up.
size = [960, 540]
# The colour behind everything, as 0xRRGGBB.
background = 0x15171c
# How every picture is sampled when a sprite shows it at another size than its own:
# "nearest" keeps pixels sharp, for pixel art; "linear" blends them. Left out: "nearest".
filter = "nearest"
# How a phone holds the game: "landscape", "portrait" or "any"; left out, landscape when
# the written frame is wider than tall.
orientation = "landscape"
# What the frame does on a screen of another shape: "letterbox" (the desktop profile's)
# keeps `size`, with background bars beside it; "fill" takes the screen's shape (a phone's
# safe part), the height kept and the width grown, or a tall frame's width kept.
# `frame.size()` reports that frame; anchored UI follows its edges and cameras see more. With a
# `[net]` table it is `size` on every screen, and "fill" draws the world on round it.
fit = "letterbox"
# Where the frame stands on a phone: "inside" (the desktop's) keeps it inside the safe
# area, clear of the notch, island and home bar, the background colour beside it; "under"
# (the phone profile's) makes it the whole screen: the world and screen things run under
# them, `frame.safe()` says how far in they reach (in the frame's units, input as the frame
# is: `[input] safe`; taken when the game starts, not again when the phone turns), and
# anchored UI keeps clear of them unless `Anchor.bleed`.
safe = "inside"
# Optional: true draws the world pixel-perfect, `size` being its pixels: the frame is
# shown at a whole number of the screen's pixels to each of its own, the background
# beside it, and every thing without `Screen` as at the frame's own pixels, its camera
# and edges on whole units, turned and scaled sprites stepped there. `Screen` things are
# drawn at the screen's pixels. Not with `fit = "fill"`, nor in 3D. Left out: false.
pixel = false
# Whether an exported game starts with "Made with Coldwave": the engine's mark for 1.5
# seconds, which a tap or a key skips, fading into the game's first frame. The game is
# not stepped under it, so no checksum changes; `frost dev` and `frost run` never show it. Left out: true.
splash = true

# Optional: the page a web export shows while the player downloads. The page opened with
# `?mute` plays no sound at all and the game runs the same.
[web]
# "default" is the game's own first picture, soft and small (`still.jpg`, drawn by the
# export), under the title and over a hairline of real progress; "none" shows nothing; a file
# like "web/loading.html" is the game's own (`frost reference export`).
loader = "default"
# The title over the loader; it names the browser tab too.
title = "Night Signal"
# The page's colour, as 0xRRGGBB, also around a frame that does not fill the window (left
# out: the window's background).
background = 0x1d2b53
# The progress line's colour, as 0xRRGGBB (left out: 0xd3e5ee, the mark's ice): also the
# page's controls' and its Resume's.
accent = 0xffec27
# Who pauses the game on its page: "page" (left out) stops the step clock on Esc, when the
# window is left or on P, and says why on a panel with Resume; "game" draws nothing over a
# game with a pause of its own, which hears the pointer let go (`input.captured`) and the
# window left (`events("away")`) and pauses itself. Never recorded: no step runs while the
# page pauses. A game with [net] is never stopped.
pause = "page"
# The page's controls over the game: "stack" (left out), a mark in the top right corner
# that opens into pause, restart, sound and fullscreen; "bar", the same along the bottom;
# "none". F, M, P and Esc are the page's only when the game binds none of them.
controls = "stack"
# The page's own script, a JavaScript module run once after the engine's: a shop, a high
# score kept by your site. `frost.say` and `frost.on` talk with the game's scripts
# (`page.say`, `events("page")`). What it imports by a path (`./web/hud.js`) comes along; a
# file that is not in the project is refused (E0616). Left out: none.
script = "page.js"

# Optional: what `frost export` writes beside the game. A file of the game may have a
# source note beside it (`art/slime.png.from.toml`, and the service's terms as
# `art/slime.png.terms.txt`), which the editor writes; the export always writes
# `credits.txt` from them. `title` names the app.
[export]
# "file" (the default) leaves the notes out of the game; "full" copies each note and
# terms file beside its file too.
credits = "file"
# "pack" (the default) seals the game's files in one, game/game.pack, which the player
# checks whole before it loads anything (E0803 for one changed by a byte); "loose" writes
# each file as it is, for a game that is to be read or modded. `--files` on the command
# line wins. Not copy protection: no key is hidden.
files = "pack"
# A square PNG for the app `frost export ios` and `frost export android` make, 1024 pixels a
# side for the stores (on Android also an adaptive icon, its background the picture's edge
# colour); left out, one made from the title's initials, and W0463.
icon = "art/icon.png"
# The colour behind the icon in Android's adaptive icon, 0xRRGGBB; left out, the colour
# the picture's edge has most.
icon_background = 0x2b8a3e
# The version the stores show, one to three whole numbers with dots between; left out,
# "1.0".
version = "1.2.0"
# The build number a store knows an upload by, from 1; raise it before each upload, for
# both stores at once. Left out, 1.
build = 7
# Whether a phone backs the game's saves up and brings them to a new phone: on Android
# the saves alone, never its pictures; false, nothing of the game. An iPhone backs its
# saves up whatever this says. Left out, true.
backup = true
# Whether the game's window shows its frame times: picture to picture and a frame's step
# time (now, median and most of two seconds), steps and draw calls, and a line naming the
# C#'s route, the graphics and the engine, at the bottom in the middle. For a build to measure
# with, not one to ship (the export says so); never in a checksum or a picture the engine
# takes. `--timings` on the command line does the same. Left out, false.
timings = false

# Optional: what only an iOS app says. `local_network` is the sentence iOS shows when a
# game with [net] first reaches another device on the local network
# (NSLocalNetworkUsageDescription); left out, "NAME plays with other players on your
# network.". `icon` is a layered icon made with Icon Composer, the `.icon` folder it saves,
# which the iPhone shows in place of [export] icon, in each of its looks; Android still
# shows [export] icon.
[ios]
local_network = "Find a friend's phone on this Wi-Fi to duel."
icon = "art/AppIcon.icon"

# Optional: the key `frost store build android` signs the .aab and the apk with, which
# Google Play knows the app by: the keystore's path from the project file's folder (keep
# it outside the game's folder, and keep a copy: a lost key loses the app) and the key's
# alias. Its password is never written here: the signing tools read it from
# FROST_KEYSTORE_PASSWORD.
[android]
keystore = "../keys/release.keystore"
key = "release"

# Optional: how the game is played over a network by rollback (the
# protocol's net.host, net.join and net.run). How many players it has is
# [input] players, 2 to 8 for a network, 16 through a relay. Left out: as written here.
[net]
delay = 2        # how many steps a player's input waits before its step, 0 to 8
window = 8       # how many steps may be played on predicted input and so played again, 1 to 16
sync_every = 30  # how many steps apart the peers compare the world's checksum, 1 to 600
wait_ms = 10000  # how long a silent player is waited for, 1000 to 60000
# start = "court.toml"          # the first scene
# address = "192.168.1.7:7170"  # with no relay: the host's
# begin_with = 2                # players in when it begins. Left out: all
# Over the internet, and in a browser: the relay whose rooms `net.host()` makes and
# `net.join()` finds. Needs the project's `id`.
# relay = "wss://relay.example.com"   # its address; a desktop reaches it by UDP 7777
# relay_key = "64 hex digits"         # its public key, which `frost relay --public-key` prints
# late_ms = 100   # how long the relay waits for a player's input once the others' is there, then takes what they held last: 20 to 10000

# Optional 3D `sound.play` range for `at`, linear between the two. Per-play `near` and
# `far` override these defaults.
[sound]
near = 2   # full within this many metres of the viewing camera
far = 30   # silent past this many metres
# Optional, in any game: a limiter on everything heard. Many sounds at once are turned
# down together for as long as they would sum past this part of full scale, where with
# no limit a sum over 1 is cut off, which crackles (`W0438`). The sum is then heard 5 ms
# later. Left out: no limiter. A browser's page has none yet and plays the sum as it is.
# limit = 0.8

# Optional: physics. Left out: as written here.
# A game has the physics when it has this table (empty will do) or a scene gives an
# entity one of its components. One whose scripts alone make colliders needs the table.
[physics]
gravity = [0, -980]  # pulls on dynamic bodies, in units a second squared
# How many world units are a metre to the simulation, 1 or more (lower it for a game of
# small pixels).
unit = 32
# How many smaller steps the solver takes in one fixed step, 1 to 16 (more is stiffer and
# slower).
substeps = 4
# A 3D game's only, 0 to 16 (left out: 0): how many worker threads a step's physics runs
# on beside the stepping thread, the same bits on any number. They are the program's one
# pool of workers, shared with everything else that uses threads. A step uses as many of
# them as its work fills (its awake bodies and their contacts), and a small one runs on the
# stepping thread alone, as workers would slow it. A
# machine with fewer cores runs on its cores less one, and `frost check` says so. A web
# export gets a threaded player beside the plain one, which a page its host serves
# cross-origin isolated plays on its threads, any other on one. Measure with the
# `workers` example of frost_physics. `FROST_PHYSICS_WORKERS=N` overrides this
# in the CLI with N total threads, including the stepping thread.
# threads = 0

# Optional: navigation, the grid `nav.request` finds paths on, baked from the colliders
# that never move. Left out: as written here. A game with this table has the physics.
[navigation]
cell = 8       # how many world units a cell of the grid is across
radius = 8     # how far a walker's middle stays from a collider, in world units
budget = 4096  # how many cells the searches of one step look at, and one search at most
# A 3D game's table is what gives it paths at all: with it (an empty one will do) the
# game has a mesh baked from its colliders, and `frost export` builds 3D navigation into
# its player. There a cell is 0.2 across (and half that high), `radius` is 0.3, `budget`
# counts the mesh's polygons, and three more keys say what an agent is:
# height = 1.8  # how tall an agent is: it walks only where that much is free overhead
# climb = 0.45  # the highest step an agent walks up or down
# slope = 40    # the steepest ground an agent walks, in degrees from level, 0 to under 90

# Optional frame graph. Omitted: all layers into `frame` in 2D; sky if present,
# meshes, then layers in 3D. Named `targets`: `format` "rgba8" (default), "rgba16f"
# or "depth"; `size` "frame" (default), "frame/N" (N 2..16), or a pixel side length.
# Each named pass writes `into` a target (default `frame`) and either draws or runs
# an effect on its `read` targets. Draws: "layers", from `from` to `to` inclusive
# (default all); in 3D, "meshes" (lit, tested against its `depth` target) or "sky"
# (the world's Sky over the target; put before meshes). First writes clear; work
# never reaching `frame` is dropped. `render.passes` lists the running graph.
# "outline": a ring round what layers `from` to `to` draw, laid over its target; put it
# before the pass that draws them (a 2D game's High contrast). `ink` is the colour of its
# line (0x14151c). `rim` is the colour round the ink (0xffffff). `widths` is how far the
# ink and the rim reach out, in points at any zoom ([2.5, 4]). A shape fainter than its
# `threshold` (0.55) gets none. A `Pass` gives it `strength` alone, 0 to 1: at 0 it draws
# nothing.
# Effects: "copy"; "resample" (copy to another size, smoothly); "bright", above `threshold` (0.6); "blur"; "add", second target
# added `strength` times (1) to first (float targets keep values above 1); "panini", distance `strength` (0 none),
# bending a wide 3D view to fill, keeping its middle. A `Pass` sets numbers each frame.
# `bright` into rgba16f keeps radiance above a nonnegative threshold, including 1.
# Into rgba8 its threshold must be below 1; it normalizes by (1 - threshold).
# Between rgba8 targets (those read and the one written) bright, blur and add count in whole
# levels (0..255), so the bytes are the same on every GPU and in a browser. `bloom` is such a
# graph. add's strength is then held to -64..64. With a float target they keep
# floats, and add reads between pixels.
# "aces": exposure `strength` (default 1, nonpositive 0), then ACES fitted curve,
# then sRGB. Requesting it enables linear mesh/sky output above 1 into rgba16f,
# including emission, fog and blending. Without it, existing graphs stay unchanged.
# Draw sky/meshes into rgba16f, read that with aces, draw layers afterward (UI/text
# unchanged). WebGL2 needs renderable/filterable/blendable
# half-float support (E0208 otherwise). frame.at names presentation unread.
# `materials` (alone or with passes): `vertex`, `fragment` and/or `light` WGSL
# files for Mesh (see Meshes); in a graph with no meshes, a `fragment` alone for the
# things with a `Material` (see Sprites). One not compiling here or in a browser
# (`a * b ^ c` needs brackets there) is refused at load (E0456). A name a file declares is its
# own, even one of the engine's. `on = ["Leaf"]`: the models' own materials whose parts it
# draws where nothing names it one. `reach` (metres, with a `vertex`): how far the `vertex` moves a
# point at most; a mesh that far out of the picture or a shadow map is then left out of it,
# as every other mesh is. With none, a mesh drawn with a `vertex` is in every one, wherever
# it is (a `Scatter`'s cells go by their models at rest): give it in a large world.
# `bloom = { threshold = 0.85, strength = 1.5 }` (defaults; alone or with materials)
# softens brightness above threshold (0..1), adding it strength times. Generated
# passes `bright`, `soften`, `bloom` accept Pass numbers. All 2D blooms; in 3D,
# sky/meshes bloom, overlay layers do not. Custom passes cannot use this shorthand:
# place bright/blur/add there yourself.
# `ao = { radius = 1, strength = 1 }` (defaults; 3D, alone or with any of the above,
# custom passes included): ambient occlusion. Where surfaces within `radius` metres
# (0..100] close a point in (a corner, a crate on a floor), the ambient light and the
# sky a metal mirrors darken, up to `strength` (0..1). Sun, lamps, shadows, emission
# and layers are untouched. It adds passes `ao_seen`, `ao_occlude` (a Pass sets radius
# and strength) and `ao_soften` before the first meshes pass, with targets `ao`,
# `ao_distance`, `ao_depth`, `ao_rough` (`ao` and `ao_rough` half the frame each way,
# brought back to each pixel by its distance). `ao_seen` fills the meshes' own depth, not
# `ao_depth`, unless `msaa = 4`: what it hides is not lit. Fixed sample pattern: no shimmer, one
# picture every run. Screen-space: what is hidden or off screen shades nothing; see-through and
# masked parts shade nothing. frame.at names it unread.
# `taa = { strength = 1 }` (defaults; 3D, alone or with any of the above, custom passes
# included): temporal anti-aliasing, which stops small lights and lines thinner than a
# pixel flickering as the camera moves. Each frame is drawn a part of a pixel aside
# (eight places), and pass `taa` mixes it into what it kept, found again by each surface's
# own motion (the camera's, a script's, a pose's, a swing's, fur with its skin), held to the
# colours round it, and let go when the camera cuts, for a thing that just came and for what
# one uncovers as it moves on; `strength` (0..1) is how much of it stays (1: a thirty-second new
# where things stand, up to 0.15 where they move). Adds `taa`
# after the first meshes pass (target `taa_steady`, which later passes read in its
# place), `taa_seen` (target `taa_distance`, `taa_depth`) unless `ao` gives the distance,
# and, for meshes drawn into `frame`, `taa_scene` and the copy `taa_shown`, to the
# engine's passes or the game's own alike: a game does not place `taa` by hand (its
# passes cannot draw a `distance`, but read one: see `effects`). What a material's
# `vertex` moves by the clock is followed too; see-through things, specks and rain have no
# motion of their own and are kept shorter. Nothing to declare; at most 4,095 posed parts a
# frame are followed, the rest by the camera alone.
# `ssr = {}` (3D, beside `taa`): screen-space reflections. Each lit surface smoother than
# roughness 0.6 follows its reflection through the picture `taa` kept the frame before,
# tested against that frame's distances, and shows what it hits in place of the sky's
# reflection, softer as it is rougher, fading at the screen's edges and where it misses
# (off screen, behind what nothing shows): there the sky stays. Adds no pass or target. A
# material with pictures of its own traces none, nor a painted ground.
# `baked = { spacing = 1, rays = 256, glows = 256, bounces = 3, from, to, moving = [] }` (3D): light
# bounced round the still meshes (sun, lamps, sky, ambient, glowing materials), baked at
# load into probes `spacing` metres apart (box `from`/`to` [x, y, z], else round the meshes)
# added to the ambient light and the sky's, those times the share a probe sees; `moving`
# names things left out; what stands nearer a lamp than a hundredth of its range, as its
# bulb does, shades none of its light;
# `boxes = [{ from, to, spacing }]` (up to 3) are denser grids where the camera goes.
# `reflections = [{ at, from, to }]` (up to 8) or `"auto"`: reflection probes, each what
# is seen from `at` in every way, baked with the light, in four levels from sharp to rough,
# and read box-projected onto its box `from`/`to` (`at` inside it), the smallest box first,
# fading over its edge; a smooth surface shows them where `ssr` finds nothing (off screen,
# behind) and in place of the sky's reflection without `ssr`. `"auto"`: one a denser box,
# then the grid in cells up to 8 m, larger when that is more than the eight in all.
# `live = { probes = 64, rays = 128 }`: the light kept up as the game plays, `probes`
# traced again a step (1..4096; rays 16..1024) with the lights, sun and sky of the frame
# and the `moving` things where they stand, each half way to what it found, and a
# reflection probe four rows a step: a lamp moved or a door opened changes the room's
# bounced light over a few rounds. On the card where the device has compute (desktop,
# WebGPU), on the processor in WebGL2; never the checksum. `render.reflections` traces
# every reflection probe again at once.
# `visibility = true`: each probe keeps the face it sees each way (an 8 by 8 octahedral
# map), and a point weighs the eight probes round it by whether they can see it, so light
# does not leak through a wall thinner than `spacing`, nor under its foot. 512 bytes a
# probe more; off unless asked.
# Open land (a `Ground` or a `Scatter`, no box written): nothing is baked before play; the light
# is worked out round the eye in four grids, the finest `spacing` apart, each 4 times the last
# (`live` says how much a step); `visibility` and `reflections` want a box.
# Kept in the cook cache by everything it read; `frost export` writes `SCENE.baked`.
# frame.at names its share `baked`, and reflection probes unread. Over 256, 64 and 256
# probes along x, y and z (with `visibility`, about 50 by 50 along x and z): E0484.
# `mirror = { y, materials = ["floor"], size = "frame/2" }` (3D, alone or with
# any of the above): a flat mirror in the plane at height `y`. The parts painted with the
# models' `materials` (by their files' names) that lie in it (within 2 cm) facing up show
# what stands above it, in place of the sky's reflection, by their colour, metal and roughness at the angle seen; softer as they
# are rougher (for near-mirrors, roughness up to about 0.1). Adds pass `mirrored` (the
# meshes from the eye mirrored in the plane, one sample, no ao, no specks; what is under
# the plane cut away) before the first meshes pass, targets `mirror` (`size`) and
# `mirror_depth`. Only the plane facing up. A part drawn with a material with pictures of its
# own shows none. frame.at names it unread. `Pass = { of = "mirrored", on = false }` rests
# it as a script says.
# `effects` (up to 8): `name = { file = "x.wgsl", reads = 1 }` (1 or 2). The file's
# `fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32>`
# returns colour at pixel centre `at` in target `size` (pixels), in the target's encoding.
# Read helpers: one(px), two(px) (whole pixels, same bytes across backends),
# under_one(at), under_two(at), one_size(), one_soft(uv), two_soft(uv) (between pixels:
# devices may round a level apart), lens(). `read = ["scene", "distance"]` (3D, `distance`
# last, not one of your `targets`): ahead_at(under_two(at)) is how many metres ahead the
# surface at `at` is, a thousand million where there is none: for a mist or a
# scan. Fade over a stretch of metres, never cut hard at one distance: with `taa` it moves by
# part of a pixel each frame. See-through things and specks are not in it. `ao`, `taa` or an
# `Outline` draw it already; without them pass `effect_seen` draws the meshes once
# more (0.3 ms in a field of reeds at 1920x1080, M4 Max). Constants: WHOLE_LEVELS (the targets read
# and written are all rgba8), BRIGHT_FLOAT (the one written is float). No clock: animate via Pass numbers;
# `numbers()` gives its `p0..p7` as two vec4s. `pictures = ["art/lut.png"]` (up to 2):
# its own pictures, read as picture_0, picture_1 (picture_sampler repeats), as a material's;
# textureLoad reads whole texels, the same bytes on every backend. Compilation errors, a
# browser's too, name file/line (E0456).
[render]
# HDR resolves rgba16f before aces, then UI.
# msaa = 4        # default 1; sky/meshes first, resolve before effects/UI. 
# scale = 0.75   # 0.5 to 1; default 1. A 3D game's scene is drawn at that much of the frame each
#                # way and brought to it smoothly; a last pass of layers (interface, text) stays at
#                # the frame's pixels. Targets sized by the frame
#                # follow; picks stay in the frame's units. A script reads and asks it: `frame.scale`
#                # A window past 2560 by 1440 pixels (a page, a desktop player's) draws the scene
#                # with no more, and fewer while the card is behind; `frame.scale` reads what was asked
# shadows = false # no light casts a shadow, whatever its `shadows` says. Left out: true
# cascades = 2    # a sun's map is split into this many cascades at most (1 to 4), whatever
#                 # its light says. Left out: as the light says
# lights = 32     # point and spot lights a frame is lit by at most (1 to 144), the most
#                 # light first; past 16 each pixel adds only those that reach it, and only
#                 # the 16 strongest cast shadows. Left out: 144
# cull = true     # follow glTF sides. Left out: false
# samplers = true # follow glTF filters. Left out: false
# sky = { size = 512 } # texels a side a pictured sky (Sky.picture) is seen at, 64 to 1024 and no
#                      # more than half its width. Left out: 512. Its light is the same
#                      # whatever this is. The sky's float atlas on the device: 1.5 MB with no
#                      # picture, 5.8 MB at 512, 19.9 MB at 1024, and twice that again in memory
#                      # for each sky held.

targets = { scene = {}, glow = { size = "frame/4" }, soft = { size = "frame/4" } }
passes = [
    { name = "world", draw = "layers", to = 99, into = "scene" },
    { name = "bright", effect = "bright", read = ["scene"], into = "glow" },
    { name = "soften", effect = "blur", read = ["glow"], into = "soft" },
    { name = "bloom", effect = "add", read = ["scene", "soft"] },
    { name = "ui", draw = "layers", from = 100 },
]

# Quality tiers: each a name for keys of this file written otherwise for the game drawn in
# it. A game starts in none; a script asks for one, all its keys at once, with
# `frame.tier("low")`, and a player's choice is a name in a save. At most 16. In no checksum
[tiers.low]
fps = 30         # `[window] fps` in this tier
scale = 0.75     # `[render] scale` in this tier
msaa = 1         # `[render] msaa` in this tier
bloom = false    # false: the file's `[render] bloom` is not drawn in this tier. Left out: it is
ao = false       # false: the file's `[render] ao` is not drawn in this tier. Left out: it is
shadows = false  # `[render] shadows` in this tier: false, no light casts a shadow
cascades = 1     # `[render] cascades` in this tier: a sun's map in one, its cascades left out
lights = 32      # `[render] lights` in this tier

[input]
actions = ["move_x", "jump"]   # the names scripts read input by
players = 2                    # how many players have input, 1 to 16. Left out: 1
# Optional recorded input. Each stretch lasts `steps` fixed steps and holds the listed
# actions at the given values, from -1 to 1; an action left out is at rest (0).
# `player` says whose input it is; left out, player 0. Each player's stretches are
# played in the order written, one after another, from step 0, alongside the other
# players'. After a player's last stretch that player's actions are at rest.
# To replay binding hints, player = { id = 0, device = "pad" } selects pad labels;
# a numeric or omitted player selects keyboard labels. The last device stays held.
# `captured = true` in that table: the device held the player's pointer captured.
# `person = false` there: nobody played the player, as an online seat no one has
# (`input.person`); left out, player 0 and each player a key, a finger or the pointer is
# bound to has a person, and no other.
# `input.history` returns a played session in exactly this form.
recording = [
    { steps = 20 },
    { steps = 55, move_x = 1.0 },
    { steps = 2, move_x = 1.0, jump = 1.0 },
    { player = 1, steps = 77, move_x = -1.0 },
]
# Optional: the saves the recording starts from, each slot with its table.
saves = { profile = { best = 120 } }
# Optional: the frame the recording was made in, when that is not `[window] size` (a game
# that fills, played on a phone): it is replayed in that frame, and `input.history` writes
# it. Left out: `[window] size`.
frame = [1060, 540]
# Optional: the frame's safe insets the recording was made with (left, right, top,
# bottom, in its units; `frame.safe()`), written by a run under a phone's notch and
# `frost run --safe`. Left out: none.
safe = [62, 62, 0, 21]
# Optional: what the system said to the run, at the steps that read it; input.history
# writes these too. Step numbers start at 1, in order; several events may share a step.
# "away" and "back": focus or visibility lost and back. "reshaped": a phone turned, with
# the frame's safe insets from that step on (`safe`, as above). "memory": the system
# warned that memory is low. "pad_came" and "pad_gone": a gamepad came to a player's seat
# or went from it (`player`, from 0). "page": the web page of a player said `name` with the
# value `said` (`events("page")`); "token" with `{ user, owned }` is what a relay says of a
# player's connect token.
activity = [{ step = 10, event = "away" }, { step = 20, event = "back" }, { step = 30, event = "reshaped", safe = [0, 62, 0, 21] }, { step = 40, event = "pad_gone", player = 0 }, { step = 50, event = "page", player = 0, name = "colour", said = { hue = 3 } }]
# Optional: script reloads, each after the steps run before it, with the script's new
# code; input.history writes these, and a replay swaps the code in before the next step.
reloads = [{ step = 120, script = "main.luau", source = "function step(dt) end" }]
# Or the name of a file that holds those keys and nothing else, as `input.history`
# returns it: recording = "run.toml". It is read when the game is first stepped on
# its recording (`frost run`, a test) and by `frost check`; a window or a web page plays
# live input and never reads it, and an export does not copy it.

# Optional: the keys that drive the actions when the game runs in a window (`frost dev`,
# the player) or in a browser. A key is named by what a US keyboard prints on it:
# "A" to "Z", "0" to "9", "Space", "Enter", "Tab", "Escape", "Left", "Right", "Up",
# "Down", "PageUp", "PageDown", "Home", "End", "Insert", "Delete", "Backspace", "F1" to
# "F12", "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft",
# "AltRight", "CapsLock", "BracketLeft", "BracketRight", "Semicolon", "Quote", "Comma",
# "Period", "Slash", "Backslash", "Minus", "Equal", "Backquote", "Numpad0" to "Numpad9",
# "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal",
# "NumpadEnter" (a key's place, whatever the layout prints on it, as a browser's
# KeyboardEvent.code; one the system or the browser keeps, as F5, Ctrl+W, Cmd+Q or
# Alt+F4, may never reach the game), and the
# pointer's buttons "MouseLeft", "MouseRight", "MouseMiddle" (a finger
# on a touch screen is "MouseLeft"). "Back" is Android's Back, its button or a swipe in
# from the screen's edge: a game that binds it stays, one that does not is left,
# as by any app's Back. A gamepad is written the same way: its buttons
# are "PadA", "PadB", "PadX", "PadY" (A at the bottom), "PadL1", "PadR1", "PadL2",
# "PadR2", "PadSelect", "PadStart", "PadL3", "PadR3" (the sticks pressed), "PadUp",
# "PadDown", "PadLeft", "PadRight", and a stick is an axis by its name alone:
# "PadLeftX", "PadLeftY", "PadRightX", "PadRightY", with right and up as 1. The
# pointer's motion this step is "MouseWheel", "MouseWheelX" (notches) and "MouseDeltaX",
# "MouseDeltaY" (the frame's pixels), each an axis by its name alone, not held. A player's
# pad is the one with the player's number. A key name alone is a button for player 0: 1 while the key is down. A table
# is a button (`key`) or an axis (1 while `positive` is down, -1 while `negative`
# is), for `player` (left out: player 0). A list of them binds it for several players
# on one keyboard, or gives one player several keys: any of them
# presses a button, and an axis is the sum of its bindings, held to -1 to 1. Over a network
# a player with nothing bound to them (no key, pointer or finger) has player 0's bindings at
# their own machine: bind for player 0 alone and everyone online plays with the same keys.
#
# An action bound to nothing here gets keys by its name: move_x/x/turn A,D, Left,Right,
# PadLeftX; move_y/y/walk S,W, Down,Up, PadLeftY; jump Space, PadA; fire/shoot/attack J,
# PadX; use/interact E, PadY; dash/run/sprint ShiftLeft, PadB; pause/menu Escape,
# PadStart, Back; start Enter, PadStart; accept/confirm Enter, PadA; back/cancel
# Backspace, PadB, Back. A game that binds Back nowhere has it added to its pause or menu
# action with keys of its own (else `[ui] back`'s, else back or cancel), so a phone's Back
# pauses a game that rebinds pause.
#
# Optional, beside `actions`: the two actions that are told where the pointer is (the
# mouse, or a finger): pointer = { x = "aim_x", y = "aim_y" }, for `player` (left out:
# player 0). Each is an axis like any other: x is -1 at the frame's left edge and 1 at its right, y is -1 at the
# bottom and 1 at the top, and a pointer outside the frame is at the nearest edge. In
# frame units that is (x + 1) / 2 * width and (y + 1) / 2 * height.
#
# Touch controls with nothing written: made from the actions and their keys, the same
# every time. Axes (two keys, or a pad's stick) are a stick on the left (`_x` with `_y`,
# else one across with one up), a second stick on the right; a `pointer` with an action
# on "MouseLeft" an aim pad on the right; the mouse's motion (`MouseDeltaX`, `MouseDeltaY`)
# the right half a look surface, a finger dragged there the mouse moving, its buttons a row
# above it; other buttons large ones on the right; pause
# (or menu) a small button in a top corner, placed clear of what the screen shows; [ui]
# accept and back the same, only while a menu's button shows; other menu actions (start,
# restart...) none. Drawn once a finger touches (from the start on a phone). A finger on
# one is not the pointer; one on a shown UI node is the pointer's. Move one with
# `[input.touch]`: `jump = "left"`, "right", "corner" or "none"; `tint = "#88c0d0"`
# colours them all. `frost check
# --explain-touch` prints them as `fingers`; `frost run --touch` draws them on shots.
#
# Optional: finger slots for a touch screen, up to 8 (in place of the made ones;
# `fingers = []` for none), each a `region` and three declared
# actions: fingers = [{ region = { x = -1, y = -1, w = 1, h = 2 }, x = "move_x",
# y = "move_y", press = "move" }] (that region is the left half), for `player` (left out:
# player 0). A region is in the units of the pointer's place: x, y its corner nearest -1,
# -1, then its width and height, the whole frame being 2 by 2; the frame is the game's own,
# as the pointer's is, and a finger over the bars beside it is at its nearest edge. A
# finger that comes down takes the first free slot, in the list's order, whose region holds
# its place (regions may overlap), and keeps it until it lifts, wherever it goes: the slot's
# `x` and `y` hold its place, -1 to 1 like the pointer's, and `press` is 1 while it is down.
# A finger in no free slot's region is no slot's, nor, in a game with a `pointer`, is one
# that lands on a shown `Button`: that finger is the pointer's alone (with no `pointer`
# the slot keeps it, its one way into the game). Slots are actions, so a recording, a test
# and a protocol client play them as they play keys. The first finger is still also the
# pointer with "MouseLeft": a panel under a slot's region sees both.
# With `stick = 0.2` a slot's `x` and `y` are how far the thumb is from where it came
# down, over that fraction of the frame's height, kept within a unit circle; lifted, both
# are 0 (`press` may be left out). A slot with no `x` and `y` is a button: `press` alone.
# With `look = true` (no `x` and `y`) a slot is a look surface: its finger's way is the
# mouse's motion (`MouseDeltaX`, `MouseDeltaY`, in the frame's pixels), as a first-person game
# looks by dragging; a `press` is held while the finger is down.
# `shown = true` draws the slot: a disc with its `label` on it (left out: the name of its
# `press` action), or a stick's ring and the knob that follows the thumb, resting in the
# region's lower outer corner. A shown control is the size of a thumb, in points, inside
# the screen's safe area, translucent at rest and brighter while pressed, and never over
# a UI node that shows. It is part of the player's picture and of nothing else: no
# entity, not in the world, a checksum or a shot. `while_hidden = "panel"` draws a slot
# and gives it touches only while the node of that name is hidden, and `while_shown` only
# while it shows (a title's START, the stick of the play under it).
# `[input] controls = { color = 0xffffff, alpha = 0.35, size = 64 }` styles every slot:
# `size` is a button's width in points, and `alpha = 0` hides them all.
[input.keys]
jump = "Space"
move_x = [
    { negative = "A", positive = "D" },
    { player = 1, negative = "Left", positive = "Right" },
]
[input.touch]
jump = "left"
```

A file whose top-level `scene` key is not a table is a project. Any other file is a
bare scene: it is loaded with no scripts, no input actions and no components of its own.

Every game has parts of the engine's own besides those above: what a thing is under, which player it is shown to, what turns at a steady rate, and in a 3D game what follows another (a third-person camera), and how its model is posed.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Parent` | | | | Puts the entity under another: in the Things tree, and for its place. A scene stays flat: each thing names what it is under |
| `Parent` | `of` | text | `""` | The name of the entity it is under. Under one with a `Transform` its own `Transform` is local to that one's; under a group (a named entity with no `Transform`) or nothing, in the world. Despawning that entity despawns this one. The tree shows siblings in the order the scene writes them; scripts walk things in the order they were made, and what is drawn over what is `layer`'s to say, never the tree's. Where it is in the world is drawn, picked, looked from (a `Camera` under a parent), heard (`sound.play` at it) and read by `placed` and world.entities; `get` reads its own fields. Under a parent flipped by a negative scale its turn is mirrored too. A `Collider` with no `Body` is held there too, moved and turned with its parents each step (its size is not scaled). A `Body`, `Mover` or UI `Node` under a thing with a `Transform` is refused, by the scene and at the next step after a script or an edit puts it there |
| `Parent` | `joint` | text | `""` | Local to this model node of `of`; empty keeps ordinary parenting. E0574 for a missing or ambiguous joint as a project loads; later it hangs from `of` itself (`W0474`). Uses the current pose, including Bone overrides |
| `For` | | | | For one player's eyes, in a game for several: drawn only by the program that plays that player, with all that is under it (`Parent`, `Node.parent`) unless that has a `For` of its own. A camera, a HUD, a body, a light. Every machine still holds and steps all of them, so the checksums agree. A program alone shows player 0 |
| `For` | `player` | whole number | -1 | The one player it is shown to, from 0; -1: everyone |
| `For` | `except` | whole number | -1 | With no `player`: the one player it is not shown to (the body their camera is in) |
| `MouseLook` | | | | `MouseLook = { right = "look_x", up = "look_y", around = "hero", height = 1.6 }` on a 3D game's camera, over the net: how your script turns it by its player's look, so the picture turns at once while the input waits for its step. Only the picture: no script or checksum sees it; alone it does nothing. The script turns by this plain sum, no easing |
| `MouseLook` | `right` | text | `""` | The action that turns it right (E0617 if the game has none such) |
| `MouseLook` | `up` | text | `""` | The one that turns it up |
| `MouseLook` | `right_degrees` | number | 0.1 | Degrees for 1 of `right`; less than 0 turns left |
| `MouseLook` | `up_degrees` | number | 0.1 | Degrees for 1 of `up`; less than 0 turns down |
| `MouseLook` | `lowest` | number | -89 | The least pitch the script allows, degrees |
| `MouseLook` | `highest` | number | 89 | The most |
| `MouseLook` | `around` | text | `""` | The thing it goes round, by name; empty: turns on the spot |
| `MouseLook` | `height` | number | 0 | Metres above that thing's place it goes round |
| `MouseLook` | `walls` | whole number | 65535 | Collider layers it stays in front of as it goes round |
| `MouseLook` | `on` | true or false | true | False while the script does not turn it by the look |
| `AtOnce` | | | | `AtOnce = { player = 0, action = "fire", sound = "shot.wav" }` on a thing with an `Opacity` your script shows for a few steps as that player fires, over the net: they see it and hear it with the press, while the shot waits for its step, and not again there. Only their picture and their ear: no script or checksum sees it; alone it does nothing |
| `AtOnce` | `player` | whole number | 0 | Whose press, from 0 |
| `AtOnce` | `action` | text | `""` | The action whose press shows it (E0617 if the game has none such) |
| `AtOnce` | `sound` | text | `""` | The sound the script plays with it, of the project's `sounds` (E0617); empty: none |
| `AtOnce` | `volume` | number | 1 | That sound's volume at the press |
| `AtOnce` | `steps` | whole number | 3 | How many steps the script shows it, fewer than pass between two shots |
| `AtOnce` | `ready` | true or false | false | Your script writes it each step: whether a press would fire now |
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
| `Tags` | | | | Words the entity is known by, in every game: what an editor groups and finds things by, and what `world.query {tag}` finds. They do nothing else |
| `Tags` | `list` | text | `""` | The words, apart by commas or spaces: `"pushable, heavy"`. A tag is one whole word of it |
| `Spin` | | | | Turns the entity at a steady rate, a step at a time after the scripts, from whatever its turn is: what is under it (`Parent`) rides round with it. In the checksum and kept by a snapshot like any turn. A script reads the turn as the end of the last step left it. Refused on an entity with a `Body`, whose turn is the physics' (E0455) |
| `Spin` | `rate` | number | 0 | Degrees a second, anticlockwise seen from the end of its axis. In 2D it turns `Rotation.angle`, kept from 0 to 360 |
| `Spin` | `axis_x` | number | 0 | In 3D, the axis it turns about, in its own frame: x |
| `Spin` | `axis_y` | number | 0 | Its y |
| `Spin` | `axis_z` | number | 1 | Its z: about its own z, the way a 2D thing turns |
| `Follow` | | | | In a 3D game: keeps the entity (a camera) behind the thing it names and looking at it, a step at a time after the scripts and the animation, and as a scene starts, so its first picture is from there; no script moves it. Behind is along the ground, away from the thing's front (its own +z). Its place and turn are written into its `Transform`: in the checksum, kept by a snapshot, read by a script as the last step left them. Passed over on a thing with a `Body` or under one with a `Transform`. In 2D: eased to the thing, `x`, `y` off it |
| `Follow` | `of` | text | `""` | The name of the thing it follows. Empty, or a name no thing has: it stays where it is |
| `Follow` | `back` | number | 6 | How far behind the thing it is, in metres |
| `Follow` | `up` | number | 3 | How far above the thing's place it is |
| `Follow` | `aim` | number | 1 | How far above the thing's place the point it looks at is: its shoulders, not its feet |
| `Follow` | `speed` | number | 5 | How much of the way to its place it closes in a second: 5 is a fifth of a second's lag. 0: at once |
| `Follow` | `walls` | whole number | 65535 | The collider layers it is kept in front of: a solid one between the point it looks at and its place puts it 0.2 in front at once, not eased (a ray; sensors and the thing it follows are not seen). 0: none |
| `Follow` | `x` | number | 0 | 2D: right of the thing |
| `Follow` | `y` | number | 0 | 2D: above the thing |
| `Follow` | `speed_y` | number | -1 | 2D: `speed` up and down, so a jump need not drag the frame: below 0 as `speed` |
| `Follow` | `dead_w` | number | 0 | 2D: the dead zone's width: the point framed moves this much about the frame's middle before the camera does |
| `Follow` | `dead_h` | number | 0 | 2D: the dead zone's height |
| `Follow` | `soft_w` | number | 0 | 2D: the soft zone's width: the point framed never leaves it, the camera moved at once if it would. 0: none |
| `Follow` | `soft_h` | number | 0 | 2D: the soft zone's height |
| `Follow` | `ahead` | number | 0 | 2D: seconds of its own motion the point framed is led by, eased by `speed`: the frame looks where it runs |
| `Follow` | `lead_x` | number | 0 | Engine-written lead along x, with `ahead`. Game state, in the checksum |
| `Follow` | `lead_y` | number | 0 | Engine-written lead along y |
| `Follow` | `was_x` | number | 0 | Engine-written x of the point framed a step before, with `ahead` |
| `Follow` | `was_y` | number | 0 | Engine-written y of the point framed a step before |
| `Follow` | `seen` | true or false | false | Engine-written: `was_x` and `was_y` hold a step's place |
| `Follow` | `within` | text | `""` | 2D: a thing whose `Collider` box or polygon (grown by its `Scale`, not turned) the frame is kept inside: a level's outline, a sensor that meets nothing. Wider than it, the frame is at its middle |
| `Follow` | `tag` | text | `""` | 2D: every thing whose `Tags` hold this word is framed with `of`: the camera frames the middle of them all |
| `Follow` | `fit` | number | 0 | 2D: eases the `Camera`'s `zoom` to keep `of` and those tagged `tag` in the frame with this margin, in units. 0: the zoom is the game's |
| `Follow` | `fit_most` | number | 1 | 2D: the most `fit` zooms in |
| `Shake` | | | | Shakes a camera's picture by trauma: add to `trauma` on a hit; it falls by `recover` a second, and the picture moves (3D: turns) up to `most` times trauma squared, by a seeded smooth noise. The `Transform` stays, so what follows or reads it is not thrown. In the checksum |
| `Shake` | `trauma` | number | 0 | 0 to 1. Set it on a hit: 0.3 a knock, 1 a blast |
| `Shake` | `recover` | number | 1 | Trauma lost a second |
| `Shake` | `most` | number | 8 | Units the picture moves at a trauma of 1 (3D: degrees turned) |
| `Shake` | `rate` | number | 15 | Turns a second |
| `Shake` | `seed` | whole number | 0 | Picks the shake: equal seeds shake alike |
| `Shake` | `time` | number | 0 | Engine-written seconds shaken, 0 if still |
| `Shake` | `x` | number | 0 | Engine-written: how far the picture is moved right |
| `Shake` | `y` | number | 0 | Engine-written: how far the picture is moved up |
| `Pose` | | | | In a 3D game, plays a clip of the model its `Mesh` names (a glTF animation: its nodes moved, its skin bent), a step at a time after the scripts. Drawn posed and shadowed like any mesh; picking (`frame.at`), its box and its collider are the model at rest. Its joints are worked out on the CPU with `+ - * /` and square roots, the same bits on every machine and in a browser, once for every thing that shows the same clip at the same step (every 4 steps for a thing drawn under 64 pixels tall; a thing holding another at a joint at its own moment exactly), and only for a thing the picture or a shadow map sees; the graphics device bends the model by them, up to eight joints a corner, so every thing on one model is one draw a part: none of that is in the world. A clip's events are the project's `[poses]`. |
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
| `Gait` | | | | Beside a `Pose`: plays `idle`, `walk` or `run` as fast as the thing goes over the ground (its place in the world, x and z, since the last step), faded between, and a walk or a run at the speed it goes over the speed the clip was made at (half to twice), so its feet keep to the ground. It reads the thing's place and never writes it: a `Mover`, a body or a script moves it as before |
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
| `Foot` | | | | In a 3D game, one foot of a posed thing, on a thing of its own (two for a person, four for a dog): after the poses went on, it is put on the ground under where the clips put it, as high over it as they hold it over the thing's floor (the physics' colliders by a ray down, else the grounds, else that floor), and held where it touched down while the clips keep it on the ground and still, so a blend, a speed or a slope the clips were not made for does not slide it. The leg (the two joints above `joint`) is bent there by two-bone reach, the foot turned to the ground's slope and the body lowered for the lowest foot, in the picture, its shadows and the joints `bone` and a `Parent.joint` read. A game with none has nothing of it. |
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
| `Hand` | | | | In a 3D game, one hand (a paw, a snout, any end of a limb of two bones) of a skinned thing, on a thing of its own: it holds on to a point of another thing. The arm (the two joints above `joint`) is bent there by two-bone reach after the poses, `Bone`s and feet went on, in the picture, its shadows and coat, and the joints `bone` and a `Parent.joint` read; the elbow stays on the side the pose has it. No order to mind: it is worked out whenever a joint is read, from where the thing it holds is then, so what a script places late, a clip moves or the other hand carries (`Parent.joint`) has the hand on it in the same step. What hangs from another body is read there before that body's own hands. Out of reach the arm is straight and stops. A game that names none has nothing of it |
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
| `Gaze` | | | | In a 3D game, a head and eyes that look, on a skinned thing or on a thing of its own that names one: `Gaze = {}` already lives (the eyes wander, and it blinks, each thing in its own time, the same in a replay; `World.Random` and `math.random` roll the same with it and without), `Gaze = { to = "player" }` looks at that thing's eyes, or at the thing. The eyes go first, the head after them; both stop where a neck does, and what is behind is let go. Turned after the poses and `Bone`s, before the feet and hands, in the picture, its shadows and every joint read. A model with a head and no eye joints looks by its faces `lookLeft`, `lookRight`, `lookUp`, `lookDown`, one with neither by its head alone; it blinks by its face `blink` (`[faces.blink]`, see `[poses]`). The rest pose faces +z. The head is the joint the model's rig file says (`head = "JOINT"`), else the first whose name ends in `head`; a neck above it and the eyes under it are found by their names. `E0574` for a model with no head, and for two `Gaze`s of one; while a game runs that one is left out and told once (`W0474`) |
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
| `Acts` | | | | Beside a `Pose`, or a sprite's `Clip` in 2D: plays the states of the project's `[acts]` (E0606 for acts or a state it has not, or a condition on a field that is not). A `Gait` beside it only measures `speed`. In the world: checksummed, kept, replayed |
| `Acts` | `name` | text | `""` | Which `[acts.NAME]` it plays |
| `Acts` | `state` | text | `""` | The state it is in, written by the engine; write it to go there at once |
| `Acts` | `was` | text | `""` | Written by the engine: the state it was in last step |
| `Acts` | `since` | number | 0 | Written by the engine: seconds in this state |
| `Layer` | | | | Beside a `Pose` of its own (which fades, blends, sends and may have `Acts`): lays it over the thing `of` names, after that thing's pose and before its `Bone`s, layers in slot order; such a thing is posed on its own |
| `Layer` | `of` | text | `""` | The thing's name; give the layer `Parent.of` too to despawn it with that thing |
| `Layer` | `from` | text | `""` | The joint it starts at: that joint and all under it (E0574 if the model has none). Empty: every joint |
| `Layer` | `weight` | number | 1 | How much of it is laid over |
| `Layer` | `additive` | true or false | false | Add the clip's change from its first moment (a breath, a recoil), not its pose |
| `Swing` | | | | In a 3D game, beside a skinned `Mesh`: hair, ears, a tail, a cape, a gown, a sling or a belly hangs from the joints it names and swings by itself. It lags behind the clips' pose, swings past, settles, lifts in a fall and blows in the scene's `Wind`; it never enters what it holds nor the ground under the thing. The picture's alone, shadows and mirrors with it: nothing of the world, a checksum, `bone` or a `Parent.joint` has it, so what must follow a swinging joint belongs in the model. It goes with the game's steps, begins at rest, and is carried along where the thing is put elsewhere, turned more than a quarter or cut to another clip. A chain is a joint and all under it, 3 to 6 for hair or a cape; the named one only turns, and the last swings as if a bone as long as its own hung from it. Several on one thing: each more on a thing of its own, with `of`. Far things are stepped more coarsely and unseen ones not at all |
| `Swing` | `joints` | text | `""` | Where its chains begin, commas between: `"ear.l, ear.r"` |
| `Swing` | `stiff` | number | 3 | Swings a second about the clips' pose: 0 hangs free, a cape 0.5, hair 2.5, ears 3, a belly 4 |
| `Swing` | `damp` | number | 0.3 | How soon it rests: 0 swings on, 0.25 is still after about two swings, 1 never swings past |
| `Swing` | `heavy` | number | 1 | How much of its weight pulls it down; less than 0 floats up. Hair modelled as a closed helmet: 0.1, `stiff` 1; at 0.5 it hangs straight down out of its shape |
| `Swing` | `cloth` | true or false | false | The chains hold each other, each the one named next, as a sheet; a ring of them (a gown) closes |
| `Swing` | `hold` | text | `""` | What nothing of it enters: joints with a radius in the model's metres, each a rod to the joint above, `"head 0.16, chest 0.2"`. A joint its model has not is one of the thing it hangs from (`Parent`), or of what that one does: hair that is a model of its own keeps out of its wearer's shoulders, and hung from nothing, out of nothing of theirs (`frost check` warns, `W0474`). One neither has is `E0574` as a project loads, and left out while a game runs. The body's own radius and half the cloth's thickness. For a helmet of hair, just less than its joints rest from the middle of the head: smaller, and the cheeks come through |
| `Swing` | `of` | text | `""` | The name of the thing whose model it swings; empty, its own |
| `Emitter` | | | | Says how a thing's specks look: a script's `emit(thing, n)` lets n of them go from where the thing is (its `shape`), within `spread` of its up, and a `rate` lets them go by itself. The specks are not things of the world: each is worked out from its burst's `seed`, its number and its age, so a moment put back or played anywhere draws the same ones, and drawing them changes nothing. In 2D a speck is a square or its picture in the batch on `layer`; in 3D the engine's `speck`, a square that faces the camera (painted with its `image`, or the model `model` names, `soft` rounding any), drawn unlit after the meshes, hidden by what stands in front (faded before it by `depth_fade`) and casting no shadow (every 3D game has it), and once one covers what is behind it every speck is drawn farthest first. In both its light is added to what is behind it by `add` and covers the rest: 1 for fire and sparks, 0 for smoke and dust. At most 16384 alive at once (`E0560`) |
| `Emitter` | `fired` | whole number | 0 | Engine-written total specks emitted, used to number them. Game state, in the checksum |
| `Emitter` | `seed` | whole number | 0 | Picks speck directions and speeds: equal seeds emit equal patterns |
| `Emitter` | `life` | number | 1 | Seconds a speck lives |
| `Emitter` | `speed` | number | 3 | Initial speck speed, units a second: between half and all of this value |
| `Emitter` | `spread` | number | 30 | Maximum degrees from the thing's up at emission: either side in 2D, all around in 3D. 180: every way |
| `Emitter` | `gravity` | number | 0 | Units a second squared a speck falls by along y: below 0 falls |
| `Emitter` | `size` | number | 0.2 | Initial speck width and height, in units |
| `Emitter` | `size_end` | number | 0 | Its size at the end of its life, grown or shrunk evenly to it |
| `Emitter` | `add` | number | 1 | How much a speck adds its light to what is behind it rather than covers it, 0 to 1 |
| `Emitter` | `fade` | number | 0 | How much of a speck is faded out by the end of its life, 0 to 1: 1 for a puff of smoke that thins away |
| `Emitter` | `soft` | number | 0 | 3D: 0 a square; above 0 round, its rim faded over that part of the way in: 1 for soft smoke |
| `Emitter` | `color` | whole number | `0xffd080` | Its colour as it leaves |
| `Emitter` | `color_end` | whole number | `0x000000` | Final colour: black fades an added speck out |
| `Emitter` | `layer` | whole number | 0 | 2D speck draw layer |
| `Emitter` | `model` | text | `""` | 3D: a model each speck is drawn as, in place of the square: its +z faces the eye, its picture is read, unlit |
| `Emitter` | `rate` | number | 0 | Specks it lets go by itself a second, a burst each step: no script. Past the most alive at once, fewer |
| `Emitter` | `owed` | number | 0 | Engine-written part of a speck `rate` has not yet let go. Game state, in the checksum |
| `Emitter` | `shape` | text | `""` | Where specks set off: `"point"` (empty) its place; `"circle"` in a disc `w` across and `"ring"` on its rim, going out from the middle within `spread`; `"box"` in `w` by `h`; `"line"` along `w`. In 3D flat about its up. `E0563`: another word |
| `Emitter` | `w` | number | 0 | The shape's width or diameter |
| `Emitter` | `h` | number | 0 | A box's height (depth in 3D) |
| `Emitter` | `drag` | number | 0 | How much of its speed a speck loses a second, smoothly: 4 stops a spark in about a second |
| `Emitter` | `radial` | number | 0 | Units a second squared out from the emitter's place, along where it set off (or the way it went): below 0 pulls in, and on through |
| `Emitter` | `vortex` | number | 0 | Degrees a second a speck's path turns about the emitter's place, anticlockwise (about its up in 3D): below 0 clockwise |
| `Emitter` | `turn` | number | 0 | A speck starts turned 0 to this many degrees (in 3D about the eye's line) |
| `Emitter` | `spin` | number | 0 | Degrees a second it turns, half to all of this, either way |
| `Emitter` | `trail` | number | 0 | Seconds of where it was drawn behind it, a ribbon thinning and fading to its tail (in 3D facing the eye). 0: none |
| `Emitter` | `depth_fade` | number | 0 | 3D: units before the surface behind a speck over which it fades out, so smoke meets a floor or wall with no hard line. Above 0 the game draws how far ahead each surface is. 0: none |
| `Emitter` | `glow` | number | 1 | 3D: its light times this; above 1 it glows in an HDR graph's bloom |
| `Emitter` | `lit` | number | 0 | 3D: how much it shows the light that reaches it in place of its own, 0 to 1: 1 for rain, snow, dust or smoke, bright in a lamp's light and dark out of it. From the sky, the sun and the view's 16 strongest lamps, with no shadows. 4,700 raindrops under six lamps: 0.3 ms of the card or less at 1920x1080 (M4 Max) |
| `Emitter` | `core` | number | 0 | 3D: how much its effect sheet's hot core (green) whitens it |
| `Emitter` | `shade` | number | 0 | 3D: how dark its sheet's halo (alpha) lies under it, 0 to 1, so a pale shape reads on pale ground |
| `Emitter` | `erode` | number | 0 | 3D: how much of it its sheet's dissolve map (blue) has eaten at its start, 0 to 1 |
| `Emitter` | `erode_end` | number | 0 | 3D: and at its end. Any of `core`, `shade`, `erode` set reads `image` as an effect sheet (red its shape) |
| `Emitter` | `face` | text | `""` | 3D: `"eye"` (empty) faces the camera; `"velocity"` runs along its flight; `"ground"` lies on the surface under it, its `turn` about up. `E0563`: another word |
| `Emitter` | `stretch` | number | 0 | With `face = "velocity"`: seconds of its flight it spans, tail to head |
| `Emitter` | `preset` | text | `""` | Starts it as an engine effect: `fire`, `embers`, `sparks`, `impact`, `scorch`, `dissolve`; what is written beside it changes it. `E0109`: another |
| `Emitter` | `sizes` | text | `""` | Its size over its life, keys spread evenly from start to end, straight between: `"2 6 0"`. Empty: `size` to `size_end`. At most 32 keys (`E0563`) |
| `Emitter` | `colors` | text | `""` | Its colour over its life, the same way: `"0xffffff 0xff8000 0x200000"`. Empty: `color` to `color_end` |
| `Emitter` | `alphas` | text | `""` | How much of it is left over its life, 0 to 1: `"0 1 0"` fades in and out. Empty: by `fade` |
| `Emitter` | `speeds` | text | `""` | Its launch speed over its life, as a share: `"1 0"` slows to a stop. Gravity and `radial` are not scaled |
| `Emitter` | `image` | text | `""` | A picture, or an atlas, each speck is drawn as, `size` wide, tinted by its colour (`0xffffff` leaves it). In 3D the speck square painted with it, unlit; `model` comes first. `"effects"`: the engine's effect sheet, frames `disc`, `flame`, `spark`, `streak`, `ring`, `crack`, `puff`, `burst` |
| `Emitter` | `frame` | text | `""` | The frame of the atlas `image` it shows |
| `Emitter` | `clip` | text | `""` | A clip of the project's `[clips]` each speck plays from its start, at the clip's `fps`, round again or held on its last |
| `Emitter` | `cells_across` | whole number | 1 | A sheet of cells in what a speck shows (its `image`, its frame or clip, or its `model`'s picture, whose uvs cover the top left cell), this many across and `cells_down` down, played once over its life, left to right and then down |
| `Emitter` | `cells_down` | whole number | 1 | The sheet's cells down, beside `cells_across` |
| `Burst` | | | | One emit's specks: a thing `emit` makes at the emitter's place with its look copied (each field after `time` is the `Emitter` field of its name as it was at the emit), which the engine ages after the scripts and takes away when their life is over |
| `Burst` | `first` | whole number | 0 | First speck's number: emitter's `fired` at emission |
| `Burst` | `count` | whole number | 0 | Speck count |
| `Burst` | `seed` | whole number | 0 | The emitter's `seed` |
| `Burst` | `time` | number | 0 | Seconds since emission, engine-written |
| `Ribbon` | | | | 3D: a strip left behind a thing, through where it was over its last `life` seconds: a blade's swing, a bolt's tail. With `to` it spans this thing and that one (a grip and a tip, each a thing under a model's joint by `Parent.joint`, or anywhere); without, it is `width` wide, facing the camera. The world keeps where it was (`points`), so a seek or a still draws the same strip. Drawn with the specks, unlit, every ribbon of one look in one draw. A thing put somewhere else is swept to: turn it `on = false` for that step. A game's own `Ribbon` must be renamed |
| `Ribbon` | `to` | text | `""` | 3D: a `Ribbon` leaves a strip where its thing was. With `to`, between this thing and that one, each anywhere or under a model's joint (`Parent.joint`): a blade's grip and tip. Empty: `width` wide, facing the camera: a bolt's tail |
| `Ribbon` | `on` | true or false | true | Whether it takes where it is each step. Off, what is left fades out; on again starts a strip of its own. A thing put somewhere else is swept to: turn it off for that step |
| `Ribbon` | `life` | number | 0.3 | Seconds a part of it lasts: its length. At most 64 steps are kept |
| `Ribbon` | `width` | number | 0.2 | Its width in units, without `to` |
| `Ribbon` | `taper` | number | 1 | How much narrower its tail is, 0 to 1: toward `to`, or about its middle without one |
| `Ribbon` | `color` | whole number | `0xffffff` | Its colour at the thing |
| `Ribbon` | `color_end` | whole number | `0xffffff` | Its colour at its tail |
| `Ribbon` | `fade` | number | 1 | How much of it is faded out at its tail, 0 to 1 |
| `Ribbon` | `add` | number | 1 | How much it adds its light rather than covers, 0 to 1 |
| `Ribbon` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Ribbon` | `soft` | number | 0 | How much of its width fades out toward its two edges, 0 to 1 |
| `Ribbon` | `depth_fade` | number | 0 | Units before a surface behind it over which it fades out, as `Emitter.depth_fade` |
| `Ribbon` | `image` | text | `""` | A picture of the project's `images` laid on it: u along its age (0 at the thing, 1 at its tail), v across it. Its alpha shapes it |
| `Ribbon` | `time` | number | 0 | Engine-written: its clock, in seconds. Game state, in the checksum |
| `Ribbon` | `points` | text | `""` | Engine-written: where its edges were at each step kept. Game state, in the checksum |
| `Decal` | | | | 3D: a mark laid on whatever is under its thing: a floor, a slope, steps, a rock. A box about the thing, `w` along its own x and `h` along its z as they lie on the level, `reach` up and down; every surface inside shows the mark straight under or over where it would lie flat. Drawn after the lit world, in its own colour: adding its light (`add` 1) or dark and covering, a shadow under it stays; a bright covering one is as bright in shadow. Things standing in the box are marked too: keep `reach` small. A game's own `Decal` must be renamed |
| `Decal` | `w` | number | 1 | Its length in units, along its thing's own x |
| `Decal` | `h` | number | 1 | Its width in units, along its thing's own z |
| `Decal` | `reach` | number | 0.5 | How far above and below its thing a surface still shows it, in units, to a 16th; it fades out over the last quarter |
| `Decal` | `color` | whole number | `0xffffff` | Its colour, times its picture's |
| `Decal` | `alpha` | number | 1 | How much of it shows, 0 to 1: fade a mark in and out with it |
| `Decal` | `add` | number | 0 | How much it adds its light rather than covers, 0 to 1 |
| `Decal` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Decal` | `soft` | number | 0 | How much of it fades out toward the box's four edges, 0 to 1 |
| `Decal` | `image` | text | `""` | A picture of the project's `images`, u along `w`; its alpha shapes the mark. `"effects"`: the engine's effect sheet, a glowing shape with a hot core. Empty: the whole box in its colour |
| `Decal` | `frame` | text | `""` | A frame of the picture's atlas, or a shape of the effect sheet: `ring`, `disc`, `crack`, `burst` |
| `Decal` | `repeat` | whole number | 1 | How many times the picture is laid along `w`, 1 to 255: arrows along a path |
| `Decal` | `u` | number | 0 | How far along the picture is moved, in pictures. Game state, in the checksum |
| `Decal` | `scroll` | number | 0 | Pictures a second `u` moves by itself: arrows that run. Negative: the other way |


### Streaming cells

A project may add one grid, active in every scene:

```toml
[stream]
folder = "cells"
cells = ["0_0.toml", "1_0.toml"] # explicit finite manifest; missing files are errors
size = 64                         # world units, positive
load = 1                          # square radius in cells, default 1
drop = 2                          # hysteresis radius, >= load, default 2
followers = ["hero"]              # union; omitted/empty: lowest placed Camera
budget = 256                      # things entered per step, default 256
reach = 600                       # view ring: units from the eye within which a model's picture is as fine as the frame reads it; "all": however far
keep = 1.25                       # view ring: a picture keeps its levels out to keep x reach, 1 to 60, default 1.25
ahead = 2.0                       # view ring: seconds along the eye's flight that are asked for before it is there, default 2
memory = "512MiB"                 # view ring: most bytes of pictures decoded and waiting for the graphics device; a whole number, text with a unit, or "all"
device = "768MiB"                 # view ring: most bytes of model pictures on the graphics device; a whole number, text with a unit, or "all"
first = "floor"                   # view ring: the first frame waits for each picture's small levels, or with "whole" for its whole view
```

The six keys from `reach` on are the view ring's, and need none of the grid's (a table with
only them has no cells). With any of them, a model's picture is on the graphics device only
as fine as a frame reads it: its levels of 128 pixels and smaller always (its floor), finer
ones while something painted with it is within `reach` and near enough to show them and
`device` has room, the largest on the screen first. They arrive behind the frames of a
played game, which never waits for one and draws the level it has; a picture a tool takes
(`--shot`, a test's shots, `frame.capture`) is drawn from what its own view settles on,
waited for, so it is the same picture whatever was drawn before. Whole whatever the view:
a picture a sprite or a sky reads too, one beside its model whose levels keep a cut-out's
cover (`coverage`), and in a web or phone export a PNG or JPEG inside its model, which is
packed there to be a small download. That last is not counted in `device`; beside its
model, or in blocks (`[pictures]`), it comes by level there too. The ring is never in the
world: a game plays the same steps with any of these values, and scripts cannot read it.
With none of the six, every picture is on the device whole, as before. `E0597`: `device` is
smaller than the floors. `W0465` (`frost check`): one picture's floor is over a sixteenth of
a budget. `stream.read` says what the ring holds, and `stream.await` waits for it.

Each cell is an ordinary scene with globally unique thing names and world coordinates.
`X_Z.toml` names its signed grid coordinate (X_Y in 2D); floor(position/size) selects it,
including negative positions. Only listed cells exist; gaps are empty world. Cell files
cannot include scenes. Each cell's things must fit the budget; split a larger cell or
raise it. Connected things (Parent, Joint, Node) belong in the base scene in this version.
Cell assets follow the existing scene cook; cell text and assets are read at game load,
including on the web. Cells bound live things and bodies, not asset memory or I/O.

After input, before physics, cells enter in coordinate order, static things before bodies,
names sorted within each group. A whole cell enters or waits for the next step's budget.
Physics waits while any requested cell is pending; scripts still run and may gate travel
on `stream.loaded`. An initial scene has no cells until step 1. Followers are read at the
start of the step, so script movement affects the next boundary. Missing followers fail
(E0577); keep them in the base scene. A teleport may show queued cells for several steps.

Changes and deletions of owned things are kept when their cell drops, including Body
velocities. Dormant bodies do not simulate; re-entry rebuilds their physics from those
fields (solver contacts and sleeping timers start fresh). A thing crossing its cell's
boundary becomes world-owned permanently, never duplicated on re-entry. Its current cell
and immediate neighbours stay required, even off camera. Script-spawned things are always
world-owned. Crossing the finite manifest's edge has no ground guarantee. Ground geometry
must cover the cell and bodies must fit the loaded margin; choose radii for their speed.

`cell.enter` and `cell.leave` are ordinary events with the string `"X,Z"` as `value`, no
entity, visible to scripts in that step. Enter means all rows exist; leave means they have
been saved and removed. Use `find` again after re-entry: old entity handles are dead.
`stream.loaded(x,z)` queries residency; `stream.hold(x,z,on?)` keeps/releases a cell.
C#: `Scene.Loaded`, `Scene.Hold`, and `Events.Count`/`Events.At` read the same events.
Holds, ownership and deltas are in world state: replay, snapshots and moments preserve
them. `scene.load` resets them with the world. `stream.read` reports that state; the
`stream` profiler span times the boundary, `stream.cells` and `stream.entered` count work.

Errors: E0576 invalid grid/cell content (fix the named file); E0577 absent/unplaced
follower or nonfinite/out-of-range position (keep followers placed inside the grid);
E0578 a name collision at entry (use unique spawned names); E0579 holding an undeclared
cell (add it to the manifest). Ordinary scene/type/file errors retain their existing codes.
