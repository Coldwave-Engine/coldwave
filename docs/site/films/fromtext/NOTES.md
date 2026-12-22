# Made from text

What the film shows: three models written as text, a table of the file at a time, and what
the engine cooks from the lines so far standing beside them at each save. The lantern's last
line lights it. The fox gets its bones and walks by a library's clips. The carrier drives,
each leg taking the ground.

| On the screen | File |
| --- | --- |
| The lantern | `art/lantern.shape.toml` |
| The fox | `art/fox.shape.toml`, played by `art/fox.rig.toml` with the clips of `art/dog.gltf` |
| The carrier | `art/rover.shape.toml`; `director.luau` turns its legs, wheels and lamp by their bones |
| The dead trees | `art/set/snag_*.glb`, written by `trees.py` |
| The stones | `art/set/stone_*.glb`, written by `stones.py`, coloured by `stone.wgsl` |
| The dead wood, the ground | scans (`CREDITS.md`), the ground's sheet by `make.py` |

What is true of it, and held:

- The words on the screen are the files' own lines. `make.py` reads the three files and
  writes `text_lantern.luau`, `text_fox.luau`, `text_rover.luau` and `art/stages/`; no line
  is typed a second time.
- Every step of a model's growth is a cook: each file in `art/stages/` is the finished file
  with some of its lines left out. The last is the finished file, held by `make.py`.
- The files belong to the film. They began as the models of `fixtures/sculpt` and were
  written again for it, finer.
- Four things are not in the shape files, and are the game's: the fox's hair (`coat.wgsl`,
  `coat_light.wgsl`); the wear and the mud on the lantern and the carrier, and what the
  unlit glass reflects (`worn.wgsl`); and the glow in the mist (`air.wgsl`).

`art/stages/` is not in git: run `python3 make.py` once before the game is played or filmed
(it writes the same bytes each time). To change a model, edit its file, run it again, and
`frost check game.toml`. The lines are kept to 36 columns, so that none is cut on the screen.

The film is drawn with sixteen moments a frame and half the shutter:
`frost film game.toml --cameras cameras.toml --out DIR --fps 30 --shutter 16 --angle 180`.
