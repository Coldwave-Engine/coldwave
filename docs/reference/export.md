# export

Use when shipping a game to desktop or browser, choosing export settings or customising the web loader.

```toml
# Optional: the page a web export shows while the player downloads. The page opened with
# `?mute` plays no sound at all and the game runs the same.
[web]
# "default" is the game's own first picture, soft and small (`still.jpg`, drawn by the
# export), under the title and over a hairline of real progress; "none" shows nothing; a file
# like "web/loading.html" is the game's own (`frost reference export`).
loader = "default"
# The title over the loader; it names the browser tab too.
title = "Night Signal"
# The page's colour, as 0xRRGGBB, also around a frame that does not fill the window (left
# out: the window's background).
background = 0x1d2b53
# The progress line's colour, as 0xRRGGBB (left out: 0xd3e5ee, the mark's ice): also the
# page's controls' and its Resume's.
accent = 0xffec27
# Who pauses the game on its page: "page" (left out) stops the step clock on Esc, when the
# window is left or on P, and says why on a panel with Resume; "game" draws nothing over a
# game with a pause of its own, which hears the pointer let go (`input.captured`) and the
# window left (`events("away")`) and pauses itself. Never recorded: no step runs while the
# page pauses. A game with [net] is never stopped.
pause = "page"
# The page's controls over the game: "stack" (left out), a mark in the top right corner
# that opens into pause, restart, sound and fullscreen; "bar", the same along the bottom;
# "none". F, M, P and Esc are the page's only when the game binds none of them.
controls = "stack"
# The page's own script, a JavaScript module run once after the engine's: a shop, a high
# score kept by your site. `frost.say` and `frost.on` talk with the game's scripts
# (`page.say`, `events("page")`). What it imports by a path (`./web/hud.js`) comes along; a
# file that is not in the project is refused (E0616). Left out: none.
script = "page.js"
```

```toml
# Optional: what `frost export` writes beside the game. A file of the game may have a
# source note beside it (`art/slime.png.from.toml`, and the service's terms as
# `art/slime.png.terms.txt`), which the editor writes; the export always writes
# `credits.txt` from them. `title` names the app.
[export]
# "file" (the default) leaves the notes out of the game; "full" copies each note and
# terms file beside its file too.
credits = "file"
# "pack" (the default) seals the game's files in one, game/game.pack, which the player
# checks whole before it loads anything (E0803 for one changed by a byte); "loose" writes
# each file as it is, for a game that is to be read or modded. `--files` on the command
# line wins. Not copy protection: no key is hidden.
files = "pack"
# A square PNG for the app `frost export ios` and `frost export android` make, 1024 pixels a
# side for the stores (on Android also an adaptive icon, its background the picture's edge
# colour); left out, one made from the title's initials, and W0463.
icon = "art/icon.png"
# The colour behind the icon in Android's adaptive icon, 0xRRGGBB; left out, the colour
# the picture's edge has most.
icon_background = 0x2b8a3e
# The version the stores show, one to three whole numbers with dots between; left out,
# "1.0".
version = "1.2.0"
# The build number a store knows an upload by, from 1; raise it before each upload, for
# both stores at once. Left out, 1.
build = 7
# Whether a phone backs the game's saves up and brings them to a new phone: on Android
# the saves alone, never its pictures; false, nothing of the game. An iPhone backs its
# saves up whatever this says. Left out, true.
backup = true
# Whether the game's window shows its frame times: picture to picture and a frame's step
# time (now, median and most of two seconds), steps and draw calls, and a line naming the
# C#'s route, the graphics and the engine, at the bottom in the middle. For a build to measure
# with, not one to ship (the export says so); never in a checksum or a picture the engine
# takes. `--timings` on the command line does the same. Left out, false.
timings = false
```

```toml
# Optional: what only an iOS app says. `local_network` is the sentence iOS shows when a
# game with [net] first reaches another device on the local network
# (NSLocalNetworkUsageDescription); left out, "NAME plays with other players on your
# network.". `icon` is a layered icon made with Icon Composer, the `.icon` folder it saves,
# which the iPhone shows in place of [export] icon, in each of its looks; Android still
# shows [export] icon.
[ios]
local_network = "Find a friend's phone on this Wi-Fi to duel."
icon = "art/AppIcon.icon"
```

## Shipping a game

`frost export desktop game.toml --out build` writes the player and `game/` beside it.
The player starts that game with no arguments. No installer or signing is supplied.
`frost export web game.toml --out site` writes a static site with WebGPU and WebGL2
players; the page chooses what the browser supports. `frost play site` serves it locally.
`frost dev game.toml --web` serves with reload. A checkout export needs the Emscripten
SDK and the wasm32-unknown-emscripten Rust target; `frost help export` lists options.

Every export seals the game in one file, `game/game.pack` (`[export] files = "pack"`, the
default): the files a loose export would write, each checked by SHA-256 and the list sealed
by one more, text stored deflated. The player checks the whole pack before it loads
anything, and refuses one changed by a byte with `E0803`, naming the pack: install or
export it again. `--files loose` (or `files = "loose"`) writes each file as it is, for a
game that is to be read or modded, the same bytes. `frost pack list game/game.pack` names
each file and its size, never what is in it. A pack stops a game being read or changed by
opening a folder and detects tampering. A page's packs are gzipped and under 24 MB each (cut in
pieces, `game.2.pack`, where larger), and what it fetches while the game plays is in
`later.1.pack` on: any host that sends files will do. A pack is not copy protection: no key is hidden in the
player, and whoever has it can in the end read what it reads. `frost dev`, `frost run`,
`frost serve`, `frost test` and the editor always read the game's own files.

Every export carries `licences.txt`: the libraries built into its player (the Rust crates,
Luau, Box2D or Jolt, stb, Basis Universal), each with its licence and where it comes from, and the texts of
those licences, each once. Most of them ask that their text goes along with a program
built from the library, which is why the file is there; the engine does not judge what
else a game owes anyone. The list follows the player's parts, so a game with no sound or
no scripts lists fewer. A downloaded `frost` builds nothing: it copies, of the ready-made
players it came with, the one with the fewest parts that has every part the game uses (one
that only draws, one with Luau, animation and sound, the same for 3D with 3D physics and an
interface, or one with every part), says which and why, and lists that one's. It is beside the game on a desktop and on the web (the page does
not load it, so no browser downloads it), inside the `.app` for iOS, and
`assets/licences.txt` in an apk. Not in it: what a compiler adds to every program (the
Rust standard library, the C and C++ runtime) and .NET's runtime in C# compiled ahead of
time.

## The loading page

Until the game's first picture a page shows the engine's loader: `still.jpg`, the game's own
first picture that is not one flat colour (looked for in its first two seconds), 640 wide and
under 60 KB; the title, if the game has one; a hairline that fills with the bytes that have
arrived; and after three seconds how much comes in all. It fades out over the real frame. The export draws the still, so a machine with
no graphics device writes none and says so; the engine's mark, a line and the size of the
download then stand there. With a menu up in it, the still is softer and dimmed: nobody can
press it.

`[web] loader = "web/loading.html"` puts a piece of HTML of the game's own there instead: what
stands in a page's body, with its `<style>`, and whatever it needs inside it (SVG, `data:`).
The page says how far it is on the element it stands in, `#loader`:

| what | is |
| --- | --- |
| `--loaded` | 0 to 1, for CSS: `width: calc(100% * var(--loaded))`; it never goes back |
| `data-stage` | `fetching`, `starting` (every byte is here), then `done` (it fades and is taken away) or `failed` (the page says why over it) |
| `data-size` | what comes in all, `10.9 MB`: `content: attr(data-size)` |
| `<i class="still"></i>` | the game's first picture, where its frame will stand |
| `<i class="bar"></i>` | the hairline, in `[web] accent` |

A script hears the same as an event, in bytes as they come over the line:

```js
addEventListener("loading", ({ detail }) => {
  const { stage, arrived, expected, reason } = detail; // reason: a sentence when "failed"
});
```

A whole one, with no script, is a ring that closes over the game's first picture:

```html
<style>
  .ring { position: absolute; inset: 0; margin: auto; width: 72px; height: 72px; border-radius: 50%;
          background: conic-gradient(#ffd34d calc(360deg * var(--loaded, 0)), transparent 0);
          -webkit-mask: radial-gradient(closest-side, transparent 88%, black 90%);
          mask: radial-gradient(closest-side, transparent 88%, black 90%); }
</style>
<i class="still"></i>
<i class="ring"></i>
```

A file that is not there, is outside the project, or is a whole page (`<html>`) is `E0615`, which `frost check`
finds. A game script is told nothing of any of it: what has arrived is no part of a run.

A game with a KTX2 picture is exported with a player that reads them; any other game's
player has no reader. From a checkout that player is built. For a downloaded `frost` those
players are a download of their own, which the export names (`E0554`) and fetches
nothing: unpack it beside `frost`, or set `FROST_KTX2_PLAYERS_FROM` to the folder or the
address that holds it and `frost export web game.toml --out site --fetch` gets it once
into frost's cache, where every later export finds it. `[pictures] use = "plain"` in the
project file ships the plain pictures instead and needs none of it; the export's last
lines say what the pictures take of graphics memory (`frost reference optimize`).

## C# as machine code (Fusion native)

A game whose every C# script Fusion compiles whole (every method of it and of its
libraries, marked `[FusionCompile]` or not) can export to `desktop`, `ios`, `android` and
`web` with no .NET in it: Fusion compiles the C# to one module, which the page runs, and
for the others wasm2c writes it as C and the target's C compiler makes
`game/csharp/fusion.dylib` (a framework on iOS, `libvenfusion.so` on Android), which the
player opens. `frost test --exported` holds the run to .NET's, step for step; the release
notes name what still differs. It is asked for with
`[csharp] fusion = "native"` in `game.toml` (or `FROST_FUSION_NATIVE=1` for one export);
the default stays .NET's until Fusion's speed is measured, and `frost check` says of
each script whether it is whole and could ship so, or what Fusion did not compile. Asked
for, the export says `Fusion compiled main.cs to machine code in csharp/fusion.dylib`, and
`frost run` of the exported game says `main.cs ran as Fusion's machine code`.
`fusion = "dotnet"` (or `FROST_FUSION_NATIVE=0`) keeps .NET everywhere, the web too.
On a desktop or a phone, a loop Fusion does four rows at a time whose rows are each their
own runs in fixed chunks of 4,096 rows on several threads (the machine's cores, at most 8;
`FROST_SCRIPT_THREADS=N`, 1 to 8, for `frost`'s verbs), to the same bits on any number; a
page runs them on its one thread.
Machine code needs wasm2c 1.0.42 (in the download with C#; else `FROST_WASM2C=PATH`) and a
C compiler (`xcode-select --install` on macOS). Without one, .NET compiles the game and one
line says why: `Fusion compiles all of this game's C#, and .NET compiles it this time: ...`.

Exports copy required assets and leave recorded input out unless requested. Browser
sound waits for a key press, click or touch. The frame keeps its aspect ratio and
input is measured within it. Configure the browser loader under `[web]` below.

## A page that drives the game

A site's own script can read and drive a web export through the page's `frost` object.
Wait for `frost.ready`. Each call is done when it returns; all but the first return
`{ step, checksum }` (the world checksum `frost run` prints, 16 hexadecimal digits) and
throw when what was asked cannot be done.

| Call | Does |
| --- | --- |
| `frost.checksum()` | The world checksum now, after any step |
| `frost.drive(true)` | The page drives the clock: no step runs by itself until `frost.drive(false)` |
| `frost.advance(n)` | `n` steps now, on the keys, pointer and pads held at that moment |
| `frost.replay(n)` | `n` steps now, on the recorded input |
| `frost.reset()` | The game again from step 0, with nothing downloaded again |
| `frost.seek(step)` | The game at that step of its recorded run |

The player evaluates no script from text: a Content-Security-Policy needs
`'wasm-unsafe-eval'` and never `'unsafe-eval'`. `frost export web --player-name NAME`
names the player's files and the page's object (`window.NAME`) and sends a browser
none of the engine's names. The engine's guide to the web page has the player's C
exports, saves under reset and seek, the policy and the limits.
