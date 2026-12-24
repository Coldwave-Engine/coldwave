<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/logo.svg"><img src="docs/logo_black.svg" width="360" alt="COLDWAVE"></picture></p>

<p align="center"><b>Every run, replayed exactly.</b><br>
A free game engine for 2D and 3D, with gameplay in Luau or C#.<br>
Version 0.5: a download for macOS on Apple silicon, and the source for everywhere else.</p>

<p align="center"><a href="https://coldwave.sh/showcase"><img src="docs/readme/last-train.webp" width="880" alt="A small wooden station high in the mountains at night, in falling snow: a lamp over the platform, warm windows, and a steam train that comes out of the snow and stops. Made in Coldwave and drawn by the engine."></a><br>
<sub>The last train, in the snow · built by a coding agent: scripts model every shape, the surfaces are free photographs. Drawn by the engine as a film, not in real time.</sub></p>

<table>
<tr>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/drowned-hall.jpg" width="430" alt="A ruined stone hall standing in still water, ivy on its great arch, and a stag looking back from the middle of it"></a><br><sub>The drowned hall</sub></td>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/marsh.jpg" width="430" alt="A marsh before sunrise: lanterns burning in the mist along a wet boardwalk, a boat tied beside it, and a heron on its post"></a><br><sub>A marsh before sunrise</sub></td>
</tr>
<tr>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/armada.jpg" width="430" alt="One figure in a red cloak before an immense gate, dark ships as tall as mountains hanging over a bright horizon beyond it"></a><br><sub>The armada</sub></td>
<td align="center" width="50%"><a href="https://coldwave.sh/showcase"><img src="docs/readme/scrap-riot.jpg" width="430" alt="Scrap Riot: a robot brawl on a factory floor, a combo of five, a press and a heap of scrap behind"></a><br><sub>Scrap Riot · a 2D crowd fight, in Luau</sub></td>
</tr>
</table>

## What it is

Coldwave is a game engine for 2D and 3D games. You write a game as text (a project file,
scenes in TOML, scripts in Luau or C#) and one program, `frost`, makes, plays, checks,
tests, profiles and exports it.

- **A run replays.** Sixty fixed steps a second and one checksum a step, the same on the
  desktop and in a browser. A game keeps a recording of a play, and `frost test` replays it
  and requires the same checksums and pictures, so a change shows exactly where the game
  went another way.
- **The engine is a server.** The editor, the command line and a coding agent are equal
  clients of one protocol: step the game, hold its input, read and write its world, swap a
  script while it runs, capture a frame. `frost mcp` serves it to an agent as tools.
- **Ask whether a game can still be won.** After a change, `frost playtest` (`game_playtest`
  for an agent) plays the game from its start with a small script that holds its inputs, and
  answers won, lost or stuck: at which step, what stood still, and a picture.
- **Models as text.** A file such as `fox.shape.toml` names parts, joins and paints them and
  gives them bones, and the engine makes the model from it: the same bytes on Apple silicon,
  on x86-64 and in a browser.
- **Small.** Built by the 0.5.4 release, a 2D game with a script (the `pong` template) is
  7.9 MB on the desktop and 1.92 MB for the web with gzip (WebGPU; 2.82 MB with WebGL2).
  `frost export` takes the smallest prebuilt player that has every part the game uses.

<p align="center"><a href="https://coldwave.sh/showcase"><img src="docs/readme/made-from-text.jpg" width="880" alt="A fox, a lit lantern and a rover with a headlamp stand on wet ground in the mist; each of the three is a model written as a text file"></a><br>
<sub>Made from text · the fox, the lantern and the rover are three text files</sub></p>

## What works today, and what does not

The current version is 0.5.4: `frost` with 9 templates and 137 protocol commands.

| | |
| --- | --- |
| **Works** | 2D and 3D games in Luau or C#, on macOS on Apple silicon, where everything is built and tested. Export to the web (WebGPU and WebGL2, tested in Chrome to the desktop's checksums), to the desktop, to an iPhone (your own, signed with your development identity, or the simulator) and to Android (an arm64 apk); both are played on real phones. 2D physics on Box2D, 3D physics on Jolt, navigation, interface, sound, animation, a profiler, a script debugger, and multiplayer by rollback |
| **Not yet** | A download for macOS on Apple silicon only, and not signed; anywhere else, build `frost` from source (below). Linux is built from source and tested on Ubuntu 24.04 on arm64, in a virtual machine with no graphics card: the tests pass and the recorded runs hold their checksums, but a window, sound and a real GPU are untried. Windows is unproven: nothing has run there yet. If you try either, please [report what happened](https://github.com/Coldwave-Engine/coldwave/issues). `frost store build` signs a build for the App Store or Google Play with your own identity; the upload to a store is yours. Consoles are planned: a port needs an agreement with each platform holder first. The editor, [coldwave-editor](https://github.com/Coldwave-Engine/coldwave-editor), lives in its own repository and follows the engine a little behind |

[What works today](https://coldwave.sh/status) is the full list, area by area, kept true
with each change.

## Install

On macOS on Apple silicon, one line installs the newest release as `~/.coldwave` and
puts `frost` on your `PATH`, after checking the download's sha256:

```sh
curl -fsSL https://coldwave.sh/install | sh
```

`frost update` brings an install to the newest release later. Or by hand: take
`coldwave-…-macos-arm64.tar.gz` from the
[releases](https://github.com/Coldwave-Engine/coldwave/releases) (the one whose name ends in `-csharp` for scripts in C#), unpack it
where you keep tools, and from inside the folder take macOS's download mark off it once:
the build is not signed.

```sh
cd coldwave-*-macos-arm64
xattr -dr com.apple.quarantine .
export PATH="$PWD:$PATH"
frost doctor
```

It exports to the web and the desktop with nothing more to install.

### From source

Anywhere else, or to change the engine, `frost` is built from this repository. It needs git, Rust
([rustup](https://rustup.rs); the toolchain the repository pins is fetched for you) and
a C and C++ compiler (on macOS, `xcode-select --install`). The first build takes a few
minutes.

```sh
git clone https://github.com/Coldwave-Engine/coldwave
cd coldwave
cargo build --release -p frost_cli          # target/release/frost
export PATH="$PWD/target/release:$PATH"
frost doctor                                # what this machine can build and export
```

`frost doctor` lists what is to fix for the desktop and the web, and exits with 1 while
anything is; `frost doctor --android` and `--ios` look at a phone's tools too, as it does
in a game made for a phone. A game is made, played and tested without any of it.

For the web, add the [Emscripten SDK](https://emscripten.org/docs/getting_started/downloads.html)
(7.0.1 is the version the engine is tested with; `source emsdk_env.sh` in the shell that
exports) and run `rustup target add wasm32-unknown-emscripten` in the `coldwave` folder, so
that the target goes to the toolchain it pins, which builds the players (anywhere else it
goes to rustup's default toolchain); the first web export builds two players,
a few minutes more. For scripts in C#, install the .NET SDK
10 or later and build with `cargo build --release -p frost_cli --features dotnet`.

## Your first game, in five minutes

```sh
frost new mygame --template platformer     # a finished small platformer to change
frost dev mygame/game.toml                 # play it in a window: arrows and Space
```

Leave it running, open `mygame/` in your editor and change a number in a script: the game
takes the saved file at once, without a restart. Then:

```sh
frost check mygame/game.toml               # what is wrong, as FILE:LINE: MESSAGE
frost test mygame                          # replay its recording: where your change shows
frost export web mygame/game.toml --out site   # a folder any static host serves
```

`frost new --list` names the templates. `frost reference` is the scripting reference,
for you and your agent alike.

## Read next

- [Install](https://coldwave.sh/start/install) and [your first game](https://coldwave.sh/start/first-game), step by step
- [The docs](https://coldwave.sh/docs/), from concepts to guides, and coming from Unity, Godot, Defold or Unreal
- [The scripting reference](https://coldwave.sh/reference/), generated from the engine
- [For AI agents](https://coldwave.sh/agents/): how an agent drives a running game and proves a change
- [Showcase](https://coldwave.sh/showcase) and [changelog](https://coldwave.sh/changelog)
- [Discord](https://discord.gg/9C8JaQRwTC), to ask a question or show what you made

To change the engine itself: [CONTRIBUTING.md](CONTRIBUTING.md), then [AGENTS.md](AGENTS.md)
and [DISCIPLINE.md](DISCIPLINE.md), the binding rules. Report a security problem as
[SECURITY.md](SECURITY.md) says; the [code of conduct](CODE_OF_CONDUCT.md) applies everywhere.

## Licence

The Coldwave License (`LICENSE`, `NOTICE`; [coldwave.sh/license](https://coldwave.sh/license)),
in plain words:

- Free for any game, commercial included: make games with it and sell them, with no fee,
  no revenue share and no account.
- You may change the engine and share it, keeping the licence with it.
- You may not sell it as a game engine.

The "Made with Coldwave" splash is on by default; turn it off with `[window] splash =
false`. No contributor licence agreement, no telemetry.
