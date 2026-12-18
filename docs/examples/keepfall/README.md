# Keepfall

A castle on a sea cliff at sundown, a trebuchet across the water, and ten stones. Point at the
castle and click (or tap) to loose a stone; the beads show the arc it will fly. Bring what stands
under the mark on the bar and the castle is taken; the next one is larger and stands later in the
evening, its lamps lit.

```
frost dev game.toml                      # play it
frost test game.toml                     # the recorded game, from the title through two castles
FROST=frost python3 tools/bot.py         # play it again by the bot and record a new run.toml
```

![The keep falls](shots/fall.png)

## What it shows

- **Real art as bodies of the physics.** Each castle is laid from Kenney's Castle Kit pieces, and
  every wall, tower, roof, house wall and flag is a body: 443 in the first castle, 475 in the
  second (`castle.luau`). Walls and towers would fall as single slabs, so `tools/fracture.py` cuts
  each kit piece in Blender along straight planes into 3 to 8 chunks. Each cut face is filled with
  the piece's own stone. Each chunk is written centred on its box, and `chunks.luau` (written by
  `tools/chunks.sh`) records where it sits in the piece. Each chunk is laid there with a `box`
  collider that fits it exactly; a round tower's chunks keep `hull` colliders, which a box would
  overreach. Boxes cost the physics less than hulls do. Over the recorded run's two castles (steps
  380 to 1800, native, release build, on a busy machine at load 41), the physics took 3.7 ms a
  step at the 99th percentile and 16 ms at worst with boxes. The same castles with `hull`
  colliders everywhere took 4.9 ms and 59 ms.
- **Rubble that stops costing.** A piece that has fallen (moved more than its reach from where it
  was laid) and lies still for a moment becomes `static` on a layer stones pass through (`falls`
  in `main.luau`). Only what is falling stays awake.
- **A blow with weight.** A stone is a heavy, glowing sphere carrying a point light (it lights the
  walls as it comes). Where it strikes, `blast` throws what stands near it away from the blow and
  along the flight. The game also adds a flash of light, sparks, chips, dust, a spreading ring, a
  camera shake scaled to the blow, and a hit-stop: `physics.pause(true)` for a few steps while the
  rest of the game goes on.
- **The big moment in slow motion.** When two dozen pieces fall within a second (`moment`), the
  physics runs every other step for 80 steps (`physics.pause` on odd steps). The camera leans in
  to the middle of the fall and narrows its lens, the ground booms, and the words say so.
- **A HUD that moves.** The score counts up to what was won, and points rise from where pieces fell.
  One mark stands for each stone in hand, the castle's bar eases down to what still stands, and
  the cards fade up into place. The type is Fraunces, two fixed instances drawn as distance fields
  (`[fonts]`). A frame narrower than it is tall (a phone held upright) gets a wider lens and a
  stacked HUD (`NARROW`).
- **A world that lives.** The sea swells (`sea-v.wgsl` moves the corners of a mesh the script
  builds) and the flags take the wind (`cloth.wgsl`, each flag's pole in its Mesh's numbers).
  Chimneys smoke, ships rock and the camera breathes. The trebuchet's arm swings over (the kit's
  model split in two by `tools/treb.py`). Defenders on the walls run from a blow and fall with
  what falls. Waves break on the rocks below.
- **The time of day as the level.** The physical sky's `time` moves on with each castle taken, and
  the town's lamps (`night = true`) light as the sun goes down.

## Files

- `main.luau`: the rules, the aim, the stones, the blast, the falls, the slow motion, the camera and
  the HUD.
- `castle.luau`: the castles. `dress.luau`: everything else.
- `coast.toml`: the scene, the specks (dust, chips, sparks, smoke, embers, splash) and the HUD.
- `tools/`: the bot; `terrain.py` (the land, made from numbers); and the tools that made the chunks,
  the trebuchet's arm and the source notes from the downloaded packs.
- `CREDITS.md`: where every brought file came from, under which licence, and what was changed.