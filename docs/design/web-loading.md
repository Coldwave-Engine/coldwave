# A web export that starts on its first scene's files

Status: design, written 20 Dec 2026. Sections 1 to 4 are built (phase 1);
5 to 7 are phase 2. Section 8 (models) is built.

Today `frost export web` makes the page fetch every file of the game before the first
frame: a large 2D game of four floors is 34.6 MB of game files with gzip. The page should
start on what the first scene needs and fetch the rest while the game plays. The goal for
that game is a first play of 8 to 10 MB; the target is 15 MB or less.

The whole design is one idea: **a file of the game is here, or on its way. Of one on its
way the game knows, from the start, everything the world can ever read of it; its pixels
and samples come later, and when they come they are taken in the way a saved picture or
sound is taken in by `frost dev --web`, which never touches the world.**

## 1. What the world can read of a picture or a sound

Loading must never change world state or the step, or a recording stops replaying. So
first: what of a picture or a sound does the world read?

- A picture's **name**: a sprite naming a picture the game does not have stops the step
  (`Painter::check_images`). A picture on its way is a picture the game has.
- A picture's **size**: a text's icon is as wide and high as its picture, and
  text is measured by the interface's layout (`frost_ui`, written into the world) and by
  scripts. So a picture on its way is known by its size.
- An atlas's **frames**: clips name them and `missing_frame` refuses a frame the atlas
  lacks. Phase 1 keeps every atlas in the first files (section 6).
- A sound's **name** (`Sounds::ask` refuses a sound the game lacks) and whether it is
  **streamed** (an Ogg Vorbis file over ten seconds, which `sound.play` refuses). So a
  sound on its way is known by its rate, channels, length and whether it is Ogg.

Nothing else: pixels are read only by the renderer and by the protocol's questions of
what is at a point (`frost_render`'s `hit.rs`, which a player does not have), samples only
by the mixer and the page.

## 2. The split, and the file that says it

**The one rule** (`Session::later_files`, `frost_remote/src/later.rs`): a file waits when
it is one of the project's lone pictures (PNG, JPEG or KTX2, whether the game gives the
KTX2 file or the export cooked the picture into blocks; not an atlas, not one with a 2D
normal map beside it, not one a material or a model reads, which are read with what draws
them) or sounds, **and** the first scene does not
need it, **and** it is larger than `SMALL`, 32,000 bytes deflated. Every other file (the
project, scenes, scripts, data, fonts, models, atlases, and every small file) is first.

*What the first scene needs* (`Session::first_need`), derived from what the game does, not
from a list a person keeps: every picture the world names and every sound asked for at
step 0, after `on_scene` (sprites, tilemaps, cookies, skies, emitters, text icons; the
title music a script starts there), and, in a game with a recorded run, at every step of
that run until its first scene ends: the sounds a player's input plays in the first scene,
and what it spawns. Whether `sound.play` is reachable from a handler cannot be decided by
reading Luau, so the recording is what says it; a game with no recording has step 0 and
the size rule, and a sound that is small never waits.

*Why 32,000 bytes.* A file that waits costs a request of its own later; one sent with the
first files costs its bytes now. Under Lighthouse's mobile profile (150 ms a round trip,
1.6 Mbit/s, the profile its mobile scores are measured with) one round trip carries
1.6384e6 / 8 × 0.15 = 30.7 KB, so below that sending it first costs less than the trip a
fetch of its own spends, and waiting saves nothing a person notices. Measured on the
templates (section 7), deflated: of 76 sounds, the effects are 0.2 to 35 KB and the themes
55 to 66 KB (Embers' dusk 48 KB); of 32 pictures, all but two are under 14 KB (Embers' flags
and sky, 54 and 92 KB, drawn in its first frame). Over the threshold are music and large
art: what a round trip is worth deferring.

For each file that waits the export writes one entry into `later.toml`, beside the
project file, in the fetch order:

```toml
[[file]]
name = "art/bg/bg_f3.png"
sha256 = "9c1e..."
picture = [2048, 1152]

[[file]]
name = "music/m_f2.ogg"
sha256 = "41d0..."
sound = [44100, 2, 4233600, 1]   # rate, channels, moments, Ogg
```

`later.toml` is one of the first files, and says `later = 1` at its top: a game's own file
of that name, which says no such thing, is the game's and says nothing here. In a pack it
is sealed with the first files. A file it names is held to its `sha256` by whatever host it
comes from, a pack's or a loose export's (`Source::sealed`), so the pack's seal reaches the
files outside it and a stale file is refused before it is taken in. One that arrived and is
refused, or does not decode, is the error it is: at load the game does not start, and when
it arrives later the player says it was not taken in; only one that has not arrived is
kept by its head. The page decodes a WAV file it fetched later only once the engine says
it took it in (`sound here`), so bytes the engine refused never reach the browser's audio.
The waiting files are sealed too, in the order of `later.toml`: `later.1.pack`, `later.2.pack`
and so on, each of 5 MB of files. A loose export writes each under its own name, fetched with
each part escaped (`art/level%232.png`).

**One folder for every host.** Some hosts refuse a file over 25 MB, some a folder of many
files, and many send a file they do not know as it is, not compressed. So every pack for a
page is gzipped whole (its texts are then not deflated inside), and one over 24 MB is written
in pieces (`game.pack`, `game.2.pack`). The page unpacks each as it comes, off its own thread
(`DecompressionStream`): by its first byte, not by the reply's headers, so a host that packs it
again, or that has unpacked it, serves the same game. `frost pack list` reads them. The
player's file lies there twice, as `frost_player.wasm` and gzipped: the page asks for the first,
and when the reply names no `Content-Encoding` it drops it and takes the second, for one more
round trip. A host that compresses by Brotli keeps its smaller one. With `--compressed` the
packs are not gzipped, since each file then lies there as `.br` and `.gz` for the host to serve.

**Something of the game at once.** The page's loader is the game's first picture, `still.jpg`: some
10 KB that the export draws (`export/still.rs`), so it is on the screen with the page and the
player's megabytes come behind it. It is softened, so the real frame is the same picture made sharp and not
another one. How far the page is, is told once (`progress`, `web/index.html`) and to any loader alike: bytes over the
line and no guess, so it never stands at 99 %; when they are all here the stage says `starting`.

**Art still on its way, in the game's own interface: designed, not built.** A game may want a
small sign while its later art comes. A script must not know: it would branch on when a file
came. So the smallest way is a part with no field, `Arriving`, on an interface node: the
renderer leaves the node out of the frame when nothing is on its way, as it draws a clear
picture for one not here. The world, its checksum, the layout and every script see the node there the whole
time; a button cannot be one (what can be pressed is the world's). It costs one word a frame reads
beside `Painter::on_its_way`. It is built when a game asks for it.

An override, `[export.web] preload = [...]`, is not built: the rule is right for every
template (section 7), and a game that wants a file sooner can name it in its first scene.
It is added only if a game shows the need.

## 3. Missing until loaded

The loader reads a waiting file as any other. When the host does not have it yet and
`later.toml` names it, the loader keeps it by its head instead of failing:

- a picture as a clear picture of its size (`Painter::on_its_way`, `parts/atlases.rs`). It is known, measured
  and framed, and draws nothing: every path that draws a picture (sprite, tilemap, icon,
  cookie, sky, emitter) draws it with no change and shows nothing. It costs what the
  picture costs as pixels once loaded, no more; one that arrives in blocks then costs
  its blocks.
- a sound as a clip with its facts and no samples (`frost_audio::Clip::on_its_way`). A
  request for it is told to the page, which has no buffer for it and drops it (and starts
  the music asked for last once it arrives), as it does for sounds before the first press;
  a desktop's mixer plays its no moments as nothing.

The first time the world names a picture on its way, and the first time a step asks for a
sound on its way, the player prints one line (`art/bg.png has not arrived yet: drawn as
nothing until it does`). Printing never touches the world.

Only a host's files can be on their way: a game read from disk or from memory reads no
`later.toml`. A game with a file of its own by that name is exported whole, as before.

## 4. Arrival, and why replays stay exact

The page asks for the first files, the player and its script at once, side by side: none of
them waits for another, and the script runs when the first files are here. It fetches the
waiting files in `later.toml`'s order, two packs at a time (four loose files), only once the first files and the
player's last byte are in, so none shares the line with what the game starts with. A pack is read
as it comes, its list first: each file in it is the game's as its last byte arrives. The
order is the page's own rule; the browser is told the same (`priority`), and may not hear it. Each that arrives is handed to the player exactly as `frost dev --web` hands
a saved file (`frost.file(name, bytes)`, `player_file`), and between two frames the player
takes it in (`Player::take_changes`, `Session::file_changed`): a picture is decoded, or a
KTX2 file waits for the device to be made into its blocks as at a load, and
replaces its clear stand-in (`Changed::Redrawn`), a sound replaces its stand-in clip
(`Changed::Swapped`; `Sounds::swap` refuses only a clip that changed between streamed and
not, which the head rules out). Neither touches the world.

So the step reads only what section 1 lists; all of it comes from the head before the file
arrives and from the file after, and they are the same values (the head is written from the
shipped bytes by the same code that reads them). When a file arrives, in what order, and
whether it arrives at all changes what is drawn and heard, never a world. `frost.reset()`
and `frost.seek(n)` load again from what is here and the heads of what is not: the same
world. A recording made before this (0.5.x) replays as before: no step, component or
recording changes.

Tests: `frost_remote`'s `tests/later.rs` plays Arena's recorded run (its foes' picture and
every sound on their way) with the files arriving at step 1, never, and one at a time in
the reverse order, and requires the checksum of every step to be the run's with every file
here; it seeks and resets with half of them here, and holds a pack to the SHA-256 of a
file beside it. `frost_cli`'s `a_web_export_fetches_first_...` holds the split of a
template, loose and packed.

## 5. Progress

The page's loader counts and shows only what it waits for: the player and the first files
(`sizes` in the page). It goes with the first picture as before. The rest is counted in
`frost.later = { files, arrived, received }`, and `frost.fetched` is a promise
kept when every waiting file is in, for a page that wants to show it or a test that waits
for it. A held step (`?hold=N`, a check's picture of the game at step N) starts the player
only once every file is here, so the picture is the whole game's, and not at all when one
did not arrive: it says so. `frost export web` lists the waiting files apart in what it
says each browser downloads, and `--compressed` packs them as it packs the rest. What is
counted is the bytes over the line, as they are in the folder. Phase 2: an optional
thin line under the game while files are still coming, by
`[web] loader`.

## 6. Phase 2

- **Atlases.** An atlas's frames are world-relevant and its pages are not. Split `NAME.vatl`
  into its frames (first) and its pages (later): the VATL format already writes the frames
  before the pages, so the head is the bytes before the first page.
- **Fetch order by first need.** Order `later.toml` by the step each file is first named in
  the game's recorded run, when it has one, instead of the project's order.
- **Music streaming.** A streamed Ogg (over ten seconds) is fetched as a stream and handed
  over in parts; the engine already decodes such a sound a part at a time
  (`ogg::pour`) and the page already fills a buffer a part at a time (`frost.given`), so the
  music starts once its first seconds are in. Until then it is a sound on its way.
- **Models** (glTF) and their pictures, for 3D games such as Embers: section 8.

## 7. Measured

`frost_cli`'s ignored test `first_play_bytes` (`cargo test -p frost_cli --bin frost
first_play_bytes -- --ignored --nocapture`) prints the game files a page fetches before its
first frame (the pack, with gzip), before this and now. The players (0.5 to 1.2 MB with
gzip) are the same bytes either way and left out. 20 Dec 2026, Apple M4 Max:

| game | before | first play | while it plays |
| --- | ---: | ---: | ---: |
| pong | 8.7 KB | 8.7 KB | 0.0 KB (0 files) |
| platformer | 113.3 KB | 113.3 KB | 0.0 KB (0 files) |
| arena | 74.7 KB | 74.7 KB | 0.0 KB (0 files) |
| breaker | 93.1 KB | 93.1 KB | 0.0 KB (0 files) |
| shooter | 115.5 KB | 54.2 KB | 59.1 KB (1 file: its theme) |
| ballast | 109.8 KB | 109.8 KB | 0.0 KB (0 files) |
| flint | 228.1 KB | 228.1 KB | 0.0 KB (0 files) |
| blank | 2.8 KB | 2.8 KB | 0.0 KB (0 files) |
| embers | 283.9 KB | 283.9 KB | 0.0 KB (0 files) |

The templates are small games: their files are small or played in their one first scene,
so they are fetched first, as they should be. What waits is large and later: Shooter's
theme, which its title does not play. The gain is in games with large art and music over
several scenes. Embers keeps its bytes first: its models and their pictures (section 6), and
its sounds, played in its one scene. The large 2D game above is not in this repository, so it is not measured here.

## 8. Models: small pictures first, then what is not drawn yet

**What the world reads of a model**: that it exists (its name), its rig and clips (`Pose`,
`bone`) and its corners. Physics is given the corners of every model the project lists, before
the first step, so that a script may give any thing a `Collider` of its shape: **no listed model
can wait** without moving the world. It never reads a picture, nor a level of detail. So two
kinds of file wait:

- **A picture inside a model** over `SMALL`. The export takes it out of the cooked model into a
  file of its own beside it (`cat.glb.0.vtex`, the bytes unchanged), and leaves the level of 64
  pixels in its place, as a PNG file, with that file's name (`Image` with both `file` and
  `cooked`). `later.toml` has its size.
- **A level of detail** (`cat.lod1.glb`) over `SMALL`, whole, unless a thing or a text of the game
  names it as a model of its own. `later.toml` says `level = 1`, the finer model is drawn until it
  is here, and then `Painter::level_here` takes it in without loading the game again.
  Its pictures, whole and inside it, go to the card one a frame, and it is drawn once the last is
  there (`Levels::unpainted`): the finer model is drawn meanwhile, so nothing is seen of it.
  It travels without its clips: a pose plays the near model's (`posing.rs` finds a rig by
  `Mesh.file`), and nothing reads a level's own.

**Order**: sounds and 2D pictures as before, then the levels, then the models' pictures,
smallest first: more things sharpen sooner that way.

**Sharpening** is the view ring's ledger (`ring.rs`), no second one: an entry has `here`, the
finest level whose bytes are here. Nothing finer is decided until the file arrives and `here` is 0.
Such a picture is then made off the frame, with a view ring or without, and seen one level finer
every six turns (`Painter::sharpen`, by a view of the one texture from that level on), a tenth
of a second each: nothing pops by more than one level. A picture asked for as it is (a shot, a
held step) is waited for and drawn as fine as it is, to the same bytes as the whole game's.

**Decoding**: the page gives a model's JPEG that arrives to the browser (`createImageBitmap`, all
conversions "none"), off its own thread, and keeps the bitmap in `frost.pictures`. The WebGPU
player takes it onto the card from there, one a frame, past its own memory (`Gfx::read_by_page`,
`browser_page.h`), and the card makes the smaller levels with the sum `halved` uses, colours in
linear light (`shaders/halve.wgsl`; the mesh shader brings a normal to length one after it is
sampled). The page trusts the browser once it has read a JPEG of 499 bytes rightly, whose
profile swaps red and blue; else, and where there is no such reader, our reader takes every
picture. So it does in the WebGL2 player, in a page that holds a step, after the device was
lost, and for a picture asked for coarser than whole by a `[stream]` view. Native programs
change nothing. In `fixtures/viewmodel`, three JPEGs and a normal map among them, 88 of 691,200
values are more than 2 from our reader's picture, by at most 8 (`tests/web/later.rs`).

**No frame does it all.** What a page fetched arrives together, dozens of files at once from a near
host. A frame takes them in, in their order, for 4 ms, and one model at most (`take_changes`); those
left are still on their way. Our own reader has only the page's thread: a picture is one job that
decodes it and one that makes its smaller levels, each in a frame of its own (`arriving/jobs.rs`).
The decoder reads a JPEG in one call, so the longest frame is that call and the frame: some 25 ms
for 1024 pixels a side in WebGL2, measured on a loaded M4 Max. The browser's reader would be off the
thread, but its pixels are not ours (above). A large 3D game, page and server on one machine, one
or two visits each at loads of 15 to 28, frames over 33 ms after the first picture: in WebGPU up to
270 ms within the first half second, now 72 and 46 (the card finishing the first picture itself),
then 34 and 35; in WebGL2 41 to 118 ms every sixth frame for 4 s, now about ten of 34 to 47 in all
that time. A picture read back waits for all.

**The first picture makes its own shaders alone.** Every mesh pipeline a game can draw with is asked
for as it loads, and each has a text of 50,000 characters or so. Pipelines waited to be drawn with,
their modules did not: 329 modules for 44 pipelines in a large 3D game. In WebGL2 naga read them all
(1.4 s); in WebGPU the page's writes to the card waited behind them (1.1 s). A module is now made when
a pipeline of it is first built. After the first picture the others are made one a frame: in WebGL2 in
a frame with time left for it (`gfx/modules.rs`), in WebGPU as their pipelines are asked for ahead
(`browser_later.h`), so one first drawn late finds its module there. With the splash a first frame does
not wait for a coat of fur either: the frames it covers grow it. That first frame, two visits each at
loads of 8 to 21: WebGPU 2,146 and 2,318 ms, now 547 and 539; WebGL2 2,617 and 2,519, now 535 and 537.
Ready-made GLSL was looked at and left: wgpu 30 takes it without the reflection its WebGL2 backend
binds by, and some 145 ms are left to win.

**The world stays the same.** The first test (`frost_cli`'s `export/tests.rs`): a recorded 3D run,
a rigged gun held by rigged arms, with every waiting file arriving at step 1, never, and one a
step with the last first, each step's checksum the run's; the same after a reset and a seek with
half of them here. A second (`parts/arriving/tests.rs`) holds that each picture is seen one level
finer at a time and ends on the very pixels of a game that had them all.

**Measured** (23 Dec, headless Chrome, WebGPU, 20 Mbit/s and 40 ms; sizes with gzip; a machine at
load 35 to 58, one to three visits, so the times are rough):

| | before the first picture | while it plays | first picture |
| --- | ---: | ---: | ---: |
| a game for many players | 48.8 to 16.4 MB | 32.9 MB | 23.4 and 28.7 to 10.1, 10.3 and 11.3 s |
| a hat with one JPEG of 6 MB | 6.7 to 3.1 MB | 3.7 MB | 3.7 to 1.6 s |
| `fixtures/viewmodel` | 3.5 to 3.1 MB | 0.5 MB | 1.8 to 1.6 s |

In the large game every file is here 20 s after the first picture. Of 1,082 frames meanwhile 18 took
over 50 ms, the worst 117, with our reader; with the browser's 8 of 1,154, the worst 83. Of its
16.4 MB, 10.8 were shapes, rigs and clips. A shape's numbers are kept by column since
(`frost_assets/src/streams.rs`, VMSH 7), every bit and every vertex's place as before, so that
physics, recordings and pictures are the same: its 50 models are 6.8 MB with gzip where they
were 12.4, and read in 61 ms where it took 21 (natively, all of them). A game that fills its
screen is loaded once (`frost_platform::screen`), where it was loaded in the project's frame
and again in the page's.
