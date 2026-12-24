# A page that drives a web export

`frost export web` writes a page that plays the game by itself. A site that wants more (a
step counter beside the game, a replay with a scrubber, many copies of one game kept in
step) drives the player from its own script. Everything here is opt-in: a page that calls
none of it plays as it always did.

## The page's calls

The exported page keeps one object, `window.frost`. Wait for `frost.ready` (a promise kept
when the game is running), then call:

| Call | What it does |
| --- | --- |
| `frost.checksum()` | The game's world checksum as it stands: 16 hexadecimal digits, the number `frost run` prints as `world checksum`. Callable after any step. |
| `frost.drive(true)` | The page drives the clock. The game runs no step of its own, only those the page asks for, and goes on drawing. `frost.drive(false)` gives the clock back: the game runs on from where it stands, and the time the page drove is not played. |
| `frost.advance(n)` | Runs `n` steps now (1 when left out) on the keys, pointer and pads held at that moment. |
| `frost.replay(n)` | Runs `n` steps now (1 when left out) on the game's recorded input, whatever it records: keys, a pointer, sticks. Past the recording's end every action is at rest. Asked of a game at step 0, it plays in the frame the recording was made in. |
| `frost.reset()` | Starts the game again from step 0, live: in the page's frame, for a game that fills. Nothing is downloaded or compiled again. |
| `frost.seek(step)` | Puts the game at `step` of its recorded run, backwards or forwards, in the frame the recording was made in. |

Every call is done when it returns. All but `frost.checksum()` return `{ step, checksum }`:
the step the game stands at and its world checksum there. `frost.advance(n, false)` and
`frost.replay(n, false)` return `{ step }` alone: the checksum reads the whole world, which
in a large game takes longer than the step (Night City: 22 ms a call against a 7.4 ms
step), so a page that steps every frame and reads no checksum passes `false`. They throw an `Error` with the
engine's message when what was asked cannot be done: the game is not running yet, a
script failed in a step (the game stands at the step that failed), or more than 36,000
steps were asked for at once.

```js
await frost.ready;
frost.drive(true);
frost.reset();
var at = frost.replay(600);        // { step: 600, checksum: "6247c06f39f26f2b" }
frost.seek(300);                   // { step: 300, ... }
frost.replay(300).checksum === at.checksum;  // true, on every machine
```

The checksum at a step is the one `frost run --headless --steps N GAME.toml` prints
natively: the same game stepped the same way gives the same number in a browser, on a
phone and on a desktop. `frost run` also prints a `run checksum`, every step's world
checksum folded into one; a page that wants it asks for one step at a time and folds
the answers itself (FNV-1a over each checksum's eight bytes, low byte first, starting
from `cbf29ce484222325`).

What to know:

- **Input by step.** `frost.advance` reads the keys before its first step, so the keys a
  page holds when it asks are that step's keys. Under the game's own clock, and with
  `frost.step(n)` (which leaves its steps for the next frame), they are read once a frame.
- **Reset and seek are not the same start for a game that saves.** `frost.reset()` is a
  fresh start, as a person's reload is: the game starts from the saves the browser
  keeps. `frost.seek(step)` stands on the recorded run, which starts from the saves the
  recording declares (none, when it declares none) and keeps nothing. To replay such a
  game from its start, `frost.seek(0)` and then `frost.replay(n)`.
- **A seek is a replay.** Forwards, a game that only its recording has moved runs on
  from where it stands. Backwards, or after live input, the game is loaded again and
  played from step 0, in the call: seeking to step 3,000 runs 3,000 steps before it
  returns. A shipped player keeps no snapshots (the tools do, `game.seek` over the
  protocol); see "Not built yet".
- **A recording in a file of its own** (`recording = "run.toml"`) is left out of an
  export unless it is asked for: `frost export web --recording`. One written in the
  project file is always there.
- **A recording plays in the frame it was made in, whatever the page's size.** The frame
  is input, as a key is: a game's interface is anchored to its edges, a camera sees to its
  sides and a script reads `frame.size()` and `frame.safe()`, all of which are in the
  world or reach it. A game that fills its window (`[window] fit = "fill"`) is live in a
  frame of the page's shape, so live it is another game on every page, and
  `frost.checksum()` at its step 0 differs with `?size=`. Its recording says the frame it
  was made in (`frame` and `safe` beside `recording`; left out, `[window] size` and no
  insets), and is played there: `frost.seek(step)`, and `frost.replay(n)` asked of a game
  at step 0, load the game in the recording's frame when it has another (the player says
  `the recording plays in its own frame, 1280 by 720, until the game is reset`), and come
  to the checksums of `frost run` on a page of any size. The game stays in that frame,
  drawn as large as fits the page, through whatever is asked next, until `frost.reset()`
  starts it live again in the page's. Recorded steps asked of a game that live input has
  moved run on in the frame it has. A held step (`?hold=N`) is always in the recording's
  frame. Before r451 a seek and a replay kept the page's frame, and a filling game came
  to a world of its own for every `?size=`.
- **Drawing goes on.** A driven game is drawn every frame as it stands. A page that
  wants no drawing (a tile off the screen) pauses the frames itself:
  `Module.pauseMainLoop()` and `Module.resumeMainLoop()`.

`frost.time(rate)` and `frost.step(n)` are as they were: the rate of the game's own clock,
and steps left for the next frame.

## Talk with the game

The page's own script is a module the project names, and every export has it, linked once
after the engine's:

```toml
[web]
script = "page.js"
```

What it imports by a path (`import "./web/hud.js"`) comes along, and so on from there; an
address (`https://`) stays the browser's to fetch, and a picture goes inside the script as
`data:`. The files lie in `game/` under their own names, on the page's own origin, so
`script-src 'self'` allows them. `frost check` refuses a file that is not there, at the line
that names it (`E0616`), and `frost dev --web` loads the page again when one is saved. The game
is the same with it and without: no checksum knows it.

There a game that talks with its page has two more calls (its page's script calls one of them,
or its own scripts name `page.say` or `events("page")`):

| Call | What it does |
| --- | --- |
| `frost.on(name, heard)` | Calls `heard(value)` each time the game says `name` (`page.say(name, value)`), after the frame that did. Once each, however often a network game plays the step again; nothing on a recording, and nothing of the time before this player came in. May be called before `frost.ready`. |
| `frost.say(name, value)` | Says a name and a value to the game, which reads them in its next step with `events("page")`. The value is anything JSON has but `null`; the name has 1 to 64 letters. Before `frost.ready` it waits. Answers `false`, with nothing said, for a value a game cannot hold, more than 512 bytes (a token: 1,024), or more than one a second after a burst of four. |

```js
frost.on("won", function (said) { show(said.score); });
frost.say("colour", { hue: 3 });
```

```lua
function step()
    for _, event in events("page") do
        if event.name == "colour" then paint(event.player, event.said.hue) end
    end
end
```

- **It is input.** The game's recording has it, and with a relay it is of one step on every
  machine, about the player of that page. A person can say anything from their own page, so a
  game trusts it no more than a key.
- **`token` is the relay's.** `frost.say("token", HEX)` hands the game's connect token
  ([the relay's guide](guide/guides/relay.md#from-the-page-to-the-game)) to the relay the
  project names: said before the game asks for a seat, the seat is asked for with it; said in
  a match, the relay checks it and tells every seat. The game reads `events("page")` named
  `"token"` with `{ user, owned }`, which no page can say itself.
- Without `[net] relay`, peers who meet by an address do not carry a page's words.

`fixtures/page` is a game that does all of it.

## When the game is seen

`frost.ready` is kept when the program has started, which is before the game's first
picture: by seconds for a game that loads much in its first frame (the open world, a 3D game in C# outside this
repository, showed its first picture 12 s after it). `frost.shown` is kept when the graphics card has finished the game's
first picture, the splash's not counted. Both write into `frost.times`, in milliseconds
since the page was opened (`performance.now()`):

```js
const times = await frost.shown;   // { ready_ms: 2140.5, shown_ms: 3912.0, shown_step: 0 }
```

`shown_step` is the step the first picture is of. The native player prints the same moment
as a line, `first picture at step 0 after 1.84 s`, from the program's start.

The page waits for what the first scene draws and plays and for small files. The game's
large other pictures and sounds (`game/later.toml` names them) are fetched while it plays,
once the player's last byte is here, in packs of some 5 MB (`game/later.1.pack` on), two at a
time, and each is drawn or heard from the frame after its own last byte arrives; until then it is drawn or played as
nothing. The large pictures inside its models come the same way: the model is drawn at once
with each at 64 pixels, and sharpens a level at a time as they arrive. So do its models' levels
of detail (`cat.lod1.glb`): the finer model is drawn until they are here. No recording
notices any of it (`docs/design/web-loading.md`). `frost.later` counts
them, `{ files, arrived, received, failed }` (`received` in bytes over the line), and `frost.fetched` is
a promise kept when every one has come or failed. A page asked to hold a step (`?hold=N`)
starts the game once every file is here, so the held picture is the whole game's, and
shows that the game could not start when one did not arrive:

```js
await frost.fetched;   // frost.later: { files: 10, arrived: 10, received: 652117, failed: 0 }
```

What a frame draws with, its pipelines, is built when a frame first draws with it: with
WebGPU by the browser beside the page, on its own threads, every one of the frame's at
once, and the rest after the first picture, a few at a time, before a frame needs them;
with WebGL2, which links on the page's thread, one or more a frame, and none ahead (a
hundred links after the first picture were seconds of a game at a few frames a second).
A frame drawn with one not built yet is not shown, and the canvas keeps the picture
before it, so a picture never lacks a thing and the page never waits for a compiler: a
3D game that took 6 to 23 s to its first picture on a first visit, with the tab frozen
meanwhile, shows it as soon as its own pipelines are built. The page's loader stays until the first picture, the splash's or the game's,
and the splash's time and the game's clock start with it: the game is not played behind
an empty canvas. The player says how far it was, `20 of 237 pipelines built for it`.

## Around the game

Every exported page does the same few things around its game, the way good players do
(`crates/frost_platform/src/web/controls.js`). A recorded or deterministic run is never touched: the page's pause stops the step
clock, so no step runs while it is up, and all the game is told (keys let go, the pointer held
or not, the window away and back) is ordinary input at a step.

| When | The page | The player sees | The game is told |
| --- | --- | --- | --- |
| The game asks for the pointer (`input.capture`) | Locks it on the press that started the game, while the browser still counts that press; else on the next press on the game, which is then the page's, never a shot | The game | `input.captured` true |
| Esc while the pointer is held (`[web] pause = "page"`) | Stops the clock before the game hears anything, lets every key go, shows its panel with Resume focused | "Paused. You pressed Esc." | Nothing until Resume |
| Resume: a click, Enter, the panel's backdrop | Takes the pointer back, then runs the clock from the same step | The game | Nothing: it never saw the pointer go |
| Resume within Chrome's second after Esc | Chrome refuses; the page asks again on the same press as the wait ends | "One moment", then the game | As above, up to a second later |
| Esc in fullscreen, a top-level page | Esc is claimed (Keyboard Lock): pauses with no wait; holding Esc leaves fullscreen | The panel, still fullscreen | Nothing |
| The window or the tab left, after the first press | Every key let go; pauses; never resumes by itself | "Paused while you were away." | `events("away")`, keys up |
| The same, in a game with a `[net]` table, or its page opened with no focus (a tab behind, a frame) | Every key let go; pauses nothing: the others play on. With the focus back the next key is the game's; a click takes the pointer again | "Click to play", until the page has the focus | `events("away")`, keys up |
| Cmd pressed (macOS sends no key-up under it) | Every key let go | - | Keys up |
| Space, the arrows, PageUp/Down, Home, End, the wheel | Never scroll the page while the game plays | The game | The key |
| Tab | The game's only while it holds the pointer; else it moves the focus | - | `Tab` then only |
| F, M, P, Esc not bound by the game | Fullscreen, sound, pause | - | Nothing |
| A double-click, in a game that binds no pointer button | Fullscreen | - | Nothing |
| The pointer refused for good (a sandboxed frame) | Stops asking; says so | "This page cannot hold the mouse here" | `input.captured` false |
| A gamepad: Start (when the game leaves it free), A, B, the cross; a pad gone | Pause and resume, the panel's buttons; a pad gone pauses | The panel | `events("pad_gone")` |
| A touch screen | Never asks for the pointer; the controls stay, thumb-sized | The game's touch controls | Fingers, as always |
| Esc in a frame, as in this site's embeds | The same as in its own page: pauses, or with the game's own pause, the game's; the site's Stop control, not Esc, ends the game | The panel | As above |
| `frost.drive` or `?hold` | No pause, panel or controls | - | - |

With `[web] pause = "game"` the game has a pause of its own and the page draws nothing over it: Esc
lets the pointer go, the page lets the keys go, and the game hears `input.captured` false (and
`away` when the window went) and shows its own menu; its own RESUME, a press of the game, asks for
the pointer and the page takes it on that press. The page still says one thing there, because the
game cannot know it: Chrome's wait after Esc. A game played over a network (`[net]`) is never
stopped by the page.

`[web] controls` is what shows over the game: `"stack"` (the default), the engine's mark in the
top right corner of the frame that opens into pause, restart, sound and fullscreen and sinks away
two seconds after the pointer last moved; `"bar"`, the same along the bottom; `"none"`. In a
frame under 300 points tall, as a site's embed is on a phone, the stack opens into one row along
the frame's top edge, the mark at its right end where it was. A press or a tap on the mark opens
them and they stay open until the mark is pressed again, the game is pressed, or a control is
chosen: pause, restart and fullscreen fold them away, sound leaves them open to be pressed back;
a keyboard's focus shows them while it is in them. They are
gone while the game holds the pointer, follow the frame's size (container queries), take the
colour of `[web] accent`, and on a touch screen stay where a thumb finds them, 44 points square.
A page whose loader shows a title of its own, a page of the game's, or nothing (`loader = "none"`), shows three dots
in place of the engine's mark. Sound starts on the first press, as always; M and the controls
mute it, and the site remembers that (`localStorage`, `frost.muted`).

A shipped page names its manifest (`manifest.webmanifest`, beside it: the game's title, its
colour, which way up it is held, `display: "fullscreen"`) and the tags a phone reads, so a game
kept on a phone's home screen opens with nothing of the browser around it: on an iPhone, which
has no fullscreen for a page's element, the one way to the whole screen.

What is not done here: a quality button (a game's `[tiers]` have no call from a page yet), the
picture button, and the page's "Game over" for a game that ends itself.

## What a frame costs in a page

A page can read what its frames take, by the engine's own spans: the names `frost profile`
and `frost bench` print (`step`, `scripts`, `render.frame` and its parts, `gpu.submit`).
Nothing is timed for the page and nothing kept until one of these is called.

```js
await frost.ready;
frost.seek(0);
const drawn = await frost.frames(300, 1);   // 300 frames now, a recorded step before each
console.log(drawn.text);                    // a table for a person
drawn.ms.median;                            // a frame's work on the processor, in ms
drawn.spans.find((span) => span.name === "render.frame").ms;

frost.profile(true);                        // time the frames the browser asks for
// ... play for a while ...
console.log(frost.timings().text);          // frames a second, and the same table
frost.profile(false);
```

- `await frost.frames(n, steps)` draws `n` frames one after another, with no wait for the
  display, and answers what they took. With `steps`, each frame comes after that many
  steps of the recorded input and the page drives the clock from then on (as
  `frost.drive(true)`): the same frames on every run and every machine, what
  `frost bench --draw` plays natively. Without it the game's own clock runs as it does.
- `frost.profile(on, kept)` times every frame the browser asks for from then on and keeps
  the last `kept` (3,600 when left out: half a minute at 120 frames a second);
  `frost.profile(false)` stops and forgets them. `frost.timings()` answers what
  those frames took.

Both answer one object, which `JSON.stringify` takes:

| Field | What it is |
| --- | --- |
| `frames` | How many frames it covers. |
| `ms` | A frame's work on the processor (its steps, its drawing, the hand-over to the graphics card) as `{ median, p99, worst }`. |
| `gap_ms`, `fps` | From `frost.timings()`: the time from one frame to the next, and the frames a second it comes to. A browser shows no more than its display does, so `ms` is the work and `fps` is what was seen. |
| `through_ms` | From `frost.frames()`: the time a frame took until the graphics card had finished them all. |
| `steps` | The steps a frame ran, `{ median, p99, worst }`: more than one when the game cannot keep up. |
| `spans` | One `{ name, ms, worst, count }` each: the median frame's time, the worst frame's, and how many times it ran in a frame, the largest first. A span inside another is in both. |
| `counters` | The median frame's `draw_calls`, `triangles`, `mesh_instance_bytes` and the rest. |
| `text` | All of it as a table. |

A browser's clock has a grain of 0.1 ms (0.005 on a page that is cross-origin isolated),
so a span that takes less reads 0 or 0.1. There is no time of the graphics card's own:
`through_ms` is the nearest thing a page can know. The player keeps none of this; the page
keeps the frames it was asked to.

`frost.replay(n)` and `frost.advance(n)` answer with the world's checksum, which reads
every byte of the world: in a large one that takes longer than the step (Night City,
87,329 things: 14.6 ms a call against a 7.4 ms step). A page that steps the game every
frame and reads no checksum passes `false` after the count, `frost.replay(1, false)`, and
is answered `{ step }` alone.

## A game in C# in a page

`frost export web` and `frost dev --web` of a game in C# (a `frost` with C#: the download whose
name ends in `-csharp`, or a build with `--features dotnet`) put .NET's runtime for a browser
beside the player, in `dotnet/`, and the page runs the game's C# in it: any C#, to the
checksums `frost run` comes to. No variable is set for that. A browser downloads about 1.1 MB
more with gzip than for the same game in Luau, compiled ahead of time: 1.65 MB of .NET, less
the Luau host, which the player of a game all in C# is built without (`frost export web
--verbose` prints each file; "What a browser downloads", below).

- **A game marked for Fusion exports as it did.** When every script of the game has a class
  marked `[FusionCompile]`, the export is a module with no .NET (`docs/csharp.md`), and the
  page is the one it was; so is any game Fusion compiles whole, marked or not, whose project
  asks (`[csharp] fusion = "native"`, docs/fusion-native.md), and `fusion = "dotnet"` gives
  any game the runtime. `FROST_CSHARP_WEB=0` holds every game to the module, so one Fusion
  does not compile whole is refused; `FROST_CSHARP_WEB=1` gives every game the runtime. A
  game in Luau exports the page it always did, whatever the variable says.
- **What the export reads.** The .NET SDK, and three packages of Microsoft's for the SDK's
  version, about 30 MB, that no SDK carries whole: `Microsoft.NET.Sdk.WebAssembly.Pack`,
  `Microsoft.NETCore.App.Runtime.Mono.browser-wasm` and `Microsoft.NET.ILLink.Tasks`. The
  download with C# has them in `csharp-web/` (for .NET 11.0.0) and the players in
  `players/gpucs`, `glcs`, `gpu3dcs` and `gl3dcs`, and lighter ones for a game in C# alone
  (`-noluau`, `-lite`): with it, nothing is built and nothing is
  fetched. A `frost` built from a checkout has no such folder; `FROST_CSHARP_WEB_PACKAGES`
  names one (a NuGet folder), and the SDK's own `library-packs` and NuGet's folder for the
  person (`~/.nuget/packages`) are read too. When none has a package the export names it
  (`E0311`) and fetches nothing: `frost export web GAME.toml --out DIR --fetch` fetches from
  nuget.org, once, into frost's cache, which later exports and `frost dev --web` read.
- **Licences.** The runtime is Microsoft's, under the MIT licence. Its licence and the
  notices of what it is made with are in `dotnet/`, and the export's `licences.txt` lists
  it with both, beside the libraries in the two players.
- **`frost dev --web`.** A saved C# script that compiles is published again and the tab
  loads itself again: some seconds, where a Luau script is swapped in a running game.
- **Which browser.** The runtime is compiled with WebAssembly's newer exceptions
  (`try_table`), so the page needs Safari 18.4 (macOS and iOS), Chrome or Edge 137, or
  Firefox 131, as
  [MDN's data](https://github.com/mdn/browser-compat-data/blob/main/webassembly/exceptionsFinal.json)
  has it and, but for Edge and iOS,
  [webassembly.org's](https://github.com/WebAssembly/website/blob/main/features.json). The
  page asks the browser first: an older one sees "This game could not start" with the
  versions, before any of the game is fetched. Played in headless Chrome only: not tested in
  Safari, Edge or Firefox. A game in Luau or Fusion needs none of it.
- **What a browser has not.** A script that names files or sockets of .NET's is warned
  of by the export (`W0316`), and by `frost check` with `FROST_CSHARP_WEB=1`; threads are
  `CW111` on every route.
- **Static fields outlive a game.** The page starts .NET once, so a game it loads again
  (`frost.reset()`, a `frost.seek` back) finds each script's static fields as the game
  before left them, where `frost` compiles a script anew at every load. The engine calls
  the script's `OnRestore()` before anything else of it in the game loaded again, as it
  does after a put back, and a script that empties its caches there plays the same game
  again (`docs/csharp.md`, "Static fields"; `fixtures/csharp/again`). Before r452 it was
  not called, and such a game replayed to another world after a reset.
  `frost test --exported web GAME.toml` holds a game to it: it plays the exported page's
  recording in both players, again after `frost.reset()` and after seeks, every step's
  world the one `frost` has.

### Compiled ahead of time

`frost export web` compiles the scripts ahead of time, with Mono's compiler and .NET's own
Emscripten, when .NET's tools for WebAssembly are on the machine, and interprets them when
they are not: a first export works on a machine that has fetched nothing, and says in one
sentence how to get the tools. `FROST_CSHARP_AOT=0`, or `[csharp] web = "interpreted"` in
the project, keeps the interpreter; `FROST_CSHARP_AOT=1` or `web = "ahead"` asks for ahead of
time and stops without the tools. `frost dev --web`, which publishes again at every save,
interprets unless `FROST_CSHARP_AOT=1`. The page is the same either way, and the export's
line for the runtime ends with which it was (`; compiled ahead of time`, `; interpreted, by
a runtime linked for this game`, `; interpreted, by the runtime as .NET publishes it`).

**The runtime linked for the game.** With the tools, the runtime is linked for the one game
(compiled ahead of time or interpreted): only what its C# calls of .NET, and three things
no game of the engine's uses, left out. Time zones (`InvariantTimezone`): the only zone is
UTC, and a script that reads the machine's zone is refused at its line wherever it is
exported (`CW105`: `TimeZoneInfo.Local`, a zone by its name, `ToLocalTime`, a `DateTime`'s
`ToUniversalTime`, `DateTimeOffset.LocalDateTime`), since another player's machine has
another. Code made as the game runs (`DynamicCodeSupport`, as in a desktop's and a phone's
export, and in the runtime as published too): `System.Reflection.Emit` throws (the export's AOT analyzer
warns of it, `IL3050`, as a desktop export's does), and a compiled `Regex` or expression tree is interpreted. And the framework's code for
WebAssembly's SIMD (`WasmEnableSIMD`): `Vector128.IsHardwareAccelerated` is false and
`System.Numerics`' vectors are worked one number at a time, which made no game of the
engine's slower (below); `[csharp] web = "simd"` keeps it, 0.3 MB more with gzip.
Globalization was invariant already: no ICU data is in any page. Whichever runtime,
every field of the scripts' types is kept by the trimming, which keeps only what is called
of the rest: the world keeps a static field's value of a type the generated code cannot
name by walking its fields, and a struct trimmed of them made `fixtures/csharp/tables`
another world from step 0 in a page, compiled or interpreted (since r459; 0.04 MB with
gzip on Vigil, where keeping the scripts whole, as a desktop export does, was 0.16 MB).

**The tools.** Compiling ahead of time needs .NET's tools for WebAssembly, which are no part
of the SDK or of the download: ten packages of Microsoft's for a Mac on Apple silicon (the
compiler `Microsoft.NETCore.App.Runtime.AOT.osx-arm64.Cross.browser-wasm`, .NET's Emscripten
with its own Node and Python, the build's targets and tasks, and the runtime), 389,405,532
bytes to fetch and 1.5 GB kept for .NET 11.0.0. The export finds them in one of three places:

- frost's cache. `frost export web GAME.toml --out DIR --fetch` fetches
  them once from nuget.org, by the SDK's own restore, into
  `frost-csharp/web/tools/VERSION-MACHINE` of the cache (`FROST_CACHE`), laid out as .NET
  lays a workload out, and says each package it fetched. Nothing of the SDK's own folder is
  written, so it works where a person may not write there, and no workload is installed.
  Which packages they are is read from the SDK's own lists (`sdk-manifests`), for its
  version and the machine.
- the SDK itself, after `dotnet workload install wasm-tools` (Microsoft's own way; it writes
  into the SDK's folder, which may ask for an administrator). Not tried here.
- a folder laid out as that workload, which `FROST_CSHARP_AOT_PACKS` names, with
  `FROST_CSHARP_AOT_NODE` and `FROST_CSHARP_AOT_PYTHON` for the Node and the Python .NET's
  Emscripten runs on.

With none of them the export interprets and names the first command; asked for ahead of
time (`FROST_CSHARP_AOT=1`) it stops (`E0310`), says both commands and fetches nothing.
`frost doctor` says on its `dotnet` line whether the tools are here and where. Fetched and
used on macOS on Apple silicon only: the lists name packages for Linux and Windows too (no
Python for Linux, where the system's is used), and nobody has run those.

**The same game.** Every game in C# of the engine's (`fixtures/csharp`, fifteen recordings,
the games Fusion has whole given .NET for it) and the open world's whole recording come to the
run `frost run` comes to, compiled ahead of time, in WebGPU and WebGL2, as they do
interpreted: `FROST_WEB_TESTS=1 FROST_CSHARP_AOT_TESTS=1 cargo test -p frost_cli --features
dotnet --test web_csharp` plays them (twenty minutes on a busy Mac; the gate does not ask
for them, and its own cache has no tools). One thing C# leaves to the machine did differ,
and is refused at the script's line whichever way it is exported (`CW101`,
`docs/csharp.md`): a `float` or a `double` out of range turned straight into a `byte`, an
`sbyte`, a `short`, a `ushort` or a `char`.

**What it costs and gives.** Measured on 6 Dec 2026 in headless Chrome on a Mac with Apple
silicon, .NET 11.0.0: six visits a cell, interpreted and compiled taking turns, the medians;
the page at 390 by 844 from a server on the same machine, each recording played whole by
`frost.replay(n, false)` once from the opened page and once more after `frost.seek(0)`
(the second is "warm"). The machine was busy (a load of 20 to 28 for Vigil and Embers, 23 to
126 for the open world): the pairs are to be read against each other, not as what a quiet machine
does. WebGPU / WebGL2 where two numbers stand. (A seek then kept the page's frame.
The open world fills its window and lays its interface out by the frame, so at 390 by 844 its
world was not the desktop's at 1280 by 720; interpreted and compiled came to one world
in every visit, which is what the pairs need.)

| | Vigil (3,732 steps) | Embers (2,653) | The open world (1,704) |
| --- | --- | --- | --- |
| steps a second, interpreted | 10,596 / 10,406 | 8,512 / 9,733 | 396 / 387 |
| steps a second, ahead of time | 25,806 / 23,287 | 14,022 / 14,301 | 773 / 756 |
| the same, warm, interpreted | 14,348 / 14,232 | 12,322 / 13,350 | 444 / 436 |
| the same, warm, ahead of time | 34,916 / 29,768 | 17,752 / 17,828 | 812 / 786 |
| C# alone for the recording, interpreted | 283 / 291 ms | 145 / 127 ms | 3,415 / 3,460 ms |
| C# alone for the recording, ahead of time | 80 / 89 ms | 49 / 50 ms | 1,440 / 1,447 ms |
| page opened to game running, interpreted | 244 / 278 ms | 303 / 315 ms | 6,544 / 6,416 ms |
| page opened to game running, ahead of time | 248 / 288 ms | 298 / 334 ms | 6,197 / 6,390 ms |
| .NET in `dotnet/`, gzip, interpreted | 1,794,069 bytes | 1,791,022 | 1,980,564 |
| .NET in `dotnet/`, gzip, ahead of time | 2,347,784 bytes | 2,335,934 | 2,987,660 |
| the page and the player, gzip | 1,458,974 / 2,343,600 | 1,984,300 / 2,868,613 | 2,025,829 / 2,908,881 |
| the game's files, gzip | 69,821 | 235,314 | 310,390,447 |

So compiled ahead of time the scripts themselves run 2.4 to 3.5 times as fast and the whole
step 1.5 to 2.4 times. That was the runtime as Microsoft publishes it; the one linked for
the game (above, since r459) is smaller and as fast, which is why ahead of time is now what
an export does. A 2D game in C# measured before was not measured again: it is not on this machine.

**What a browser downloads.** Every file a browser fetches before the game's first frame,
in megabytes of a million bytes, gzip (`gzip -9`) / Brotli (`brotli -q 11`), measured on
7 Dec 2026 from exports of `fixtures/csharp/again` (the smallest game in C#), Vigil, Embers
and the open world. "Before" is r457, "now" this revision; "interpreted, now" is `FROST_CSHARP_AOT=0`
on a machine with the tools (a runtime linked for the game). The loader is .NET's three
scripts (`dotnet.js`, `dotnet.runtime.*.js`, `dotnet.native.*.js`), the runtime its
`dotnet.native.*.wasm`, the assemblies the game's scripts (`Script0`, `Scripts`),
`System.Private.CoreLib` and `System.Runtime.InteropServices.JavaScript`; there is no ICU
data (`icudt*.dat`) and no other file. The page is `index.html` (its loader inside it);
WebGPU and WebGL2 are each the player's `.js` and `.wasm`. Whole is the page, one player,
.NET's files and the game's.

| game | page | WebGPU player | WebGL2 player | .NET loader | .NET runtime | assemblies | game's files | whole, gzip, WebGPU / WebGL2 | whole, Brotli |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| again, ahead of time, before | 0.01 / 0.01 | 1.45 / 1.10 | 2.33 / 1.76 | 0.12 / 0.10 | 1.84 / 1.32 | 0.34 / 0.28 | 0.00 / 0.00 | **3.75 / 4.64** | 2.81 / 3.46 |
| again, interpreted, before | 0.01 / 0.01 | 1.45 / 1.10 | 2.33 / 1.76 | 0.10 / 0.09 | 1.23 / 1.00 | 0.45 / 0.37 | 0.00 / 0.00 | **3.24 / 4.12** | 2.57 / 3.23 |
| again, ahead of time, now | 0.01 / 0.01 | 1.45 / 1.10 | 2.23 / 1.68 | 0.12 / 0.10 | 1.29 / 0.99 | 0.28 / 0.24 | 0.00 / 0.00 | **3.15 / 3.93** | 2.43 / 3.01 |
| again, interpreted, now | 0.01 / 0.01 | 1.45 / 1.10 | 2.23 / 1.68 | 0.12 / 0.10 | 0.48 / 0.41 | 0.37 / 0.31 | 0.00 / 0.00 | **2.42 / 3.20** | 1.92 / 2.51 |
| Vigil, ahead of time, before | 0.01 / 0.01 | 1.45 / 1.10 | 2.34 / 1.76 | 0.12 / 0.10 | 1.87 / 1.33 | 0.34 / 0.28 | 0.07 / 0.06 | **3.87 / 4.75** | 2.89 / 3.55 |
| Vigil, interpreted, before | 0.01 / 0.01 | 1.45 / 1.10 | 2.34 / 1.76 | 0.10 / 0.09 | 1.23 / 1.00 | 0.46 / 0.38 | 0.07 / 0.06 | **3.32 / 4.21** | 2.65 / 3.31 |
| Vigil, ahead of time, now | 0.01 / 0.01 | 1.46 / 1.10 | 2.23 / 1.69 | 0.12 / 0.10 | 1.31 / 1.00 | 0.29 / 0.24 | 0.07 / 0.06 | **3.26 / 4.04** | 2.51 / 3.10 |
| Vigil, interpreted, now | 0.01 / 0.01 | 1.46 / 1.10 | 2.23 / 1.69 | 0.12 / 0.10 | 0.48 / 0.41 | 0.38 / 0.32 | 0.07 / 0.06 | **2.51 / 3.29** | 2.00 / 2.58 |
| Embers, ahead of time, before | 0.01 / 0.01 | 1.98 / 1.48 | 2.86 / 2.15 | 0.12 / 0.10 | 1.86 / 1.33 | 0.34 / 0.28 | 0.27 / 0.24 | **4.58 / 5.46** | 3.44 / 4.11 |
| Embers, interpreted, before | 0.01 / 0.01 | 1.98 / 1.48 | 2.86 / 2.15 | 0.10 / 0.09 | 1.23 / 1.00 | 0.45 / 0.38 | 0.27 / 0.24 | **4.05 / 4.93** | 3.20 / 3.86 |
| Embers, ahead of time, now | 0.01 / 0.01 | 1.98 / 1.48 | 2.76 / 2.07 | 0.12 / 0.10 | 1.31 / 0.99 | 0.29 / 0.24 | 0.27 / 0.24 | **3.98 / 4.76** | 3.06 / 3.65 |
| Embers, interpreted, now | 0.01 / 0.01 | 1.98 / 1.48 | 2.76 / 2.07 | 0.12 / 0.10 | 0.48 / 0.41 | 0.38 / 0.32 | 0.27 / 0.24 | **3.24 / 4.02** | 2.55 / 3.14 |
| The open world, ahead of time, before | 0.02 / 0.02 | 2.02 / 1.51 | 2.90 / 2.17 | 0.12 / 0.10 | 2.40 / 1.70 | 0.44 / 0.36 | (left out) | **5.00 / 5.88** | 3.69 / 4.35 |
| The open world, interpreted, before | 0.02 / 0.02 | 2.02 / 1.51 | 2.90 / 2.17 | 0.10 / 0.09 | 1.23 / 1.00 | 0.64 / 0.54 | (left out) | **4.00 / 4.89** | 3.16 / 3.82 |
| The open world, ahead of time, now | 0.02 / 0.02 | 2.02 / 1.51 | 2.80 / 2.10 | 0.12 / 0.10 | 1.86 / 1.35 | 0.39 / 0.32 | (left out) | **4.40 / 5.18** | 3.30 / 3.88 |
| The open world, interpreted, now | 0.02 / 0.02 | 2.02 / 1.51 | 2.80 / 2.10 | 0.12 / 0.10 | 0.48 / 0.41 | 0.56 / 0.47 | (left out) | **3.19 / 3.97** | 2.51 / 3.09 |

**As fast, linked.** The same visits as above (7 Dec, medians of five for Vigil and Embers,
three for the open world, load 10 to 28; the runtime's files of one export swapped for another's,
so the player and the game are the same bytes): steps a second warm, WebGPU / WebGL2, and
the C# alone for the recording warm.

| | Vigil | Embers | The open world |
| --- | --- | --- | --- |
| ahead of time, the runtime as published | 36,987 / 36,841, 56 ms | 17,938 / 18,398, 37 ms | 895 / 911, 1,123 / 1,101 ms |
| ahead of time, linked for the game (now) | 37,097 / 37,508, 56 ms | 17,546 / 18,271, 39 ms | 876 / 828, 1,154 / 1,199 ms |
| the same with SIMD kept (`web = "simd"`) | 36,841 / 37,545, 57 ms | 17,889 / 18,334, 40 ms | 896 / 921, 1,126 / 1,093 ms |
| interpreted, linked for the game | 15,814 / 15,922, 183 ms | 13,225 / 13,725, 83 ms | 505 / 493, 2,604 / 2,649 ms |
| interpreted, as published | 15,807 / 15,807, 183 ms | 13,392 / 13,508, 83 ms | 476 / 485, 2,741 / 2,683 ms |

Linked, ahead of time keeps 97 to 102% of the published runtime's speed but on the open world in
WebGL2 (91% of its steps, 92% of its C#: those visits ran at a load of 23 against 17). The
interpreter linked for the game is the smallest download of all (above) but runs the C#
2.1 to 3.3 times as slowly: it stays what `FROST_CSHARP_AOT=0` gives.

The open world's game files are 318.56 / 296.29 MB of its whole (its pictures and models), the
same before and now, and left out of its rows. What the player's `.wasm` holds, by the
names in a build with `--profiling-funcs` (WebGPU code 3.21 MB / WebGL2 4.94 MB raw): Luau
and its Rust binding 0.96 / 0.97 MB, Rust's standard library 0.55 / 0.81, the engine's
own crates about 1.4 / 1.6, and on WebGL2 alone `wgpu` with `naga` 1.19 MB, which turns
the engine's WGSL into GLSL in the page and draws through WebGL2. That, with its data
(0.25 MB more), is why WebGL2's player is 0.88 MB larger with gzip than WebGPU's, which
hands WGSL to the browser as it is. Its build also carried `wasm-bindgen`'s notes for its
own tool, 0.5 MB raw that nothing reads (`glow`, the GL `wgpu` draws with, brings them):
the export leaves them out of the file it writes since r459, 0.10 MB with gzip.

Compiled code's stack is not walked: it has only the functions with a `try` of their own.
So a script's error then names the nearest of those, or else the function the engine called
(`(in Main.Step)`), under which it was thrown: not always the one it was thrown in, as
interpreted.

## The player's exports

A site with a page of its own (several players in frames, a page with no loader) calls
the player's C exports directly, as the exported page does. Each of these returns a
NUL-terminated text that stays where it is until the next of them is called;
`Module.ccall(name, "string", ...)` reads it.

| Export | Returns |
| --- | --- |
| `player_checksum()` | The world checksum, 16 hexadecimal digits; empty when no game is running. |
| `player_drive(on)` | The answer below. `on` not 0: the page drives the clock. |
| `player_step(count, unsummed)` | The answer, after `count` steps on the input held now. With `unsummed` not 0 the step alone, `600`: the checksum is not worked out. |
| `player_step_recorded(count, unsummed)` | The same, on the recorded input. |
| `player_reset()` | The answer, at step 0. |
| `player_seek(step)` | The answer, at `step` of the recorded run. `step` is a number (a double). |

The answer is the step and the checksum with a space between, `600 6247c06f39f26f2b`,
or `!` and the reason when what was asked was not done.

For timings: `player_frame()` runs one frame now; `player_timed(on)` has the player call
the page's `framed(ms)` after every frame, with what the frame took; `player_timings()`
returns what was timed since it was last called and starts again from zero, as lines:
`t NS` (the time since), `s COUNT NS LONGEST_NS NAME` for each span and `c VALUE NAME`
for each counter.

The exports a page already had are named the same way now: `player_file_room` and
`player_file`, `player_said`, `player_save`, `player_key`, `player_pointer`, `player_finger`,
`player_pad`, `player_wheel`, `player_motion`, `player_captured`, `player_resize`,
`player_time` and `player_told` (`crates/frost_platform/src/web.rs` says what each
takes). Their names from before, `frost_file_room` to `frost_told`, are exported beside
them and do the same, so a page written for those plays on.

Such a page also says where its functions are, for what the engine calls in it (sound,
saves, pointer lock, what the game says to it: `said(name, json)`): `Module.page = thePageObject` before the player starts. A page
that does not is found by its global `frost`, as before.

## A player under a name of your own

`frost export web GAME.toml --out DIR --player-name NAME` writes an export in which
nothing a browser is sent carries the engine's names. NAME is a small letter, then small
letters, digits or `_`. With `--player-name player`:

- the player's files are `gpu/player.js`, `gpu/player.wasm`, `gl/player.js` and
  `gl/player.wasm`;
- the page's object is `window.player` (`player.ready`, `player.replay(600)`), and
  there is no `window.frost`;
- a save's key in `localStorage` starts with `player.save.` and not `frost.save.`: saves
  kept by an export without the option are not found by one with it;
- the lines the player prints start with `player: ` (`player: holding at step 150
  checksum …`), and the headers of `?report=` are `X-Player-…`;
- the player exports `player_…` alone, and the paths its messages name are written
  `engine/remote/src/…`.

The player is built for it, with the `neutral` feature (a download's `players` folder
has none), so the export needs a checkout, Rust and the Emscripten SDK. It is the same
engine: the same steps and the same checksums.

What is still there, and why: one word in the program, `frost_stream`, the key a world
keeps a streamed scene's state under, which is part of such a game's checksum; the
command `frost` where an error message says what to run (`frost test`, `frost export`); in a
game in C# for the web, the four functions its own module exports (`frost_count` and the
rest); and whatever the game's own files say. A game with physics may also carry
the paths of the physics library's source files as its compiler wrote them (not
measured).

## Any host

An exported folder plays from a host that only sends files. The game is a few packs, gzipped
by the export and each under 24 MB (a larger one is cut into pieces, `game.2.pack`), and the
player's file lies there gzipped too (`frost_player.wasm.gz`), which the page takes when the
host sends the plain one with no `Content-Encoding`. Where the host has not that file, or
refuses its ending, the page takes the plain one after all and says so on the console. A game
for many players is 19 files where it was 82, and from a host that compresses nothing its
first picture stands after 5.5 s where it took 17.6 (headless Chrome, WebGPU, 20 Mbit/s and
40 ms, two visits each, a machine at load 12 to 20). The game's files of a loose export (`--files loose`) are left as they are, for a host that
compresses: `fixtures/viewmodel` stands after 2.4 s loose from one that does not, and after 1.3 s
packed.

The files' endings, for a host that takes only those it knows: `.html`, `.js`, `.wasm`, `.gz`,
`.pack`, `.jpg`, `.txt` and `.webmanifest`; `.png` with `[export] icon`; `.br` with `--compressed`; `.dat` for a game in C#
that .NET runs. A loose export has the game's own besides. No file is over 24 MB but a player's or a
.NET runtime's that is (none we have measured).

## Brotli

A browser takes every file of an export packed with gzip or with Brotli, when the host
sends it so (`Content-Encoding`), and Brotli is about a quarter smaller. `frost export web
--compressed` writes every file the page fetches again beside itself as `FILE.br` (with the
`brotli` program, when it is on `PATH`: its best level, and the next for a file of the
game's over 1 MB, about 1% larger and thirty times as fast) and `FILE.gz`, where packed it is smaller
(the packs are then not gzipped inside), and says
what each kind of browser downloads from a host that serves them. The page and .NET's
loader ask for the plain names, so the same folder plays from a host that packs files
itself, from one that sends them as they are, and from one that serves the packed ones:
**on a static host, turn on the serving of files packed ahead of time** (nginx's
`gzip_static on;` and `brotli_static on;`, Caddy's `file_server { precompressed br gzip }`,
and their kin). Both players hold `frost run`'s checksums served either way.

## Content-Security-Policy

The player runs no script from text. What the engine asks of the page (pointer lock,
decoded sound, saves, a compiled C# module's door) are functions the player imports
(`crates/frost_platform/src/web/seam.js`), so no game needs `'unsafe-eval'`. A site that
keeps the page's script in a file of its own can serve:

```
default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self';
img-src 'self' data:; connect-src 'self'
```

`'wasm-unsafe-eval'` is what compiling WebAssembly needs. The page `frost export web`
writes holds its script and its loader's style in the page itself, so served as it is
it also needs `'unsafe-inline'` for `script-src` and `style-src`. A game that names a relay
(`[net] relay`) opens a WebSocket to it: add that address to `connect-src`
(`connect-src 'self' wss://relay.example.com`). A game with sounds
decodes them with the browser's audio from the bytes the page fetched: nothing more to
allow.

## Threads

A 3D game whose physics asks for threads (`[physics] threads = N`, `frost reference
project`) is exported with two players for each browser: the plain one (`gpu/`, `gl/`) and
a threaded one (`gpu-threads/`, `gl-threads/`), whose physics runs on N of the page's
worker threads beside the main one, Jolt's jobs on the same pool as natively. Both play the
game to the same checksums, every step; the threaded one is faster where thousands of
bodies move at once (a step uses as many threads as its work fills, and a small one runs
on one in both).

Threads in a page share memory, and a browser shares memory only with a page that is
**cross-origin isolated**: one its host sends with these two headers.

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

The page reads `crossOriginIsolated`. When it is, the page loads the threaded player;
when it is not, the plain one, and the browser's console says, in one line, that the
physics runs on one thread and why. A game is never refused for it. `frost dev --web` and
`frost play` send both headers, so a game being made plays as on a host that does. A page
on a phone's browser over the local network (`frost play`'s address) is not a secure
context and is never isolated: it plays the plain player.

What to do on each host:

- **itch.io**: in the game's page settings, under Embed options, tick *SharedArrayBuffer
  support*. itch.io then sends the headers for the game's frame.
- **Cloudflare Pages** and **Netlify**: a file named `_headers` at the top of the folder you
  upload, with:

  ```text
  /*
    Cross-Origin-Opener-Policy: same-origin
    Cross-Origin-Embedder-Policy: require-corp
  ```

- **GitHub Pages** sets no headers of yours: the plain player plays there. A service
  worker that adds the headers to every response it serves (the `coi-serviceworker`
  approach) makes such a page isolated from its second load on: it costs a reload on the
  first visit, a script of about 2 kB, and does nothing where service workers are off (a
  private window in some browsers). The engine does not ship one; a page of your own can.
- **Your own server**: send both headers with the page and everything it fetches.

`require-corp` refuses anything the page fetches from another origin that does not say it
may be embedded (`Cross-Origin-Resource-Policy`). An export fetches only its own files; a
page of your own that adds a script or a picture from elsewhere needs that origin to send
`Cross-Origin-Resource-Policy: cross-origin`, or `crossorigin` on the element with CORS.

A threaded player's memory is shared with its threads and may grow on any of them: a
page of your own that reads or writes the player's memory takes `frost.memory` (the
`WebAssembly.Memory`, `null` for the plain player) and makes its view of it again when
`Module.HEAPU8` is shorter than `frost.memory.buffer`, as the page's own code does.

**What it costs.** The threaded players are a download only for an isolated page, which
fetches one of the two players and never both.

## Limits

- **Which browser.** Safari 16.4 (on an iPhone or iPad, iOS 16.4), Chrome or Edge 96, or
  Firefox 113, or later, for every game; a game in C# needs more (above). The player is
  compiled with three of WebAssembly's later parts: 128-bit SIMD (the physics' Box2D and
  Jolt use it for their sums, and a game's Fusion module for its loops of four rows),
  exceptions (Rust's unwinding, as the engine's error reaches a script's `pcall`) and
  references. Safari 16.4 is SIMD's version there; Chrome 96 is references' and Firefox
  100 exceptions' ([webassembly.org's
  features](https://github.com/WebAssembly/website/blob/main/features.json)). The game's
  packs are gzipped, and Firefox unpacks gzip for a page (`DecompressionStream`) from 113
  ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/DecompressionStream)). The page
  asks the browser first, with a module of one function that uses all three: an older
  one sees "This game could not start" with these versions, before any of the game is
  fetched, and not a page that breaks as the player compiles. A browser with neither
  WebGPU nor WebGL2 is told so the same way. Tested in headless Chrome. Looked at by hand
  in Safari 27.2 on an iPhone simulator, which has WebGL2 and no WebGPU, and shows
  whatever a shadow map covers in shade: not on a phone, nor in Edge or Firefox.
- **One player to a page.** The player's script is one global `Module`: several players
  on one page each need a frame (`<iframe>`) of their own. They can share the download:
  fetch the game's files once, compile the `.wasm` once
  (`WebAssembly.compileStreaming`) and hand the module to each frame's
  `instantiateWasm`.
- **Sixteen WebGL2 contexts.** Chrome keeps 16 live WebGL contexts to a page and takes
  the oldest away past that; phones allow about 8. WebGPU has no such count.
- **A player needs a canvas**, even to print one number.

## Not built yet

Design notes for what would lift those limits. None of it exists.

### Seeking from kept moments

The tools seek from keyframes: every so many steps of a replay the session keeps the
whole game (world, physics, clock, input, saves, the scripts' `state`), and a seek back
puts the nearest one before the step back and plays on from there, proving the first
one it uses against the checksum it knew (`crates/frost_remote/src/keyframes.rs`,
`snapshot.rs`). Both are compiled only with the protocol, which a shipped player does
not carry. To give a player the same: a `seek` feature on `frost_remote` that compiles
`snapshot.rs` and `keyframes.rs` without the protocol's commands, asked for by
`frost export web --seek` (it is code every other game would pay for in its download),
and nothing else changes: `player_seek` already calls `Session::seek`, which uses
keyframes when it has them. To measure first: the bytes it adds to the player, and the
memory of the keyframes in a 16 MB heap (the tools cap them at a fixed number of bytes
and thin them out by halves).

### A player as a module, and many worlds on one canvas

Two steps, the first useful alone.

1. **A modular player.** Link with `-sMODULARIZE -sEXPORT_ES6` and a factory in place
   of the global `Module`; the page's script becomes a function of a canvas, a folder
   and options that returns the `frost` object. What stands in the way is small and
   known: the page seam finds its page by the global `frost` (`seam.js`; it would read
   `Module["frost"]`), the graphics path takes Emscripten's one `Module.canvas` (already
   per module), and the keyboard listeners are on `window` (they would go to the
   canvas, or to whichever player the page says has the focus). Several players then
   live in one page with no frames, each with its own memory (about 17 MB) and its own
   graphics context: the cap of 16 WebGL2 contexts stays.

2. **One player, N worlds, one canvas.** One instance holds N `Session`s of the same
   game, made from the same files (pictures, meshes and compiled scripts are read once
   and shared; each session has its own world, script state and random source), and
   draws each into its own viewport of the one canvas, in one frame: one graphics
   device and one context for the whole wall, however many tiles. The seam grows by an
   index: `player_worlds(count, columns)` lays the worlds out as a grid, and the calls
   above take the world they are for (`player_step_recorded_in(world, count)`,
   `player_key_in(world, code, down)`, `player_checksum_of(world)`); the calls with no index
   mean every world, so a wall steps all its tiles in one call and reads N checksums
   from one text. In the engine it needs: `Session::open_window` to take a viewport
   and not own the surface (the renderer already draws into a target of any size; the
   present would become one pass per world into a rectangle of the surface), a
   `Player` that holds a list of sessions with one `Play` each (input is per world),
   and the pictures on the GPU shared between sessions that load the same files (to
   check: today each session is thought to upload its own). Determinism is not touched: each world is stepped
   exactly as one is today, and the test is the one this page's calls have, per world.
   A headless instance (no canvas, for a page that only wants the number) falls out of
   the same change: a player with worlds and no viewport.
