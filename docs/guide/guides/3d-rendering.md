# 3D rendering

Make a 3D game look the way you want: models and shapes, materials, lights and shadows,
the sky, fog, open land, baked and live light, reflections, ambient occlusion, bloom,
smooth and steady edges and effects. This page is the tour,
with one scene you can copy; every field is in the reference ([3d](../../reference/3d.md)
and [render](../../reference/render.md)).

::: assumes
A game made with `frost new` ([Your first game](../start/first-game.md)) and [things and components](../concepts/things.md).
:::

![Caravan at dawn: the sun low behind a mountain, long shadows over cracked earth. A Sky with shadows (its script moves Sky.time through one day), ambient occlusion, and a float frame graph: bloom, then the aces tone map and a grade effect](../../media/render/caravan-dawn.webp)

That is [Caravan](../showcase.md#caravan), an open world made on the engine, and every picture on
this page is the engine's own frame: no paint-over, no other renderer. Each section below
says which settings made its picture.

@@demo:sky@@

The scene to copy is smaller: the lit-room sample,
which `frost test` holds to the same checksum and this picture every run.

![The lit-room sample at step 120](../../examples/lit-room/shots/dusk.png)

Its project file:

::: include examples/lit-room/game.toml

## A 3D game

`space = "3d"` in the project file makes the game 3D. Its `Transform` then has:

| Part | Is |
| --- | --- |
| A place | `x`, `y`, `z` in metres, y up |
| A turn | A quaternion, or `turn = { x, y, z }` in degrees in a scene |
| A scale | `sx`, `sy`, `sz` |

- A `Camera` looks along its own -z; the lowest thing with one sees.
- `Shake = { most = 2 }` beside it shakes the picture when a script adds to `trauma` (0 to
  1) on a hit: the camera turns up to `most` degrees times trauma squared, settling by
  `recover` a second. Only the picture turns; the camera's `Transform`, what follows it and
  what reads it do not, and a replay shakes the same way. A degree or two reads as a heavy
  blow; more is rarely kind.
- With no `[render]` table the frame is the sky, then the meshes, then the 2D layers over
  them (the interface, text). The sky is worked out only where nothing hides it.

## Meshes and shapes

| Write | Draws |
| --- | --- |
| `Mesh = { file = "art/hero.glb" }` | A glTF model (`.glb` or `.gltf`), cooked once into the engine's own format and kept in a cache |
| `Mesh = { file = "art/lantern.shape.toml" }` | A [model written as text](models-as-text.md): named solids, joined, cut and painted |
| `Mesh = { file = "box" }` | One of the engine's shapes with no file: `box`, `sphere`, `plane`, `capsule`, `cylinder`, each a metre across, so the thing's scale sizes it |

A model only a script names goes in the project's `models`.

## Materials

A model's own glTF material is used as written: base colour, metal and roughness, normal,
occlusion and glow pictures, alpha masks and blending. A thing can change its look like
any value:

| Field | Values | Does |
| --- | --- | --- |
| `Mesh.roughness`, `Mesh.metallic` | 0 to 1; below 0, the model's | How rough, how metal |
| `Mesh.blend` | `"blend"`, `"add"`, `"premultiplied"`, `"opaque"` | How it covers what is behind it; `"add"` adds its light, for a beam or a flame |
| `Tint` | a colour | Multiplies the colour of a thing and what is under it |
| `Opacity` | 0 to 1 | Fades it |
| `Emission = { color, strength }` | a colour, a number | A thing's own light, regardless of lighting; above 1 it saturates and, with bloom, glows |

### Your own materials

For a look no glTF material gives, `[render.materials]` declares up to eight of your own:

- Each is one WGSL function for the vertex, the fragment, or both.
- A `Material` component gives a thing its sixteen numbers: `p0` to `p7` handed to the
  functions, `p8` to `p15` read by `more()`.
- A material can name two pictures of its own, read as `picture_0` and `picture_1`.
- It can read a model's second uvs as `uv2`, for a picture laid once over a whole model
  whose first uvs tile.
- Its clock, `clock()`, is the seconds of the step drawn, never the wall's: a frame put
  back, a seek and a replay draw the same picture.

> **Limit.** A browser with WebGL 2 has room for no more than two pictures beside the
> engine's own: pack more into one picture's channels.

A sea that scrolls its own foam by the clock and is lit by a shore picture through its
second uvs. The project file names the material:

```toml
[render]
materials = { sea = { fragment = "sea.wgsl", pictures = ["art/water.png", "art/shore.png"] } }
```

And `sea.wgsl` is its fragment function:

```wgsl
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let drift = vec2<f32>(more()[0].x, more()[0].y) * clock();
    let foam = textureSample(picture_0, picture_sampler, uv + drift).r;
    let shore = textureSample(picture_1, picture_sampler, uv2).r;
    return vec4<f32>(mix(color.rgb, vec3<f32>(0.9), foam) * shore, color.a);
}
```

## Lights

`Light = { kind = ..., color, energy }`:

| `kind` | Lights |
| --- | --- |
| `"ambient"` | Everything, evenly |
| `"sun"` | Along its own -z, from infinitely far |
| `"point"` | From its place, fading to nothing at `range` |
| `"spot"` | A cone along its own -z: whole within `inner` degrees, nothing past `outer` |

- Each frame lights every point and spot that reaches the view, up to 144 (`[render] lights`
  caps it, a tier too), the most light first. Past the 16 strongest each pixel adds only the
  lights whose reach meets its part of the view, so a street of lamps costs a pixel the few
  near it. Of the 16 strongest, two points and two spots at most cast [shadows](#shadows). With
more than the cap, the last ones lit dim
  toward the best left out, so none pops in or out.
- A point or spot with `night = true` shines only once the Sky's sun is down, smoothly
  over dusk.

![Caravan at dusk: the Pass-Keeper, a stone golem, against the guard by a campfire in a cave. A point light at the fire, warm (0xff7a34) with night = true, over the Sky's dusk](../../media/render/caravan-keeper.webp)

## Shadows

Shadows are off by default and cost nothing until asked for.

| Who | With `shadows = true` casts |
| --- | --- |
| A sun, or a `Sky` | A 2048-pixel shadow map of the ball `range` (the Sky's `reach`) metres round a point that far ahead of the camera, soft over one map pixel |
| One spot | A 1024-pixel map of its cone; it can also project a picture (`cookie = "art/mask.png"`) |
| Other points and spots | Into a shared shadow atlas: two points and one spot at most, the ones that give the view the most light |

### Cascades

A big outdoor scene splits the sun's map into cascades: `cascades = 4` on the sun (or the
Sky) draws four maps of 1024 pixels, each reaching three times as far as the one before,
out to the same `2 × reach` ahead (no further than the camera's `far`).

| `cascades` | Draws |
| --- | --- |
| 1 (the default) | The one map |
| 2, 3 or 4 | That many maps of 1024 pixels |

- The nearest is a few metres deep, so a fence's slats cast slats; the last is the whole
  distance, so a tree 200 metres off still has its shadow.
- A point takes its shadow from the nearest cascade that holds it and fades into the next
  over that one's outer tenth, so no line shows where one ends. Past the last the
  shadows fade out.
- Each cascade's size is the same whichever way the camera turns and its middle stands on
  a whole pixel, so a shadow's edge does not crawl or shimmer as the camera moves.
- It costs a few more draws (a thing is drawn into each cascade it is in) and more looks
  into the map a pixel: nine texels in each of the two cascades a point reads, each read
  at its middle and mixed by the shader itself, so Chrome draws the same shadows as the
  desktop.

A sky whose sun casts shadows in four cascades:

```toml
[sky]
Sky = { time = 16, shadows = true, reach = 150, cascades = 4 }
```

![Caravan's town gate at late morning: blue domes, stalls and townspeople, every shadow from the Sky's sun. Sky = { shadows = true, reach = 80, haze = 300, haze_far = 42000 } with ambient occlusion](../../media/render/caravan-gate.webp)

## The sky

`Sky = { time = 15.5 }` is a day: the hour sets the sun's direction, colour and strength,
the sky's colours and the ambient light, with no picture.

| Hour | The sun |
| --- | --- |
| 6 | Rises along +x |
| 12 | Stands 50 degrees up towards -z |
| 18 | Sets along -x |
| night | A dim moon shines from the other side |

`turn` turns that path about y. `time` is a field like any other, so the sample's script
moves it, and a recording, a seek and a checksum all see it:

::: include examples/lit-room/dusk.luau
::: include examples/lit-room-cs/dusk.cs

- `haze` and `haze_far` fade meshes and ground into the horizon's colour between two
  distances, melting the world's edge into the sky.
- `fog` and `fog_height` fill the low ground with that colour too: `Sky = { haze = 60,
  fog = 0.01, fog_height = 30 }` is fog thick at the ground and thinning by e every 30
  metres up (a seventh of it at 60), and none nearer than 60 metres, so the hero stays
  sharp and a valley floor and the far plain soften more than the ridges over them: from
  60 metres up, a ridge 300 metres off keeps 72% of its colour, one 1,000 off 28%. It works the same under the physical sky, in its air.
- Metal mirrors the sky above it, blurred by its roughness; with `[render] ssr` and
  [reflection probes](#reflection-probes) it reflects the things round it too, and a flat
  floor can mirror them (`[render] mirror`).
- Without a Sky, `Fog = { color, density }` fades lit meshes towards a colour instead.

![Embers, a template: a ruined arena under a green aurora at blue hour. Sky = { picture = "art/sky.png", time = 19.3 } paints the aurora, and a spot light standing for the moon casts the arena's shadows](../../media/render/embers-aurora.webp)

Three more kinds of sky:

| Key | Values | Gives |
| --- | --- | --- |
| `model` | `"physical"` | A sky worked out from a real atmosphere: the sun's and the sky's colours from the air itself ([details](#a-physical-sky)) |
| `look` | `clear`, `desert`, `alpine`, `overcast`, `storm` | A named physical sky |
| `picture` | an equirectangular PNG | A sky of your own |

A Sky with none of the three keeps its painted day, its picture and its checksums.

### A physical sky

It has twilight, stars, a moon with phases, two sheets of cloud with their shadows, and
light and reflections from that same sky, on every backend:

```toml
Sky = { model = "physical", look = "desert", time = 17.75 }
```

### The shade of a mountain

`shadows = true` holds `reach` metres round the eye. Past that a valley is lit however high the
mountain between it and the sun, until you write `land_shadow`:

```toml
Sky = { look = "clear", time = 17, shadows = true, reach = 60, land_shadow = true }
```

- Every `Ground` of the world counts, all of them as one land, so tiles shade each other. One that
  is turned is left out.
- The land is read at 180 places a side: a ridge shades, a wall or a ledge does not. What stands
  a place or two from a slope is left to the shadow map and to which way the slope faces.
- The shade moves with the sun and goes over softly.

### An overcast day

`look = "overcast"` is a low grey sky with no sun in it, `look = "storm"` a heavier one:

```toml
Sky = { look = "overcast", clouds = "soft", time = 16 }
```

- The sky is grey, brightest overhead and half as bright at the horizon. No sun, moon or star
  is left and nothing casts a shadow by them: things stand in the sky's light alone, and are
  lit from below only by what the ground gives back (`albedo`).
- `cloud_density` says how dark the day is: at 0.5 (`overcast`) a little over half of a clear
  day's light comes through, at 1.5 (`storm`) three tenths. `clouds = "soft"` gives the grey
  soft bodies to look at; the plain form is drawn thin on it.
- The horizon, the haze, the `fog` and the light on things are one grey, so land fades into the
  sky with no seam. It is the sky for a landscape in mist, and towards evening, `time` 17 to 18,
  for a cold street with one warm window in it.
- `cloud_coverage` closes the clouds: 2 in both looks, and at 1 the sun still shines through. A
  script may close them by and by: the light follows within a few seconds, as it follows the
  sun. A step of more than a quarter at once, a cut, is lit at once, in one longer frame.

## Lamps in fog

A lamp lights surfaces. With `fog` it lights the fog round it too, the Sky's (`Sky.fog`) or a
`Fog`'s: a glow round a street lamp, a beam under a spot.

```toml
[sky]
Sky = { look = "overcast", cloud_coverage = 2, clouds = "soft", time = 18, fog = 0.036, fog_height = 3.6 }

[lamp]
Transform = { x = 4, y = 3.2, z = -8 }
Light = { kind = "point", color = 0xffb066, energy = 1.2, range = 7, fog = 0.6 }
```

- `fog = 1` is as much light as fog that thick really sends on to the eye, so thicker fog
  glows more by itself; 2 or 3 shows a lamp in a thin mist, less than 1 keeps a glow close in
  a thick one. Left out it is 0: give it to the lamps that carry the picture, not to every
  small light.
- The glow is strongest at the lamp and thins by the square of the distance, as light in real
  fog does, to nothing at the lamp's `range`. A lamp with a longer `range` is a larger lamp,
  and glows wider.
- It is worked out along each pixel's ray, not in steps, so it has no noise and nothing to
  settle: the first picture is the last, the same in a still, a film and a browser. It is
  there before surfaces, see-through things, specks and the sky. The fog between the eye and
  the lamp dims it, and bloom, the tone curve and `taa` take it as light.
- The lamps past the 16 strongest light the fog too. A pixel pays for the lamps whose glow is
  before its surface, so many small ones cost less than a few that overlap everywhere.
- `frost check` says of a lamp that asks where there is no fog (`W0467`), and `frame.at` gives
  each lamp's share of a pixel, `fog_light`.

> **Limit.** The glow ends at the surface the eye sees and at no other wall: a lamp in a hut
> lights the fog outside its walls. Keep its `range` to the room, or leave its `fog` out. A
> spot's `cookie` is not in its beam.

**Cost.** Nothing for a game whose lamps leave `fog` out. Else it grows with the lamps whose
range a pixel looks through: 40 lamps of range 5 before and behind a bed of reeds took the
graphics card from 3.9 to 5.6 ms a frame at 1920x1080 on an Apple M4 Max, and 40 spots from
3.8 to 5.7 (`frost bench --draw`, median of three).

## Ground

`Ground = { file = "art/hill.ground.toml" }` is a height field from a grey PNG: drawn in
tiles of 64 by 64 cells, each with only as much detail as its distance needs, in one
colour, in up to four pictures blended by slope and height, or painted (below). `ground.at(x, z)` gives the
height, the slope and each picture's weight under a point, and `Collider = { shape =
"ground" }` makes the physics walk on it.

Open land is the same ground, painted: `layers` in its file (at most 16) draws it in
pictures by slope, by height or by a mask, with normals of their own and cliffs read from
three sides, and a ground may be 4096 samples a side. `Scatter = { file =
"art/meadow.scatter.toml" }` places rocks, bushes and trees over it from a table, `Grass`
grows blades on a layer near the eye, one `Wind` bends the grass and sways what is
scattered, and `Sky = { fog, fog_height }` lays fog over the ground. All of it is drawing
alone, so no recorded run's checksum moves. [The ground's reference](../../reference/ground.md)
has every key.

## Ambient occlusion

`[render] ao = { radius = 1, strength = 1 }` darkens the ambient light and the sky's
reflection where surfaces close a point in: corners, a crate on a floor. Sun, lamps,
shadows and emission are untouched. Its sample pattern is fixed, so it never shimmers and
every run draws one picture. It is screen-space: what is hidden or off screen shades
nothing.

## Baked light

Light that bounces: a lamp's glow on the wall beside it, a red wall tinting the floor, a
room lit only by a glowing panel, the corner a window does not see left dark.
`[render.baked]` works it out once, from the meshes that stand still, into a grid of
probes that the lit pass reads in place of the light that is everywhere. Things that move
are lit by the grid as they go. With `live` the grid is kept up as the game plays
([Live light](#live-light)); with `reflections` the bake also gives smooth surfaces what
they reflect ([Reflection probes](#reflection-probes)).

1. Add the table to the project file:

   ```toml
   [render]
   baked = { spacing = 0.5, moving = ["ball"] }
   ```

2. Run the game. The first load bakes and says how long it took (`baked the light of
   scene.toml in 0.3 s: 2592 probes`). The grid is kept in the cook's cache under a key
   of everything the bake read (the triangles, surfaces, lights, sky and settings, and the
   bake's own code), so the next load takes it from there and an unchanged scene bakes
   nothing. The same scene bakes to the same bytes on any number of threads.
3. Export as always: `frost export` bakes every scene and writes each grid beside its
   scene (`scene.toml.baked`), and the player reads it, on the desktop and in both browser
   builds. A scene a script loads is lit by its own bake. `frost cook` bakes every
   scene into the cache ahead of time.

What a probe holds: the light the scene gives it (the sun's, every point and spot light's
and the sky's light given back by what stands still, and the glow of emissive materials,
`emissiveFactor` times `KHR_materials_emissive_strength`, and of `Emission`, which light
what they face), and how much of the light that is everywhere and the Sky's it sees past
what stands round it. The lit pass draws the Sky's light and the light that is everywhere
as it always does, times that share (the sky's reflections too), and adds the scene's: so
a surface in the open is lit as with no bake, one in a narrow street or under an awning sees less of the sky and more of
what the street gives back. The sun, the lamps and their shadows are drawn each frame as
before. `[render] ao` still darkens it. Past the grid's box the light is as with no bake.

| Setting | Default | What it does |
| --- | --- | --- |
| `spacing` | `1` | Metres between probes, 0.05 to 100. Half a metre suits a room |
| `rays` | `256` | Rays from each probe, 16 to 4096. More smooth out a grid's blotches; the bake takes as much longer |
| `glows` | `256` | Points drawn on the glowing surfaces from each probe, 16 to 16384, each probe its own, chosen by how much light each glowing part could give that probe (its light over its distance squared, as it faces it: a light tree), so a small bright glow beside a probe is not lost beside a great dim one far off. A scene lit by many small glowing parts needs more; each costs a shadow ray |
| `bounces` | `3` | How many times light bounces, 1 to 8 |
| `from`, `to` | round the still meshes | The box the probes fill, `[x, y, z]` each: where the camera goes, in a large scene |
| `boxes` | `[]` | Up to three denser grids where the camera goes, `{ from, to, spacing }` each: close up where it matters, coarse elsewhere. A surface near a box's edge mixes the two over one spacing of the whole grid |
| `moving` | `[]` | Things that move, by name, with what is under them: left out of the bake. Posed models and bodies the physics moves are left out by themselves |
| `reflections` | none | Up to eight reflection probes, `{ at, from, to }` each, or `"auto"` ([below](#reflection-probes)) |
| `live` | none | `{ probes = 64, rays = 128 }`: the grid kept up as the game plays ([below](#live-light)) |

`frame.at` names the grid's share of a pixel as `baked`. A grid of more than 256 probes
along x or z, or 64 up y, is refused (`E0484`), and with `visibility` one of more than about
50 by 50 along x and z: give a larger `spacing` or a smaller box.
`fixtures/bounce` is a room lit this way, and `flat.toml` beside it the same room without.

### Open land

In a world with a `Ground` or a `Scatter`, write no box:

```toml
[render]
baked = { spacing = 1.5, moving = ["hero"] }
```

Nothing is baked before play then. The light is worked out round the eye as it goes, in four
grids one within the other, each four times as wide as the last: `spacing` is the finest's, and
the widest reaches a kilometre and a half from the eye at 1.5. A red roof tints the grass by it,
a wood is dark inside with green light under its leaves, and a house keeps its own dark. Trees
count as leaves over the ground, other models as a few triangles; what is under 0.75 m gives light
back as the ground does. The first seconds after a load it is still finding out. Of a world laid
in several grounds it sees the largest alone.
`visibility` and `reflections` want a box, and with one the light stands still.
`live = { probes = 128, rays = 64 }` is how much is traced a step.

### Reflection probes

`reflections = [{ at = [0, 1.5, 0], from = [-4, 0, -4], to = [4, 3, 4] }]` bakes, with the
light, what is seen from `at` in every way, sharp and at three levels rougher. A smooth
surface inside the box `from`/`to` reads it along its reflection as though the probe's
picture lay on the box's walls (box projection), so a polished floor shows the walls of
the room where they are, not where the probe stands. Boxes may overlap: the smallest is
read first and the larger fill what it leaves, each fading over the last fifth of its
shortest side (a metre at most). With `[render] ssr` a surface shows the probes where the
screen has no answer (off its edge, behind something); without it, in place of the sky's
reflection. `reflections = "auto"` places them for you: one for each of `boxes`, then the
grid in cells of at most 8 metres. Up to eight; the project file is refused, with the
line, for more or for an `at` outside its box.

They live in the grid's own texture, so they cost no picture slot, and WebGPU, WebGL2 and
the desktop read the same texels the same way: one picture everywhere. Each is 64 texels
a side, folded onto a square (octahedral), four levels: about 0.2 MB each in half floats.

### Live light

`live = { probes = 64, rays = 128 }` keeps the grid up as the game plays: each step the
next `probes` of the grid are traced again, by the bake's own tracer, with the lamps, sun
and sky of the frame and the things `moving` names where they stand, and each moves half
way to what it found; a reflection probe is traced again four rows a step. A lamp carried
across a room moves its bounced light after it; a door that opens lets the light of the
yard into the room over a few rounds; a sun that turns lights the street it now sees.
Light bounces once more each round, so a grid kept long enough is a bake of many bounces.

> **Note.** Keep the mesh of a bulb clear of the lamp's own place. For now a mesh round
> the lamp shuts its light in as the probes are traced again, and the walls give none of
> it back. Put the lamp just outside the bulb.

The probes go round in a fixed scattered order and every ray is the bake's own, so there
is no noise and two runs draw the same frames; `taa` hides the steps between rounds. A frame
drawn after a seek or a long stretch undrawn traces what it missed, up to six rounds, in one
go. A picture that is read back (a shot, a capture, `frost run --shot`) starts from the bake
and goes 32 times round every probe for the world as it is, the light it settles to, so
it is the same picture however the game came to that step. It takes a few tenths of a
second on the card and over a second on the processor. What the world is, the checksum,
never depends on it. A frame drawn with no `live` is lit by the bake as before.

Where the device has compute (the desktop, and WebGPU in a browser) the probes are traced
on the card (`relight.wgsl`): the bake's trees go to the card once, the things that move go
as their own shapes and where they stand each frame, and the grid is kept on the card and
written into its texture in place, with the same order, the same half-way step and the same
filling of closed probes. On WebGL2, which has no compute, the processor traces them, on a
quarter of its threads (one on the web). A test holds the two to the same grid. Measured on
an M4 Max on `fixtures/relight` at 1080p (release build, load about 5; medians):

| probes a step | card: card time | card: processor time | processor path: processor time |
| --- | --- | --- | --- |
| 64 | 0.35 ms | 0.21 ms | 0.78 ms |
| 128 | 0.35 ms | 0.21 ms | 1.15 ms |
| 256 | 0.37 ms | 0.20 ms | 1.86 ms |
| 1,024 | 0.68 ms | 0.21 ms | |

On the card a step costs much the same up to a few hundred probes, so a game can trace
more of them a step and follow a change sooner. The processor's part on the card path is
the reflection probes' rows, which are still traced there. A round is every open probe once
(about 1,340 in that room: 42, 21 and 11 steps a round at 64, 128 and 256 a step, 2 at
1,024). After a lamp jumps across a room a tenth of the way is left after six rounds and a
twentieth after eight, on either path (measured in the tests' room, `bake/live.rs`): in
that room at 128 a step, 126 frames, two seconds at 60 a second; at 1,024 a step, 12.

`render.reflections` traces every reflection probe again, whole, in the next frame drawn,
for an agent or a tool that changed the scene and wants every probe up to date at once
rather than a few rows a step.

### Visibility: no light through thin walls

A point is lit by the eight probes round it, and a probe on the other side of a wall
thinner than the spacing counts as much as one on its own side: light leaks through. In
the tests' room (`bake/live.rs`, probes 1 m apart, a lamp on one side of a wall), the far
side of the wall is given this much of the near side's light:

| wall | without | `visibility = true` |
| --- | --- | --- |
| 5 cm | 0.89 | 0.003 |
| 20 cm | 0.23 | 0.002 |
| 50 cm | 0.002 | 0.000 |

`visibility = true` in `[render.baked]` has each probe keep the face it sees each way: of
nine rays through each part of an 8 by 8 octahedral map, the flat face most of them meet, and
the share that go on past its edge, traced once of the still meshes when the bake is made. A
point then weighs each of the eight probes by whether it lies past those faces (read a
quarter spacing off the surface) and by whether the probe stands in front of it, then by how
near it is, and the weights are made to sum to one: the visibility of Majercik and others'
irradiance fields (DDGI, 2019), which keep how far a probe sees each way and how much that
varies. A wall seen at a slant is at many distances at once, more of them than it is thick,
so those two numbers let its light out along its foot; a face says exactly which points are
behind it. A probe inside a wall sees nothing and counts for nothing, so
a closed room is not lit through its walls by the probes outside it either (its light that is
everywhere comes in by its doors and windows alone). One mechanism in the lit pass, in the
processor's twin and in live light's tracers on the card and on the processor, so a frame is
the same on the desktop, in WebGPU and WebGL2; `fixtures/relight/wall.toml` is its game (a
5 cm wall with an opening, the lamp on one side: its light comes through the opening, not the
wall), and a test holds the device's pixels to the twin's.

It costs 512 bytes a probe in the shipped grid: a house of 12 by 6 by 10 metres is 1,792
probes at a `spacing` of 0.75, so 0.9 MB more in what ships, and 5,760 at 0.5, 2.9 MB. It is
800 bytes a probe in the texture (each probe's map a tile of 10 by 10 texels, its edges the
texels across the fold, so the four round a way stand side by side; a probe is 40 bytes of
the texture without) and 1,024 in live light's scene on the card. The lit pass reads the
eight probes one by one where it filtered them in five reads.
Measured on `fixtures/relight` at 1920 by 1080 (a release build, `frost bench --draw`, 240
steps, medians, an Apple M4 Max at a load of 26 to 30, so take them as a rough guide; the
processor path is native forced to WebGL2's with the tests' `FROST_LIVE_ON_PROCESSOR=1`):

| ms a frame | without | `visibility = true` |
| --- | --- | --- |
| lit pass, on the card | 0.78 | 1.33 |
| live light, on the card | 0.36 | 0.37 |
| live light's processor time, card path | 0.24 | 0.28 |
| live light, on the processor | 1.34 | 1.74 |
| whole frame, card path | 2.3 | 2.9 |

Off unless a game asks: a game baked before keeps its look and its bytes.

::: limit
What it does not do yet: without `live` a light that moves, or a sun that turns, keeps its
bounce where it was baked (bake again for another time of day); live light is traced on
the processor in WebGL2, so a grid of tens of thousands of probes takes many rounds to
follow a change there; without `visibility` a wall thinner than half the spacing may let
light leak through to the other side, and with it what a probe sees is of the still meshes,
so a door that moves does not change it; see-through surfaces (but for glowing glass), posed models and
grounds neither block nor bounce light; a picture is read at each triangle's corners and
middle, so fine detail inside a triangle is lost.
A glowing surface lights the room at its own strength (`KHR_materials_emissive_strength`):
lamp glass made for looks, at a strength of a few, lights little round it at an evening's
exposure; give a lamp the strength of a lamp.
:::
## A flat mirror

`[render] mirror = { y = 0, materials = ["floor"] }` makes the parts painted with the
models' material `floor` a mirror in the plane at height `y`: a polished floor, still
water, ice. The world is drawn once more from the eye mirrored in that plane, into a
target half the frame's size (`size = "frame"` for the whole), with what is under the plane
cut away, and the floor adds what it shows to its light by its colour, metal and
roughness, in place of the sky's reflection. It costs the meshes a second time at the
mirror's size; a game with no `mirror` draws nothing more. `fixtures/mirror` is its game.

## Bloom, float light and tone mapping

`[render] bloom = { threshold = 0.85, strength = 1.5 }` spreads what is brighter than the
threshold into a soft glow. For light above 1 kept through the frame, draw the sky and
meshes into a float (`rgba16f`) target and read it with the `aces` effect, which tone
maps it: the [render reference](../../reference/render.md) shows the passes.

![Embers, a template: its embers glowing over the arena floor. The sky and meshes drawn into an rgba16f target, bright, one blur at a quarter of the frame's size and an add for the bloom, then the aces tone map; the interface is drawn last, over it all](../../media/render/embers-bloom.webp)

## Smooth edges

`[render] msaa = 4` takes four samples a pixel on the sky and meshes, with alpha to
coverage on masked materials. `cull = true` and `samplers = true` follow a glTF's
double-sided flags and its texture filters; both are off by default so older games draw
as they did.

## Steady edges: temporal anti-aliasing

`[render] taa = {}` stops small lights, railings and lines thinner than a pixel
flickering as the camera moves. Each frame is drawn a part of a pixel aside of the last
(eight places, round and round), and the `taa` pass mixes it into what it kept from the
frames before, found again where each pixel's surface was. A still
view settles near the average of its eight places, not exactly on it: each frame adds a
thirty-second of itself, so older frames weigh less, bright pixels are tamed before they
are mixed, and what was kept is held to the colours round the pixel now. Measured, its
flicker is close to an offline film's eight pictures a frame (see [status](../status.md)). `strength` (0 to 1, 1 by default) is how much of the frames before stays.

It follows the camera, what a material's `vertex` moves by the clock (a flag, leaves in
the wind) and whatever moves by itself: a thing a script moves, a walker bent by its joints,
a plume that swings, an instanced row, fur with the skin it grows from. The pass that draws
how far ahead each surface is also writes where it was the frame before. A thing that just
came, and what one uncovers as it moves on, has nothing to follow and shows the new frame at
once, so nothing leaves a ghost. You declare none of it. A thing that jumps (a teleport) is
followed too, and what is kept there is held to its colours now. Light that changes (a lamp carried
round a room, a light put out) is followed the same way: what it lit is held to the
colours round it now, and nothing of the old light stays (`fixtures/relight/smear.toml`
is a room with a lamp that circles it). Where mist, falling water or another
see-through thing covers a pixel, more of the new frame goes in, since what it shows
moves by itself. It shares ambient occlusion's distance
pass, or draws one of its own when the game has no `ao`. With your own passes it is added the same way,
after your first pass that draws meshes; you do not place it by hand. Its passes
are effects, which every backend runs, WebGL2 too. `stress/street/taa.toml` is the street of the
stress scenes with it, and [status](../status.md) has what it costs and what it steadies.

A picture that is read back (a shot, a capture, `frost run --shot`, a player's
`--picture-at`) is a still: it keeps nothing of the frames drawn before it, so it is the
frame `taa` starts from, in the first of its places, and a shot is the same picture
whether the game was played to its step, put back to it, or drawn on the way or not.
Only a window's frames follow each other: the steady edges, and the reflections on the
screen below, are in what a window shows and not in a shot.

## The camera's lens

A lens has one distance in focus, and what is nearer or farther is blurred. It says what to look
at: a face before a street, a ship before its harbour.

```toml
[eye]
Transform = { y = 1.4, z = 4 }
Camera = { fov = 40, focus_on = "hero", blur = 0.01 }
```

- `blur` is how wide something very far is spread, as a share of the picture's height, so the
  picture looks the same at every size: 0.005 is a hint, 0.01 a portrait, 0.03 a toy town. 0.06
  is the most. 0, the default, is no lens.
- `focus` is the distance in focus, in metres ahead of the camera. `focus_on` names a thing to
  be in focus instead, found where it is drawn in each frame, so it is never a step late.
- What is half as far as the focus is as blurred as what is very far; what is nearer still, more.
- To change the subject, write `focus_on` in the step that changes the picture:
  `set(eye, "Camera", "focus_on", "door")`. To pull the focus slowly, leave `focus_on` empty and
  write `focus` a little farther each step; it is drawn smoothly between steps.
- What is in focus is as it was drawn, to its edge: no light of it lies on what is behind, and
  single hairs stay, steadied by `taa` where the game has it.

`frost check` says of a `blur` with nothing in focus (`W0468`).

> **Limit.** A see-through thing or a speck is blurred as what is behind it, for that is the
> distance the engine has there: a pane before a far street is as blurred as the street. The
> focus of a film's own cameras is not built; one with `game = true` has the game's lens.

**Cost.** Nothing for a game whose cameras have no `blur`. Else 0.4 ms of the graphics card at
1920x1080 on an Apple M4 Max with the subject near and sharp, 0.6 with it near and blurred
(`frost bench --draw`), and the pass that draws how far away each surface is, which `ao`, `taa`
and outlines share.

## Reflections on the screen

`[render] ssr = {}`, beside `taa`, makes smooth surfaces reflect what is on the screen: a
wet road the houses and lanterns, a polished floor what stands on it. Each lit surface
smoother than roughness 0.6 follows its reflection through the picture `taa` kept the
frame before, in even steps across the screen, until it passes behind a surface there,
and shows that surface in place of the sky's reflection, softer as it is rougher. What
the screen does not show (off its edge, behind something, the far side of a thing) it
cannot reflect: there it fades back to the sky's reflection. It draws no pass and keeps
no target of its own. A material with pictures of its own reflects none (its pictures
take the place the reflections are read from). `stress/street/ssr.toml` is the street
after rain with it. With baked [reflection probes](#reflection-probes) what the screen
cannot show is read from them instead of the sky.

## Your own frame graph and effects

`[render]` can name targets and passes:

| Kind | Names |
| --- | --- |
| What draws where | `layers`, `meshes`, `sky` |
| Effects that read targets | `copy`, `bright`, `blur`, `add`, `aces`, `panini` |
| Your own effects | Up to eight WGSL files with one function, `effect(at, size, threshold, strength)`, that returns a pixel's colour |
| How far away a surface is | `read = ["scene", "distance"]`: the engine gives the effect the distances, and `ahead_at(under_two(at))` is the metres to the surface at a pixel. For mist or a scan line, with no second drawing of the meshes to get them |

- A `Pass` component sets a pass's numbers from a script each frame.
- `render.passes` over the protocol lists the graph that is running.

## Explain a pixel

`frame.at` over the protocol says what is drawn at a pixel and how it is lit: the
triangle of which mesh and material, then one line a light with its share and why.
Asked of the lit-room sample at step 120, at a pixel of its floor:

```json
{"name": "floor", "mesh": "box", "material": "shape", "distance": 11.324,
 "light": [
  {"kind": "sky",   "name": "sky",        "share": 0.586, "why": "the sky's light, everywhere"},
  {"kind": "sun",   "name": "sky",        "share": 0.0,   "why": "the sky's sun: in shadow"},
  {"kind": "point", "name": "lamp_left",  "share": 0.414, "why": "3.123 away, 0.141 of its light left there"},
  {"kind": "point", "name": "lamp_right", "share": 0.0,   "why": "out of its reach: 7.811 away, it reaches 4.5"},
  {"kind": "haze",  "name": "sky",        "share": 0.0,   "why": "11.324 away, nearer than the haze begins (15)"}],
 "unread": ["ambient occlusion (`[render] ao`) is not read; ..."]}
```

It needs no graphics device and changes nothing. `frost blame GAME.toml --pixel X,Y` asks
the same of a 2D frame from the command line; [debugging](debugging.md) has more.

## Every backend, one picture

Native, WebGPU and WebGL2 draw the same picture to the eye. Measured in Chrome on a Mac:

- In WebGL2 a smoothed edge's pixel may be one level of 255 off: with `Fur` or grown grass
  up to one pixel in a hundred.
- KTX2 pictures: up to 4 pixels in a hundred, by at most 3 levels, in WebGPU too.
- Two surfaces at exactly one depth (a pillar standing exactly on a floor) may tie
  differently, so sink a thing a hundredth of a unit into what it stands on.

> **Limit.** Tested in Chrome. In Safari in Xcode's iPhone simulator, shadows from shadow maps
> come out as plain shade, because WebKit gives a page no comparing sampler on that simulated
> card; an exported app draws them there. A real iPhone, Edge and Firefox were not tried. Model
> pictures over 2048 on a side are halved for the web (`W0455` says which). See
> [status and limits](../status.md) for what 3D does not do yet.

For a whole lit 3D game to start from, [A first-person game, from its
template](../walk/first-person.md) makes Flint: a walled yard under an afternoon sun, with
cascaded shadows, ambient occlusion and a material of its own.
