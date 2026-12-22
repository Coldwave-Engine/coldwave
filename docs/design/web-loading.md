# A web export that starts on its first scene's files

Status: design, written 20 Dec 2026. Sections 1 to 4 are built (phase 1);
5 to 7 are phase 2.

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
The waiting files are written loose beside the pack, and fetched by their names with each
part escaped (`art/level%232.png`).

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

The page fetches the waiting files in `later.toml`'s order once the first ones are in, a
few at a time. Each that arrives is handed to the player exactly as `frost dev --web` hands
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
says each browser downloads, and `--compressed` packs them as it packs the rest. Phase 2: an optional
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
- **JPEG stays JPEG.** The export writes a JPEG as the PNG of its pixels, because a player
  reads PNG only; a 506 KB key art JPEG ships as a 2.3 MB PNG. The player reads JPEG with
  the engine's own decoder (`frost_assets/src/jpeg.rs`, today the tools' alone), behind a
  feature only a game with a JPEG ships, as `basis` is for KTX2. The browser's decoder is
  not used: it is not the same pixels in every browser, and shots compare pixels.
- **Models** (glTF) and their pictures, for 3D games such as Embers.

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
