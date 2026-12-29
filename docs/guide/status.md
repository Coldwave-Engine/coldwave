# What works today

This page describes `frost` {{facts:engine.version}} {{facts:engine.revision}}, its {{facts:template_count}} templates and its {{facts:protocol_commands}} protocol commands.

Coldwave is before 1.0. This page says plainly what works and what is not built yet, so
you can decide whether it fits your game and plan around the gaps. When something here
ships, it leaves the page and gets a line in the [changelog](../../CHANGES.md).

## Where your game runs

| Where | How well it works today |
| --- | --- |
| macOS on Apple silicon | Fully tested: this is where the engine is built and checked |
| The web (Chrome) | Tested: WebGPU and WebGL2 builds, playing a recorded run to the same checksums as the desktop |
| iPhone | Tested in the simulator; no real iPhone yet; `--device --play` signs the app and starts it on your own iPhone; builds the `.ipa` for the App Store ([details](#iphone)) |
| Android | Tested in the emulator; no real phone yet; builds what Google Play takes ([details](#android)) |
| Linux | Tests passed on an earlier version, on Ubuntu 24.04 on arm64 with no graphics card; no download, built from source ([details](#linux)) |
| Windows, x64 | Early: built from source and run by hand as an experiment; no download, and no C# yet ([details](#windows-and-consoles)) |
| Consoles | Planned: a port needs an agreement with each platform holder first |

### The download and the licence

- Coldwave {{facts:engine.version}} is the current version; 0.5.0 was the first public one.
- Its download is for macOS on Apple silicon. It is not signed yet, so macOS needs its
  download mark taken off once ([install](start/install.md)).
- Coldwave is source available, under [the Coldwave License](../../LICENSE): free for any
  game, commercial included.
- What changed lately, version by version, is in the [changelog](../../CHANGES.md).

### iPhone

- `frost export ios` makes an app for the simulator. It is tested there.
- With `--device --play` it signs the app with your own development identity and starts it
  on your iPhone. We have not played a game on a real iPhone yet.
- `frost store build ios` writes the `.ipa` for the App Store, signed with your
  distribution identity.
- `frost store check ios --ipa` reads it back item by item.
- Haptics (`haptic.play`) are asked for in the simulator (iOS 27.2), all six kinds, and each
  call returns. A simulator cannot buzz, and no hand has felt them on a real iPhone yet.

> **Note.** The upload to the App Store is yours.

### Android

- `frost export android` makes an apk for arm64, signed with a debug key. It is tested in
  the emulator. We have not played a game on a real phone yet.
- `frost store build android` writes what Google Play takes: the `.aab` and an apk signed
  with your release key.
- Haptics (`haptic.play`) are shown in the emulator (Android 14): all six kinds are asked
  for, and the system lists each vibration. No hand has felt them on a real phone yet.

> **Note.** The upload to Google Play is yours.

### Linux

- Built from a fresh clone and tested on Ubuntu 24.04 on arm64, in a virtual machine with
  no graphics card.
- The counts here are an earlier run's, not taken again for {{facts:engine.version}}.
  With no graphics adapter all 2,666 tests pass, the fixtures' and templates' recorded runs
  to their checksums among them (268 skip what they draw, 139 what needs a browser).
- With Mesa's software Vulkan (llvmpipe) the drawing tests run too, and 2,658 of 2,664
  passed: the 6 that fail compare pictures, kept on Apple's GPUs, that a software
  rasteriser draws a few pixels apart (71 of 138 games hold every picture).
- The assets cook to the same bytes as on macOS, and an exported desktop player runs.
- x86-64: every fixture's recorded run holds its checksum, run under Rosetta, and a moment
  saved on one of arm64 and x86-64 plays on to the same checksums on the other.

> **Not yet.** A real GPU, a window, sound from a device, the web export. There is no
> download for Linux: [build it from source](start/install.md#or-build-it-from-source).
> Reports are welcome.

### Windows and consoles

- **Windows, x64:** early. It is [built from source](start/install.md#or-build-it-from-source)
  and has been run by hand, as an experiment. No test suite is known to pass there, a build
  with C# does not link yet, and there is no download. Reports are welcome.
- **Consoles:** planned. A port needs an agreement with each platform holder first. The
  engine is built for it: no JIT, portable C and C++ only.

## Coming next

Being built now, and not in `frost` yet:

- The rest of the engine's effects: cards and `Mesh.shadows`.
- The profiler's next parts: a performance bisect, export to trace viewers, numbers from
  browsers and phones.
- Real-time drawing of the largest scenes ([performance](performance.md#what-is-not-fast-yet)).

## Rendering

- Each frame lights up to 144 points and spots that reach the view (`[render] lights`), the
  most light first; more are left out, fading as they near the best left out. Of them at
  most two points and two spots cast shadows, beside the sun: one spot with a map of its
  own, the others in a shared atlas. A light cannot yet be baked only.
- On WebGL2 a lit pipeline binds at most sixteen pictures; with baked light the engine's
  own and a material's two (or a flat mirror's) take all sixteen, so screen-space
  reflections do not reach a material with pictures of its own yet
  (`crates/frost_gfx/src/gfx/slots.rs`). Reflection probes live in the baked grid's own
  texture and need no slot.
- Screen-space reflections (`[render] ssr`, beside `taa`): a smooth surface reflects what
  the picture `taa` kept shows along its reflection, in place of the sky's, softer as it is
  rougher, none past roughness 0.6. What is off screen or hidden is read from the
  [reflection probes](guides/3d-rendering.md#reflection-probes) where the game bakes them,
  else the sky stays there. On the wet street (`stress/street/ssr.toml`,
  4 samples, so no depth fill) it adds about 0.75 ms to the lit pass at 1920 by 1080 (frame
  6.3 to 7.0 ms on the card's timers, M4 Max, release build, a busy machine; medians of
  five pairs, taken in December 2026 before the release, not again with its download) and about 1.9 ms at 3840 by 2160 (24.3 to 26.4). A material with pictures of
  its own traces none, so a scene whose every mesh is such a material is
  unchanged.
- Temporal anti-aliasing (`[render] taa`) steadies small lights and thin lines. It cuts
  the flicker of a moving camera by a fifth to nine tenths, not all of it: the share of
  pixels that blink (`scripts/blink`) falls from 1.0% to 0.76% on `stress/street/taa.toml`,
  and in four flights over film scenes from 3.1% to 1.9% (Otheryn), 2.7% to 0.8% (a river city),
  0.10% to 0.01% (Vaura) and 4.7% to 3.7% (Sennarow). The films' eight pictures a frame,
  with their motion blur, blink 1.9%, 0.7%, 0.03% and 2.2% over the same flights: TAA
  matches them on three and falls short on Sennarow, where what blinks is the near rock
  face sweeping past, which the films' motion blur smooths. Where mist or falling water
  covers a pixel it takes more of the new frame, which brings it nearer the film there
  (the river's waterfall 5.8 to 5.3 levels apart) for a little more blink (0.72% to
  0.76%). What it costs, by the card's own timers on
  an M4 Max in a release build (20 Dec 2026, a busy machine): `taa` itself 0.5 to 0.6 ms at
  1920 by 1080 and 2.0 to 2.4 ms at 3840 by 2160. Where the game has `ao` it shares its
  distance pass, and that is all (the river, the street: under 0.6 ms at 1080p). Where it
  has none, its own distance pass (3.2 ms in Otheryn at 1080p) fills the meshes' depth,
  so what it hides is never lit: Otheryn's lit pass falls from 12.1 to 8.2 ms, and the
  frame with TAA takes no longer than without (12.3 against 13.1 ms; 4K 25.9 against 24.8). It follows the
  camera and what a material's `vertex` moves by the clock (each surface's motion, drawn
  with its distance), and a first-person view model as it moves with the eye (drawn in
  the distance pass too: 0.1 ms more there at 1080p in `fixtures/viewmodel`), and since
  23 Dec 2026 a thing that moves by itself: a script's, a walker's joints, a swinging one, fur
  (`fixtures/swing/ghosts.toml`); a see-through part is followed as what is behind it. It softens a moving picture a little (the history is read through a
  Catmull-Rom curve); a sharpen after it was tried and measured to bring the flicker back
  (Sennarow 3.7% to 4.8%), so there is none. WebGPU in a browser and WebGL2 draw it as natively (a web test
  holds both to the native picture); no phone has drawn it yet.
- Light that bounces is [baked before play](guides/3d-rendering.md#baked-light), from what
  stands still, and with `live` [kept up while playing](guides/3d-rendering.md#live-light):
  a few probes a step traced again, so a lamp moved or a door opened
  changes the room over a few rounds; the same frames on every backend, WebGL2 included.
  On `fixtures/relight` at 1920 by 1080 on an M4 Max (release build, a machine at a load
  of about 60): the bake's probes and reflection probes cost the card about 0.3 to 0.6 ms
  a frame together. Live light is traced on the card where the device has compute (the
  desktop and WebGPU): about 0.35 ms of the card a frame and 0.2 ms of the processor at
  64 to 256 probes a step; WebGL2 traces on the processor, 0.8 to 1.9 ms
  ([the changelog](../../CHANGES.md) has the entry). Not measured on a quiet machine or
  a phone. Box-projected [reflection
  probes](guides/3d-rendering.md#reflection-probes) give metal and smooth floors what the
  screen does not show; one flat floor can mirror what stands on it.
- Light baked round the eye in open land sees one ground, the largest, of a world laid in
  several.
- No water. A scatter (`Scatter`) places rocks, bushes and trees over a ground at
  cook, and grass (`Grass`) grows on a painted ground near the camera, both moved by one
  `Wind`; grass casts no shadow, a swaying place leans rather than bends, and a scatter's
  places are never colliders. With `taa`, ground cover a scatter grows round the eye
  (`grown = true`) can smear a little in the wind. Text in the built-in font has no outline
  or soft shadow: a font style kept as distance fields has both.
- Of glTF, these are not read: a third UV set and colour sets, lines and
  points, material extensions but emissive strength, lights and
  cameras. `frost check` says each (`W0460`), with what the game will look like for it.
- A KTX2 picture is read; the engine does not write one for a model's pictures itself.
- The graphics card's time per pass is read where the device has timers: not on WebGL2
  or in the iOS simulator.

## Animation

- A model's node cannot be hidden.

## Physics

- A `"mesh"` collider is for level geometry (static or kinematic); a body that moves
  takes a `"hull"`, the convex hull of its model.
- A collider cannot be offset from its thing's `Transform` (put it on a child thing).
- Of 3D joints, a `"wheel"` joint (a `Vehicle` is the car), a weld's `spring` and a
  distance joint's `power` are refused, and a `"ball"` joint has no limits.

## Input and sound

- A sound played once has no handle. A sound that must be stopped is a `sound.loop`,
  which has one (32 at once).
- Placing a sound in 3D is a left-to-right pan and a fade with distance, nothing more.
- One music track at a time.

## C#

- C# runs on the desktop, on phones (compiled ahead of time with Native AOT) and on the web
  (with .NET's runtime beside the player).
- A small game in C# is a {{facts:csharp_web.webgpu.gzip|mb}} download with gzip on WebGPU.
- A game whose every script is marked for [Fusion](guides/fusion.md), the engine's own
  compiler, ships with no .NET. Fusion does not compile every call yet.
- Multiplayer refuses a game in C# (`E0543`).
- Libraries are compiled into each script, so in practice one script is the root that
  composes the rest. A library's compile errors are reported at the script.
- `[State]` holds only these:
  - `bool`, `int`, `uint`, `float`, `double`, `Thing`, `SoundLoop`
  - lists of the first five
  - structs of public fields of those five
- A spawned thing is seen the next step, and a script cannot read an event it sent.
- `World.Spawn` takes at most 8 component names.

> **Warning.** `HashCode` and `GetHashCode` differ from run to run: never let them decide
> anything in your game.

## Tools

- Cooked assets and runs are written to your user cache folder unless you set
  `FROST_CACHE`. Over 20 GB of cooked assets, those used longest ago go by themselves; one is
  kept for a day after it was last used, and for as long again as it had been in use, so a
  larger game that you work on is not cooked again.
- Luau scripts have no unit tests yet: you test such a game by its recorded runs. A game
  in C# can have xUnit tests too (`frost add tests`, [testing C#](guides/csharp-testing.md)).
- `frost bench` counts no allocations.

## Multiplayer

Rollback multiplayer between players over UDP is built. For players who are not on one
network, and in a browser, there is a relay you host: `frost relay`, in every download.

> **Not yet.** Taking back the seat of a host who left, a lobby that finds games, C# games,
> and a network view in the editor.
