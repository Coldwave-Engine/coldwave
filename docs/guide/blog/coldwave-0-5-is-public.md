# Coldwave 0.5 is public

18 December 2026, by the maintainers.

![Last rain at Otheryn, a film drawn by the engine: a terrace at sunset with burning lamps and red banners, a parent and child looking at a column of blue light rising to a city in the sky](../../media/showcase/new/otheryn.webp)

Coldwave is a game engine for 2D and 3D, written in Rust, with gameplay in Luau or C#.
We have been building it for our own games. Today its source and its first download are
public.

## The one idea

A game here is a simulation in fixed steps that gives the same result every time. Give it
the same input and it plays out the same way, step for step, on a desktop and in a
browser, and a checksum of the whole world at every step says so.

Most of what the engine does follows from that. A play session, recorded once, is a
test: `frost test` plays it again and names the first step and the script line that
differ. Multiplayer by rollback is built in, because every machine reaches the same
world. An agent can try a change on a copy of the running game and prove it before it
lands.

> **Note, 29 December 2026.** This post describes 0.5.0. Since then the empty game grew (the
> `blank` template's size today is on [the templates page](../start/templates.md)), and the
> engine has been built and run by hand on Windows, as an experiment. No real phone has played a game yet.

## What you get today

- `frost`, one program that makes, plays, checks, tests, profiles and exports a game,
  with {{facts:template_count}} templates to start from.
- 2D and 3D, with physics, navigation, interface, sound and animation.
- Exports to the web, the desktop, an iPhone and an Android phone. An empty game is
  {{facts:budgets.web_empty_gpu_mb}} MB for the web with gzip, on WebGPU.
- Fusion, our own compiler for C#: a game's C# as machine code, with no .NET in the game.
- An editor, built from source for now.

[Install it](../start/install.md) and make
[your first game](../start/first-game.md) in about ten minutes.

## What it looks like

Games that run on it, as they are played:

::: shots
![Caravan at dawn: the hired guard walks out over cracked earth towards a mountain, long shadows](../../media/showcase/caravan-dawn.webp)

![Scrap Riot: a robot brawl on a factory floor](../../media/showcase/scrap-riot-fight.webp)
:::

And films, which show what the renderer can draw. Each was drawn by the engine one frame
at a time and is not a game running at full speed; the [showcase](../showcase.md) says of
each picture which it is.

::: shots
![The armada: a single figure in a red cloak before an immense oval gate, vast dark ships hanging over a bright horizon beyond it](../../media/showcase/new/armada.webp)

![Sennarow: lantern-lit balconies and rope bridges wound round the trunks of giant trees at night](../../media/showcase/new/sennarow.webp)

![Frozen Horizon: a stone ring standing on dark ice at night under an aurora](../../media/showcase/demos/horizon.webp)

![Vaura Cut: a lit station and a rover on the grey floor of a crater under a black sky full of stars](../../media/showcase/new/vaura-cut.webp)
:::

## What does not work yet

It is young. Only Macs with Apple silicon are proven today. Linux builds from source;
Windows builds and has not been run by us. No game made with it has been through a
store's review. [What works today](../status.md) keeps the whole list, and a thing
leaves that page only when it ships.

## The licence

The source is there to read and to change, and the engine is free for any game. It is
source available, not open source: the [licence](../../../LICENSE) adds one condition, that
the engine itself is not sold as a game engine.

## This blog

We will write here about the choices behind the engine and what each one cost: what we
measured, what we refused, and what is still not true. One post a topic, with the numbers
and how they were taken.
