# Showcase

What Coldwave does, shown. **Play in your browser** is a game running live in this page; **Film** is a film, not a game running at full speed, every frame the engine's drawing. Every piece is in Coldwave {{facts:engine.version}} except where its card says **Not in {{facts:engine.version}}**.

## Places

Places made for this site, the newest first. Each is a film, drawn by the engine frame by frame, not a game at full speed. [What the engine did in the marsh](#the-marsh-before-sunrise).

@@showcase:places@@

## A model is a text file

A film of three models, each written as text. [How they were made](#made-from-text).

@@showcase:text@@

## Earlier places

Places made to find out how far the engine's drawing goes. All are films, drawn by Coldwave, frame by frame; some are too heavy to play at full speed. [About the earlier places](#about-the-earlier-places).

@@showcase:earlier@@

## Large scenes and a whole interface

The engine draws scenes far larger than a small game, and a whole game front end written
as interface components. All four are films:

- **Three large scenes**, made for testing renderers: drawn by Coldwave, frame by frame.
- **A game front end** over a live scene. It is an interface demonstration, with no game
  behind it.

[About the large scenes](#large-scenes).

@@showcase:draws@@

## Every run replays exactly

Give a Coldwave game the same input and it plays out the same way, step for step, on every
platform Coldwave tests ([see Status](status.md)). A step is one sixtieth of a second of the game. These three show
what that gives you: what a test printed, Cinder live in this page, and one run of it filmed
before and after a change.

@@showcase:lead@@

## Everything else

A game, the templates to play and pictures of the interface. Filter or search to find a piece
in any group: a filtered view has its own address, so it can be shared.

@@showcase:filters@@

### Games made with it

Scrap Riot, a whole game in 2D, ported from Unity: two films from its own footage; the game
does not play in this page. [Caravan](#caravan) is a whole game in 3D with its gameplay in
C#, and its source is there to read.

@@showcase:games@@

### Templates you can play here

Finished small games to start yours from; Cinder, above, is one of them. Each runs live in
this page, fetched only when you press Play. The last card is no template: a galaxy in C#,
which runs live on the C# page. [Every template](#games-to-start-from), the two in 3D
included, is in a table below.

@@showcase:templates@@

### Interface

What the engine's interface draws: screens written as interface components, and boxes with
corners, borders and glows. All are pictures, and none is a game.

@@showcase:interface@@

## About these pieces

::: details
### Caravan
You are a hired guard walking a salt-and-silk caravan across one day: off the steppe at
dawn, through a market town at noon, over the dunes and into a mountain pass at dusk, where a
golem keeps the way. If the camels die, you lose. [Its source](https://github.com/Coldwave-Engine/caravan)
is a repository of its own, and the game runs on the engine as it is.

::: did What the engine did here
- Its recorded run of {{facts:caravan.run_steps|n}} steps is held to checksum `{{facts:caravan.run_checksum}}` by `frost test` after every change.
- All its gameplay is C#, {{facts:caravan.cs_files|n}} files run by the engine's .NET host; a desktop export compiles them ahead of time, and a phone export compiles them for the phone with Native AOT.
- On the web it has not been measured yet. Any C# can be exported for the web with .NET's runtime beside the player.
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
### Made from text
Three [shape files](../reference/shapes.md) made these models: a lantern (114 lines), a fox
(469) and a carrier (291), written by Opus 5.6 in Claude Code. The words shown are the files'
own lines. So a model can live in your project as text: change a line, and the game has the
new model, bones included. Hair, wear and mist are the film's materials; the ground and the
dead wood are CC0 scans ([credits](credits.md)).
:::

::: details
### About the earlier places
Each is a Coldwave project: a scene, its models, its materials in WGSL and a camera, stepped
sixty times a second and drawn at every step. They were made with coding agents, Opus 5.5 in
Claude Code and gpt-6.3-astra in Codex, whose scripts wrote the models and textures from
nothing. Sennarow also uses free CC0 models and textures
([credits](credits.md)). The scenes are not in the download.

A film frame is the average of eight pictures the engine drew within that sixtieth of a second, as a camera's open shutter gathers it, so small lights do not flicker as the camera flies. Nothing is painted or added.

Drawn as fast as they go on an Apple M4 Max at 1920 by 1080, a frame takes this long at the
median (`frost bench --draw`, 300 steps of one view of each scene, 17 December 2026, with
other work running on the machine):

| Scene | A frame | Frames |
| --- | ---: | ---: |
| The armada, at the gate | 14 ms | about 70 a second |
| Last rain at Otheryn, the terrace | 17 ms | about 59 a second |
| Vaura Cut, the crater floor | 56 ms | about 18 a second |
| Sennarow, the lantern city | 64 ms | about 16 a second |
:::

::: details
### The marsh before sunrise
One shot of fourteen seconds along an old causeway, made for this site
(`docs/site/films/marsh`) and drawn by `frost film`. It is a film, not a game running: a
picture took about 1.1 seconds to draw on an Apple M4 Max, and is the average of eight the
engine drew within that sixtieth of a second.

::: did What the engine did here
- The mist is the sky's own: fog that lies on the ground, and the air between the eye and a thing made six times as thick (`fog` and `air` of the [Sky](../reference/3d.md)). Four thin sheets drift through it.
- Still water and wet boards mirror what is in the picture ([reflections on the screen](guides/3d-rendering.md#reflections-on-the-screen)).
- The reeds, the sedge and the trees are a [scatter](guides/3d-rendering.md#ground) of 1,076 plants, every leaf a bent sheet and not a picture of one, thinner in detail as they stand farther off. One wind moves the reeds and the sedge.
- Every surface is a [material of the scene's own](guides/3d-rendering.md#your-own-materials): the film of water, the stains and the moss on the boards, the ripples, and a tint for each reed that comes from where it stands.
- The light round each lantern is such a material too, a soft square that faces the camera. The engine's fog does not take a lamp's light by itself.
:::

A script models every shape, the heron included (`docs/site/films/marsh/make.py`). The
surfaces are photographs of real wood, bark, mud and stone, all CC0 ([credits](credits.md)).
:::

::: details
### Large scenes
Three flights through scenes made for testing renderers: a Paris street of about two and a
half million triangles, the bistro inside it, and Zero-Day, a machine hall of about six
million triangles lit only by its own panels.

Each uses light bounced off walls and baked once before play, and Zero-Day a floor that
mirrors what stands on it: both are in Coldwave {{facts:engine.version}}, and off in a game that does not ask
for them. One detail of the Zero-Day film is not: the small lights mirrored in its floor are
drawn out a little upright, where {{facts:engine.version}} draws dots. Every frame is the engine's, its
corner credit and the opening splash included. The scenes were converted to glTF and lit for
the engine, and are not in the download.

Each scene's credit is on its card and on the [credits](credits.md) page.
:::

::: details
### Interface demonstrations
What these demonstrations show is in {{facts:engine.version}}; the [changelog](../../CHANGES.md) says how to
use each.

#### Depot Nine

An interface demonstration: there is no Depot Nine game, and its files are not in the
download. It is the front end of a polar survey game, made to see how far the engine's
interface goes: a title screen, a logbook, a sledge manifest, a HUD, a pause screen and
settings, written as components over a live scene, with a sound for each press.

#### The box look

Boxes with rounded corners, borders, soft shadows, glows and gradients, set on any panel or
button. The pictures are the same screens without the box look and with it.
:::

::: details
### Games to start from
Each template is a finished small game: `frost new mygame --template NAME` copies one for
you to change, and `frost new --list` names them all. Those in 2D are played above, in this
page, as the engine exports them. An export plays the run its template was recorded with:
Cinder's comes to the checksum `{{facts:templates.platformer.test.checksum}}` on the desktop and in both of the
browser's players, WebGPU and WebGL2 (`frost test --exported web`).
[A first-person game, from its template](walk/first-person.md) walks through Flint and plays it.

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
`frost export ios` or `frost export android` (with Xcode or the Android SDK). Runs and sizes:
`frost` {{facts:engine.version}} {{facts:engine.revision}}, {{facts:measured}}.

**Keepfall** is no template but an example in 3D, with its code to read: a castle on a sea
cliff brought down by a trebuchet, every wall, tower and roof a body of the physics
([docs/examples/keepfall](../examples/keepfall/README.md)). Its models and sounds are free
ones ([credits](credits.md)).
:::
