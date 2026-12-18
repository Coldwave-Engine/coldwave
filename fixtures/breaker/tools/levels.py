#!/usr/bin/env python3
"""Writes the three level scenes from the compact layouts below. Standard library only.

A layout is 13 bricks wide and up to 12 rows, one letter a brick:
  r g w  plain bricks (red, gold, pale)      s  steel (two hits)
  x      iron (never breaks)                 e  powder (blows up its neighbours)
In the scene a brick is one tile of the Tilemap, 16 units wide and 8 high; steel that has
been hit once is `c`. What the three levels share is in common.toml, which each includes.
"""
import pathlib

LEVELS = [
    ("FIRST BLOOD", 116, [
        ".............",
        "r.....e.....r",
        "rr.wwwwwww.rr",
        "grr.wwwww.rrg",
        ".grr.sss.rrg.",
        "..grr.w.rrg..",
        "...grr.rrg...",
        "....grerg....",
        ".....grg.....",
        "......g......",
    ]),
    ("CROSSFIRE", 126, [
        ".............",
        ".ggg.....ggg.",
        "g.r.g.x.g.r.g",
        "grerg.x.grerg",
        "g.r.g.x.g.r.g",
        ".ggg.....ggg.",
        "....wwwww....",
        "ss.wwrerww.ss",
        "....wwwww....",
        "x.rr.....rr.x",
    ]),
    ("LAST WORD", 136, [
        ".............",
        "...wwwwwww...",
        "..wwwwwwwww..",
        ".wwrrwwwrrww.",
        ".wwrewwwerww.",
        ".wwwww.wwwww.",
        "...s.s.s.s...",
        "...sssssss...",
        ".............",
        "x.g.g...g.g.x",
    ]),
]

HEAD = '''# Breaker, level {number} of 3: {name}. Written by tools/levels.py; change the layout there.
#
# The camera, the field, the panel and the curtain are in common.toml. Here: what this
# level says about itself, and its bricks, 13 across, each a tile 16 units wide and 8 high.
include = ["common.toml"]

[level]
Level = {{ number = {number}, name = "{name}", speed = {speed} }}

[bricks]
Transform = {{ x = 8, y = 68 }}

[bricks.Tilemap]
image = "art/bricks.png"
tile = 16
tile_h = 8
legend = "rgwscxe"
rows = """
{rows}
"""
'''

folder = pathlib.Path(__file__).parent.parent
for at, (name, speed, layout) in enumerate(LEVELS):
    rows = list(layout) + ["." * 13] * (12 - len(layout))
    assert all(len(row) == 13 for row in rows), name
    text = "\n".join(rows)
    count = sum(1 for row in rows for b in row if b in "rgwse")
    path = folder / f"level{at + 1}.toml"
    path.write_text(HEAD.format(number=at + 1, name=name, speed=speed, rows=text))
    print(f"{path.name}: {name}, {count} bricks to break")
