## Example 1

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

## Example 2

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

## Example 3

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

## Example 4

```js
addEventListener("loading", ({ detail }) => {
  const { stage, arrived, expected, reason } = detail; // reason: a sentence when "failed"
});
```

## Example 5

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

