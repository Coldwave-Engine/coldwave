---
name: frost-shapes
description: Use when sculpting a 3D model as text, a .shape.toml file of solids joined, cut, painted and bound to bones.
---

# shapes

Use when sculpting a 3D model as text, a .shape.toml file of solids joined, cut, painted and bound to bones.

## A model as text

`NAME.shape.toml` is a 3D model written as text: named parts, each one solid, joined in
the order written. The engine cooks it to the model a `.glb` becomes, so `Mesh = { file =
"art/fox.shape.toml" }` draws it, a `Pose` plays it, a `Bone` turns a joint, a `Collider` of
shape "mesh" or "hull" is made from it, and an export ships it cooked, to a browser too. The
same text cooks to the same bytes on arm64, x86-64 and wasm32.

```toml
detail = 0.01                 # metres: the smallest thing kept (left out: a 64th of its longest side)
triangles = 3000              # the triangles it is thinned to (left out: 4000); many separate
                              # pieces keep more. Two coarser levels are made

[material.iron]               # color, rough (0.8), metal (0), glow (0: its colour, lit, times this)
color = 0x4d545e
metal = 0.6

[bone.hips]                   # a joint: at, parent, mirror
at = [0, 0.5, 0]

[bone.leg.l]                  # a name may have dots: this is the bone "leg.l"
at = [0.1, 0.45, 0]           # in the model, as every `at` is, not from its parent
parent = "hips"
mirror = "x"                  # makes its twin, "leg.r"

[socket.grip]                 # a named place on a bone, for `Parent.joint`: at, turn, bone
at = [0.3, 0.5, 0]
bone = "hips"

[part.body]                   # exactly one solid, then how it is placed, changed and joined
box = [0.4, 0.3, 0.6]
at = [0, 0.5, 0]              # where its middle is; turn = [x, y, z] degrees, as a scene's
round = 0.03                  # softens edges (box, cylinder, cone, wedge, extrude)
color = 0x8a5a2b              # a corner colour, or material = "iron"
bone = "hips"                 # left out: its `in` part's, else the first bone
fur = 0.5                     # how long a `Fur`'s hair grows on it, 0 none to 1 (left out)

[part.hole]
cylinder = [0.05, 1]
at = [0, 0.5, 0]
op = "cut"                    # "union" (left out), "cut", "intersect"
in = "body"                   # joined into that part first; left out: into all before it
```

| Solid | Size |
| --- | --- |
| `box`, `wedge` | `[x, y, z]`; a wedge is a ramp, full height at -z |
| `sphere` | radius, or `[rx, ry, rz]` |
| `capsule`, `cylinder` | `[radius, height]` along its y |
| `cone` | `[bottom radius, top radius, height]` |
| `torus` | `[ring radius, tube radius]`, flat about its y |
| `lathe` | a closed outline of `[radius, y]` points, turned about y |
| `extrude` | a closed outline of `[x, z]` points, with `height` |
| `tube` | `[x, y, z]` points, with `radius` (or `[start, end]`) and `cap = "round"` or `"flat"` |

- Every `at` (of a part, a piece `in` one, a bone, a socket) is metres in the model, never
  from a parent bone or the part it is `in`; a piece does not take that part's `turn`. The
  points of a lathe, an extrude and a tube are from their `at`, and an extrude reaches half
  its `height` above and below it.
- `blend = 0.05` joins smoothly over that many metres; colours and bone weights mix
  across it, so a limb bends where it meets the body.
- `mirror = "x"` (or `"z"`, `"xz"`) copies a part and its `in` pieces across the model's
  axis; the copy across x is bound to its bone's twin.
- `repeat = { count = 4, step = [0.2, 0, 0] }` copies along a line;
  `{ count = 8, around = "y", centre = [0, 0, 0] }` round a ring.
- `shell = 0.02` hollows it to a wall of that many metres. Then `taper = 0.6` makes its top
  (+y) that much as wide as its bottom, its wall with it; `twist = 90` turns it about its y as
  `turn` would and `bend = 45` curls it toward its own +x (-45: toward -x), both in degrees a
  metre of its y, its `at` staying put. A bend is a whole turn at most.
- A cut keeps the body's colour; give the cutter `color` or `material` to paint the hole.
- `NAME.rig.toml` beside it gives it a library's clips, as for any model (page `animation`);
  name bones as a rig is named (`Hips`, `FrontLeg.01.L`) and the roles are guessed.

The loop: edit the text, then `frost cook FILE.shape.toml --stills OUT.png` (no game
needed) says its parts, triangles, bounds and bones and writes four pictures side by side:
front, side, top, three-quarter. In a served game `assets.picture {path, width, height,
views: ["front", "side", "top", "three-quarter"]}` is the same call. Look, then edit.

Advice: metres, y up, front +z, feet at y 0. Keep every feature thicker than three times
`detail`. A cook over a few seconds wants a larger `detail`. `E0610`: a line is wrong, with
the line and what to write; `E0611`: a part, bone or material named and not there; `E0612`:
no surface, too fine a `detail`, over 4,096 solids with every copy counted, or parts over
16 deep by `in`.
