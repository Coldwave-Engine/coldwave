---
name: frost-hair
description: Use when giving an animal fur, or hair, ears, a tail or a cape that swings.
---

# hair

Use when giving an animal fur, or hair, ears, a tail or a cape that swings.

- `Fur = { length = 0.02, comb = "art/cat.comb.png", wet = 0.0 }` beside a `Mesh` grows
  hair on its model, thousands of fine strands rooted on its skin, bent by its joints as a
  `Pose` plays, blown by the `Wind`, coloured by the model's own picture under each root.
  `length` is the longest hair (metres); `density` (1) how many of a coat's tufts, `thick`
  (1) how thick a hair, `lie` (0.6) how flat (0 stands, 1 lies), `curl` (0.1) and `clump`
  (0.4) how much it winds and gathers in locks. `wet` (0 to 1) lays it flat in dark, shining
  points, clear drops at the tips of a few long hairs round its edge, and darkens the skin
  too: a script writes it as rain falls (`set(cat, "Fur", "wet", 0.6)`).
  With no `comb` hair lies away from the nose (the farthest corner toward +z) and a little
  down, its length times the corner colour's alpha (a `.shape.toml` part's `fur`, 0 to 1).
  A `comb` picture says it over the model's uv: red and green the way along u and up v (128
  none), blue how long (of `length`), alpha how thick, 0 none (eyes, a nose): 256 to 512 pixels
  across hold all a coat reads of one, a sixteenth of the memory of 2048. It grows then
  only on parts painted with a picture, and shortens by itself toward bare skin. Lit as a
  mesh is, and by light from behind; its body casts the shadow, and a flat mirror shows the
  body. A coat is grown over some frames as it is first seen; an export grows those its
  recorded run (`replay`) shows ahead, so have every furred thing in it. Fewer, wider tufts as it is smaller on the screen, none where hair is under two
  pixels. Drawing alone: no checksum moves. 3D games only. What reads how far ahead a pixel
  is (`ao`, `taa`) sees a coat whose hair is over 50 pixels long (10 with `blur`), else its
  body; where two animals' hair overlaps it sees the one drawn last, which may be the farther.
  Fur is seen through glass, plastic or water as it is beside it: a see-through thing round a
  coat (a visor, a bubble) is drawn in two pieces, behind the hair and before it. It is cut
  for one coat, the largest in the picture; a `Scatter`'s places and what writes depth are not cut.
  With no graphics card: where each hair stands at a step (`frame.in` with `hairs: true`), and how
  many tufts each thing draws, which is what a coat costs by (`profile.summary`'s `fur`).

- `Swing = { joints = "ear.l, ear.r, tail", stiff = 3 }` beside a skinned `Mesh` lets what
  hangs from those joints swing by itself: hair, ears, a tail, a cape, a gown. It lags behind
  the clips' pose, swings past and settles, blows in the `Wind`, and never enters what `hold`
  names nor the ground. Drawing alone: no checksum, `bone` or `Parent.joint` has it. Another
  on the same model stands on a thing of its own, with `of`. 3D games only.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Swing` | `joints` | text | `""` | Where its chains begin, commas between: `"ear.l, ear.r"` |
| `Swing` | `stiff` | number | 3 | Swings a second about the clips' pose: 0 hangs free, a cape 0.5, hair 2.5, ears 3, a belly 4 |
| `Swing` | `damp` | number | 0.3 | How soon it rests: 0 swings on, 0.25 is still after about two swings, 1 never swings past |
| `Swing` | `heavy` | number | 1 | How much of its weight pulls it down; less than 0 floats up. Hair modelled as a closed helmet: 0.1, `stiff` 1; at 0.5 it hangs straight down out of its shape |
| `Swing` | `cloth` | true or false | false | The chains hold each other, each the one named next, as a sheet; a ring of them (a gown) closes |
| `Swing` | `hold` | text | `""` | What nothing of it enters: joints with a radius in the model's metres, each a rod to the joint above, `"head 0.16, chest 0.2"`. A joint its model has not is one of the thing it hangs from (`Parent`), or of what that one does: hair that is a model of its own keeps out of its wearer's shoulders, and hung from nothing, out of nothing of theirs (`frost check` warns, `W0474`). One neither has is `E0574` as a project loads, and left out while a game runs. The body's own radius and half the cloth's thickness. For a helmet of hair, just less than its joints rest from the middle of the head: smaller, and the cheeks come through |
| `Swing` | `of` | text | `""` | The name of the thing whose model it swings; empty, its own |

