# Coldwave: every run, replayed exactly

A free game engine for 2D and 3D, with gameplay in Luau or C#. Give a game the same input
and it plays out the same way, every time, on every platform Coldwave tests ([see Status](status.md)). So a recorded
play session is a test, and you or your coding agent can change a game and see exactly
what the change did.

Coldwave {{facts:engine.version}} is the current version, source available under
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

Four numbers, each with how it was measured:

- {{facts:agents.one_prompt.median_s|.0}} s from one prompt to a game exported for the
  desktop and the web: the median of {{facts:agents.one_prompt.runs}} runs, of which
  {{facts:agents.one_prompt.passed}} passed, by {{facts:agents.one_prompt.harness}} with
  {{facts:agents.one_prompt.model}}, on a build from before the first release
  ({{facts:agents.one_prompt.engine}}) ([the benchmark](../agents/benchmark.md#results)).
- {{facts:templates.pong.web.webgpu.gzip|mb}}: Pong, a whole game, downloaded by a browser
  with WebGPU, with gzip ([the templates](showcase.md#games-to-start-from)).
- {{facts:perf.starts.platformer.cold_ms}} ms from the command to the first frame of Cinder,
  a whole platformer, and {{facts:perf.scenes.game.frame_ms|ms}} a frame of a whole game of
  2,000 sprites, 300 bodies, 200 scripted units, 100 interface nodes and a tilemap: both
  timed with {{facts:perf.build}}
  ([performance](performance.md#the-numbers)).

How small a game is, exported by the {{facts:engine.version}} download and measured on
{{facts:measured}}:

- The `blank` template (one square and a script) is
  {{facts:empty_game.web.webgpu.gzip|mb}} for the web with gzip (WebGPU;
  {{facts:empty_game.web.webgl2.gzip|mb}} with WebGL2) and {{facts:empty_game.desktop_bytes|mb}} for the desktop.
- A small game in C# is {{facts:csharp_web.webgpu.gzip|mb}} for the web with gzip (WebGPU;
  {{facts:csharp_web.webgl2.gzip|mb}} with WebGL2).

## A play session is your test

Every game keeps a recording of someone playing it. After a change, `frost test` plays
the recording again and names the first moment the game went another way. Here it is on
The Last Lamplighter, the `shooter` template, after one number of its script was changed (the
speed of the last fight's rings, 38 to 76):

```
$ frost test mygame
mygame/game.toml: FAILED: at step 2881 e3.21.Transform.x is 232.0 and was 233.0
(57 more values differ there); last written by script main.luau:49 in place, called
from main.luau:565 in move_orbs, called from main.luau:946 in step
```

1. When: step 2881, 48 seconds into the run. A step is one sixtieth of a second.
2. What: `e3.21.Transform.x`, where an orb of the first ring is: it was at 233, and is at 232.
3. Where: `main.luau:49` in `place`, called from `move_orbs`: the line that wrote it.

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
| iPhone | Tested in the simulator; played on real iPhones by hand, which no test does; `frost store build ios` signs a build for the App Store with your distribution identity |
| Android | An arm64 apk signed with a debug key, tested in the emulator; played on real phones by hand, which no test does |

The download is for macOS on Apple silicon; elsewhere, build from the source.
[What works today](status.md) lists plainly what does not work, and
[the changelog](../../CHANGES.md) what changed lately: new in {{facts:engine.version}} are open
land in 3D (a painted ground, scatter, grass and wind), light that follows a lamp as it
moves, feet that stand on the ground, skeletons in 2D, `frost film` and
[more](../../CHANGES.md).
