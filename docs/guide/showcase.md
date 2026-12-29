# Showcase

What Coldwave does, shown. **Play in your browser** is a game running live in this page; **Film** is a film, not a game running at full speed, every frame the engine's drawing. Every piece is in Coldwave {{facts:engine.version}} except where its card says **Not in {{facts:engine.version}}**.

## Places

Places made for this site, one shot each. All are films, drawn by the engine frame by frame, not games at full speed. What the engine did in [the marsh](#the-marsh-before-sunrise), [the hall](#the-drowned-hall) and [the snow](#the-snow-halt).

@@showcase:places@@

## A film with a story

A puppet film for Christmas, with music. It is drawn by the engine frame by frame, not a game at full speed. [How it was made](#the-last-note).

@@showcase:story@@

## A model is a text file

A film of three models, each written as text. [How they were made](#made-from-text).

@@showcase:text@@

## Earlier places

Places made to find out how far the engine's drawing goes. All are films, drawn by Coldwave, frame by frame; some are too heavy to play at full speed. [About the earlier places](#about-the-earlier-places).

@@showcase:earlier@@

## Large scenes

The engine draws scenes far larger than a small game. These three were made for testing
renderers; all are films, drawn by Coldwave frame by frame.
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
which runs live on the C# page. [Every template](start/templates.md), the two in 3D
included, is in a table on a page of its own.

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
- The light round each lantern is such a material too, a soft square that faces the camera. The film was made before the engine's fog took a lamp's light; since 0.5.3 it does ([lamps in fog](guides/3d-rendering.md#lamps-in-fog)).
:::

A script models every shape, the heron included (`docs/site/films/marsh/make.py`). The
surfaces are photographs of real wood, bark, mud and stone, all CC0 ([credits](credits.md)).
:::

::: details
### The drowned hall
One shot of sixteen seconds through a fallen hall and out to the sea behind it, made for this
site (`docs/site/films/hall`) and drawn by `frost film`: a film, not a game running. A
picture took about half a second on an Apple M4 Max, and is the average of eight the engine
drew within that sixtieth of a second.

::: did What the engine did here
- The still water mirrors the walls and the stag ([reflections on the screen](guides/3d-rendering.md#reflections-on-the-screen)).
- The sea outside, the moss and the damp on the stones are [materials of the scene's own](guides/3d-rendering.md#your-own-materials).
- The shafts of sun are such a material too, which reads the sun's shadows. The engine's fog does not take the sun's light by itself.
:::

A script models the hall, the ivy and the stag (`docs/site/films/hall/make.py`). The rocks are
scans, and the stone is a photograph, all CC0 ([credits](credits.md)).
:::

::: details
### The snow halt
One shot of sixteen seconds at a mountain halt in the blue hour: snow falls, and a train comes
out of it. Made for this site (`docs/site/films/halt`) and drawn by `frost film`: a film, not a
game running. A picture took about two seconds on an Apple M4 Max, and is the average of eight.

::: did What the engine did here
- The snow is a model wherever its edge shows, and the falling snow is 82,000 small squares that face the camera, lit by the train's lamp.
- The lamp's beam, the smoke and the steam are one [material of the scene's own](guides/3d-rendering.md#your-own-materials), summed along each line of sight.
:::

A script models all of it (`docs/site/films/halt/make.py`). Wood, bark and iron are photographs
of real ones, all CC0 ([credits](credits.md)).
:::

::: details
### The last note
A film of 33 seconds with sound, made for Christmas and drawn by `frost film`: a film, not a game
running. It moves as puppet films do, in twelve poses a second.

::: did What the engine did here
- The wool of the coat and the hat, and the beard, are [`Fur`](../reference/hair.md): the engine grows the strands on each model.
- The beard, the end of the hat and the hem of the coat swing after the body by themselves (`Swing`, on the same page).
- Each mitten is held on the thing it touches (`Hand`, in [skeletons](../reference/skeletons.md)), and the arm follows it.
- The camera has a [lens](../reference/render.md): `focus` stays on what a shot is about, his face, the plunger or the ball, and `blur` softens the rest.
:::

Scripts made the models, and every sound is worked out by a script, with no recording. The tune is
Jingle Bells, by James Lord Pierpont (1857). The wood, the plaster and the bark are photographs,
all CC0 ([credits](credits.md)). The scene is not in the download.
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

#### The box look

Boxes with rounded corners, borders, soft shadows, glows and gradients, set on any panel or
button. The pictures are the same screens without the box look and with it.
:::
