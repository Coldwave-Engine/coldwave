# Coldwave: every run, replayed exactly

A free game engine for 2D and 3D, with gameplay in Luau or C#. Give a game the same input
and it plays out the same way, every time, on every platform Coldwave tests ([see Status](status.md)). So a recorded
play session is a test, and you or your coding agent can change a game and see exactly
what the change did.

Coldwave 0.5 is its first public version, source available under
[the Coldwave License](../../LICENSE): free for any game, commercial included; no fees, no
revenue share, no account, no telemetry. Its download is the command line, `frost`; the
editor is not in it ([the editor today](start/editor.md)).

The front page's picture is Frozen Horizon, a scene made and drawn by the engine: a stone
ring standing on dark ice at night under an aurora, the moon drifting inside the ring, and
the whole scene mirrored in the ice below.

## Start here

- [Install](start/install.md): one program, `frost`, makes, plays, tests and exports your
  games.
- [Your first game](start/first-game.md): from a template to a change you made, checked
  and exported, in about ten minutes.
- [The reference](../reference/index.md): every call, component, command and error code,
  generated from the engine itself.
- [For agents](../agents/index.md): how an agent reads these pages, connects to a running
  game and proves each change. An agent starts from [llms.txt](../../llms.txt).

How small a game is, all under the engine's own budgets (measured on
{{facts:measured}}):

- An empty game is {{facts:budgets.web_empty_gpu_mb}} MB for the web with gzip (WebGPU;
  {{facts:budgets.web_empty_gl_mb}} MB with WebGL2) and {{facts:budgets.native_empty_mb}} MB
  for the desktop.
- A small game in C# is {{facts:budgets.web_csharp_gpu_mb}} MB for the web with gzip.
- Built by the 0.5.0 release, the `blank` template (one square and a script) is
  {{facts:empty_game.web.webgpu.gzip|mb}} for the web with gzip (WebGPU;
  {{facts:empty_game.web.webgl2.gzip|mb}} with WebGL2) and {{facts:empty_game.desktop_bytes|mb}} for the desktop.

## A play session is your test

Every game keeps a recording of someone playing it. After a change, `frost test` plays
the recording again and names the first moment the game went another way. Here it is on
Pong, after its ball was made faster (420 to 700):

```
$ frost test mygame
mygame/game.toml: FAILED: at step 46 ball.Transform.x is 469.35532 and was 473.6132
(5 more values differ there); last written by script pong.luau:112 in move_ball
```

1. When: step 46, under a second into the match. A step is one sixtieth of a second.
2. What: `ball.Transform.x` was 473.6132 and is 469.35532.
3. Where: `pong.luau:112` in `move_ball`, the line of the script that wrote it.

For each kept picture of the game that changed, `frost test --write` writes the frame as
it is now beside it, and what changed: the frame in grey, and in magenta each pixel that
differs from the same step before the change. [Your first game](start/first-game.md)
walks through it.

## Ask for a change, watch it land, see the proof

An agent changes a running game while it plays, then replays the recording with the
change. The engine checks the two runs against each other: the same world up to the step
the change first acts on, and the first difference named. The agent uses the same
controls a person does: pause, step, read any value, take a picture, try a change from a
saved moment. [An agent's change, from the request to the proof](../agents/recipes/prove-a-change.md)
walks through one, on Cinder.

## Faster, and the same game

An agent can make your game faster and prove it changed nothing else: it measures where the
time goes, changes one thing in a copy of the game, and keeps the change only when both
play the same world at every step and the copy is faster
([agentic optimization](guides/profiling.md#agentic-optimization)).

## What it can do

Scenes made on the engine, each a film of its own recorded run, and the stress tests with
their numbers: [performance](performance.md).

## Two games, and {{facts:template_count}} to start from

{{games:summary}}: each replays its recorded run exactly.

- **Caravan.** An open world in 3D written in C#: a hired guard walks a caravan across one
  day, from the steppe at dawn to the mountain pass at dusk.
::: game scrap-riot
- **Scrap Riot.** A twin-stick factory brawler in 2D, first made in Unity and ported to
  Coldwave, its gameplay rewritten in Luau.
:::
- **{{facts:template_count}} templates to start from.** `frost new mygame --template arena`, and
  Ballast, Breaker, Cinder, Embers, Flint, Pong, the shooter and a blank game.

[See the showcase](showcase.md).

## {{facts:protocol_commands}} commands: the editor has no private way in

Every command the editor uses is open to a program over JSON-RPC or to an agent over MCP:
reading the world, stepping time, capturing frames, rewinding, debugging. See
[the protocol commands](../reference/protocol-commands.md).

## Coming from Unity, Godot, Defold or Unreal?

`frost skills --port` gives your agent the engine's port skills: it converts your scenes
and art and rewrites the code in Luau or C#, proving each piece against a recorded run.
[From Unity](from/unity.md), [from Godot](from/godot.md), [from Defold](from/defold.md),
[from Unreal](from/unreal.md).

## Where your game runs today

| Where | Today |
| --- | --- |
| Web | `frost export web` writes a folder for any static host. Tested in Chrome, WebGPU and WebGL2 |
| Desktop | Tested on macOS on Apple silicon. On Linux, the whole test suite has passed on Ubuntu 24.04 on arm64, built from source. On Windows, nothing has run there yet |
| iPhone | Played on real iPhones, and tested in the simulator; `frost store build ios` signs a build for the App Store with your distribution identity |
| Android | An arm64 apk signed with a debug key, played on real phones and tested in the emulator |

The download is for macOS on Apple silicon; elsewhere, build from the source.
[What works today](status.md) lists plainly what does not work, and
[the changelog](../../CHANGES.md) what changed lately: new in the engine since
1 December are [agentic optimization](guides/profiling.md#agentic-optimization), 3D
colliders from models, meshes built by scripts, outlines and [more](../../CHANGES.md).
