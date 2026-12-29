# Models as text

A 3D model in Coldwave can be a text file: a list of named solids that are joined, cut and
painted. The engine turns that text into the model a game draws, so you or your coding agent
can write a prop, a creature or a machine without another program.

This is a whole one, `art/lantern.shape.toml`:

::: whole
```toml
detail = 0.004
triangles = 2400

[material]
iron = { color = 0x4a5560, metal = 0.6, rough = 0.45 }
flame = { color = 0xffa040, glow = 2 }

[part]
foot = { cylinder = [0.13, 0.03], at = [0, 0.015, 0], round = 0.01, material = "iron" }
house = { box = [0.18, 0.24, 0.18], at = [0, 0.14, 0], round = 0.01, color = 0xa8452c }
candle = { cylinder = [0.025, 0.07], at = [0, 0.06, 0], color = 0xe8dcc0 }
flame = { sphere = [0.014, 0.03, 0.014], at = [0, 0.125, 0], material = "flame" }
roof = { cone = [0.15, 0.04, 0.07], at = [0, 0.285, 0], round = 0.004, material = "iron" }
cap = { sphere = 0.04, at = [0, 0.335, 0], material = "iron", blend = 0.03 }
ring = { torus = [0.05, 0.008], at = [0, 0.415, 0], turn = [90, 0, 0], material = "iron" }

[part.window]
box = [0.12, 0.17, 0.3]
at = [0, 0.145, 0]
op = "cut"
in = "house"
repeat = { count = 4, around = "y" }
```
:::

![The engine's picture of exactly that text: a red lantern with an iron foot, roof and ring, and a candle burning inside](../../media/shapes/lantern-text.webp)

Sizes are in metres, and y is up. A part can be written on one line, or as a table of its own as
`window` is. To put the lantern in a scene, name the file like any other model:

```toml
[lantern]
Transform = { x = 1, y = 0, z = -2 }
Mesh = { file = "art/lantern.shape.toml" }
```

To look at it without a game, run `frost cook art/lantern.shape.toml --stills lantern.png`. It
prints the parts, the size and the triangles, and writes four views side by side.

## From text to the screen

The engine calls this work *cooking*. These are its steps, each shown on the lantern above.
The engine drew every picture here except two, which are marked as drawings.

::: stages
::: stage
![Eight solids set apart: foot, house, window, candle, flame, roof, cap and ring](../../media/shapes/lantern-parts.webp)

### 1. Read the parts

The text is eight solids, here set apart. The orange one is `window`: it is there to cut, not
to be seen. A wrong line stops the cook, and the message gives the line and the fix.
:::

::: stage
![The lantern in one plain grey, with its windows cut and its cap flowing into the roof](../../media/shapes/lantern-joined.webp)

### 2. Join and cut

The parts become one shape, in the order written. `op = "cut"` takes the window out of the
house, on all four sides. `blend` lets the cap flow into the roof. `round` softens an edge.
:::

::: stage
![Drawing: one corner post of the lantern cut across, on a grid. Dots inside it are blue. An orange outline with one point in each crossed cell keeps three corners sharp and one round](../../media/shapes/lantern-grid.svg)

### 3. Find the surface

*A drawing: one corner post, cut across.* Space is divided into cells of `detail`, 4 mm here.
Where the surface passes through a cell, the cell gets one point, placed so that a sharp edge
stays sharp and a round one stays round.
:::

::: stage
![The lantern with the edges of its triangles drawn over it: many on the ring and the cap, few on the flat walls](../../media/shapes/lantern-triangles.webp)

### 4. Keep the triangles that matter

Flat walls need few triangles, curves need more. With the limit out of the way this text keeps
13,544. `triangles = 2400` thins it to 2,400, taking first what changes the shape least.
:::

::: stage
![The lantern twice: once coloured by the way its surface faces, once in its plain colours with no light on it](../../media/shapes/lantern-corners.webp)

### 5. Direction and paint

Each corner of a triangle gets the way its surface faces (left, shown as a colour) and its
part's colour (right). A hard edge needs a corner for each side, so 1,194 places become 1,462
corners. Metal, roughness and glow are kept by material.
:::

::: stage
![Three lanterns with their triangles drawn, each coarser than the one before](../../media/shapes/lantern-levels.webp)

### 6. Two coarser levels

The same places make two lighter versions, of 1,200 and 600 triangles. The engine draws them
when the lantern is small in the picture; `[lods]` in the project file says how small.
:::

::: stage
![Drawing: the cooked file's 99,536 bytes as bars. Triangles 25,200, places 20,752, colours 23,452, left empty 23,396, directions 5,848, names and materials 888](../../media/shapes/lantern-pack.svg)

### 7. Pack and keep

*A drawing, to scale.* 857 bytes of text become one file of 99,536 bytes, about 30 kB with
gzip. It stays in a cache until the text changes. An export ships this file, not the text, so a
player's machine or browser cooks nothing.
:::

::: stage
![The lantern lit at dusk on wet stony ground, its light on the stones and in the mist, dead trees behind](../../media/shapes/lantern-drawn.webp)

### 8. Draw

From here it is a model like any other, with the game's lights, shadows and fog. The scene
round it, and the light at its flame, are the game's.
:::
:::

**How long it takes.** The lantern cooked in 469 ms, the median of nine cooks that each began
with an empty cache. With `detail = 0.008`, cells twice as wide, it took 85 ms. Read back from
the cache, `frost cook` reports 0 ms. Measured with Coldwave 0.5.4 on an Apple M4 Max that was
busy with other work; `frost cook` prints the time on yours.

## Change one line, see it

Keep `frost dev game.toml` running and make the roof wider:

```toml
roof = { cone = [0.19, 0.04, 0.07], at = [0, 0.285, 0], round = 0.004, material = "iron" }
```

![The lantern before the change, and after it with a wider roof](../../media/shapes/lantern-change.webp)

- **You save.** The engine sees the file, cooks it again and shows the new model. The game waits
  for the cook, then goes on at the same step with everything in it as it was.
- **You make a mistake.** The game keeps the last model that worked and says what is wrong. For
  `in = "hous"`: *the shape names the part "hous" on line 21, and its parts are foot, house,
  candle, flame, roof, cap, ring, window. Write "house".*
- **The model has bones, or a `Collider` is made from it.** Then the game starts again from its
  files, because its world holds the bones and the collider.

## Bones, sockets and clips

A bone is a point the model turns about. A socket is a named place on it, to hang something
from. Four lines at the end of the lantern's file give it one of each:

```toml
[bone.body]
at = [0, 0.46, 0]

[socket.wick]
at = [0, 0.13, 0]
```

A part follows the bone it names with `bone = "body"`. One that names none follows the first
bone, so here everything does. In the scene, one thing turns the bone and another hangs a light
from the socket:

```toml
[swing]
Parent = { of = "lantern" }
Bone = { of = "lantern", joint = "body" }

[light]
Transform = {}
Parent = { of = "lantern", joint = "wick" }
Light = { color = 0xffa850, energy = 2, range = 4 }
```

A script swings it:

```lua
function step(dt)
    state.time = (state.time or 0) + dt
    local angle = 0.35 * math.sin(state.time * 3)
    local swing = find("swing")
    set(swing, "Bone", "qz", math.sin(angle / 2))
    set(swing, "Bone", "qw", math.cos(angle / 2))
end
```

![The lantern at rest, and swung to one side about its ring, its light moving with it](../../media/shapes/lantern-bones.webp)

- **A body that bends.** Where two parts meet with `blend`, their bones share the surface, so a
  leg bends where it joins the body.
- **Clips.** The text holds no animation. A model with bones can take clips from another model:
  put `fox.rig.toml` beside `fox.shape.toml` and name the library in it. The cook fits the clips
  to the model's own bones. The fox in [Made from text](../showcase.md#made-from-text) walks this
  way, by the clips of a dog.

```toml
# art/fox.rig.toml
clips = "dog.gltf"
family = "quadruped"
```

## What it does not do yet

- **No file for other programs.** The cooked model is the engine's own format. There is no `.glb`
  output.
- **No automatic skeleton.** You write each bone and its place. The engine only works out how the
  surface follows them.
- **No clips and no face shapes** in the text.
- **No pictures on the surface.** A part has a colour, metal, roughness and glow. For grain or
  wear, give the thing a [material of the game's own](3d-rendering.md#your-own-materials).
- **No check for loose parts or holes.** The cook refuses a line that is wrong, not a cup whose
  handle does not touch it. Look at the stills.
- **No very thin features.** Keep everything thicker than three times `detail`. A finer `detail`
  takes longer to cook.
- **It is not for portraits or cloth.** Solids suit props, machines and simple creatures. For a
  sculpted face, use a modelling program and bring in a `.glb`.

## Next to other tools

[Bob](https://github.com/bndrwe/bob) and [Sculta](https://github.com/wrong-nebula/sculta) also
make models from text and were built for AI agents.
[Blender](https://www.blender.org) is a complete 3D program and does far more than the other
three.

| | Coldwave's text models | Bob | Sculta | Blender |
| --- | --- | --- | --- | --- |
| Made for | Models inside a Coldwave game | Models, pictures and films made by an agent | Checked parts made by an agent, for games, CAD and 3D printing | All of 3D: modelling, rigging, animation, simulation, rendering, video editing |
| You write or do | A list of named parts, in TOML | A script, one step after another | A script, one step after another | Model by hand; Python scripts can drive it too |
| What comes out | A model in the running game; no file for other programs | `.glb`, `.stl`, `.obj`, `.step`, `.usdz` and more; pictures, GIF, video | `.glb`, `.step`, `.3mf`, `.stl`, `.svg` and more; a preview picture | `.blend`, `.glb` and other formats; pictures and films |
| Bones and animation | Bones and sockets you write; clips from another model | Skeletons, automatic skinning, ready-made motions, named clips in the `.glb` * | None in its files; its makers have a separate tool, BoneDry | Rigging and animation in full |
| Checks the shape | No; it refuses a wrong line | Holes, gaps, loose pieces, size, volume * | Gaps, broken edges, size, volume * | Not compared |
| Needs a person at a screen | No | No | No | Usually; it also runs without a window, from a script |
| Licence | [Free for any game](../../../LICENSE), source available | MIT | MIT since 28 December 2026, GPL before | GPL 3 |
| Take it when | The model is for a Coldwave game and should change while the game runs | You want files, finished pictures or a moving character from an agent | You want exact parts for CAD or printing, or files for several programs | You want sculpting, faces, cloth, painted surfaces, or full control by hand |

A star (\*) marks what only the project itself says. We ran none of the three. Our sources, read on
29 December 2026, are the README files of [Bob](https://github.com/bndrwe/bob#readme),
[Sculta](https://github.com/wrong-nebula/sculta#readme),
[Blender](https://github.com/blender/blender#readme) and
[Blender's glTF exporter](https://github.com/KhronosGroup/glTF-Blender-IO#readme), and Sculta's
[format reference](https://github.com/wrong-nebula/sculta/blob/main/docs/reference/language-and-formats.md).
How Blender runs without a window is in
[its manual](https://docs.blender.org/manual/en/latest/advanced/command_line/arguments.html).

You do not have to choose. All three write `.glb`, the format Coldwave reads models from, and a
model from Blender brings its materials, bones and clips. We have not tried a file from Bob or
Sculta. One game can use text models for its props and Blender's for its hero.

## Go on

- Every solid, key and limit: [the shapes reference](../../reference/shapes.md), offline with
  `frost reference shapes`.
- For an agent: [start here](../../agents/index.md), then the shapes reference. The loop is to
  write the text, cook it with `--stills`, look, and change a line.
- Clips, blends and rig files: [the animation reference](../../reference/animation.md).
