# Your first game

Make a game from a template, change it while it runs, add a script of your own and export
it for the web and the desktop. It takes about ten minutes.

Start with [the small core and index](reference/core.md); fetch details with
`frost reference PAGE` or `frost reference --search words`.

## 1. Get `frost`

On a Mac with Apple silicon the download is the quick way
([install](guide/start/install.md)). Elsewhere, or to have the newest, build `frost` from the
engine's source with Rust. These commands clone the source and build it:

```sh
git clone https://github.com/Coldwave-Engine/coldwave
cd coldwave
cargo build --release -p frost_cli
```

**How you know it worked:** the program is `target/release/frost`. The rest of this page
writes `frost` for it.

### When something is off

`frost doctor` checks this machine, and a game when you name one:

```sh
frost doctor                    # this machine and this frost
frost doctor mygame/game.toml   # and the game
```

It prints one line a check, in under two seconds:

| Line | Means |
| --- | --- |
| `ok` | The check passed |
| `FIX` | Something to fix; the command or link that fixes it is under it |
| `warn` | Something that limits what can be done here |
| `skip` | Not checked, and why |

What it looks at:

| Area | Checks |
| --- | --- |
| This frost | On PATH, its players, the macOS quarantine mark, .NET for C# |
| Graphics card | The card, and whether the profiler can time it |
| Web | Emscripten, a browser with WebGPU |
| iOS | Xcode, simulators, a signing identity |
| Android | SDK, adb, NDK, Java, emulators, phones |
| This machine | Free disk and the cook cache |
| A game (when named) | Whether it loads, its recording, its `.mcp.json` and skills, and where it can be exported from here |

| Option | Does |
| --- | --- |
| `--why NAME` | Explains one check at length (`--why gpu-timing`: why the profiler's GPU time is null) |
| `--json` | The same answer as data, for an agent; the MCP tool `doctor` gives it too |

> **Note.** `frost doctor` changes nothing: it starts no window, browser or server and
> reaches no network.

## 2. Start from a template

A template is a finished small game. `frost new` copies one into a new folder, and you
change a game that already works.

```sh
frost new mygame
```

That copies `pong`, the smallest: two paddles and a ball, one script. Name another with
`--template`:

| Template | What it is |
| --- | --- |
| `pong` | The default and the smallest: two paddles and a ball, one script |
| `platformer` | A side-scroller with a tilemap level, a camera and music |
| `arena` | One screen, waves of enemies, a score |
| `breaker` | A brick breaker: three levels as three scenes, capsules, a combo |
| `shooter` | A top-down shooter aimed with the mouse, with a boss |
| `ballast` | A physics puzzle in three rooms: a crate to push, a lift, a seesaw, a cart, a drawbridge on a chain, and darts to hide from |
| `embers` | A third-person game in 3D: a hero to steer with the camera behind it (the engine's `Follow`), ramps, pillars, eight embers to gather and two wardens that chase |
| `flint` | A first-person target range in 3D: mouse look, a pistol with a magazine and recoil, targets that rise in three waves, a walkway up a ramp |
| `blank` | One square that moves, with every key of the project file written out, for starting from nothing |

**How you know it worked:** the folder now holds:

| File | Is |
| --- | --- |
| `game.toml` | The project file: which scene and scripts make the game, the window, the game's own components, the keys |
| `court.toml` | The scene: every entity the game starts with, by name, with its components |
| `pong.luau` | The script: a `step(dt)` function the engine calls sixty times a second |
| `sounds/` | Four WAV files, and the Python script that made them |

All of it is text you can read, apart from the sounds.

## 3. Play it

```sh
frost dev mygame/game.toml
```

**How you know it worked:** a window opens. W and S move the left paddle, Up and Down the
right one; first to five wins.

To play in a browser instead, add `--web` and open the address it prints (this needs the
Emscripten SDK; see step 7).

Leave it running for the next step.

## 4. Change it while it runs

Open `mygame/pong.luau`. Near the top is a table of numbers:

```lua
local TUNING = {
    ball_speed = 420, -- units a second at the serve
```

Change `420` to `700` and save.

**How you know it worked:** the game does not restart. The score and the ball stay where
they were, and the ball is faster from the next serve. `frost dev` prints one line for
each reload, with how long it took.

If you save a mistake, the line says what is wrong and where, the game waits, and it goes
on when you save a fix.

This works because what the game must remember is not in the script's local variables:
it is in components (the score is in the entity named `match`) and in the script's
`state` table, and both outlive a reload.

## 5. Add something of your own

Pong counts the hits of a rally but shows nothing. Show the longest rally so far, in
three steps.

**1. A place to write it.** Add this entity at the end of `mygame/court.toml`:

```toml
[best]
Transform = { x = 480, y = 28 }
Text = { text = "", size = 2, color = 0x8f939d, layer = 2 }
```

`Transform` puts it at the middle of the bottom edge (the frame is 960 by 540, the
origin is the bottom-left corner and y grows up). `Text` draws in the built-in font.

**2. A script to fill it.** Make a new file, `mygame/rally.luau`:

```lua
-- Shows the longest rally so far. `state` outlives a reload and is saved with the game.
state.best = state.best or 0

function step(dt)
    local rally = get(find("ball"), "Ball", "rally")
    if rally > state.best then
        state.best = rally
        set(find("best"), "Text", "text", "LONGEST RALLY " .. state.best)
    end
end
```

`find` looks an entity up by the name the scene gave it; `get` and `set` read and write
one field of one component. `Ball` is a component this game declares itself, in
`game.toml` under `[components]`.

**3. Tell the project about the script.** In `mygame/game.toml`, change the `scripts` line to:

```toml
scripts = ["pong.luau", "rally.luau"]
```

A new entity or a new script is read when the game starts, so stop `frost dev` (close the
window) and start it again.

**How you know it worked:** after the first rally the bottom edge reads `LONGEST RALLY`
and the count. From then on, saving `rally.luau` reloads it like any other.

## 6. Check it without playing

`frost check` lists what is wrong with a game without running it, one problem a line with
the file and the line:

```sh
frost check mygame/game.toml
```

It finds, for example, a key the project file does not know, a component a scene names
that nobody declared, a script that does not parse, a picture that is missing.

A game can also be run with no window, for a test or a picture:

```sh
frost run --headless --steps 2124 --shot end.png --state mygame/game.toml
```

The template's project file holds a recorded match (`recording`), and `frost run` replays
it: 2,124 steps, the same every time and on every machine. It prints:

- the step count
- a checksum of the world at the end, and one of the whole run
- with `--state`, what each script keeps in `state`

**How you know it worked:** the state line holds `"rally.luau":{"best":4}`, and `end.png`
is the last frame.

The project file also says what that match comes to (`replay = { steps = 2124, checksum
= "..." }`), and `frost test mygame` holds the game to it and to its `shots`. A change that
alters how the match goes fails the test and prints the new checksum. When the change is
meant, write that one in.

## 7. Export it

### For the web

The web export needs, from a source build:

| You need | How |
| --- | --- |
| The [Emscripten SDK](https://emscripten.org/docs/getting_started/downloads.html) | On your `PATH` |
| The web target for Rust | `rustup target add wasm32-unknown-emscripten` |

`frost` says so if either is missing. This command writes the folder a static web host
serves:

```sh
frost export web mygame/game.toml --out mygame-web
```

The folder holds a page, the game's files and two builds of the player, one for browsers
with WebGPU and one for the rest.

**How you know it worked:** it prints what each kind of browser downloads. To try the
folder, serve it with any static server, for example
`python3 -m http.server --directory mygame-web`.

### For the system you are on

This command writes the player, named after the game, with the game's files beside it:

```sh
frost export desktop mygame/game.toml --out mygame-desktop
```

Send the folder to someone on the same kind of system; they start the player and it
plays.

> **Note.** There is no installer, and nothing is signed.

## Where next

- [The core and index](reference/core.md) start small; `frost reference CALL` fetches one entry.
- `frost reference --all` ([scripting.md](scripting.md)) is the whole scripting API and every component that is
  drawn, on one page.
- Give each kind of thing its own component (`Moth = {}`, `Coin = {}`), and a name to a
  thing there is one of: editors group a scene's entities by it, and `each("Moth")`
  finds them.
- The other two templates are worth reading even if your game is neither: their
  `kit.luau` is a library of helpers to copy and change (tile collisions, a camera that
  follows, animation frames, a key pressed this step).
- `frost serve mygame/game.toml` and `frost mcp mygame/game.toml` serve the running game to
  a program or an AI agent: it can step the game, hold keys, read and change entities,
  and take pictures. `frost protocol` lists the commands.
- `frost --help` lists the commands a game is made with; `frost help --all` lists everything `frost` does.

## Command output

Plain-text `next:` hints go to standard error for every CLI command, leaving the
result last on standard output for callers that read it. JSON answers carry hints
as data; protocol streams never contain unframed hints.
