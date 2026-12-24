# Frozen Horizon: what it is made of

The film at the top of the front page: a ring of dark stone on the ice under an aurora, the
moon drifting through it, and all of it mirrored. One shot of 24 seconds whose end is its
beginning, drawn by the engine. Nothing is painted over a picture afterwards; it is only made
smaller.

The first film of this place was drawn by an engine of November 2026 and its scene was not
kept. Its ring was some 48 straight pieces and its lamps and stones flat facets, which showed.
This is the same picture made anew: the same places, colours and motion, with a ring that is
round, stones that are stone, and lines that do not break.

## Where the numbers are from

The scene is written to the first film, measured from its 720 pictures.

- The eye stands 1.6 metres over the ice and looks level; a metre a thousand metres off is one
  pixel of a picture 1280 wide. A foot on the ice at row y is then 1600 / (y - 360) metres off,
  and every thing is placed by the pixels it was seen at (`make.py`).
- `measured.json`: the stars, the hills' lines and the way of the cracks.
- `art/aurora.png` is a score, not a picture of the sky: for 320 places across and 90 moments
  of the round, how bright each of the three curtains is and where its lower edge hangs, worked
  out from the first film by least squares and smoothed. `sky.wgsl` draws the light from it.
- The moon's way, the sky's colour by height and side, the moon's halo and the skater's way are
  written out as formulas, fitted to the same pictures.

Everything else is modelled or worked out here: `make.py` models the ring, hills, stones,
lamps, skater, cracks, glints and snow, and the materials give stone, land and ice their
surface. No photograph, no kit, no library, no picture or model from a generator. A coding agent
wrote the code.

## How it keeps its outlines

- The ring is 2048 pieces round. At 3840 across, a piece is off the curve by 0.0002 of a pixel.
  Down to 12 degrees over its middle it is a true circle; there it eases upright into the ice,
  as the first film's did, so the ring and its mirror are one unbroken line.
- The light line round it is worked out in `ring.wgsl` from the distance to the edge, so it is as
  thick all round.
- The moon is a disc worked out in `sky.wgsl`, not a shape.
- The mirror is not an effect: each thing stands a second time under the ice, upside down.
- The skates' track and the cracks are ribbons of a point every 0.7 of a pixel.

## Making it again

```
python3 make.py            # numpy; some seconds; the same models each time
frost check game.toml
python3 film.py OUT        # the whole film, in 16 runs of 45 pictures, and the site's three files
```

The models (110 MB) are not in the repository.

## What drew the film on the site

- The engine: `frost 0.5.2 r639 (commit 17c0cba8aeda)`, a build made after 0.5.2 was released,
  sha256 `51b126147911bb8b0982c87fac8057a6555de0ab495dd3789519cc0559f13df2`. Not yet held against
  a released download.
- 720 pictures, steps 0 to 1440, 3840x2160, 30 a second, eight moments a picture with the
  shutter half open: 0.30 to 0.40 seconds each on an Apple M4 Max with other work on it.
- Sixteen runs of 45 pictures. A picture depends on its own steps alone, so the runs meet
  without a seam, and so do the end and the beginning: one picture differs from the next by 0.25
  of 255 on the median and 0.38 at most, from run to run by 0.33 at most, and the last from the
  first by 0.37.
- The camera is one of the film's own (`cameras.toml`), though it stands where the game's does:
  `frost film` moves each moment aside by a part of a pixel for such a camera only, and without
  that every still edge is a stair of the size drawn.
- `frost film` hands its raw pictures to ffmpeg; for these runs ffmpeg kept them without loss
  (H.264 in RGB, quantiser 0). The site's files are made of those: Lanczos scaling, then H.264 in
  two passes with one key picture, so that no second one makes the sky change by a hair at once.

## Held against the first film

The site's film, at 0, 4, 8, 12, 16 and 20 seconds, in pixels of 1280 by 720:

| | Off the first film |
| --- | --- |
| The ring's light line | 0.5 on the median, 1.6 at most, where the first one's pieces stray from their own curve |
| The moon in the sky (36 moments of the round) | 0.7 at most |
| The moon in the ice (the same 36) | 0.5 across; up and down 3.2 at one moment and 2.0 or less at the rest, where the glints break its edge |
| The horizon | 0.1 on the median, 0.4 for nine columns in ten |
| The hills' lines | 0.4 on the median; for nine columns in ten 0.6 at the left and 2.5 at the right |
| The stones' edges | 1.5 at most, but up to 3 at the last two on the right |
| The lamps | 0.2 across, 0.8 up |
| Colour, the median of a band of rows | 1 of 255 |
| Colour, blocks of 16 by 16 | 2 of 255 on the median, 6 for nine in ten |

What differs: the ring, moon, lamps, cracks and track have no corners or gaps; the stones have
a worn surface; the moon's seas and the snow's flakes are others; the skater is modelled anew on
the first one's way, held to its lantern.
