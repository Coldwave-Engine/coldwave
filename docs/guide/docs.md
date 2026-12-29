# Coldwave documentation

Coldwave is a game engine for 2D and 3D games, with gameplay in Luau or C#. Give a game
the same input and it plays out the same way every time. So you can record someone
playing, and replay that recording as a test after every change.

Coldwave {{facts:engine.version}} is the current version: a download of `frost`, the one program that
makes, plays, tests and exports a game. The editor is not in the download yet ([the editor today](start/editor.md)).

These pages take you from nothing to a game on the web, the desktop and phones. New here?
Start with [your first game](start/first-game.md): about ten minutes, and no engine
knowledge needed.

## Start here

::: doors-grid
::: door
![The pong template mid-rally](../../fixtures/pong/shots/rally.png)

### [Your first game](start/first-game.md)

[Install `frost`](start/install.md), make a game from a template, change it while it runs
and see what your change did. About ten minutes.
:::

::: door
![The editor with a game open](../media/start/editor.webp)

### [Get started with the editor](start/editor.md)

Open a finished game, play it, go back in time, change a thing by hand and judge an
agent's change.
:::

::: door
![Lanterns, the 2D walkthrough's game, with every lantern lit](../examples/lanterns/shots/lit.png)

### [A 2D game, start to web](walk/2d.md)

From an empty folder to a game on a web page: a hero who runs and jumps, lanterns to
light, a sound and a test. About thirty minutes.
:::

::: door
![Tumble, the 3D walkthrough's scene, as the ball strikes the tower](../examples/tumble/shots/down.png)

### [A 3D scene with physics](walk/3d.md)

A lit room, a tower of crates built by a script and a ball that knocks it down the same
way every time. About thirty minutes.
:::
:::

## Find your way

::: doors-grid
::: door
### Learn how it works

The ideas everything else is built on, then each area in turn.

- [How a game is made](concepts/things.md) and [steps and recorded runs](concepts/runs.md)
- Guides: [2D](guides/2d.md), [3D](guides/3d-rendering.md), [physics](guides/physics-start.md),
  [input](guides/input.md), [interface](guides/ui.md), [sound](guides/audio.md) and
  [game feel](guides/game-feel.md)
:::

::: door
### Bring a game from another engine

What you know, in Coldwave's words, with code before and after.

- [From Unity](from/unity.md) and [from Godot](from/godot.md)
- [From Defold](from/defold.md) and [from Unreal](from/unreal.md)
:::

::: door
### Write my game in C#

The same calls as Luau, live reload while you work, and Fusion, the engine's own compiler.

- [Gameplay in C#](guides/csharp.md)
- [Testing your C#](guides/csharp-testing.md)
- [Fusion, its compiler](fusion.md)
:::

::: door
### Ship to phones and the web

One project, exported to the web, the desktop, iPhone and Android.

- [Ship your game](guides/ship.md) and [phones in full](../export.md)
- [What works today](status.md), place by place
:::

::: door
### Let an agent build with me

Short recipes with exact commands and the checks that prove a change.

- [Start here, for agents](../agents/index.md)
- [Set up Claude Code, Codex or Cursor](../agent-harnesses.md)
:::

::: door
### Look something up

Every call, component and protocol command, written by the engine itself.

- [Scripting reference](../reference/index.md) and [protocol commands](../reference/protocol-commands.md)
- [Error and warning codes](../reference/errors.md)
:::
:::

## Words you will meet

| Word | Means |
| --- | --- |
| `frost` | The one program that makes, plays, tests and exports a game |
| Template | A finished small game that `frost new` copies for you to change |
| Step | One sixtieth of a second of game time: a game moves one step at a time |
| Recorded run | What was pressed, step by step, while someone played: the game keeps it as its test |
| Checksum | A 16-digit fingerprint of the whole game at a step: equal checksums mean equal games |
| Luau | A small scripting language: the templates are written in it |
| Fusion | The engine's own compiler for C# |

## Try a game first

@@play:platformer@@

Cinder, the platformer template, played in this page as the engine exports it for the web.
[Games to start from](start/templates.md) lists every template; [the Showcase](showcase.md) plays those in 2D.

## Before you start

Coldwave stands on [Luau](https://luau.org), [Box2D](https://box2d.org),
[Jolt](https://jrouwe.github.io/JoltPhysics/), Recast and [wgpu](https://wgpu.rs); the
download's `licences/` folder has the licence of everything in it.

Coldwave is before 1.0. [What works today](status.md) says what is not built yet, and the [changelog](../../CHANGES.md) what changed lately. Every page is also plain
Markdown at the same address with `.md`, for you and your agent; the front page's and the
Fusion page's are shorter than the pages.
