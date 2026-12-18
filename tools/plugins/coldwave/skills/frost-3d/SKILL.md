---
name: frost-3d
description: Use when building a 3D scene, placing meshes, adding a point light or sun, setting sky, ground or a following camera.
---

# 3d

Use when building a 3D scene, placing meshes, adding a point light or sun, setting sky, ground or a following camera.

| In a script | Does |
| --- | --- |
| `screen.project(camera, x, y, z)` | World point to pointer x/y (-1 to 1, y down) and signed forward depth; positive is in front. Unclipped; the camera plane is refused (E0575) |
| `screen.ray(camera, x, y)` | Pointer coordinates to world origin x/y/z and unit direction dx/dy/dz, starting at the camera. Both calls use the live 3D Camera, its parents and frame aspect; finite inputs required (E0575) |

### 3D

The `screen` calls use y down, while `[input] pointer` actions use y up.
Negate the pointer y when calling `screen.ray`, or negate the y returned by
`screen.project` when comparing it with pointer input.

A game is 3D when its project file says `space = "3d"` (left out, or `"2d"`: 2D, as
always). Then its one `Transform` has ten fields: where (`x` right, `y` up, `z` towards
the viewer, in metres), how it is turned (a quaternion `qx`, `qy`, `qz`, `qw`, no turn
`0, 0, 0, 1`) and how it is scaled (`sx`, `sy`, `sz`, 1). Axes are right-handed, y up,
as glTF's: a model faces +z, a camera and a light look along their own -z. A Transform
is in the world, or local to its `Parent`'s when that one has a Transform, as in 2D. The 2D `Rotation` and
`Scale` are not there in a 3D game. A scene writes a turn as the quaternion or as
degrees, `turn = { x = 0, y = 90, z = 0 }`: yaw about y, then pitch about x, then roll
about z, made a quaternion once as the scene loads. Numbers are 32-bit: far from the
origin they lose their fine part (at 8 km a step is about a millimetre).

| In a 3D game | Does |
| --- | --- |
| `place(entity, x, y, z, qx, qy, qz, qw)` | Writes where an entity is and how it is turned, in one call: what a script that moves many things a step uses. Scale is `set` |
| `quat.turn(yaw, pitch, roll)` | The quaternion of a turn in degrees, as a scene's `turn`: four numbers |
| `quat.look(x, y, z)` | The turn that points a thing's front (+z) along a direction, keeping it upright. A camera looks along -z: `quat.look(-x, -y, -z)` |
| `quat.mul(ax, ay, az, aw, bx, by, bz, bw)` | Turning by `b`, then by `a`, as one turn |
| `quat.slerp(ax, ay, az, aw, bx, by, bz, bw, t)` | The turn `t` of the way from `a` to `b`, the short way, at an even speed |
| `quat.rotate(qx, qy, qz, qw, x, y, z)` | The vector `x, y, z` turned: three numbers |
| `ground.at(x, z)` | In a 3D game, the ground under `x`, `z`: `{ entity, height, nx, ny, nz, layers }` of the lowest thing whose `Ground` is there (its surface's y, its normal, each picture layer's weight), or nil where no ground is. The protocol's `ground.at` answers the same |

The `quat` functions work out each number from the same 64-bit arithmetic on every
machine and in a browser, and `place` rounds to the field's 32 bits as `set` does.

### Meshes

In 3D (`space = "3d"`), the frame graph draws lit, depth-tested meshes, then layers over
them. Without `[render]`, these passes are `meshes` then `layers`, preceded by `sky`
when a scene entity has `Sky`.

- `Mesh = { file = "racers/halo.glb", tint = 0xffffff }` draws the named `.glb` or
  `.gltf` scene's meshes (a script's: page `render`), cooked at load (`E0436`: unreadable;
  `E0537`: a damaged meshopt view), placed by the entity's
  and parents' `Transform`. Its pictures are PNG, JPEG or KTX2, inside it or beside it
  (`E0534`: a JPEG that cannot be read; `E0538`: a KTX2). Corner colour is `COLOR_0` times material base colour and
  base colour picture times entity and ancestor `Tint`, as in 2D. Write `Tint`;
  legacy `Mesh.tint` still multiplies it.
  Linear lighting uses metal, roughness, normal, occlusion and glow pictures and factors;
  occlusion may share the metal/roughness picture or have its own. Normals follow
  an uneven scale (the inverse transpose), also under joints. All pictures use the
  base colour picture's `KHR_texture_transform`. Masked materials omit pixels below
  their cutoff; blended ones use alpha, drawn after opaque things, farthest position
  first. A thing's faces are unsorted; intersecting see-through things draw in
  position order, not intersection order. All faces draw; double-sided materials
  light backs like fronts. Under a `Sky`, metal reflects only its zenith,
  horizon and ground, in the metal's colour, blurred by roughness: no sun or surroundings,
  no reflection without Sky. Unread, each said by `frost check` (W0460) with what it
  looks like: a third uv set, second colours, morph targets, lines, other extensions.
  `frost run --shot F.png --beside REF.png` writes the frame beside a reference picture.
  `Mesh.far` is the draw distance from the eye in metres (0: the project's `[lods] far`):
  a brazier's fire can outlive nearby crates. The thing, its shadow and what it holds
  fade over the last tenth, then disappear; the world is unchanged.
  Override the model's look by setting `Mesh.roughness` and `Mesh.metallic` (0 to 1;
  below 0, the default, uses the model's) and `Mesh.blend` (`"blend"`, `"add"`,
  `"premultiplied"`, `"opaque"` or `""`: see See-through meshes, page `render`), like any value. `Mesh.u` and `Mesh.v`
  are added to each corner's uv before its pictures are read: one model shows any cell of
  a face sheet, `set(e, "Mesh", "u", 0.5)` (C#: `World.Set`) moves it to the next, and things
  in different cells still draw together. `Opacity` fades 3D as in 2D
  (see Opacity). Exports carry and draw cooked models (`NAME.vmsh`).
  `Tints = { list = "wax_seal = 0xff3020, #2 = 0x2050ff" }` beside `Mesh` multiplies
  named material parts by colours over `tint` and `Tint`, leaving others unchanged.
  Name materials as in the file (bare or double-quoted), or by zero-based `#` index.
  Colours are `0xRRGGBB`; use `Opacity` for alpha. Separate entries with commas;
  spaces and a trailing comma are allowed. Invalid tints or unknown materials raise
  `E0483`. Update with `set(e, "Tints", "list", "...")` (C#: `World.Set`). Differently
  tinted things still draw together.
  Model pictures over 2048 on a side are halved until they fit on the web (`W0455` names
  them and their web sizes). Checksums match native; frames differ. `frost test` captures
  and compares shots only natively, never against browser frames.

- **Shapes.** `Mesh = { file = "box" }` draws a built-in `"box"`, `"sphere"`, `"plane"`,
  `"capsule"` or `"cylinder"`. Each is centred, one metre across, sized by its thing's scale
  like a `Collider` of 1: a box is 1 each way; a plane lies flat facing up; spheres and
  upright cylinders are 1 high; capsules are 2 high, matching
  `Collider = { shape = "capsule", w = 1, h = 2 }`. White and rough, coloured by `tint`.
  These are the only shape names without `.glb`/`.gltf`.
  Every program, including players, makes them: no game file or exported asset.
  `assets.cooked {path = "box"}` reads their parts.

- `Emission = { color = 0xffffff, strength = 0 }` beside `Mesh` adds linear colour times
  strength, independent of lighting, plus every ancestor's emission (`Parent`). Flash all
  parts from the root: `set(e, "Emission", "strength", 2)`, then back to 0.
  Above 1, colour saturates. A blooming `[render]` graph (`bright`, default threshold 0.6,
  then `blur` and `add`) spreads a halo. Default 0 adds nothing; 2D ignores `Emission`.
  As with `Opacity`, declare `Emission = {}` in the scene or when spawning.

- `Camera = { zoom = 1, fov = 60, near = 0.1, far = 0 }` is the eye: it looks along its turn's -z,
  `fov` degrees from the frame's bottom to its top, from `near` to `far` (0: no far end).
  The lowest entity with a Camera and a Transform sees.

- `ViewModel = { fov = 55 }` on a held rig's root: drawn over the world at its own `fov`,
  never cut by walls; casts no shadow; no fog or AO. One a game (`E0449`).

- `Light = { kind = "point", color = 0xffffff, energy = 1, range = 10, inner = 20, outer = 30 }`:
  `"ambient"` everywhere, `"sun"` along local -z, `"point"` from its place fading to
  nothing at `range`, `"spot"` likewise in a cone along local -z: whole within `inner`
  degrees, fading to nothing at `outer`. Each frame lights the points/spots that give
  the view the most light, up to 144 (`[render] lights`; brightness, nearness to the eye
  for the range); off ones and ones reaching nothing in view take no place; ties go to
  the lower entity; the 16 strongest alone cast shadows. With more, the last fade out.
  A sun with `shadows = true` first draws a 2048² map of the ball `range` units round
  the point `range` ahead of the Camera; it lights only points with nothing nearer in
  that map, soft over one map pixel at shadow edges. `cascades = 2` to `4` (default 1:
  the one map) splits the same `2 × range` ahead (no further than the Camera's `far`)
  into that many 1024² maps, each reaching three times as far as the one before, each
  round the ball that holds its slice of the Camera's view: its size the same however the
  Camera turns, its middle on a whole pixel, so edges do not crawl. A point reads the
  nearest cascade holding it and fades into the next over its outer tenth, and past the
  last into no shadow. An eye with no perspective keeps the one map. A shadowing spot uses a 1024²
  perspective map of its cone to `range`, equally soft. Among the lights drawn,
  the lowest entity spot requesting shadows with `0 < outer < 90` wins.
  Its near plane is range/100; closer casters are clipped.
  Other drawn points and spots with `shadows = true` share one 2048² atlas, the same on
  every device: a point six 512² faces, a spot 1024², two points and a spot at most;
  those giving the view most light first, the rest unshadowed, each fading as it nears
  the best left out. A mesh is drawn into the faces its bounds meet; posed ones use their model reach.
  A map is drawn again only where its light or a caster moved.
  `Mesh.cast = false` leaves a thing out of every shadow map (the sun's, a spot's, the
  atlas): drawn, lit and shaded as before, and it still takes shadows (a vault over a road).
  Off by default: no extra pass. A `Sky` controls its sun's shadows.
  The winning spot's `cookie = "art/mask.png"` projects a PNG across its cone (top at
  local +y), multiplying linear RGB and alpha with the picture filter. `""` (default)
  skips sampling; other lights ignore cookies. `frame.at` names the cookie unread.
  A point/spot with `night = true` shines as the Sky's sun goes down: none while a little
  up, all just under the horizon, smoothly. Its `energy` stays as written; only the
  picture follows time. Without Sky it always shines.

- `Sky = { time = 12, turn = 0, shadows = false, reach = 30, haze = 0, haze_far = 0 }`:
  `time` is hours modulo 24 (scripts may add forever), determining sun direction, colour
  and strength, sky colours and ambient light (added to any `"ambient"` Light), without
  a picture. The sun rises along +x at 6, stands 50 degrees up towards -z at 12 and sets
  along -x at 18. `turn` rotates that path about +y in degrees. At night a dim blue moon
  shines from the opposite side. Sky replaces a `"sun"` Light and its shadows.
  `shadows = true` casts its sun/moon's shadows as that light does, `reach` replacing
  `range` and `cascades` (default 1) as the light's: the same maps, moving with time.
  With `haze_far > haze`, meshes and ground fade smoothly into the current horizon
  colour from `haze` units from the eye to fully at `haze_far`. Below the horizon the
  sky becomes horizon colour too, melting the world's edge into it.
  A `draw = "sky"` pass draws horizon, zenith, ground and sun disc over its whole target,
  before meshes. Games whose scripts alone make Sky, or with their own `[render]`,
  name that pass: `{ name = "sky", draw = "sky" }`. A scene's Sky with explicit passes
  but no sky pass is `W0458` (check and load): lit, unseen.
  The lowest entity's Sky wins. Like any component, `world.set`, script
  `set(find("sky"), "Sky", "time", 18)`, recordings and checksums see it.
  **Physical sky (base tier, all backends):** opt in with
  `Sky = { model = "physical", look = "desert", time = 17.75 }`.
  Leaving `model`, `look` and `picture` empty keeps the exact legacy sky and checksums.
  A nonempty `look` or `picture` also opts in. Presets are `clear` (default), `desert`,
  `alpine`, `overcast`, `storm`; e.g. `Sky = { look = "alpine", time = 9 }`.
  The atmosphere (Rayleigh, Mie, ozone, multiple scattering), twilight, sun, phased moon,
  stars and two cloud sheets are worked out by portable CPU maths. Sky light is nine
  spherical harmonics; reflections have six roughness levels. `frame.at` names sky light,
  moonlight, cloud transmission and aerial perspective. Low cumulus is a 600-metre slab
  for ground views (not for flying through); cirrus a thin sheet; the ground is shaded by
  the cloud above it. Wind and twinkle follow the saved step. The sun stays HDR for bloom.

Additional fields (examples show one override; include `model = "physical"` or `look`):

| Field | Meaning and one-line example |
  | --- | --- |
  | `turbidity` | Aerosol multiplier, 1..10; `turbidity = 5` for dust. |
  | `albedo` | Ground reflectance, 0..0.95; `albedo = 0.4` for pale sand. |
  | `tint` | sRGB tint of atmosphere/clouds; `tint = 0xffd8bb`. Default white. |
  | `altitude` | Ground elevation in metres, added to camera y; `altitude = 2000`. Default 0; view altitude clamped 1..50000. |
  | `cloud_coverage` | Low-sheet coverage, 0..1; `cloud_coverage = 0.6`. |
  | `cloud_density` | Low-sheet optical thickness, 0..4; `cloud_density = 1.4`. |
  | `cloud_height` | Low sheet above world y=0, metres, 100..20000; `cloud_height = 1800` (default). |
  | `cirrus_coverage` | High-sheet coverage, 0..1; `cirrus_coverage = 0.3`. |
  | `cirrus_density` | High-sheet optical thickness, 0..4; `cirrus_density = 0.3` (default). |
  | `cirrus_height` | High sheet above world y=0, metres, 100..20000; `cirrus_height = 8000` (default). |
  | `wind_x` | Cloud drift in metres/second along x; `wind_x = 8` (default). |
  | `wind_z` | Cloud drift in metres/second along z; `wind_z = -2` (default +2). |
  | `seed` | Integer stellar/noise seed; `seed = 1` (default). |
  | `moon_phase` | Orbit fraction, 0 new, .25/.75 quarter, .5 full; `moon_phase = 0.5` (default). |
  | `night_light` | How bright the night is: moonlight and the night sky's glow, and the light they give things, 0..4; `night_light = 0.3` lets lamps carry a night scene. Default 1. The moon's disc and the stars are drawn as before. |
  | `picture` | Equirectangular LDR PNG, +x at its middle, y up; `picture = "art/sky.png"`. `turn` rotates it. SH/reflections derive from it; procedural clouds/stars are suppressed. Size: `[render.sky]`. |

`turbidity`, `albedo`, both coverages and `cloud_density` default to -1 (preset);
  nonnegative overrides clamp to the ranges above. Clear defaults: 2, .2, .35, .25, 1
  respectively. `time`, `turn`, `shadows`, `reach` keep their meanings; physical shadows
  follow the sun (moonlight is unshadowed). RGB aerial transmission replaces flat haze
  before sRGB encoding. `haze_far`: sampled distance (default 100000 metres); `haze`:
  un-fogged distance before it. Pictured skies also supply distant radiance.
  Weather changes only uniforms. Sun moves over 0.3 degrees, 20-metre altitude-band
  crossings or atmosphere edits rebuild in slices (`sky.slice`), one a step, fading over
  30 steps. No timed rebuilds. Captures settle exactly, reusing unchanged lighting.

- `Fog = { color = 0x000000, density = 0 }`: without Sky, the lowest entity's Fog fades
  lit meshes and ground towards its sRGB colour by `1 - exp(-(density * distance)^2)`,
  distance from the eye in world units. Nonpositive density is off; try `0.058`.
  Sky takes precedence. Background stays unchanged; set it to the fog colour if wanted.
  `frame.at` explains fog; no beam scattering.

- `Ground = { file = "art/hill.ground.toml", color = 0x7c8a5c }` is a height field, drawn
  lit in one colour where its thing's Transform puts its middle (its turn and scale are not
  read). The file is a few lines of TOML: `heights = "hill.png"` (a grey PNG beside it,
  16 bits a sample or 8, square, its side even and from 4 to 1024 samples, row 0 at -z),
  `size = [64, 64]` (metres across x and z), `low = 0` and `high = 4` (the heights of
  black and white). The cook makes it into metres once (`frost export` ships it cooked,
  `NAME.vgrd`); each cell is two triangles split from its corner nearest -x and -z. It is
  drawn in tiles of 64 by 64 cells, each only when its box is in the view (one draw a
  tile, which `render.passes` counts; the sun's shadow pass draws those the sun sees), with
  every corner, every second or every fourth: the fewest that move its surface less than
  half a pixel from where the eye sees it (a coarser tile hangs a skirt a metre down its
  edges, so no crack shows beside a finer one). Each corner keeps its normal in two 16-bit
  numbers and its place is worked out on the device, so a ground's picture may differ by
  one level in up to about one pixel in a thousand from the same ground drawn as one mesh.
  The
  protocol's `ground.at {x, z}` says the height and the slope there. `E0490`: a ground the
  cook cannot read. `W0459` (`frost check`, `frost export web`): a ground over 512 samples a side, said
  with what its tiles hold on the device with every level: about 12 MB of buffers at 1024
  (one mesh of it would hold 80 MB), which a phone or a browser may need for the rest of
  the game. A `Collider = { shape = "ground" }` beside it makes the 3D physics
  collide with it (Jolt's height field, each height kept to 8 bits within its 2 by 2
  block, so it is off what `ground.at` says by at most a 510th of how much the block's
  heights differ).
  `layers = [{ image = "grass.png", tile = 4 }, { image = "rock.png", tile = 6, slope =
  [25, 38] }, { image = "snow.png", tile = 8, height = [15, 17] }]` (at most 4) draws it in
  pictures, each repeating every `tile` metres over x and z, in place of its `color`: the
  first everywhere, each later one over those before it from none at its first number to
  all at its second (smoothly), by the slope in degrees (of the drawn surface, its normal
  mixed across each triangle) or by the height in the world. Its pictures are cooked into
  the ground with every level. `ground.at` says each layer's weight there by the same rule.

- The 2D layers are drawn over the meshes as in a 2D game: seen from the Camera's `x`
  and `y` with its `zoom`, and a `Screen` thing stays where the frame puts it. `zoom`
  never touches the meshes' view: to frame a 3D scene, move the Camera or change `fov`.

- **A material's own pictures.** `pictures = ["art/water.png"]` (at most 2) gives it
  `picture_0`, `picture_1` and a repeating `picture_sampler`; read them at the top of
  `fragment` or `light`. `uv2`: a model's `TEXCOORD_1`, else its first uvs.

- Two surfaces at one depth (a pillar standing exactly on a floor, along its foot) are a tie
  that each graphics backend may break its own way: WebGL2 takes depth through GL's -1 to 1
  and rounds it differently, so a picture can differ there by a pixel. Sink a thing a little
  into what it stands on (a hundredth of a unit) to have one picture everywhere.

- With `[render] msaa = 4`, a pixel on a smoothed edge may be one level (of 255) off in
  WebGL2 from the native and WebGPU pictures, which are the same: the browser's GL
  averages the four samples itself and rounds its own way. Nothing else differs.

- On Apple's cards a masked part (`alphaMode` `MASK`) may differ in a few pixels from one
  drawing to the next; with `msaa = 4` it does not.

- A model only a script names goes in the project's `models` (`E0438`: a Mesh names one
  not loaded; `frost check` says `E0439` of a script naming one).

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Follow` | `of` | text | `""` | The name of the thing it follows. Empty, or a name no thing has: it stays where it is |
| `Follow` | `back` | number | 6 | How far behind the thing it is, in metres |
| `Follow` | `up` | number | 3 | How far above the thing's place it is |
| `Follow` | `aim` | number | 1 | How far above the thing's place the point it looks at is: its shoulders, not its feet |
| `Follow` | `speed` | number | 5 | How much of the way to its place it closes in a second: 5 is a fifth of a second's lag. 0: at once |
| `Follow` | `walls` | whole number | 65535 | The collider layers it is kept in front of: where a solid collider on one stands between the point it looks at and its place, it is put 0.2 in front of it at once, not eased (a ray, past the thing it follows; sensors are not seen). 0: none |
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


For runnable call forms, read [call examples](examples.md).
