---
name: frost-looks
description: Use when giving a box rounded corners, a border, a shadow, a ring, a gradient or glass.
---

# looks

Use when giving a box rounded corners, a border, a shadow, a ring, a gradient or glass.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Corners` | `r` | number | 4 | Every corner's radius, in world units; too large ones shrink together, so a large `r` is a pill |
| `Corners` | `tl` | number | -1 | The top-left corner's own radius. Below 0: `r` |
| `Corners` | `tr` | number | -1 | The top-right corner's |
| `Corners` | `br` | number | -1 | The bottom-right corner's |
| `Corners` | `bl` | number | -1 | The bottom-left corner's |
| `Border` | `width` | number | 1 | How thick, in world units, inside the edge |
| `Border` | `color` | whole number | `0xffffff` | Its colour as `0xRRGGBB` |
| `Border` | `alpha` | number | 1 | How much of what is behind it it covers: 1 all, 0 none |
| `Border` | `light` | number | 0 | A white line one unit thick inside the top edge, this strong: glass's highlight |
| `Halo` | `color` | whole number | `0x000000` | The shadow's colour: black for a shadow, a bright one for a glow |
| `Halo` | `alpha` | number | 0.5 | How strong the shadow is at its strongest. 0: no shadow, only the ring |
| `Halo` | `x` | number | 0 | How far right of the box the shadow is, in world units |
| `Halo` | `y` | number | -2 | How far up; below the box is negative. `x` and `y` 0: a glow all round |
| `Halo` | `blur` | number | 8 | How soft its edge is, in world units, as CSS's `box-shadow` blur. 0 is sharp |
| `Halo` | `spread` | number | 0 | How much larger than the box the shadow is on every side (inset: smaller) |
| `Halo` | `inset` | true or false | false | True: the shadow is inside the box, over its fill: a well |
| `Halo` | `ring_width` | number | 0 | A sharp band this wide outside the box's edge: a focus ring. 0: none |
| `Halo` | `ring_color` | whole number | `0xffffff` | The ring's colour |
| `Halo` | `ring_alpha` | number | 1 | How much of what is behind it the ring covers |
| `Gradient` | `to` | whole number | `0x000000` | The colour at the far end |
| `Gradient` | `alpha` | number | 1 | How much the far end covers: 0 fades the fill out towards it |
| `Gradient` | `via` | whole number | -1 | A third colour as `0xRRGGBB`, at the middle. Below 0: none, two colours |
| `Gradient` | `angle` | number | 270 | Which way it runs, in degrees anticlockwise from the right: 270 top to bottom |
| `Gradient` | `radial` | true or false | false | True: round a point instead, from `color` at the point to `to` at `r` |
| `Gradient` | `x` | number | 0.5 | The point, from the box's left edge (0) to its right (1) |
| `Gradient` | `y` | number | 0.5 | The point, from the box's bottom (0) to its top (1) |
| `Gradient` | `r` | number | 1 | How far it reaches `to`, in parts of the way from the point to the box's furthest corner |
| `Backdrop` | `blur` | number | 12 | The blur's radius, in world units; the frame's strongest sets it for all |
| `Backdrop` | `saturate` | number | 1.4 | How many times as vivid what shows through is: 1 as it is, 0 grey |

