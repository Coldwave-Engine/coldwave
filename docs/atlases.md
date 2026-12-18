# Atlases: frames by name

Put many pictures on one page and show each by name, so a layer of sprites is one draw
call.

What the scripting reference (`docs/scripting.md`) leaves out to stay short. The tests
are `crates/frost_assets/src/atlas/tests.rs`, `crates/frost_remote/tests/atlases.rs`,
`crates/frost_remote/tests/flipbook.rs`, `fixtures/atlas` and `fixtures/flipbook`; for
Aseprite files `crates/frost_assets/src/aseprite/tests.rs`,
`crates/frost_remote/tests/aseprite.rs` and `fixtures/aseprite`.

An atlas is many pictures on few, each a frame with a name: a sprite gives the atlas as
its `image` and the frame as its `frame`. Every sprite of an atlas's page is one picture
to the device, so sprites of one page on a layer are one draw call, wherever they are.
An atlas is a file of its own, `NAME.atlas.toml`, in one of two forms. The first packs
PNG files onto pages:

```toml
# art/hero.atlas.toml: the PNG files the patterns match, packed onto pages; each
# frame is named by its file's name without .png (hero/run_0.png is "run_0").
pictures = ["hero/*.png"]
trim = true        # cut each picture's clear borders off; it keeps its first size
rotate = true      # a frame may lie a quarter turn clockwise where it packs tighter so
page = 1024        # the largest page side, 16 to 4096 (left out: 4096)

# The point of a frame that stands on Transform, in pixels from its top left, y down,
# before it was trimmed: by its name, or a pattern of names.
[pivots]
"run_*" = [8, 22]
idle = [8, 21]
```

The second cuts one sheet into cells:

```toml
# art/coins.atlas.toml: one sheet cut into cells, row by row from the top left; each
# name is the next cell's.
sheet = "coins.png"
grid = [8, 8]
names = ["turn_0", "turn_1", "turn_2", "turn_3"]
```

The keys of an atlas file:

| Key | Values | Default | Does |
| --- | --- | --- | --- |
| `pictures` | a list of patterns | none | The PNG files to pack; each frame is named by its file's name without `.png` |
| `trim` | `true`, `false` | `false` | Cut each picture's clear borders off; it keeps its first size |
| `rotate` | `true`, `false` | `false` | A frame may lie a quarter turn clockwise where it packs tighter |
| `page` | 16 to 4096 | 4096 | The largest page side |
| `[pivots]` | `NAME = [x, y]` | the frame's middle | The point of a frame that stands on `Transform`, in pixels from its top left, y down, before it was trimmed; by name or a pattern of names |
| `sheet` | a PNG file | none | One sheet cut into cells, row by row from the top left |
| `grid` | `[w, h]` | none | A cell's size |
| `names` | a list | none | Each name is the next cell's |

A sheet takes `[pivots]` too; it is never trimmed, turned or split.

The errors an atlas can raise:

| Code | When |
| --- | --- |
| `E0530` | A frame larger than a page alone |
| `E0531` | A sprite names a frame the atlas does not have; it says the three nearest |
| `E0532` | A pattern that matches nothing, a frame two `[pivots]` patterns match, or a pivot name or pattern that finds no frame |
| `E0533` | A sprite with a `frame` and a `Repeat` ([details](#a-frame-and-a-repeat)) |
| `E0453` | A clip names a frame the atlas has not, a pattern that matches none, or an event past the last frame; at load, with the nearest names |
| `E0558` | An Aseprite file the cook cannot read or does not draw, naming the frame or the layer |
| `E0559` | An Aseprite file's tag is a clip named as another clip is |

## Patterns

- Paths are from the atlas file's folder.
- In a pattern, `*` is any run of a file's name in one folder, and nothing else is
  special: no `**`, no `?`, no braces, no `*` in a folder's name.
- Matches are taken in sorted order. A pattern that matches nothing is `E0532`, and
  `frost check` prints what each pattern matched.
- A pattern under `[pivots]` matches frame names the same way. A frame's own name comes
  before a pattern, and a frame two patterns match, or a name or pattern that finds no
  frame, is `E0532` too.

## The pages

| The atlas asks for | Packed | On |
| --- | --- | --- |
| None of `trim`, `rotate` and `page` | By shelves, as it always was: tallest first, each picture whole | The smallest page that holds them, its width a power of two from 16 |
| Any of them | Tightly, by MaxRects ([details](#tight-packing)) | The smallest square page of a power of two that holds them, cut to as tall as what is on it |

- Either way, frames that do not fit the largest page go on a second page, and so on. A
  frame larger than a page alone is `E0530`.
- Everything is whole numbers taken in one order, so the same pictures cook to the same
  bytes (`frost cook --check`).

### Tight packing

Each picture goes where it leaves the least of a free space, ties to the top and the left,
unturned before turned.

### Borders

Each picture keeps a border of one pixel:

- past a trimmed edge, its own next pixel (clear);
- past an edge it was not trimmed at, its edge pixel copied once outward.

So a frame draws the pixels its picture draws alone:

- exactly, with `filter = "nearest"` at a whole number of times its size;
- stretched so that a pixel's middle falls exactly between two of the picture's, a
  trimmed frame may take the other of the two;
- with `"linear"`, a scaled frame may differ from its picture alone by one step in a few
  pixels at its edges.

A sheet is kept as it is.

## A sprite on a frame

- **Trimmed.** A trimmed frame keeps its first size and where its kept part sat. A sprite
  on it is worked out on that first picture: its size (`w`, `h`, or the frame's first
  size), its `src_*`, a nine-slice and its flips. Each piece is then cut to the part kept,
  so only clear pixels are left undrawn and nothing jumps from frame to frame.
- **Turned.** A frame that lies turned on its page is drawn as a quad a quarter turn
  anticlockwise more than the sprite, its sides swapped, so its pixels land where its
  picture had them.
- **Pivot.** A frame's pivot stands on `Transform`: the sprite is drawn moved by its
  middle less the pivot (scaled with the sprite's `w` and `h`, mirrored with a flip), and
  the thing's own `Pivot`, `Rotation` and `Scale` then turn and grow it about that point.
  A frame with no pivot is drawn about its middle.
- **A part of a frame.** With a `frame`, `src_x`, `src_y`, `src_w` and `src_h` cut a part
  of the frame, from its top left, a width or height of 0 being the rest of it. A part
  that would reach past the frame's edge stops at it, so a sprite never shows its
  neighbour on the page (and never stretches the frame's edge the way a part past a
  picture's own edge does).
- **A name it does not have** is `E0531`, which says the three nearest.

### A frame and a Repeat

A sprite with a `frame` and a `Repeat` is refused (`E0533`): a repeat reads the whole
page, so a repeating sprite needs a picture of its own. It is refused whichever came first
and whenever they meet:

- at load;
- when the editor puts a `Repeat` on a sprite with a frame (`world.insert` is refused and
  the world stays as it was);
- at the end of the step in which a script spawns such a sprite or a frame is written on a
  repeating one, by a script or by `world.set`. The step stops with `E0533`, shown where
  the game shows errors, as a picture that was not loaded is with `E0420`.

Until then such a sprite is not drawn at all: never drawn wrong.

## Clips of frames

A clip under `[clips]` plays an atlas's frames by name (Defold's flipbooks, kept in the
project file with the other clips, their events and `end`). Three clips, by pattern, by
range and by a list:

```toml
[clips]
run = { image = "art/hero.atlas.toml", frames = "run_*", fps = 12 }
back = { image = "art/hero.atlas.toml", frames = "run_5..0", fps = 12 }
wave = { image = "art/hero.atlas.toml", frames = ["wave_0", "wave_1..3"], fps = 8, order = "pingpong" }
```

| Key | Values | Does |
| --- | --- | --- |
| `frames` | a pattern, a range or a list | Which frames play, in order ([below](#frames)) |
| `order` | `"forward"`, `"reverse"`, `"pingpong"` | `"pingpong"` goes there and back, each end once; with `loop = false` it ends on the first frame. For clips of cells too |
| `events` | `[{ frame, name }]` | An event's `frame` is a place in the clip's `frames`, counted from 0 |

### Frames

- A pattern's matches play in counting order: `run_10` after `run_9`.
- A range is `run_2..5`, backwards too, the number's zeros kept as the first has them.
- A list holds names, patterns and ranges.
- A clip of frames writes the sprite's `image` and `frame` (and its `src_*` to 0, the
  whole frame), so the frame is in the checksum. A script that writes `frame` itself
  animates too.
- A name the atlas has not, a pattern that matches none, or an event past the last frame
  is `E0453` at load, with the nearest names.

## Aseprite files

An Aseprite file (`.aseprite`, `.ase`) is an atlas too: a sprite, a clip or the project's
`images` names it where it would name an `.atlas.toml` file, and the cook makes it into
one, with nothing to write beside it.

| In the file | In the game |
| --- | --- |
| Each frame | A frame named by its number from 0 (`"0"`, `"1"`, ...): its visible layers laid over each other, trimmed, frames of the same pixels packed once |
| Each tag | A clip named `STEM/TAG`, the file's name without its folder and ending, then the tag's: `hero/walk` for the tag `walk` of `art/hero.aseprite` |
| A tag's direction | Forward, reverse, ping-pong and ping-pong reversed, each end once |
| A tag's repeat count | 0 plays for ever; N plays N times (a ping-pong's way there or back counted as one) and stays on its last frame |
| Each slice | A frame named by the slice, cut from the frame of its first key |
| A slice's pivot | The pivot of its own frame, and of every frame its keys cover, as a point of the canvas |
| A slice's nine-slice centre | Its frame's borders, which `frost cook` prints and `assets.cooked` gives: write them in the sprite's `Slice` |

```toml
[hero]
Transform = { x = 120, y = 40 }
Sprite = { image = "art/hero.aseprite", frame = "0" }
Clip = { name = "hero/walk" }
```

- **Durations.** The engine shows a frame for whole steps of 1/60 s, so each frame's
  milliseconds are rounded to steps with the error carried on to the next, and a frame is
  listed in its clip once for each unit (the tag's greatest common divisor of steps) it
  lasts. A frame under one step shows for one, and `frost cook` says so.
- **Layers.** Visible layers, in visible groups, by normal blending at the layer's and the
  cel's opacity, rounded as Aseprite's own exports are; hidden and reference layers are left
  out. A cel's z-index moves it among the frame's cels as in Aseprite. Colour modes RGBA,
  grayscale and indexed.
- **Refused** (`E0558`, naming the file, and the frame or the layer): a visible layer or
  group with another blend mode, a group below full opacity, a tilemap layer, a visible
  cel with a z-index where a visible layer is in a group, an indexed file with no palette,
  a tag past the last frame, two slices giving one frame a pivot, a slice named as a frame
  is, and a file larger than the cook makes (frames and slices of more than 134 million
  pixels, more than a billion pixels of cels drawn in all, a clip of more than 65,536 frames).
- **Clips.** A tag's clip named as another clip is (`E0559`). A `[clips]` entry may name the
  file's frames by hand as any atlas's (`frames = "0..3"`).
- **Saved.** A saved file is drawn again at once; when its tags changed, the game starts
  again, as for a changed `[clips]`.
- **Exported.** An export ships the atlas, `NAME.aseprite.vatl`, and the clips its tags
  make written into the shipped project's `[clips]`, never the file itself: a player reads
  them as any. A player has the `aseprite` feature only for a game that names such a file.

The reader was written from the format's public description and is tested with files the
engine's own writer makes. Eighteen files saved by Aseprite were cooked too (16 Dec 2026):
where the artist's own export of a file is of the same version, every frame is the
export's, pixel for pixel. `fixtures/aseprite/real/README.md` says how to see what more
files cook to.

## Cooked and exported

- `frost cook FILE.atlas.toml` prints its pages and each frame's size and place, page,
  turn, trim and pivot.
- The editor reads the same through `assets.cooked {path}`: `pages`, and every frame's
  `{name, x, y, w, h, page, rotated, trim, pivot}`, `trim` the kept part's place in the
  first picture and that picture's size.
- An exported game carries each atlas cooked, `NAME.atlas.toml.vatl`, and not the
  pictures packed in it.
- An atlas that asks for nothing new cooks to the bytes it always did (VATL 1); one with
  more pages, trimmed, turned or with pivots, to VATL 2.

A page is a picture of its own to the device: page 0 under the atlas's name, page N under
the atlas's name with `#N` after it.

> **Tip.** Sprites that follow each other on a layer and show frames of one page are one
> draw call. A layer that goes from page to page pays a call at each change, so keep a
> clip's frames on one page (a page large enough, or an atlas of its own).

## In blocks

A game that asks for its pictures in blocks (`[pictures] sprites = "blocks"`, `frost
reference optimize`) has each page of each atlas cooked into a KTX2 file of blocks, inside
the `.vatl`. The player makes it into the device's own blocks as the game loads: a
quarter of the graphics memory.

- Each page is first grown to a whole number of 4 pixels each way with clear pixels to its
  right and below, which no frame reaches, so a frame is placed by a page of whole blocks.
  A lone picture whose sides are not multiples of 4 is held in blocks too, its last ones
  running past it with its edge again.
- A page blocks would change visibly keeps its pixels, as does an atlas the project names
  in `plain` (`plain = ["art/hero.atlas.toml"]`).

> **Note.** A block of 4 by 4 may hold pixels of two frames side by side, so a frame's edge
> pixels can move toward its neighbour's colours, by no more than the cook lets the whole
> page move.
