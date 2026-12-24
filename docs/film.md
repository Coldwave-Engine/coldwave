# Films of a recorded run: `frost film`

`frost film` draws a game's recorded run from cameras that are not in the game, and
writes each film as an MP4 with the game's own sound under it. The cameras live in a
small TOML file beside the game. They read the world and never write it: the run is
played exactly as recorded, and the command refuses to film a run whose checksum is not
the recording's (`E0593`). The same file and command make the same frames, to the byte.

```
frost film game.toml --cameras shots.toml --out film --size 3840x2160 --fps 60
```

What it writes in `--out`: `film.mp4` (the cuts, one after another), one MP4 for each
camera with `--takes` (or when the file has no cuts: a camera only cut to for a hold has
its holds as its take), the sound of each film as WAV, and
`film.txt`, the record of how it was made: the command, the frost version, the run's
checksum and whether it is the recording's, ffmpeg's version and arguments, each file's
frames and seconds, and the time a frame took.

## Cameras

Each `[camera.NAME]` is one of four ways to move, plus a lens. A camera's NAME names its
take's file, so it is letters, digits, `_` and `-`, and not `film` (the cuts' film):

```toml
# Keys: places at steps, eased between. A key's place carries on until one changes it.
[camera.wide]
keys = [
  { step = 0, at = [0, 14, 22], look = "player", fov = 50 },
  { step = 120, at = [6, 10, 16], fov = 40, ease = "inout" },
]

# Behind a thing, along its front, smoothed over `lag` seconds before and after.
[camera.chase]
follow = { of = "player", back = 4, up = 2.2, side = 0.8, lag = 0.4 }
look = { of = "player", up = 1.2, lead = 0.25 }

# Round a thing or a place: `from` degrees at step 0, `speed` degrees a second.
[camera.ring]
orbit = { around = "player", radius = 9, height = 5, speed = 40 }

# The game's own camera, and everything the game draws over it (its interface too).
[camera.play]
game = true
```

A place is `[x, y, z]` (`[x, y]` in a 2D game), a thing's name, or
`{ of = "NAME", offset = [..], frame = "world" | "thing", up = METRES, lead = SECONDS }`:
the thing's place, moved by `offset` (turning with the thing when `frame = "thing"`),
`lead` seconds ahead along its path (the plan knows the whole run). A camera that looks
at nothing looks along its key's `turn` (`[x, y, z]` degrees).

The lens: `fov` (degrees, tall) or `ortho` (the height seen, in world units), `roll`
(degrees), `near` and `far`. Left out, the game camera's. A key may change `fov`,
`ortho` and `roll` too. `ease` is how a camera arrives at a key: `smooth` (the default:
a curve through every key, no stop at each), `linear`, `in`, `out`, `inout` or `cut`.

A 2D game's camera is the same file: `at` is the middle of the view and `ortho` its
height (a 2D game's own, when left out); `follow` keeps the thing in the middle,
`side` and `up` away from it.

Except `game = true`, a camera draws the world alone: the game's interface and anything
it draws on the screen are left out.

## Cuts, slow motion and held time

```toml
[[cut]]
camera = "wide"
steps = [0, 240]          # the run from step 0 to step 240

[[cut]]
camera = "chase"
steps = [240, 300]
rate = 0.25               # a quarter of the speed: 1 second of run is 4 of film

[[cut]]
camera = "ring"
hold = 300                # the run stops at step 300 ...
seconds = 2               # ... for 2 seconds, while the camera goes on

[overlay]
letterbox = 2.39          # black bars to this shape, wide over tall
fade = { in = 0.5, out = 0.5 }

[sound]
game = 1.0                # the game's sound's volume under the film; 0 for none
```

Between steps, a slowed or held cut draws the world as it is between them (the same
in-between a window draws at more frames a second than steps), so slow motion is smooth
and a held step is still while the camera moves. A held or slowed cut is silent; a cut
at the run's own speed has the sound of its steps under it, faded in and out over 20 ms.

## Motion blur

Each frame is the average of `--shutter` moments (8 when left out), spread over the time
the shutter is open (`--angle`, 360 degrees when left out: the whole frame; 180 is half
of it), averaged in linear light, each moment shifted by a part of a pixel (the same
pattern the renderer's steady frames use). Fast things smear the way film does, and edges
are smooth with nothing shimmering. `--shutter 1` is one moment a frame, sharp.

## For agents: check, still, render

- `frost film GAME.toml --cameras shots.toml --check` reads the file, plays the run once
  and says each camera's steps, each film's frames and seconds, and an estimate of the
  render's time. Every error is at its file, line and column, with what was meant
  (`E0596`), and a thing that is not alive while a camera needs it is named with its
  steps. The protocol's `film.check {cameras}` answers the same, with `errors` as a list.
- `--still STEP` (more than once for more) writes each camera's picture at that step as
  PNG, `CAMERA-STEP.png`, without rendering the film. The protocol's
  `film.still {cameras, camera, steps, width, height}` answers up to 16 steps of one
  camera side by side as one PNG, for an agent to look at. Each is a still, as every
  picture read back alone is: one moment, with nothing of the pictures drawn before it
  (`taa` starts from its first frame, with no reflections on the screen, and live light
  is settled for that step), so it is the same whichever others were asked. A film's
  frames follow one another as a window's do and keep both.
- Then the render. `--only CAMERA` renders that camera's take alone; `--frames` writes
  PNG frames in place of MP4s (no ffmpeg needed). In a game for several players a film shows
  what player 0 is shown (`For`: their HUD, and not the body their camera is in), and with
  `--player N` what player N is.

`cameras` in the protocol is the camera file's text, or a file beside the project.

## ffmpeg

Films are encoded by the ffmpeg on `PATH` (or the one `FROST_FFMPEG` names); frost
takes no video library. Without one, `frost film` says how to get it (`E0592`), and
`frost doctor` lists it among the parts. The frames are piped to it raw, never written as
files. `--codec x264` (the default: H.264, `yuv420p`, CRF 14), `videotoolbox` (the
Mac's hardware H.264) or `prores` (ProRes 4444 for editing; the MP4 is then a `.mov`).

## Errors

| Code | When |
| --- | --- |
| `E0591` | The file and the run do not fit: a cut past the run's end, a 2D place in a 3D game |
| `E0592` | No ffmpeg on `PATH` |
| `E0593` | The filmed run's checksum is not the recording's |
| `E0594` | ffmpeg stopped with an error, which is said with it |
| `E0596` | The camera file is wrong at a place: a key, a value, a name, an order |

## What it costs

Measured on an Apple M4 Max (release build, other builds running), 60 frames of a game's
own camera, encoding included: `fixtures/embers` at 1920x1080 takes 17 ms a frame with one
moment a frame and 54 ms with eight; at 3840x2160, 40 and 113. `frost run --headless
--frames`, which writes a PNG for each frame, took 340 ms a frame at 1080p and 850 at 4K
for the same steps, before any encoding.

Not built yet: a focus and a blur on a film's own cameras (`game = true` has the game's own
lens, `Camera.blur`), a film from a recording other than the project's own
(`--input`), the protocol's `film.render`.
