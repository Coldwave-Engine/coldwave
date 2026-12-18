## Example 1

```toml
[player]
Transform = { x = 120, y = 118 }
Rect = { w = 36, h = 36, color = 0xf2364b, layer = 2 }

[coin]
Transform = { x = 300, y = 200 }
Sprite = { image = "art/coins.png", src_w = 16, src_h = 16, w = 32, h = 32, layer = 3 }

[score]
Transform = { x = 480, y = 500 }
Text = { text = "0", size = 4, color = 0xd9b98a, layer = 9 }
```

## Example 2

```toml
[ground]
Transform = { x = 0, y = 0 }

[ground.Tilemap]
image = "tiles.png"
tile = 16
legend = "#=^"
rows = """
..........
....C.....
...===..^.
##########
"""
```

## Example 3

```toml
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
```

