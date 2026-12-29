# The frame cap, the render scale, pixel-perfect and quality tiers

Cap how often your game draws a picture, draw a 3D scene smaller than the screen, draw a
2D world pixel-perfect, and name sets of such choices as quality tiers a player picks in
a settings menu.

These are things a game asks of the display, and a player changes in a settings menu:

- **The cap:** how often a picture is drawn.
- **The render scale:** how large a 3D scene is drawn.
- **Tiers:** each a name for several such choices at once ([below](#tiers)).

A phone game caps at 30 or 60 to save battery and heat, and draws its scene smaller than
the screen with its interface at the screen's own pixels.

> **Note.** Neither is the world's: a step is a sixtieth of a second whatever the display
> does, and the same steps run at any cap and any scale.

## On this page

- [Names](#names): the keys and the calls.
- [The rule for reading](#the-rule-for-reading): what a script reads, and a player's choice.
- [The cap](#the-cap), and what each platform paces by.
- [The render scale](#the-render-scale), and the pixel budget in a page.
- [Pixel-perfect](#pixel-perfect): a 2D world at its frame's own pixels.
- [Tiers](#tiers), [adapting to the card](#adapting-to-the-card), and [what is not built](#not-built).

## Names

The project file's keys:

| Key | Values | Default | Does |
| --- | --- | --- | --- |
| `[window] fps` | a whole number, 1 to 240 | left out, or 0: as many as the display shows | The most pictures drawn a second |
| `[window] vsync` | `true`, `false` | `true`: a picture waits its turn for the display | `false`: a picture is shown as soon as it is drawn |
| `[render] scale` | 0.5 to 1 | 1 | A 3D game's scene is drawn at that much of the frame each way |
| `[render] shadows` | `true`, `false` | `true`: lights that say `shadows` cast one | `false`: no light casts a shadow |
| `[render] cascades` | 1 to 4 | as each sun says | A sun's map is split into this many cascades at most |
| `[render] lights` | 1 to 144 | 144 | Point and spot lights a frame is lit by at most, the most light first |
| `[tiers.NAME]` | a table | none | A quality tier ([Tiers](#tiers)) |

The calls. Each reads what the game asks; given a value, it asks for it first:

| Luau | C# | Reads or asks |
| --- | --- | --- |
| `frame.fps()`, `frame.fps(30)` | `Frame.Fps()`, `Frame.Fps(30)` | The cap |
| `frame.scale()`, `frame.scale(0.75)` | `Frame.Scale()`, `Frame.Scale(0.75f)` | The scale |
| `frame.tier()`, `frame.tier("low")` | `Frame.Tier()`, `Frame.Tier("low")` | The tier the game is drawn in |

- A cap is a whole number from 0 to 240 and a scale a number from 0.5 to 1. Anything else
  is refused with a sentence, in the project file (`E0408`) and in a script.
- `vsync` has no call: it is taken when the window opens.

Where the cap and scale are said, since a frame time means nothing without them (a cap of
30 makes a 33 ms frame of any amount of work):

- `game.info` and `profile.summary` answer `display: {fps, scale}`.
- `frost profile`'s verdict ends with the cap and scale its frames were drawn under.
- `frost doctor GAME.toml` has a `display` line.

## The rule for reading

`frame.fps()` and `frame.scale()` answer **what the game asked for**: the project file's
value, or what a script last asked. Never what a screen made of it (a 120 Hz display, a
browser that only has every second frame, a phone that ignores a hint). So what a script
reads is a function of the game's files and of the calls its own run made, which a
recording replays: a script may read them in a step, as it reads `frame.size()`.

- They are in no checksum, and asking for another cap or scale moves no world.
- A snapshot keeps them, only so that a script reads in a moment put back what it read
  there; the presenter and the painter follow.
- A script that keeps what it read in `state`, or branches on it, has made its own world
  follow its own ask. That is the script's doing and replays the same.
- What the display really does is a measurement: `profile.summary` says it, no script.

**A player's choice is a save.** The engine keeps no settings file of its own: a game
keeps what its player chose in a save slot, as it keeps a volume, and asks for it when it
starts. Saves are input the recording declares, so a recording made after a player chose
30 replays with 30.

This script asks for the kept settings once, and keeps a battery saver's choice:

```lua
function step(dt)
    if not state.asked then
        local kept = save.get("settings")
        if kept then frame.fps(kept.fps) frame.scale(kept.scale) end
        state.asked = true
    end
    for _ in events("battery_saver") do          -- a Toggle in the settings menu
        frame.fps(30)
        save.set("settings", { fps = frame.fps(), scale = frame.scale() })
    end
end
```

> **Limit.** In a game played over a network every peer runs the same calls on the same
> inputs, so one player's menu changes every peer's cap. Nothing yet lets one peer ask
> alone: a game played with others should take its cap and scale from its project file.

## The cap

A cap changes how often a picture is drawn and nothing else.

- Steps run at sixty a second from the same clock.
- Input is read every turn of the loop, pictured or not: a press reaches its step as soon
  as it ever did.
- What a cap costs is on the way out: a step's picture comes up to one interval of the cap
  after it (33 ms at 30) where it came within a refresh.

The presenter keeps the moment the next picture is due: the one before's own moment plus
the interval, not the time it happened to be shown. So a display a little early or late
does not move the ones after.

- A frame within an eighth of the interval of its moment is on time.
- Late frames do not queue: a picture a whole interval late starts a new count.

Under a cap the loop does not wait for the display's every refresh: after each turn it
comes back when the next picture is due, or after a sixtieth of a second for the steps,
whichever is sooner. With no cap it is paced as it always was.

| Where | What paces | A cap of 30 |
| --- | --- | --- |
| Desktop, vsync on | The display shows each picture at a refresh; the loop asks for one only when it is due | Every second refresh at 60 Hz, every fourth at 120 Hz |
| Desktop, `vsync = false` | The loop alone. With no cap, as fast as it draws | A picture every 33 ms, steps every 16.7 ms |
| Browser (WebGPU, WebGL2) | The page's frame callback, which is all a tab has | Every second callback at 60 Hz, every fourth at 120 Hz. `vsync` changes nothing |
| iOS | As a desktop with vsync on, at most 60 refreshes a second unless `[window] fps` asks more | Every second refresh of 60 Hz |
| Android | As a desktop with vsync on, the system told `[window] fps`, or 60 | The same |

Measured once in a window on a 120 Hz display (pictures counted over two seconds; no
test holds a clock on the wall): a cap of 30 drew 30 a second and one of 20 asked by a
script 20, a cap of 60 drew 60 and no cap 121; with `vsync = false`, a cap of 120 drew
119 and one of 45 drew 45. The steps were 60 a second in each.

On a display whose rate the cap does not divide (60 on 144 Hz) the pictures come at the
cap on average, unevenly: the nearest refresh after each is due. A cap above the
display's rate drops nothing.

### On phones, the system is told the project file's rate

A phone shows a game at most 60 pictures a second unless `[window] fps` asks for more, a
battery's choice on a 120 Hz screen.

| Phone | Told | When |
| --- | --- | --- |
| Android 11 and later | `[window] fps`, or 60 when it is left out or 0 (`ANativeWindow_setFrameRate`) | When its window is made, again when it comes back, and as a script's ask changes |
| Android 8 to 10 | Nothing | |
| iPhone | `CADisableMinimumFrameDurationOnPhone`, written only for a game whose `[window] fps` is over 60, so a ProMotion screen gives such a game its rate | At export |

- The Android player prints what the screen shows and what was asked.
- Measured on the Android 16 emulator: its layer at 60.00 Hz asked by a game that says
  nothing, 120.00 Hz for one that asks 120, after away and back too.
- Under that rate the cap works as on a desktop: the loops of iOS and Android skip
  pictures by the same count, which a test holds with a clock of its own.
- What a script asks while the game runs (`frame.fps`) is that cap. An Android player
  tells the system that too, as it changes (after the frame that asked; the player prints
  the line again), so a battery saver's 30 lets the screen itself slow down.

> **Limit.** An iPhone is told only the project file's rate. A game that offers more than
> 60 in a settings menu writes the most it offers in `[window] fps` and asks less as it
> starts.

## Smooth motion: a picture between two steps

The game steps sixty times a second whatever the display shows. A display at 120 Hz
would show each step twice, one at 144 Hz one, two or three times, and a frame that
comes a little late would show two steps at once: drawn as it last stepped, a thing
moving at an even speed moves by uneven jumps, which the eye sees as judder. So a live
picture is drawn a part of a step behind the game, between the step before and the
step it is at, as far between as real time has gone into the next step
(`frost_core::World::drawn_between`, `Play::simulate`, `session/screen/between.rs`).
Every frame then shows the game time that passed since the frame before, at 60, 120 or
144 Hz alike.

What is drawn between: where a thing is, how it is turned (the short way) and scaled
(`Transform`; in 2D `Rotation` and `Scale`), the camera's `zoom` and `fov`, a 2D
`Shake`'s offset, a `Pose`'s times and its fade, all that bends a body after its clips
(a `Bone`'s turn and place, a `Hand`, a `Foot`, a `Layer`'s weight, a `Gaze`'s eyes and lids), what a `Swing`
swings, a `Light`'s energy, range, cone and fog, a burst of specks' age, and a
material's `clock()`. Between two steps a clip is read at a sixteenth of a step, and
at a step as it always was; things on one clip at one moment share its pose either
way. Each is written for the drawing alone and put back, to the bit, before anything
else runs: no step, checksum, recording, script or physics ever reads one. Not drawn
between, but as it is: a thing that was not there the step before, a clock that went
back or was set ahead (a clip started again), a thing that jumped (more than 8 metres
in a step in 3D, 128 units in 2D, or a quarter turn), and numbers that are about
something else than the step before (another clip, another joint, another thing it is
under or holds, a lamp put out or lit), so a camera cut or a thing put somewhere else
is not swept across the screen. Nor is what no rule tells from a choice: a material's
`p0` to `p15` and a colour are as the last step has them, so a shader that is told
where a joint is reads it up to a step ahead of the joint.

A look is not drawn between either. While the game holds a pointer (`input.capture`),
each thing with a `Camera`, and each thing it is under, is drawn turned as its newest
step left it, and only its place is drawn between: turned between, the mouse's motion
would show up to a step late. Measured on `fixtures/orbit`'s recorded turn by the mouse,
as the clock paces pictures at 60 and 120 Hz from four phases of a step, the camera's yaw in
a picture was
0.625 of a step (10.4 ms) behind its newest step on average and a whole step (16.7 ms)
at worst; it is now none (`a_live_picture_of_a_looking_eye_is_drawn_at_its_newest_step`).
At 120 Hz the look then turns on every other picture, at the step's rate, which is what
a first-person game wants over a smoother view that answers later.

Only a live picture in a window is drawn so. A held page (`?hold=`), one whose clock the
page drives or that asked the game anything since its last picture, a picture read
back (`frame.capture`, `--shot`, `--picture-at`) and a game paused or stopped by a
failed script are drawn at the step itself, as before. Playing with peers draws the
step itself too.

A frame's time is the display's: on a page the time the browser gives its frame
callbacks (`requestAnimationFrame`'s, the moment the refresh began), on a desktop and a
phone the frame's start kept on the display's beat (`frost_platform`'s `on_beat`: a
whole number of refreshes after the frame before when it is within a quarter of a
refresh of one), so the work a frame waits behind does not make its motion uneven. A
page that reads `frost.timings` finds `c N picture.behind`: how far behind its last
step the picture was, in thousandths of a step.

Measured in headless Chrome (2400 by 1300 points at two pixels a point; Keepfall played
with clicks, 25 seconds a run; displays of 120 and 144 Hz emulated by the page's frame
callback): how much game time each new frame showed, against the time it was shown
for. Before, at 120 Hz half the frames showed nothing new and the others two
refreshes' worth (on average 8 ms off a frame's own time); at 144 Hz 0, 1.2 or 2.4
refreshes' worth; at 60 Hz with the processor slowed four times, one frame in five
showed nothing and as many two steps. Now every frame shows its own time, to 0.02 ms
at the 95th percentile, in each of those and with no cap at all. The cost, measured
alternately in the same runs: no difference in a frame's time beyond the run-to-run
spread (about 2 ms on a busy machine); natively 0.15 to 0.2 ms a picture to draw
between, in Keepfall's 443 bodies.

## The render scale

In a 3D game the scene is drawn smaller and brought up to the frame:

1. Every pass of the frame graph that wrote `frame` writes a target of its own instead,
   `frame.scaled`, at scale × the frame's pixels each way.
2. `resample`, a built-in effect, brings it to the frame, read smoothly between its pixels
   (bilinear).
3. A last pass that draws layers into the frame stays as it is, after it, at the frame's
   own size.

So the interface, text and every 2D thing of a 3D game's last layers are sharp at any
scale.

- **A 2D game is drawn as ever.** Its layers are its whole picture, and pixel art
  resampled is not what its author drew. `frame.scale` is kept and read back and scales
  nothing.
- **Every target sized by the frame follows** (`frame`, `frame/4`): a bloom's quarter is
  a quarter of the scaled scene, the depth is the colour's size, ambient occlusion reads
  the depth it was drawn with. A target sized in pixels (`size = 64`) keeps its size.
- **Antialiasing** (`msaa = 4`) is of the scaled scene: four samples of each smaller
  pixel, resolved before the scene is brought to the frame.
- **A graph the game declares** is scaled by the same rule: all but a last pass of layers
  into the frame. A graph with no such last pass has everything scaled.
- **Picking is in the frame's units at any scale.** `screen.ray`, `screen.project`,
  `frame.at`, `frame.in` and the pointer read the camera and the frame, never a target.
- **A picture is taken at the scale in force**: a shot, `frame.capture`, a player's own
  picture. At scale 1 the game is drawn through the graph it always had, with no target
  and no pass added, so no kept shot changes. Going to or from 1 makes the scaled
  graph's pipelines once; any other change of scale compiles nothing.
- **Between devices** a scaled scene's pixels may differ by a level where `resample`
  reads between two pixels, as any smooth read may; the interface over it does not.

### The pixel budget

A browser's canvas, and a desktop window maximised or full screen, has the screen's every
pixel. A large screen at two pixels a point is twelve million, thirteen times a 1280 by 720
frame, and a 3D scene with antialiasing, ambient occlusion and a bloom drawn at that size
takes a fast graphics card 30 ms a picture.

So in a page and in a shipped game's desktop window the scene of a 3D game is drawn with
**at most 2560 by 1440 pixels**:

- A larger canvas or window draws it at the scale that fits (above, at the smaller of that
  and the game's own), and its interface and text over it at the canvas's every pixel.
- While the pictures come less often than 60 a second (or the game's `[window] fps`, when
  that is fewer) and the processor's own work is not what holds them, the scene is drawn
  with fewer, a step at a time, down to 1280 by 720.
- The scale is always one of 1, 0.75 and 0.5 each way (`frost_remote::SCENE_SCALES`), the
  largest that fits: an even ratio of the canvas's pixels, so the scene's pixels land
  evenly on it when it is brought up (at 0.5 each is two by two of the canvas's). A scale
  such as 0.54 lays them unevenly, and a small bright highlight shimmers as things move.
- No step goes below 0.5, the least the renderer draws; a canvas of 4800 by 2600 is drawn
  at 0.5 from the start.
- Once they keep that pace, a step up is tried after four seconds. One that misses is
  taken back within a dozen frames, and the next waits twice as long (up to a minute), so
  the picture does not swell and shrink.
- Each change is a line the player prints (in a page, in the console): `the 3D scene is
  drawn with at most N pixels`.

- A canvas or window of 1280 by 720 pixels or fewer is always drawn whole, as are a game
  held at a step (`?hold=`, `--hold`) and a page whose clock the page drives: so is every
  picture a test takes.
- Only the picture follows. `frame.scale()` reads what the game asked, no step of the
  world changes, and a page plays the same checksums at any size.
- A 2D game is drawn as ever, at every pixel of the canvas.
- A phone has no budget: its screen is within the most. The windows of `frost dev` and
  `frost run` draw the scene at the game's scale, as before.
- `scripts/frame_times FROST GAME.toml` plays a game at that size in Chrome, by both web
  players, and on the desktop at 4096 by 2218, and fails when a frame takes longer than the
  maintainers' numbers in `scripts/frame_times.toml` allow; the release's proof runs it on
  Embers.

Measured on an M4 Max in headless Chrome, a window of 2400 by 1300 points at two pixels a
point (4800 by 2600), 30 seconds each: a 3D island game went from 29.5 to 58 pictures a
second on WebGPU and from 26 to 59 on WebGL2; a 3D arena game from 32.5 to 58 and from 24
to 59. Half a second of each is the loading.

> **Not yet.** Sharper ways up (a contrast-adaptive sharpen after `resample`, or an
> upscaler that reads the frame before) fit where `resample` is: one more effect between
> the scene's target and the frame. None is built.

## Pixel-perfect

`[window] pixel = true` draws a 2D game's world as pixel art is drawn: at the frame's own
pixels (`[window] size` is the reference resolution), shown at a whole number of the
screen's pixels to each of them.

```toml
[window]
size = [320, 180]
pixel = true
```

- **The fit.** The frame is shown as large as a whole number of pixels to one of its own
  allows (on a 1920 by 1080 screen, 6 to each of 320 by 180), in the middle from a whole
  pixel, with bars of `background` on every side that is left (the odd pixel goes below
  and to the left). On a phone that is inside the safe area, as any frame. A window
  smaller than the frame shows it smaller, as without pixel mode: not pixel-perfect.
- **The world.** Everything without `Screen` is drawn as if into a picture of the frame's
  size and then scaled up: the camera and every quad's edges on whole units, and each
  pixel of the screen showing what the middle of its frame pixel shows. A sprite moved or
  a camera that follows by fractions steps a whole frame pixel at a time and never
  shimmers. A turned sprite, a sprite scaled by 1.5, a zoom of 1.5, specks, tiles and
  world text are stair-stepped at the frame's pixels: no pixel is ever finer than the
  frame's. Pictures are read by their nearest texel whatever `filter` says.
- **Text and interface.** Things with `Screen` are drawn at the screen's own pixels, in
  their layers among the world's as ever. The built-in font keeps each of its pixels a
  whole number of the screen's (`size` 1 is one frame pixel to a font pixel, so it
  matches the art), placed on the screen's pixels; a `Font` style is laid out for the
  screen's pixels and is sharp at them.
- **Shapes** (`Shape`, and boxes with `Corners`, `Border` and the like) in the world are
  placed on whole units and drawn at the screen's pixels, with their smooth edges: they
  are not stepped.
- **A `Mask`** in the world is cut as at the frame's pixels too: whether a frame pixel
  shows what is under it is its picture's alpha (times its colour) at that pixel's
  middle, half or more, so its edge steps with the things under it (`pixel_mask.wgsl`).
  A mask with `Screen` is cut at the screen's pixels.
- **The same picture everywhere.** Natively and in both web players every pixel is the
  same byte (`fixtures/pixel`, three canvas sizes, held by the web tests). A turned edge
  that passes within a millionth of a frame pixel's middle may land on either side of
  it on another device, as any turned edge may.
- **What it costs.** Nothing in a game without it: its player has none of the shader
  text, and `frost export` gives it only to a game that asks (`pixel`). With it, one
  more pipeline: the quads of the world grown by a frame pixel each way, whose pixels
  outside the quad draw nothing.
- Not with `fit = "fill"` or `space = "3d"`: both are refused as the project is read.

## Tiers

A quality tier is a named table of the project file that writes, for the game drawn in
it, keys the file has without it. It adds no setting of its own. This file has a high
tier that changes nothing and a low one:

```toml
[render]
msaa = 4
bloom = {}
ao = {}

[tiers.high]            # writes nothing: the file as it is

[tiers.low]
fps = 30                # [window] fps
scale = 0.6             # [render] scale
msaa = 1                # [render] msaa
bloom = false           # the file's [render] bloom is not drawn
ao = false              # nor its [render] ao
shadows = false         # [render] shadows: no light casts one
cascades = 1            # [render] cascades: a sun's map whole, its cascades left out
lights = 32             # [render] lights: the 32 that give the view the most light
```

| Key | Is | In a tier |
| --- | --- | --- |
| `fps` | `[window] fps` | The most pictures a second, 0 to 240 |
| `scale` | `[render] scale` | 0.5 to 1 |
| `msaa` | `[render] msaa` | 1 or 4 |
| `bloom`, `ao` | `[render] bloom`, `ao` | `false` leaves the file's out; a tier adds none the file has not |
| `shadows` | `[render] shadows` | `false`: no shadow map is drawn and every light shines as one that casts none |
| `cascades` | `[render] cascades` | 1 to 4: the most cascades a sun's map is split into; a phone's tier says 1 or 2 |
| `lights` | `[render] lights` | 1 to 144: the most point and spot lights a frame is lit by; a phone's tier may say fewer (not yet measured on a phone) |

A game starts as its file is written, in no tier.

- `frame.tier("low")` (`Frame.Tier` in C#) asks for the whole tier by the same route as
  `frame.fps` and `frame.scale`. The cap and the scale become the tier's (the file's own
  where the tier writes none), and the scene is drawn through the graph the tier's keys
  make.
- `frame.tier()` answers the tier's name, nil in none.
- A name the file has not is an error that lists the names it has.
- A game names at most 16.

- **The rule for reading holds**: a tier is what was asked, in no checksum, kept by a
  snapshot only so a script reads it back; the same steps run in any tier.
- **A player's tier is one name in a save**, asked for when the game starts.
- **`frame.fps` and `frame.scale` after a tier** change that one number and leave the
  tier; asking for the tier again puts its numbers back.
- **A tier's graph is made when it is first asked for**: its pipelines once, at the
  switch (a settings menu's moment), as a change of scale to or from 1 makes its own.
  Nothing is compiled after that.
- `game.info` and `profile.summary` answer `display: {fps, scale, tier}`; `frost profile
  --tier low` measures the game in a tier and its verdict names it.
- A saved change to `[tiers]` under `frost dev` starts the game again; a saved change
  to `[render]` is taken in place, in the tier the game is drawn in.

> **Not yet.** Not in a tier yet: a cap on how many lights are drawn, and which cooked
> pictures a player loads (a size cap per tier is the cook's and the export's work).

### Adapting to the card

A game can let its player step down through its tiers by itself while the graphics card is
behind, and back up when it catches up. One key turns it on:

```toml
[tiers]
adapt = ["medium", "low"]   # best first: the steps down past the pixels

[tiers.medium]
msaa = 1
ao = false

[tiers.low]
scale = 0.5
msaa = 1
ao = false
bloom = false
shadows = false
```

- **Off unless the game asks.** With no `adapt` a game is drawn and weighs exactly as
  before: its player is built without this (`frost export` gives the `adapt` part only to
  a game that writes the key).
- **One ladder with the pixel budget.** The [pixel budget](#the-pixel-budget)'s steps come
  first (a large window or a page: 1, 0.75 and 0.5 each way), then each tier the key names
  in its order. On the way up the tiers are left first, then the pixels come back. A phone,
  and a window of 1280 by 720 pixels or fewer, has no pixel steps: the tiers are the
  ladder.
- **The same reading of the frames.** A step down is taken when the median gap between
  shown frames, over 30 frames, is a quarter later than due (a sixtieth of a second, or
  the cap in force when that is fewer) and the processor's own work is under half of it:
  late for the card, not for the scripts. A step up is tried when they keep their pace
  (within a tenth), four seconds after the last change; one that misses is taken back
  within a dozen frames, and the next waits twice as long, up to a minute, so it never
  flips back and forth. Four frames after each change are not read, and a gap over a
  quarter of a second (a load, a window away) starts the count again.
- **It starts as it starts today**: as the file is written, in no tier.
- **The game's choice wins.** A tier the game asks for (`frame.tier`, a settings menu, a
  save) is drawn, and nothing adapts from then on.
- **Only the picture follows.** The tier drawn is the presenter's and the painter's: the
  world, its checksum, a snapshot and what a script reads back (`frame.tier()` answers the
  tier the game asked, nil in none; `frame.fps()`, `frame.scale()`) are the game's at every
  tier. A tier's own keys are drawn over what the game asked, so a tier's `fps` caps the
  pictures while it is drawn.
- **Never in a recording, a test or a picture.** Only a player playing live input adapts:
  `--measure`, a held step (`--hold`, `?hold=`), a page that drives the clock, `--picture-at`,
  `frost run`, `frost test` and every shot are drawn as the game asks.
- **It says which tier and why.** Each move is a line the player prints (in a page, in the
  console): `drawn in tier `low`: the frames came 33.4 ms apart against 16.7 ms due, 2.0 ms of
  each the processor's: the card is behind`, or `drawn as the game asks: the frames kept their
  pace, ...`. The profiler's level `adapt.tier` holds the tier's place. A picture an editor
  or a tool takes (`frame.capture`, a shot) is never adapted, so it is drawn in the tier
  `display.tier` names.
- **A tier's graph is made at the switch**, as a settings menu's is: the first frame
  after a move can be long, which is why the frames after a change are not read.

What the frames are read by: the time between pictures shown and the processor's work in
each, on every platform. A frame capped by the display's refresh (vsync) says only that it
was on time, not how much room was left, which is why a step up is a probe that is taken
back when it misses. The card's own timestamps, where a device has them (the profiler's
`gpu_ms`: Metal on a Mac and an iPhone, most Vulkan phones; not WebGL2 or WebGPU in a
page), are not read yet: they would let a step up be judged before it is tried.

## Not built

- Adapting by the card's own timestamps ([above](#adapting-to-the-card)).

- A frame rate told to an iPhone when a script asks another (above; Android is told).
- A picture taken at another scale than the one in force.
