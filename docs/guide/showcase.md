# Showcase

What Coldwave does, shown. **Play in your browser** is a game running live in this page; **Film** is a film, not a game running at full speed, every frame the engine's drawing. Every piece is in Coldwave 0.5 except where its card says **Not in 0.5**.

## Five places

Five places made to find out how far the engine's drawing goes. All are films, drawn by Coldwave, frame by frame; some are too heavy to play at full speed. [About the five places](#about-the-five-places).

@@showcase:places@@

## Large scenes and whole interfaces

The engine draws scenes far larger than a small game, and a whole game front end written
as interface components. All five are films:

- **Three large scenes**, made for testing renderers: drawn by Coldwave, frame by frame.
- **Two game front ends** over live scenes: a film of each. They are interface
  demonstrations, with no game behind either.

[About the large scenes](#large-scenes).

@@showcase:draws@@

## Every run replays exactly

Give a Coldwave game the same input and it plays out the same way, step for step, on every
platform Coldwave tests ([see Status](status.md)). A step is one sixtieth of a second of the game. These four show
what that gives you. Keepfall runs live in this page; the others are what a test printed
and two films.

@@showcase:lead@@

## Films of its own runs

Coldwave is a whole engine, from physics to a city; the four above show what makes it
different. Each is a film, not a game: a recorded run, drawn by Coldwave, frame by frame.

@@showcase:films@@

## Everything else

Each group below shows its first row; **Show all** opens the rest. Filter or search to find
a piece in any group: a filtered view has its own address, so it can be shared.

@@showcase:filters@@

### More scenes

One thing the engine draws in each: light, shadows, outlines, a flock in C# and a 2D level.
All are films of recorded runs, drawn by Coldwave, frame by frame.

@@showcase:scenes@@

### Games made with it

Whole games are made with Coldwave. Two are shown: Caravan, in 3D with its gameplay in C#,
and Scrap Riot, in 2D, ported from Unity. These are films and pictures from the games'
own footage; neither game plays in this page.

@@showcase:games@@

### Templates you can play here

Finished small games to start yours from. Every one runs live in this page, fetched only
when you press Play; the galaxy runs live on the C# page.

@@showcase:templates@@

### Interface

What the engine's interface draws: frosted glass, boxes with corners, borders and glows,
and screens written as interface components. All are pictures, and none is a game.

@@showcase:interface@@

### Before and after

What a change to the engine did: the same picture before it and after it. Drag the line to compare.

@@showcase:compare@@

## About these pieces

::: details
### Caravan
You are a hired guard walking a salt-and-silk caravan across one day: off the steppe at
dawn, through the market town of Sarai-Kum at noon, over the dunes at golden hour and into
a mountain pass at dusk, where a golem keeps the way. If the camels die, you lose. The game
is kept in a repository of its own and runs on the engine as it is: its 3D physics and
character movement, its sky, its models and its interface.

::: did What the engine did here
- Its recorded run of {{facts:caravan.run_steps|n}} steps is held to checksum `{{facts:caravan.run_checksum}}` by `frost test` after every change.
- All its gameplay is C#, {{facts:caravan.cs_files|n}} files run by the engine's .NET host; a desktop export compiles them ahead of time, and a phone export compiles them for the phone with Native AOT.
- On the web it has not been measured yet. Any C# can be exported for the web with .NET's runtime beside the player; [Fusion](guides/fusion.md), the engine's own C# compiler, which needs no .NET in the game, compiles 789 of Caravan's 832 methods.
:::

Caravan uses third-party models, music and fonts, each under its licence: see the
[credits](credits.md).
:::

::: game scrap-riot
::: details
### Scrap Riot
![A wave on the second floor, Paint and Trim: robots on the line, the factory's interface and the touch sticks](../media/showcase/scrap-riot-floor.webp)

A twin-stick factory brawler: shoot a robot and it lights, and lit robots set each other
off, across four floors to the Head Press. It was first made in Unity and ported to
Coldwave, with its gameplay rewritten in Luau.

::: did What the engine did here
- Its recorded shift of {{facts:scrap_riot.run_steps|n}} steps is held to checksum `{{facts:scrap_riot.run_checksum}}`, and every recorded shift replays exactly.
- On a phone it fills the whole screen, under the notch and the home bar, with touch sticks: it runs so in the iPhone simulator and the Android emulator.
:::
:::
:::

::: details
### Demos
The films above are scenes the engine drew frame by frame from a recorded run.
**Keepfall**, a castle on a sea cliff brought down by a trebuchet, every wall, tower and
roof a body of the physics, is a game to play in this page, with its code to read
([docs/examples/keepfall](../examples/keepfall/README.md)). The farm's four films are one
place, made for this site from free models by Quaternius and Kenney, and Meadow hop is
drawn from Kenney's pictures ([credits](credits.md)).
:::

::: details
### About the five places
Each is a Coldwave project: a scene, its models, its materials in WGSL and a camera, stepped
sixty times a second and drawn at every step. They were made with coding agents, Opus 5.5 in
Claude Code and gpt-6.3-astra in Codex, whose scripts wrote the models and textures of four
of them from nothing. Sennarow also uses free CC0 models and textures
([credits](credits.md)). The scenes are not in the download.

A film frame is the average of eight pictures the engine drew within that sixtieth of a second, as a camera's open shutter gathers it, so small lights do not flicker as the camera flies. Nothing is painted or added.

Drawn as fast as they go on an Apple M4 Max at 1920 by 1080, a frame takes this long at the
median (`frost bench --draw`, 300 steps of one view of each scene, 17 December 2026, with
other work running on the machine):

| Scene | A frame | Frames |
| --- | ---: | ---: |
| The armada, at the gate | 14 ms | about 70 a second |
| Last rain at Otheryn, the terrace | 17 ms | about 59 a second |
| The river of bells, the valley | 171 ms | about 6 a second |
| Vaura Cut, the crater floor | 56 ms | about 18 a second |
| Sennarow, the lantern city | 64 ms | about 16 a second |
:::

::: details
### Large scenes
Three flights through scenes made for testing renderers, far larger than a small game: a
Paris street of about two and a half million triangles, the bistro inside it, and
Zero-Day, a machine hall of about six million triangles lit only by its own panels.

Each uses light bounced off walls and baked once before play, and Zero-Day a floor that
mirrors what stands on it: both are in Coldwave 0.5, and off in a game that does not ask
for them. One detail of the Zero-Day film is not in 0.5: the small lights mirrored in the
floor are drawn out a little upright there, and 0.5 draws them as dots. Every frame is the
engine's, the opening "Made with Coldwave" splash and the corner credit included. The scenes were
converted to glTF, with their cameras, light and settings set up for the engine, and are
not part of the download.

"Amazon Lumberyard Bistro" is by Amazon Lumberyard and "Zero-Day" by Mike Winkelmann
(Beeple), both from the NVIDIA Open Research Content Archive under CC BY 4.0, with no
endorsement by their authors, Amazon or NVIDIA ([credits](credits.md)).
:::

::: details
### Interface, physics and the first person
What the engine in 0.5 draws and does, shown by demonstrations: the work is in 0.5, and
the [changelog](../../CHANGES.md) says how to use each.

#### Depot Nine

An interface demonstration: there is no Depot Nine game, and its files are not in the
download. It is the front end of a polar survey game, made to see how far the engine's
interface goes: screens written as interface components, a title screen, a
logbook, a sledge manifest, a HUD for the march, a pause screen and settings, drawn over
a live scene of snow, an aurora and a lit station, with a sound for each press. Its
letters are IBM Plex Sans and Barlow Condensed, under the SIL Open Font License.

#### Solwarden

An interface demonstration too: there is no Solwarden game, and its files are not in the
download. It is the launcher of a space
game, with news cards, patch notes, its settings and an update that downloads, is checked
and plays, over a ringed planet the engine draws, with the sounds of each press. Its
letters are IBM Plex Sans and Barlow Condensed.

#### Kestle

A demonstration made with the engine, not a product: a small robot that sorts six objects
in a yard by real physics. It is 15 bodies on hinges and sliders with motors, driven by
its script, and its two fingers hold what they pick up by friction alone, with no weld.

Every run replays to the same checksum, a 16-digit fingerprint of the whole game's
state: its recorded run of 12,400 steps is held to one. From one saved moment of that
run, 64 grip forces are tried. Its game is `fixtures/kestle` in the engine's source.
Its letters are IBM Plex Sans, under the SIL Open Font License.

#### Flint's front end

Flint's title, pause, score and HUD screens, written again as interface components, the
way a web page's interface is written, and turned into the engine's own interface when
the game is built (`fixtures/flinthud` in the engine's source). The Flint template keeps
its earlier screens.

#### Frosted glass and the box look

Panels that blur what is behind them, so their words stay readable over a moving scene;
and boxes with rounded corners, borders, soft shadows, glows and gradients, set on any
panel or button. The before and after pictures are the same screens drawn with the box
look and without it. Their letters are Fraunces, under the SIL Open Font License.

#### The held pistol

In first person, the hands and the pistol are drawn over the world with a field of view of
their own: they no longer sink into a wall the player stands against, and they keep
their shape on a wide screen. The pistol is Service Pistol by Mateusz Sadek, from Poly
Haven, and the arms are cut from Quaternius's mannequin, both CC0.

#### Smoother edges

A 3D game that asks for four samples a pixel (`[render] msaa = 4`) draws the edge of a
cut-out leaf or a model's outline without steps. The pictures are four times their size,
before on the left of the line and after on the right.

#### The mannequin

A character that runs, jumps, crouches, aims and falls on animations made for another
skeleton, fitted to it as the game loads (`[poses]` with `from`, and `[rigs]`): its body and
its animations from Quaternius's Universal Animation Library (CC0), holding Service
Pistol (Poly Haven, CC0). A demonstration: its game is not in the download.
:::

::: details
### Games to start from
Each template is a finished small game: `frost new mygame --template NAME` copies one for
you to change, and `frost new --list` names them all. Each is a card above, played in this page as the engine exports it for the web: nothing is
downloaded until you press its Play.
[A first-person game, from its template](walk/first-person.md) walks through Flint.

| Template | What it is | What it shows you | Recorded run | Web download, gzip |
| --- | --- | --- | --- | --- |
| `pong` | Two paddles and a ball for two players on one keyboard | The smallest whole game: one scene, one script | {{facts:templates.pong.test.steps|n}} steps | {{facts:templates.pong.web.webgpu.gzip|mb}} (WebGPU) |
| `platformer` | Cinder: a side-scroller with a tilemap level, a camera, enemies, pickups, lives and music | A 2D level, a camera that follows, music | {{facts:templates.platformer.test.steps|n}} steps | {{facts:templates.platformer.web.webgpu.gzip|mb}} (WebGPU) |
| `arena` | Vigil: one screen, waves of enemies, shooting, a score and lives | Spawning waves and keeping score | {{facts:templates.arena.test.steps|n}} steps | {{facts:templates.arena.web.webgpu.gzip|mb}} (WebGPU) |
| `breaker` | A brick breaker with three levels, capsules and a combo | Levels as separate scenes | {{facts:templates.breaker.test.steps|n}} steps | {{facts:templates.breaker.web.webgpu.gzip|mb}} (WebGPU) |
| `shooter` | The Last Lamplighter: a top-down shooter aimed with the pointer, four waves and a boss | Aiming with the mouse | {{facts:templates.shooter.test.steps|n}} steps | {{facts:templates.shooter.web.webgpu.gzip|mb}} (WebGPU) |
| `ballast` | A physics puzzle in three rooms: a crate on a switch, a lift, a seesaw, a drawbridge on a chain | 2D physics: a switch, a lift, a chain | {{facts:templates.ballast.test.steps|n}} steps | {{facts:templates.ballast.web.webgpu.gzip|mb}} (WebGPU) |
| `embers` | A third-person arena in 3D: gather eight embers and keep clear of two wardens | 3D, a following camera, touch controls | {{facts:templates.embers.test.steps|n}} steps | {{facts:templates.embers.web.webgpu.gzip|mb}} (WebGPU) |
| `flint` | A first-person target range in 3D: three waves of targets, one pistol, a walkway up a ramp | First person: mouse look, hitscan, a held pistol, tuning | {{facts:templates.flint.test.steps|n}} steps | {{facts:templates.flint.web.webgpu.gzip|mb}} (WebGPU) |
| `blank` | One square that moves | A project file with every key written out | {{facts:templates.blank.test.steps|n}} steps | {{facts:templates.blank.web.webgpu.gzip|mb}} (WebGPU) |

Every template comes with a recorded run, so `frost test` tells you at once whether a
change altered how it plays. Each exports to iPhone and Android with one command,
`frost export ios` or `frost export android` (with Xcode or the Android SDK). The runs and sizes are measured from `frost` {{facts:engine.version}}
{{facts:engine.revision}}, on {{facts:measured}}.
:::
