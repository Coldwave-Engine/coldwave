<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/logo.svg"><img src="docs/readme/logo_black.svg" width="380" alt="Coldwave"></picture></p>

<h3 align="center">Every run, replayed exactly.</h3>

<p align="center">A free game engine for 2D and 3D.<br>
Rust at the core, gameplay in Luau or C#, made for you and your agents.</p>

<p align="center"><a href="https://coldwave.sh"><b>coldwave.sh</b></a> · <a href="https://coldwave.sh/docs/">Docs</a> · <a href="https://coldwave.sh/showcase">Showcase</a> · <a href="https://coldwave.sh/status">What works today</a> · <a href="https://discord.gg/9C8JaQRwTC">Discord</a></p>

<p align="center"><a href="https://coldwave.sh/showcase"><img src="docs/readme/last-train.webp" width="880" alt="A small wooden station high in the mountains at night, in falling snow: a lamp over the platform, warm windows, and a steam train that comes out of the snow and stops. Made in Coldwave and drawn by the engine."></a><br>
<sub>The last train, in the snow. Built by a coding agent and drawn by the engine as a film, not in real time.</sub></p>

## Start in one minute

On a Mac with Apple silicon:

```sh
curl -fsSL https://coldwave.sh/install | sh
```

Open a new terminal, make a platformer and play it:

```sh
frost new mygame --template platformer
frost dev mygame/game.toml
```

On Linux or Windows, [build it from source](#build-from-source).

## What it is

Your game is a folder of text: a project file, scenes in TOML, and scripts in Luau or C#. One program, `frost`, makes, plays, tests and exports it.

### Your run is the test

Give a Coldwave game the same input and it plays out the same way, on the desktop and in the browser. So you play once, keep the recording, and `frost test` replays it after every change.

Here one number in a script was changed, and the test found it:

```text
$ frost test mygame
mygame/game.toml: FAILED: at step 2881 e3.21.Transform.x is 232.0 and was 233.0
(57 more values differ there); last written by script main.luau:49 in place, called
from main.luau:565 in move_orbs, called from main.luau:946 in step
```

You get the moment, the value and the line that wrote it.

### Made for coding agents

Your agent uses the same commands as you and the editor. It can:

- **Play** the running game, step by step, and hold its inputs
- **Look** at any frame, and read or change any value in the world
- **Prove** what a change did, down to the step and the line
- **Check** that the game can still be won, with `frost playtest`

Set a game up for Claude Code, Codex or Cursor in one go:

```sh
frost new mygame --template platformer --agent claude    # or codex, or cursor
```

In [our benchmark](https://coldwave.sh/agents/benchmark), one prompt became a small platformer, exported for desktop and web, in about 90 seconds. That is the median of five runs, and all five passed.

### Models as text

A model can be a text file too. It names the parts, joins and paints them, and gives them bones. You can read it, edit it and see the change in a diff.

<p align="center"><a href="https://coldwave.sh/showcase"><img src="docs/readme/made-from-text.jpg" width="880" alt="A fox with its bones drawn over it, beside a lantern on wet ground, and the lines of the text file that describe those bones"></a><br>
<sub>This fox is a text file, bones included.</sub></p>

## What you get

| Area | What is in it |
| --- | --- |
| **2D** | Sprites, tilemaps, terrains and 2D lights |
| **3D** | Shadows, baked and live light, fog, reflections and temporal anti-aliasing |
| **Physics** | Box2D for 2D, Jolt for 3D, and navigation |
| **Animation, sound and interface** | Animated models, music and effects, menus and HUDs |
| **Multiplayer** | Rollback for 2 to 8 players, or up to 16 through a relay. You write no network code. Luau only for now |
| **C#** | Desktop, web and phones. [Fusion](https://coldwave.sh/fusion) compiles scripts to machine code, so a game can ship without .NET |
| **Tools** | Live reload, a script debugger and a profiler |
| **Size** | The `pong` template is 2.01 MB for the web (gzip, WebGPU) and 8.1 MB for the desktop |

<table>
<tr>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/drowned-hall.jpg" width="430" alt="A ruined stone hall standing in still water, ivy on its great arch, and a stag looking back from the middle of it"></a><br><sub>The drowned hall</sub></td>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/marsh.jpg" width="430" alt="A marsh before sunrise: lanterns burning in the mist along a wet boardwalk, a boat tied beside it, and a heron on its post"></a><br><sub>A marsh before sunrise</sub></td>
</tr>
<tr>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/armada.jpg" width="430" alt="One figure in a red cloak before an immense gate, dark ships as tall as mountains hanging over a bright horizon beyond it"></a><br><sub>The armada</sub></td>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/scrap-riot.jpg" width="430" alt="Scrap Riot: a robot brawl on a factory floor, a combo of five, a press and a heap of scrap behind"></a><br><sub>Scrap Riot, a 2D brawler written in Luau</sub></td>
</tr>
</table>

## What works today, and what does not

Coldwave is young. The current version is 0.5.5, and this is where it stands:

| Platform | Status | Good to know |
| --- | --- | --- |
| **macOS**, Apple silicon | Fully tested | The only download so far. It is not signed yet |
| **Web** | Tested in Chrome | WebGPU and WebGL2, with the same result as the desktop |
| **iPhone** | Played in the simulator | No real phone yet. Signed with your own Apple identity |
| **Android** | Played in an emulator | No real phone yet. Builds for arm64 |
| **Linux** | Early | Build from source. Tests passed on an earlier version, on Ubuntu 24.04, arm64. A game window, sound and a real graphics card are untried |
| **Windows** | Early | Build from source. It has been run by hand, with no C# yet |
| **Consoles** | Planned | Needs an agreement with each platform holder |

If you try Linux or Windows, [tell us how it went](https://github.com/Coldwave-Engine/coldwave/issues). The [status page](https://coldwave.sh/status) covers every area in detail.

## Your first game, in five minutes

Keep `frost dev` running, open `mygame/` in your code editor and change a number in a script. Save, and the running game takes it without a restart.

These are the commands you will use most:

| Command | What it does |
| --- | --- |
| `frost dev mygame/game.toml` | Plays the game and reloads what you save |
| `frost check mygame/game.toml` | Lists what is wrong, by file and line |
| `frost test mygame` | Replays the recording and shows what changed |
| `frost export web mygame/game.toml --out site` | Writes a folder any static host can serve |
| `frost reference` | Prints the scripting reference, offline |
| `frost update` | Installs the newest release |

Every template is a small game with its own recorded run:

| Template | What you start with |
| --- | --- |
| `platformer` | A side-scroller with enemies, pickups and music |
| `shooter` | A top-down shooter with four waves and a boss |
| `ballast` | A physics puzzle in three rooms |
| `embers` | A third-person arena in 3D |
| `flint` | A first-person target range in 3D |
| `pong`, `breaker`, `arena`, `blank` | Three small classics and an empty start |

**Coming from another engine?** `frost skills --port` teaches your agent to bring a project over. There are guides for [Unity](https://coldwave.sh/from/unity), [Godot](https://coldwave.sh/from/godot), [Unreal](https://coldwave.sh/from/unreal) and [Defold](https://coldwave.sh/from/defold).

## Build from source

You need git, [Rust](https://rustup.rs) and a C and C++ compiler. On a Mac, `xcode-select --install` gives you the compiler.

```sh
git clone https://github.com/Coldwave-Engine/coldwave
cd coldwave
cargo build --release -p frost_cli
export PATH="$PWD/target/release:$PATH"
frost doctor
```

The first build takes a few minutes. `frost doctor` then tells you what is still missing, and `--android` or `--ios` checks the phone tools too.

The [install guide](https://coldwave.sh/start/install) covers Linux packages, web export, C# and installing by hand.

## Read next

| You want to | Go to |
| --- | --- |
| Make a first game, step by step | [Your first game](https://coldwave.sh/start/first-game) |
| Look up a call or a component | [Scripting reference](https://coldwave.sh/reference/) |
| Work with a coding agent | [For AI agents](https://coldwave.sh/agents/) |
| Use a visual editor | [coldwave-editor](https://github.com/Coldwave-Engine/coldwave-editor), built from source for now |
| See what changed | [Changelog](https://coldwave.sh/changelog) |
| Ask something or show your game | [Discord](https://discord.gg/9C8JaQRwTC) |

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md), then read [AGENTS.md](AGENTS.md) and [DISCIPLINE.md](DISCIPLINE.md), the rules every change follows. Report security problems as [SECURITY.md](SECURITY.md) says. The [code of conduct](CODE_OF_CONDUCT.md) applies everywhere.

## Licence

Coldwave is source available, under the [Coldwave License](LICENSE):

- **Free for any game**, commercial included. No fee, no revenue share, no account.
- **Yours to change and share**, as long as the licence stays with it.
- **Not for sale as an engine.** You may not sell it as a game engine.

A "Made with Coldwave" splash is on by default. Turn it off with `[window] splash = false`. There is no telemetry.
