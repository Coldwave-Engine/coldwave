# Coldwave scripting reference

Everything a game's script can call, every component the engine draws or simulates, and every key of
the project file. A game is a project file, scenes and Luau scripts; `frost new NAME` makes one to start from.
This page is written by `frost reference` from the engine's own text: do not edit it.

## Scripts

This list is the whole API. An entity is a number; keep it, compare it, use it as a key.
Every function but `print` needs the world, so it works inside `step` and not at the
top level of a script, which runs when the script is loaded.

| In a script | Does |
| --- | --- |
| `function step(dt)` | Defined by the script. Called once per fixed step; `dt` is the step in seconds |
| `state` | The script's own table. It survives a reload and is saved with the world; see below |
| `keeps_things({ "path", ... })` | Says which numbers the script keeps in `state` are things, at its top level: each a path of keys with a dot between, `*` for any key (`keeps_things { "hero", "bits.*.e" }`). A test of a change (`copy.land`, `change.test`) then holds such a number to the same thing, by name, however a thing added to the scene moved it, and any other kept number to the same number; a change that adds a thing and this line together is held by its own line. A key below the top is said `state:SCRIPT:hero.e`. Keeps nothing and moves no checksum. Called anywhere else, it is an error |
| `function on_restore()` | Defined by the script, if it keeps a cache. Called before it next runs when the game was put back to another moment; see `state` |
| `world.checksum()` | Last completed world checksum as 16 lowercase hex digits, matching `game.info` and `frost run`: step N-1 while step N runs; at step 0, the loaded world before any step (before the initial `on_scene` while that callback runs). Stable throughout a step, including scene callbacks. Reading changes nothing and moves no checksum. Worked out only for a game whose code names it: read by a name put together while the game runs (`world["check" .. "sum"]`) it is refused |
| `find("name")` | The entity that has that name, from the scene file or from `spawn`, or nil when there is none |
| `bone(entity, "joint")` | World x, y, z, qx, qy, qz, qw of a unique model node, including this step's writes, without drawing; E0574 for a missing/ambiguous joint or invalid rig. See Bone |
| `screen.project(camera, x, y, z)` | World point to pointer x/y (-1 to 1, y down) and signed forward depth; positive is in front. Unclipped; the camera plane is refused (E0575) |
| `screen.ray(camera, x, y)` | Pointer coordinates to world origin x/y/z and unit direction dx/dy/dz, starting at the camera. Both calls use the live 3D Camera, its parents and frame aspect; finite inputs required (E0575) |
| `get(entity, "Component", "field")` | Reads one field |
| `set(entity, "Component", "field", value)` | Writes one field. The value must match the field's type |
| `has(entity, "Component")` | Whether the entity has the component. False for one that is gone |
| `each("A", "B", ...)` | The entities that have every named component |
| `spawn("A", "B", ...)` | Creates an entity with the named components at their defaults, and returns it (`local e = spawn("Transform")`) |
| `spawn("A", { B = { field = value } })` | The same with values: a table gives components by name, each with the fields to set. Names and tables mix in any order |
| `spawn("A", { name = "boss" })` | The same with a name, which `find("boss")` and the protocol then find. A name a living entity has is an error (`E0006`) |
| `despawn(entity)` | Removes an entity; false if it was already gone |
| `emit(entity, n)` | Emits n specks with the entity's `Emitter` look; returns one `Burst`. `E0560`: over 16384 alive at once; `E0561`: no `Emitter`; `E0562`: n is not a whole number from 1; `E0563`: a shape or curve it cannot read |
| `input.get("action", player?)` | A player's value for an action this step: an axis -1 to 1, a button 0 or 1. Players count from 0; left out, 0. The order before, `input.get("action", player)`, works for one more release with a warning (W0314) |
| `input.held("action", player?)` | Whether a player holds a button action (its value above one half); the player as for `input.get` |
| `input.just_pressed("action", player?)`, `input.just_released("action", player?)` | True only on the step a button action goes down (or up): held now and not the step before. Recorded input, so a replay agrees; player defaults to 0 |
| `input.capture(player, on?)` | Asks for a player's pointer to be captured (hidden and held, its motion read as `MouseDeltaX`/`MouseDeltaY`), or let go with `false`. The ask is world state, in the checksum; the device may refuse. Online each machine holds its own player's |
| `input.captured(player)` | Whether the device holds the pointer captured, as asked and granted: recorded input. A web page grants it at once when asked just after a press (a START button), else at the next press on the canvas; Escape or a lost focus lets it go; a touch screen never grants it, and a pad needs none: turn a camera by the mouse's motion (which a finger's drag is too) and the stick whenever the game plays, and ask this only to pause. Online every machine reads the same of each player |
| `input.person(player)` | Whether a person plays this player. Over a network it is false for a seat nobody has, or whose person went: play it with a bot of your own, which stops the step a person takes it. Alone it is true for player 0 and each player the project binds a key, a finger or the pointer to. Recorded input, the same on every machine |
| `input.keys("action", player?)` | List of unique key/pad control names bound to the action for the last-used device; player defaults to 0. Before input, keyboard/pointer. Empty if unbound on that device; unknown actions are errors. Device changes are recorded and restored. Network play uses keyboard labels on all peers |
| `ui.measure("text", "style"?)` | Width and height in design units at Text.size 1, using the declared font style; omit style for the built-in font. Unknown styles are errors |
| `math.random()`, `math.random(n)`, `math.random(m, n)` | Seeded random: 0 to 1, 1 to n, m to n |
| `send("event", entity?, value?)` | Queues a world event. A number is sent as a 32-bit float |
| `events("event")` | The queued events of that name, each `{ entity = ..., value = ... }`, and `other` for an event between two entities (see Physics) |
| `sound.play("hit.wav", { volume = 1, pitch = 1, vary = 0, at = entity })` | Plays a sound once. The table and its keys are optional: `volume` 0 to 1, `pitch` 0.25 to 4 (a speed), `vary` 0 to 1 (a fraction of `pitch`, either way); in 3D `near` and `far` too; `player = 1`: only that player hears it (see Sound) |
| `sound.volume(level)` | Sets the gain of everything heard, 0 to 1 |
| `sound.effects(level)` | Sets the gain of effects, including loops, 0 to 1 |
| `sound.mono(on)` | Sums everything heard to one channel (true), or leaves left and right as mixed (false) |
| `sound.loop("hum.wav", { volume = 1, pitch = 1, pan = 0 })` | Returns a handle: `h:set{volume, pitch, pan, cutoff}` changes supplied fields; `h:stop()` stops it. `at` may replace `pan`. `times = 1`: heard once, a sound that can be stopped. `cutoff = 380`: through a low-pass |
| `haptic.play("medium")` | Buzzes once in the hand, on a phone; with `{ player = 1 }`, of that player alone: `"light"`, `"medium"`, `"heavy"`, `"success"`, `"warning"` or `"error"`. See Haptics |
| `haptic.on(on?)` | Whether the game's haptics are on: true as a game starts. Given true or false, turns them on or off first, for a settings screen |
| `music.play("theme.ogg", { volume = 1, crossfade = 0 })` | Loops a sound as the one music track, in place of the track before |
| `music.stop(seconds)` | Stops the music, fading out evenly over `seconds` (left out, or held: at once) |
| `music.pause()`, `music.resume()` | Holds the music where it is, and lets it go on. Sounds play on. `music.play` lets go of a hold |
| `music.volume(level, seconds)` | Moves the music's own volume, 0 to 1, to `level` evenly over `seconds` (left out: at once). It outlasts the track |
| `net.host()`, `net.join(address)`, `net.cancel()`, `net.state()`, `net.player()` | A menu's requests to play over a network, done after the step, and where it stands: in a room of the project's relay (`net.join("K7MX2Q")`, `net.state().room`; `net.join()` any with a seat, outside a browser only one at most four seconds old), or at a machine's IP:PORT. Refused once the game plays with others. See `[net]` in `frost reference project` |
| `net.window()` | The project's `[net] window` (0 with no `[net]`): after this many steps nothing is taken back, so what must be said once on a screen waits for it: keep the step it happened at, act when `now - then == net.window()`. The same on every machine and in a replay; answers while the game plays with others too |
| `page.say("won", { score = 3 })` | Tells the web page the game runs in a name and a plain value: `frost.on("won", ...)` in its script hears it, once, when the step is certain. With `{ player = 1 }` as a third value that player's page alone hears it, else every one. At most 16 a step, 4 KB each; nothing without a page and in a replay. See `events("page")` |
| `scene.load("level2.toml")` | Replaces every entity with those of a scene, once this step is over; `"level2"` finds `level2.toml`. See below |
| `tween(entity, "Transform", "x", to, seconds, { ease = "out_quad" })` | Takes one number field of an entity from what it is to `to` over `seconds`, a little each step, and returns the tween (an entity: `despawn` it to stop). Options: `ease`, `from`, `loop` (`"restart"`, `"pingpong"`), `done` (an event sent when it ends). See Animation |
| `timer(seconds, "event", entity?, { loop = true })` | Sends a plain event once `seconds` have passed (about `entity` when given), and again each `seconds` with `loop`; read it with `events("event")` the step after it rings. Returns the timer (an entity: `despawn` it to stop). Deterministic: counted in steps by animation |
| `play(entity, "clip", { fade = seconds })` | Plays a clip: a 2D `Clip` from its first frame, or a 3D `Pose`, eased in over `fade`. Nothing when that clip plays already, so call it every step |
| `tagged("enemy")` | The entities whose `Tags = { list = "enemy, boss" }` holds that word, in the order the world keeps them |
| `frame.size()` | The frame's width and height: `[window] size`, or the screen's shape for a game that fills (`fit = "fill"`), as its recording says; always `size` with a `[net]` table |
| `frame.safe()` | Left, right, top and bottom: how far in from the frame's edges its safe part begins, in its units, for a frame that runs under a phone's notch and home bar (`[window] safe = "under"`). All 0 on a desktop and in a run given none (`frost run --safe`); input, as the frame is, taken when the game starts and again when a phone is turned (`events("reshaped")`, below) |
| `frame.background(colour)` | The colour behind everything from now on, `0xRRGGBB`: kept in the world, so a snapshot keeps it |
| `frame.fps(fps?)` | The most pictures drawn a second. Given a number, asks for it (1 to 240; 0: as many as the display shows); returns what the game asks now. Steps stay sixty a second. See The display |
| `frame.scale(scale?)` | How large a 3D scene is drawn, of the frame each way. Given a number, asks for it (0.5 to 1); returns what the game asks now. The interface stays at the frame's pixels; a 2D game is drawn as ever |
| `frame.tier(name?)` | The quality tier the game is drawn in, of the project file's `[tiers]`. Given a name, asks for all that tier writes at once (its cap, its scale, what it is drawn with); returns the tier's name, nil while the game is drawn as its file is written. See The display |
| `stream.loaded(x, z)` | Whether the cell at this world position is fully resident; false without streaming. In 2D use x/y. Finite coordinates required (E0577) |
| `stream.hold(x, z, on?)` | Hold the cell at a world position at the next step boundary; false releases, omitted means true. Holds are booleans, not counted; unknown cell is E0579. See project streaming |
| `scene.name()` | The scene the game is in, as the project file names it |
| `save.get("slot")`, `save.set("slot", table)`, `save.delete("slot")`, `save.slots()` | What a game keeps between runs |
| `tuning` | The project's `[tuning]` numbers: `tuning.jump` |
| `library("kit.luau")` | Runs a library of the project and returns what it returns. See below |
| `require("kit.luau")` | The same as `library`, by Luau's own name for it |
| `data("levels/one.toml")` | A data file of the project as a new plain table. See below |
| `print(...)` | Writes its values as one line to standard error. See below |

`events("away")` reports lost window focus, minimisation or backgrounding;
`events("back")` reports focus and visibility restored. Both have no entity or value,
arrive before scripts in the next step, and are recorded as `[input] activity`.
They do not pause time or change audio. If the OS suspends callbacks, both may arrive
on the first step back. Network play omits local window events, as it does pointer
capture: peers exchange actions only. C#: `Events.Read("away")` / `Events.Read("back")`.
Example: `for _, e in events("away") do state.menu = true end`.

`events("reshaped")` reports that a phone was turned while the game played: its notch,
island and home bar now cover other sides of the frame, and `frame.safe()` answers the new
insets from this step on. The interface's anchors and the made touch controls have moved
clear already; a script that places things by `frame.safe()` itself places them again.
No entity or value; recorded as `[input] activity` with its insets, so a run replays the
turn at its step; never sent between network peers. C#: `Events.Read("reshaped")`.
Example: `for _ in events("reshaped") do state.laid = false end`.

`events("memory")` reports that the system warned the program it is short of memory: a
phone ends an app that keeps too much, without a word. The engine has let go of what it
can make again by then (the scripts' garbage, glyph pages, the pool of poses, the
pictures' pixels, of which the graphics device keeps its copy); a game drops caches of
its own here, tables it can fill again. No entity or value; recorded as `[input] activity`; never sent between network peers. C#: `Events.Read("memory")`.
Example: `for _ in events("memory") do state.cache = {} end`.

`events("pad_came")` and `events("pad_gone")` report a gamepad that came to a player's
seat (plugged in, paired, or there as the game starts) or went from it; `value` is the
player's number, from 0. A pad keeps its seat while it is there, and only a player the
project binds something for has one. Recorded as `[input] activity`; never sent between
network peers. C#: `Events.Read("pad_gone")`.
Example: `for _, e in events("pad_gone") do state.paused = true end`.

`events("page")` reports what the web page of a player said to the game
(`frost.say("colour", { hue: 3 })` in its script): a row has `player`, from 0, `name` and
`said`, the value. It is input: recorded as `[input] activity`, one a second after a burst of
four, 512 bytes each, and through `[net] relay` of the same step on every machine. Trust it
no more than that player's keys. The name `"token"` is the relay's alone, `said` then
`{ user, owned }`: who the player is and the numbers of the items their connect token says
they own. Alone nobody says it. C#: not yet.
Example: `for _, e in events("page") do if e.name == "token" then state.owned = e.said.owned end end`.

Kinds: give each kind of thing a game spawns a component of its own that says what it
is, even one with no fields (`Moth = {}` under `[components]`, then `spawn("Moth", ...)`),
and give a thing there is one of a name. `each("Moth")` then finds them, and editors group
a scene's entities by it.

`each(..., {"Transform.x", ...})` also requires the selected numeric fields' components
(`f32`, `f64`, `i32` or `u32`) and returns IDs, then one copied f64 buffer per field:
eight little-endian bytes per ID.
`set(ids, component, field, buffer)` writes one back in list order (duplicates too).
Dense lists; metatables ignored. Spawns stay out; dead IDs error, never write reused slots.
Length errors write nothing; entry errors keep earlier writes. Budget: one unit per field
and copied value. Example:
`local ids,xs=each("Transform",{"Transform.x"}); for i=1,#ids do local p=(i-1)*8; buffer.writef64(xs,p,buffer.readf64(xs,p)+dt) end; set(ids,"Transform","x",xs)`.

Numbers: Luau uses 64-bit floats. Field defaults select storage: `0.0` is f32
(`0.1` reads back as `0.10000000149011612`); `0` is signed i32;
`{ f64 = 0.0 }` keeps every double bit; `{ u32 = 0 }` holds 0..4294967295.
Integer fields refuse fractions and out-of-range values. Float storage preserves NaN
payloads, but a column a compiled C# step may write comes back with one quiet NaN;
equality and checksums treat all NaNs alike, but distinguish signed zeros.
Scene text canonicalizes NaNs; JSON inspection returns null for nonfinite floats.
Tweens calculate in f32, including when targeting f64/u32.

### The language

Scripts are Luau, in a sandbox: besides the API above they have Luau's `table`, `string`,
`math`, `bit32`, `utf8`, `buffer`, `vector` and `coroutine` libraries and its basic
functions (`pairs`, `ipairs`, `type`, `tostring`, `tonumber`, `assert`, `error`, `pcall`,
`select`, `unpack`). There are no files, no clock, no network and no `require` but the game's own libraries: what a
script works with is the world, and the same scripts, world and inputs play the same on
every machine. `math.random` is the game's seeded source, not the machine's. All of
`math` gives the same bits on every machine and in a browser (its trigonometry, `exp`,
`log` and `pow` are the engine's own): turn and aim with it freely. One thing is the
machine's: the `^` operator with a power other than a written `2`, `3` or `0.5`. Use
`math.pow(x, y)` for those. Two are the engine's additions, for code ported from C, C# or
JavaScript: `bit32.mul(a, b)`, the product of two 32-bit words, wrapped as C wraps it (a
plain `a * b` of two words passes 2^53 and drops low bits); and `math.roundeven(x)`, the
nearest whole number with halves to the even one (`math.round` takes them away from zero).

A script cannot hang or starve the game. One run of a script is stopped after a million
loop turns and function calls (`E0305`), and all scripts together may hold 64 MiB
(`E0306`). Both are counted, not timed, so they fall at the same point on every machine.
An error in `step` stops the game at that step with the script's name and line (`E0302`);
under `frost dev` the game waits, and goes on when the file is saved again.

### Input

A script reads actions, never a device: `input.get("move_x")`. The project file says
which keys drive which action (`[input.keys]`); a recording, a test or a protocol client
drives the same actions, so the game cannot tell them from a hand.

The pointer (a mouse, or a finger on a touch screen) is actions too. Its buttons are
keys, bound like any key, and a finger is `"MouseLeft"`: `fire = ["Space", "MouseLeft"]`.
Its place goes to the two actions the project names with `pointer` under `[input]`, each
-1 to 1 across the frame. In frame units, the units of an entity with `Screen`:

```lua
local x = (input.get("aim_x") + 1) / 2 * 320 -- the frame's width
local y = (input.get("aim_y") + 1) / 2 * 180 -- its height
```

On a touch screen a game can follow two thumbs at once: each finger slot under
`[input] fingers` is a part of the frame, and a finger that comes down in it drives that
slot's three actions (its place and its press) until it lifts. They are read like any
actions: `input.get("move_x")`, `input.get("move")`.

The pointer's motion is four more axes, each by its name alone and with no end (an action
bound to one is not held to -1 to 1): `"MouseWheel"` and `"MouseWheelX"` are the wheel's
notches this step, away from the person and to the right (a line is a notch, a page 3,
and a touchpad's or a browser's pixels a notch every 100); `"MouseDeltaX"` and
`"MouseDeltaY"` are how far the pointer moved this step in the frame's pixels, right and
up, also outside the frame. While the pointer is captured (`input.capture`) they are the
mouse's own motion, so a drag never stops at the window's edge. A stick is a rate and
the mouse a distance, so bind each to an action of its own (`look_mouse = ["MouseDeltaX"]`,
`look_pad = ["PadRightX"]`) and add them in the script, the pixels times a factor and the
stick times degrees a second; bound to one action they are summed, not held to -1 to 1:

```lua
-- [input.keys] zoom = ["MouseWheel"]  turn = ["MouseDeltaX"]  hold = ["MouseRight"]
function step(dt)
  input.capture(0, input.held("hold"))
  if input.captured(0) then state.yaw = (state.yaw or 0) + input.get("turn") * 0.01 end
  state.distance = math.clamp((state.distance or 8) - input.get("zoom"), 2, 30)
end
```

A gamepad is bound in the same table: a button is a key, and a stick is an axis by its
name alone, with a dead centre. The project file's `[input.keys]` lists every name:

```toml
[input.keys]
move_x = [{ negative = "A", positive = "D" }, "PadLeftX", { negative = "PadLeft", positive = "PadRight" }]
jump = ["Space", "PadA"]
```

In a game for several players (`[input] players`, `[net]`) every machine plays the whole
world, and shows the part that is for its own player. `For = { player = 1 }` on a thing
shows it, and all that is under it, to player 1 alone, and `For = { except = 1 }` to everyone
but player 1. So each player has a camera and a HUD of their own, no script asks whose
machine it is on, and the checksums agree:

```toml
[eye-1]
Transform = {}
Camera = { fov = 60 }
Follow = { of = "hero-1" }
For = { player = 1 }

[hud-1]                  # and every node whose `parent` is "hud-1"
Transform = {}
Screen = {}
Node = { w = 100, h = 22 }
Anchor = { x = 0, y = 1, dx = 10, dy = -10 }
Rect = { color = 0x2f68ab, layer = 10 }
For = { player = 1 }
```

A player looks through the camera `For` them, else through the first one that is for
everyone. A name over a head (`Anchor.to`) is where one camera sees that head, so each player
who reads it has a node of their own; one that several are shown is placed for player 0. A
player's input uses the buttons `For` them, with a focus of their own (a `For` on the button itself tells a script whose
the event's `entity` is); what several are shown answers player 0, as `ui.focused()` does. A
program alone shows player 0, and `--player 1` on `frost dev`, `frost run --headless --shot`
and `frost film` shows player 1.

### `state`

`state` is where a script keeps what must outlive a step and is not a component:
counters, timers, a list of entities. At the end of every step the host copies it into
the world, so it is part of every snapshot
and of the checksum, a protocol client can read it (`script.state`), and a world that
is rolled back hands the script its old `state` again before the next step.

What a game is belongs in the world or in `state`, and nowhere else. A `local` at the
top of a script is a cache: it is not saved, not in the checksum, and empty again after
a reload, so keep there only what can be built again from the world and `state` (a
lookup table, a list of entities found with `each`), and build it in `on_scene` or when
it is first needed. `state` costs every step for what it holds: the engine walks it at
the end of each step to keep the world's copy exact (about 50 ns an entry on a fast
desktop), so a big table that never changes, such as the handles of 900 pieces laid once,
is cheaper in such a `local`, built again in `on_scene` and `on_restore`.

When the game is put back to another moment (`game.restore`, `game.try`, a seek, a
rollback) `state` comes back as it was then, its tables new ones, and such a `local`
still holds what it had in the future the game came back from. A script that defines
`on_restore()` has it called once, before it next runs, after every such put back (and
after a reload that failed and put `state` back): empty its caches there (`cache = nil`,
`table.clear(seen)`) and they are built again when next needed. It must change nothing
of the game, only what a `local` keeps; `frost test --restore` finds one that does. A
`local` that `on_restore` empties is a cache to `frost check`, which does not warn of it.

So `state` holds sound-loop handles (reserved `$sound.loop` records when read as JSON),
numbers, strings, true and false, and tables
of those with numbers or strings as keys. Anything else is refused at the end of the
step that put it there, with the error `E0307` naming the place: a
function, a coroutine, a buffer, a vector, a table with a metatable, a table that
holds itself or nests deeper than 32, a string that is not UTF-8. A table reachable by
two paths is stored once for each.

A C# script's `[State]` struct keeps a `List<>` of `bool`, `int`, `uint`, `float` or
`double` as such a list: the same table in the world, the checksum and a snapshot. In a
step it is never null (it starts empty, and null is kept as an empty list), and it is
handed over and taken back whole each step, so it costs what it holds. A list of
anything else, an array or a dictionary is refused where it is declared (`E0309`).

Read as JSON (`script.state`, `frost run --state`), a table with keys 1 to n is a list
and any other table an object; a table with nothing in it is always `{}`, never `[]`,
so a reader of a list that may be empty accepts both. An entity kept in `state` is its
number: `generation * 4294967296 + index`, where the protocol writes the same entity
`eINDEX.GENERATION` (`4294967299` is `e3.1`). It is always a whole number below 2^53,
so JSON and every language that reads it keep it exactly.

**What is deterministic.** A game is its project, its files, its seed and its input: the
same ones play to the same world, bit for bit, on every machine, in a browser, and at any
number of physics threads (C#: see `frost reference csharp`), which is what a recording,
`frost test`'s checksum and a network game rely on. That covers the scripts (no clock:
`dt` is the fixed step; no files or network), `math.random` (the project's `seed`), all of `math`, 2D and 3D physics,
navigation (counted, never timed), tweens, animation and the interface. Not in it, and free
to differ: what is drawn and heard (no picture or sound is in the checksum), the frame
rate (`frame.fps`), and the time a step takes. Three things break it: `^` with a power
other than `2`, `3` or `0.5` (use `math.pow`), a `local` outside a script's functions that
a function writes (W0309: a snapshot does not hold it; keep it in `state`), and a value a
protocol client sets that no recording keeps.

### Saves

`save.set("profile", { best = 120 })` replaces a slot's table, kept between runs;
`save.get("profile")` returns a copy or nil; `save.delete` empties a slot;
`save.slots()` lists the names. A save holds numbers, strings, true and false,
and tables of those, gaps too (`{ [3] = 41.5 }`); a number key is whole. A component's
number is a 32-bit float: 0.4 saves as 0.4000000059604645. A slot's name is a to z,
digits, `-` and `_`; a slot is at most 64 KB as TOML, a game at most 32 slots.

A shipped game keeps its slots in the player's data folder, or a browser's
`localStorage`, under the project's `id`; `frost dev`, in `saves/` by the project. A
changed slot is written once, after its step. Saves are input, not in the world or the
checksum: `frost run`, `frost test`, `frost check` and replays start from the `saves` their
recording declares, or none, and write nothing. Read a save in `on_scene`: a script's
top runs again on a reload.

### Sound

Sound is output: a script cannot read what was heard. Requests and playback
positions are outside the world and checksum; snapshots keep loop playback separately.

A sound is named as the project lists it under `sounds`: a WAV or Ogg Vorbis file. An
Ogg file over ten seconds is decoded as it plays: only `music.play` takes it. A volume
is 0 to 1 and a pitch is a speed, 0.25 to 4; outside its range is an error, not a
clamp. `vary` 0 to 1 is a fraction of `pitch`: `vary = 0.1` draws each play's pitch
within a tenth of `pitch` either way from the game's random source, so adding it to a script moves the `math.random` numbers after it.
`at = entity` or `x = 40` puts a play left or right by that world x against the
camera, once. In 3D, `at = entity` uses the thing's position relative to the viewing
camera at request time (`Follow` placed it at the previous step's end). Pan follows
distance along camera-right: behind-left stays left regardless of camera direction.
The distance fade multiplies `volume`: full within `near` metres, silent past `far`,
linear between. Defaults: `[sound]`, else 2 and 30; overrides in a play's table:
`near = 1, far = 12`. With several players the camera is the one the program shows
(`For`), and `player = 1` is heard by that player alone: the click of their own hit. A
loop takes it too, as it starts. Requests carry computed results: recordings sound the
same on every machine and in a browser. At most 4 of one sound and 32 in all are heard: one
more eases out the quietest, the oldest on a tie. A one-shot has no handle: for a
sound to cut off (a charge, a spoken line), `sound.loop(name, { times = 1 })` is heard
once, the samples `sound.play` gives, and ends; `times = 3`, three times through.
`sound.loop` repeats sample-exactly, independently of music and one-shots. Keep its
handle in `state`; `h:set{volume = 0.2, pitch = 1.5}` changes only supplied fields,
without restarting. `pan` is -1 to 1; `at` samples an entity's place when called
(supply volume too to update 3D attenuation). Silent loops still advance.
`cutoff` is a low-pass on the loop, in Hz: what is higher is heard less, 12 dB less an
octave (an engine note that opens with speed, a voice behind a wall). Set it every step:
the mixer eases it between, so a sweep has no steps. 0, or left out, is no filter.
`h:stop()` stops immediately; repeated stops and sets after stopping, or after a
loop with `times` ended, do nothing.
At most 32 loops run; starting another stops the oldest. They stop with their scene.
Snapshot restore brings back their positions, gains, cut-offs, times left and handles, even
after the request log wraps. Only handles explicitly kept in `state` enter its checksum.
The calls work at a script's top level too, which a reload runs again.

Volumes multiply. A settings screen's sliders write `music.volume` and
`sound.effects`. `sound.mono(true)` is its "Mono audio" switch, for a player who hears
with one ear: after the mix, both sides are the mean of left and right, music, loops and
pans included, until `sound.mono(false)`. A game starts with it off. `music.play("next.ogg", {crossfade = 1})` fades the previous track
out while the next fades in over one second, including streamed music. A new
transition replaces an older outgoing track. Omit `crossfade` for the old immediate
replacement. Fades are 0 to 60 seconds.

### Haptics

`haptic.play` asks for one buzz in the player's hand: `"light"` for a thing picked up or
a button touched, `"medium"` for a hit, `"heavy"` for a hard landing, and `"success"`,
`"warning"` and `"error"` for a goal reached, time running out and a move refused. Of
several asked for in one step only the strongest is felt, the last in this order. Any
other word is an error that lists the six. Online every phone buzzes, unless the call says
whose: `haptic.play("medium", { player = p })` for the one who landed the hit.

Haptics are output, as sound is: no request is in the world or its checksum, and none is
felt in `frost test`, nor while a game is moved to another step (a seek, a snapshot put
back). A computer has nothing to buzz with: `frost dev` prints a line for each a phone
would play. `frost run --headless` ends with how many there were (`haptics: 14 (light 9,
medium 4, success 1)`), `--sounds` prints each with its step, and `audio.requests` lists
them among the sounds.

An iPhone plays the system's impact and notification feedback of the same names. Android
performs its own haptic feedback: a tick, a click and a heavy click; its confirm and
reject from Android 11, before that a click and a heavy click; and a heavy click for a
warning, which it has no word for. So in an app the phone says how each feels, as in
other apps, and nothing is felt where the person turned haptics off in its settings; the
game needs no permission and is not told. In a browser it is `navigator.vibrate`, which
Chrome on Android has and Safari has not, once the page was touched: a short vibration of
the engine's own lengths. What the phone's settings do to that one has not been shown, so
offer a switch of the game's own there. A gamepad does not rumble yet.

`haptic.on(false)` is that switch, for a settings screen: `haptic.play` then asks for
nothing. The engine keeps no settings, so the choice is a save:
`save.set("settings", { haptics = haptic.on() })`, and in `on_scene`, where
`save.get("settings")` is not nil, `haptic.on` with what it kept.

A game played with others starts from the saves the game declares, not the player's own:
the switch and the volumes of sound a player chose in the menu are lost in the match, and
one changed in the match is changed for every player. What `haptic.on()` answers is not
the same on a player who joined late: do not write it into the world of such a game.

### The display

`frame.fps(30)` asks for at most 30 pictures a second (0: as many as the display shows)
and `frame.scale(0.75)` for a 3D scene drawn at three quarters of the frame each way,
its interface over it at the frame's own pixels; a 2D game is drawn as ever. Each
returns what the game asks now, and with no argument only reads it: the project file's
`[window] fps` and `[render] scale` until a script asks. Steps stay sixty a second.
Neither is the world's: no checksum holds them, and what is read is what the game
asked, never what a screen made of it, so a recording replays the same; a snapshot puts
back what was asked at its moment. `frame.tier("low")` asks for a whole tier of the
project file's `[tiers]`: the cap and the scale it writes, and what it leaves out of
the picture (antialiasing, bloom, ambient occlusion, shadows), by the same rule; a name
the file has not is an error. A player's choice is a save: keep it with `save.set`
and ask for it when the game starts, as with a volume. A C# class marked
`[FusionCompile]` does not have the two calls yet.

### Scenes

`scene.load(name)` starts a scene: when the step in which it was called is over, every
entity is removed and the scene's own are made, as when the game started. The name is
the scene's path as the project file writes it: its `scene`, or one of its `scenes`.
Loading the scene the game is in starts it again, which is how a game restarts.
What several scenes share (a camera, a HUD) is written once, in a scene file the others
`include` (see the project file's `scenes`).

Only the entities change. Every script keeps its `state`, so a score or a level
number carries over, and a script that wants a clean start clears its own. An entity
number kept from before names nothing any more: look entities up again with `find`.
The rest of the step that called `scene.load` still runs in the old scene, and the
random source goes on from where it was. Then, still in that step, every script that
defines `on_scene(name)` has it called with the scene's name and the new entities in
place: spawn what the scene needs and set what it shows there, and no frame is drawn of
the scene as its file alone has it. A `scene.load` called from `on_scene` waits for the
end of the next step; while it waits it is in the checksum and a snapshot. The scene the game starts in gets the same call, once the game is
loaded and before its first step. A name that is no scene of the game fails the step
(`E0423`).

### Libraries

A library is a Luau file that scripts share. The
project lists it under `libraries`, and a script takes it in by the path written
there:

```lua
local kit = library("lib/kit.luau")
```

`library` reads no file while the game runs: the libraries were loaded with the game. The library's text is run and what it returns, usually
a table of functions, is the result. It is run again for every call, so each
script has its own copy and scripts share nothing through it; call it once, at the
top of a script. Two calls make two copies, in two scripts or in one (two libraries that
each take in a third): a table one copy makes is never `==` to one another makes, so
tell such tables apart by a field, not by which table they are. A library has no `state` and no `step` of its own: its functions use
the script API, and so work where the script that calls them could. A library may
take in another, by the name the project file writes, or from its own folder with `./`
or `../` (`library("./maths.luau")` in `lib/kit.luau` is `lib/maths.luau`), so a set of
libraries that take each other in works from any project that lists them. When a library
fails, the error names the script that was running, and the message starts with the
library's name and line.

### Data files

A data file is TOML that scripts read as a plain table: a level, a list of waves, a
course. The project lists it under `data`, and a script reads it by the path written
there, or from its own folder with `./` or `../`, as with `library`:

```lua
local level = data("levels/one.toml")   -- [[waves]] count = 3 ... is level.waves[1].count
```

A TOML table is a table with text keys, an array a list from 1, a string text, an
integer or a float a number and a boolean true or false. A date is refused, and so is
an integer past 2^53, which a number cannot hold exactly. Data files are read when the
game loads and never while it runs; each call returns a new table, so a script may
change its own. A run depends on its data as on its scripts: a changed data file starts
the game again, and a replay recorded with other data gives another checksum.

### `print`

`print` is for the author, not for the game: its output is not part of the simulation
and no command returns it. It goes to standard error, one line per call, values
separated by tabs: the terminal the program was started from (for an MCP client,
wherever it shows a server's error stream), or a browser's console. Standard output is
never written, because `frost serve` and `frost mcp` speak their protocol there.

### Warnings

`frost check` lists warnings: what is probably a mistake though nothing failed, like
`W0308`, a script with no global `step` function, which loads and never runs.
`W0315`: a function another engine calls by its name (`update`, `start`,
`onCollisionEnter`) and this one never does, with what does. `W0314`: a name from before
a rename (`physics.ray`, `events("contact")`, `input.get(0, "jump")`), which still works for one
release; the warning names the new one.

### From another engine

The names other engines use, and this engine's call. A script that uses one of the left
column stops with an error naming the right one and a line that works.

| Elsewhere | Here |
| --- | --- |
| update(dt), Update(), _process | `function step(dt)` |
| start(), init(), _ready | `function on_scene(name)` |
| onCollisionEnter, onTriggerEnter | `events("contact_enter")`, `events("sensor_enter")` |
| input.getAxis, isKeyPressed, wasPressed | `input.get("move_x")`, `input.just_pressed("jump")` |
| instantiate, world.spawn, destroy | `spawn("Enemy", {...})`, `despawn(e)` |
| timer.after, task.delay, wait | `timer(2, "event")`, then `events("event")` |
| findWithTag, world.findAll | `tagged("enemy")` (`Tags = { list = "enemy" }`) |
| physics.raycast(origin, dir, dist) | the same; `physics.linecast(x1, y1, x2, y2)` for two points |
| audio.play, animator:play, particles.emit | `sound.play`, `play(e, "run")`, `emit(e, 30)` |
| camera.follow(hero) | `Follow = { of = "hero" }` on the camera, in the scene |
| math.randomseed(42) | `seed = 42` in the project file |
| require("lib.luau") | the same as `library("lib.luau")` |

### 3D

The `screen` calls use y down, while `[input] pointer` actions use y up: negate y between the
two.

A game is 3D when its project file says `space = "3d"` (left out: 2D). Then its one `Transform` has ten fields: where (`x` right, `y` up, `z` towards
the viewer, in metres), how it is turned (a quaternion `qx`, `qy`, `qz`, `qw`, no turn
`0, 0, 0, 1`) and how it is scaled (`sx`, `sy`, `sz`, 1). Axes are right-handed, y up,
as glTF's: a model faces +z, a camera and a light look along their own -z. A Transform
is in the world, or local to its `Parent`'s when that one has a Transform, as in 2D. The 2D `Rotation` and
`Scale` are not there in a 3D game. A scene writes a turn as the quaternion or as
degrees, `turn = { x = 0, y = 90, z = 0 }`: yaw about y, then pitch about x, then roll
about z, made a quaternion once as the scene loads. Numbers are 32-bit: far from the
origin they lose their fine part (at 8 km a step is about a millimetre).

| In a 3D game | Does |
| --- | --- |
| `place(entity, x, y, z, qx, qy, qz, qw)` | Writes where an entity is and how it is turned, in one call: what a script that moves many things a step uses. Scale is `set` |
| `placed(entity)` | Where an entity is in the world: its own `Transform` composed with its parents' when it is under a thing with a `Transform` (its own fields are local to that one, and `get` reads them). Three numbers in 2D, x, y and its angle; seven in 3D, x, y, z and its turn. What a camera that follows a thing under a parent reads. In 2D too |
| `quat.turn(yaw, pitch, roll)` | The quaternion of a turn in degrees, as a scene's `turn`: four numbers |
| `quat.look(x, y, z)` | The turn that points a thing's front (+z) along a direction, keeping it upright. A camera looks along -z: `quat.look(-x, -y, -z)` |
| `quat.mul(ax, ay, az, aw, bx, by, bz, bw)` | Turning by `b`, then by `a`, as one turn |
| `quat.slerp(ax, ay, az, aw, bx, by, bz, bw, t)` | The turn `t` of the way from `a` to `b`, the short way, at an even speed |
| `quat.rotate(qx, qy, qz, qw, x, y, z)` | The vector `x, y, z` turned: three numbers |
| `physics.wheels(car)` | A `Vehicle`'s four wheels, front left, front right, back left, back right, each `{ x, y, z, qx, qy, qz, qw, touching }` (its axle is its own x), or nil for no car |
| `physics.joint(entity)` | Its `Joint` as the last step left it, read from Jolt, the same bits everywhere and after a put back: `{ kind, at, rate, effort, limit, fx, fy, fz }`, or nil. `at`: a hinge's degrees from how it was made (-180 to 180; with no limits it counts whole turns) or a slider's travel; `rate` a second; `effort` its motor's force in `power`'s unit; `limit` -1 at `min`, 1 at `max`, else 0; `fx..fz` the force holding the body at a hinge, ball or weld |
| `ground.at(x, z)` | In a 3D game, the ground under `x`, `z`: `{ entity, height, nx, ny, nz, layers }` of the lowest thing whose `Ground` is there (its surface's y, its normal, each picture layer's weight), or nil where no ground is. The protocol's `ground.at` answers the same |
| `mesh.make(name, parts)` | In a 3D game, builds the mesh `name`, or makes it again: `parts` is `{ points = { x, y, z, ... }, triangles = { 1, 2, 3, ... } }` (corners counted from 1), with `normals`, `uvs` and `colors` (`0xRRGGBB`), one a corner, if wanted. A `Mesh` whose `file` is `name` draws it. No points: removed. See Meshes a script builds |
| `mesh.rewrite(name, points, normals?)` | New places for the corners of the mesh `name`, as many as it has, and their normals (left out: made from its triangles); its triangles, uvs and colours stay. A rope or a ribbon rewritten every step |

The `quat` functions give the same numbers on every machine and in a browser; `place` rounds to
32 bits as `set` does.

With a `[physics]` table a 3D game has Jolt's physics, the same everywhere. `Body` gains
`vz` and `spin_x`, `spin_y`, `spin_z` (degrees a second); `Collider.shape` is `"box"`,
`"sphere"`, `"capsule"` or `"cylinder"` (upright), with depth `d`, or `"ground"`: the
height field of the thing's own `Ground`, which never moves (E1102 otherwise). From the
model its own `Mesh` draws, scaled with it (mirrored too), it is `"mesh"`, its triangles,
for level geometry: no `Body` or a kinematic one (E1102 on a dynamic one); or `"hull"`,
the convex hull of its corners, for any body: a prop. Corners at one place are joined, so
nothing catches on a seam.

In 3D, the model of a `"mesh"` or `"hull"` is one the scene's mesh or hull colliders draw,
one the project lists under `models` (for a script's spawn), or a mesh a script built
(`mesh.make`; made again when written); a save of a model file restarts the game, as a
ground's does.

In 3D, physics writes `x`, `y`, `z` and the turn, never the scale, which a `Collider`'s
size is multiplied by (see Scale, under Physics). Units are metres; gravity defaults to
`[0, -9.81, 0]`. Events are 2D's.

In 3D, `physics.linecast(x1, y1, z1, x2, y2, z2, mask?, ignore?)` answers `{ entity, x, y,
z, nx, ny, nz, fraction }` or nil, as in 2D, and `physics.ground(mover)` too.
`physics.cast(x, y, z, w, h, d, dx, dy, dz, mask?, ignore?)` answers so for the unturned
box moved by `dx, dy, dz`, and `physics.overlap(x, y, z, w, h, d, mask?, ignore?)` lists
what touches it, in slot order. With a shape first both ask of a ball `w` across,
`physics.cast("sphere", x, y, z, w, dx, dy, dz, mask?, ignore?)`, or a capsule standing
up, `w` across and `h` tall, `physics.overlap("capsule", x, y, z, w, h, mask?, ignore?)`:
a character's sweep, a free spot.

In 3D, `physics.mass(entity)`: a cube of a metre at `density` 1 weighs 1.
`physics.impulse(entity, x, y, z, px?, py?, pz?)` and `physics.force` push as in 2D, a
force for the fixed step's length (kept up, bit for bit an impulse of `x * dt` each step);
off the middle they turn it right-handed: that cube pushed up by 1 half a metre right of
its middle gets `spin_z` 171.9.

In 3D, a `Joint` is 2D's, with `z`, `to_z` and a hinge's or slider's `axis_x`, `axis_y`,
`axis_z` (made one long; all 0 is 2D's z, or `angle` for a slider; given, it wins over
`angle`). `"ball"` turns every way, with no limits yet; `"wheel"`, a weld's `spring` and a
distance joint's `power` are refused at load. `target` (number, 0),
where a hinge's or a slider's `spring` pulls it, in `min`'s units; see Joints driven
and read, in 3D. A `Vehicle` is a car: see Physics.

A `Mover` walks as in 2D, with `vz`; `drop` is refused. Movers walk before the bodies:
one standing on a body is carried by it, up, down and across, stays on it when it stops,
and goes round a turning one unturned. What a script, a clip or a parent moves after the
physics (a collider under a beast, on a joint) carries it rigidly in the same step, turned
with it about up, before `Follow`; a `Gait` on or under it sees only its own walk. Two movers pass through each other; a dynamic body
pushes one as in 2D; it sends no `contact_enter` (a sensor sees it). A capsule or place a script writes is the mover's from that step; a
capsule with no room is refused.

## What is drawn

An entity is drawn when it has a `Transform` and one or more of `Rect`, `Sprite`, `Text` and
`Tilemap`. These are the components the engine declares; a game declares its own in the
project file's `[components]` table, and scripts read and write both kinds the same way.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Transform` | `x` | number | 0 | The centre of what is drawn, in world units from the left edge |
| `Transform` | `y` | number | 0 | The centre of what is drawn, in world units from the bottom edge |
| `Rect` | `w` | number | 1 | Width in world units |
| `Rect` | `h` | number | 1 | Height in world units |
| `Rect` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB`: red, green and blue, two hex digits each. Higher bits are ignored |
| `Rect` | `layer` | whole number | 0 | Drawing order: a higher layer is drawn over a lower one |
| `Rect` | `alpha` | number | 1 | How much the fill covers: 0.1 a faint sheet. It fades the fill alone, not its border, halo or children |
| `Sprite` | `image` | text | `""` | The picture: a PNG or JPEG file's path, relative to the project file, or an atlas's (a `.atlas.toml` file). Empty draws nothing |
| `Sprite` | `frame` | text | `""` | The frame to show of an atlas `image` (see Atlases); `src_*` then cut a part of it, stopping at its edge. Unknown: `E0531` |
| `Sprite` | `w` | number | 0 | Width in world units. 0 is the width of the part shown, one unit to an image pixel |
| `Sprite` | `h` | number | 0 | Height in world units. 0 is the height of the part shown |
| `Sprite` | `src_x` | whole number | 0 | The left edge of the part shown, in image pixels from the image's left |
| `Sprite` | `src_y` | whole number | 0 | The top edge of the part shown, in image pixels from the image's top |
| `Sprite` | `src_w` | whole number | 0 | The width of the part shown, in image pixels. 0 is everything to the right of `src_x` |
| `Sprite` | `src_h` | whole number | 0 | The height of the part shown, in image pixels. 0 is everything below `src_y` |
| `Sprite` | `tint` | whole number | `0xffffff` | A colour as `0xRRGGBB` that every pixel is multiplied by. White leaves the picture as it is |
| `Sprite` | `flip_x` | true or false | false | Mirror the picture left to right |
| `Sprite` | `flip_y` | true or false | false | Mirror the picture top to bottom |
| `Sprite` | `layer` | whole number | 0 | Drawing order, shared with `Rect` and `Text` |
| `Sprite` | `cover` | true or false | false | Fill `w` by `h` with the middle of the picture, cut to that shape, not stretched |
| `Text` | `text` | text | `""` | What to write. `\n` starts a new line |
| `Text` | `size` | whole number | 1 | World units to one font pixel: a glyph is 5 by 8 font pixels, the next starts 6 further on and the next line 10 down, so a line of n letters is `(6n - 1) * size` wide. Less than 1 is 1 |
| `Text` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB` |
| `Text` | `align` | number | 0.5 | Where `Transform.x` is along each line: 0 its left end, 0.5 its middle, 1 its right end |
| `Text` | `layer` | whole number | 0 | Drawing order, shared with `Rect` and `Sprite` |
| `Text` | `source` | text | `""` | What the engine writes in place of `text`. `"fps"`: the pictures the screen showed over the last second, a Show FPS label; measured where the game is shown, so no script reads it and no checksum moves. A picture taken off-screen shows the rate the game asks for (`[window] fps`, or 60). `"error"`: the error that stopped the game, on its fatal card (`fatal`). `""`: `text` |
| `Tilemap` | `image` | text | `""` | The tileset: a PNG file's path. It is cut into cells, counted along its rows from the top-left |
| `Tilemap` | `tile` | whole number | 16 | The width of a cell in image pixels, and of a tile in world units |
| `Tilemap` | `tile_h` | whole number | 0 | The height of both. 0: the same as `tile`, a square |
| `Tilemap` | `legend` | text | `""` | Which character draws which cell: the first character the first cell, and so on. A character that is not here draws nothing |
| `Tilemap` | `rows` | text | `""` | The map: one line of characters a row of tiles, the top row first |
| `Tilemap` | `layer` | whole number | 0 | Drawing order, shared with the others |
| `Tilemap` | `turns` | text | `""` | How each tile is turned: lines like `rows`, a character for the tile in the same place. `1` to `3` turn it that many quarters anticlockwise, `4` mirrors it left to right, `5` to `7` mirror it and then turn it 1 to 3 quarters. Any other character, or none, leaves it as drawn |
| `Tilemap` | `clips` | text | `""` | Characters that play a clip of `[clips]` wherever they are, parted by commas: `"~ = water, * = torch"`. A clip the game has not, an entry not so written, or a clip of atlas frames kept turned or trimmed stops it with `E0589` |
| `Camera` | `zoom` | number | 1 | How many frame units one world unit covers. Not above 0 is 1 |
| `Pass` | `of` | text | `""` | The pass's name in `[render]`: `bright`, `add`, `panini`, `aces`, an outline or a game's own effect: these read numbers (`frost check` warns of another, W0457) |
| `Pass` | `threshold` | number | 0.6 | Its threshold, as the pass's own |
| `Pass` | `strength` | number | 1 | Bloom strength, Panini distance, ACES exposure, or how much of an outline's ring is drawn (0 none) |
| `Pass` | `p0`..`p7` | number | 0 | Eight more for a game's own effect, which reads them by `numbers()` |
| `Pass` | `on` | true or false | true | `false` puts a pass that draws meshes or layers, or the flat mirror (`mirrored`), to rest: it draws nothing, and what reads its target finds it cleared (a mirror's floor shows the sky). Not for an effect, whose numbers turn it off (`E0449`). Passes made for the meshes (`ao`, `taa`, `distance`) go on |
| `Screen` | | | | Keeps the entity in place on the frame: the camera does not move it |
| `Opacity` | `alpha` | number | 1 | How much of what the entity draws covers what is behind: 1 all of it, 0.5 half. Not above 0 hides the entity: nothing is drawn for it. Above 1 is 1 |
| `Tint` | `color` | whole number | `0xffffff` | The colour multiplied by; white changes nothing |
| `Rotation` | `angle` | number | 0 | How far the entity's rectangle and sprite are turned about `Transform`, in degrees, anticlockwise |
| `Shadow` | `color` | whole number | `0x000000` | The colour of the copy of the entity's text drawn under it |
| `Shadow` | `x` | number | 2 | How far right of the text the copy is drawn, in the text's units |
| `Shadow` | `y` | number | -2 | How far up; below the text is negative |
| `Shadow` | `blur` | number | 0 | How soft the copy's edge is, in the text's units, in a style with a `field`: with `x` and `y` 0, a glow. 0 is sharp |
| `Outline` | `color` | whole number | `0x000000` | The colour of the line |
| `Outline` | `width` | number | 2 | How far the line reaches out from the letters, in the text's units |
| `Pivot` | `x` | number | 0 | The point of the entity's rectangle and sprite that stands on `Transform`, in units right of their centre |
| `Pivot` | `y` | number | 0 | The same point, in units above their centre |
| `Blend` | `add` | number | 1 | How much the entity is added to what is behind it instead of covering it: 1 all light, 0 the usual covering. Outside 0 to 1 is the nearer end |
| `Slice` | `left` | whole number | 0 | How many pixels at the left of the sprite's picture are a border that keeps its size |
| `Slice` | `right` | whole number | 0 | The same at the right |
| `Slice` | `top` | whole number | 0 | The same at the top |
| `Slice` | `bottom` | whole number | 0 | The same at the bottom |
| `YSort` | `foot` | number | 0 | The entity sorts by height within its layer: this is where its feet are, in units above `Transform` (below is negative) |
| `Mask` | | | | The entity's rectangle and sprite are not shown: the things under it are drawn only where they cover |
| `Order` | `at` | whole number | 0 | Within a layer, lower is drawn first: before `YSort` and slot order |
| `Order` | `group` | true or false | false | The things under it (`Parent`) are sorted as one, in its place, and by their own `Order` among themselves |
| `Scale` | `x` | number | 1 | How many times wider everything the entity draws is. Below 0 mirrors it |
| `Scale` | `y` | number | 1 | How many times taller |
| `Shape` | `kind` | text | `"ring"` | `"ring"`: a band inside the ellipse the rectangle holds; `"disc"`: all of it; `"line"`: a line along the rectangle's width, through its middle |
| `Shape` | `w` | number | 1 | The rectangle's width in world units: a circle's diameter |
| `Shape` | `h` | number | 1 | Its height. Unequal to `w`, a ring is an ellipse |
| `Shape` | `width` | number | 1 | How thick a ring's band or a line is, in world units |
| `Shape` | `from` | number | 0 | Where a ring or a disc starts, in degrees anticlockwise from the right: with `to` below a whole turn on, a ring is an arc and a disc a wedge |
| `Shape` | `to` | number | 360 | Where it ends |
| `Shape` | `dash` | number | 0 | Dashes this long with gaps as long, round a ring or along a line, in world units. 0: unbroken |
| `Shape` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB` |
| `Shape` | `layer` | whole number | 0 | Drawing order, shared with the others |
| `Corners` | `r` | number | 4 | Every corner's radius, in world units; too large ones shrink together, so a large `r` is a pill |
| `Corners` | `tl` | number | -1 | The top-left corner's own radius. Below 0: `r` |
| `Corners` | `tr` | number | -1 | The top-right corner's |
| `Corners` | `br` | number | -1 | The bottom-right corner's |
| `Corners` | `bl` | number | -1 | The bottom-left corner's |
| `Border` | `width` | number | 1 | How thick, in world units, inside the edge |
| `Border` | `color` | whole number | `0xffffff` | Its colour as `0xRRGGBB` |
| `Border` | `alpha` | number | 1 | How much of what is behind it it covers: 1 all, 0 none |
| `Border` | `light` | number | 0 | A white line one unit thick inside the top edge, this strong: glass's highlight |
| `Halo` | `color` | whole number | `0x000000` | The shadow's colour: black for a shadow, a bright one for a glow |
| `Halo` | `alpha` | number | 0.5 | How strong the shadow is at its strongest. 0: no shadow, only the ring |
| `Halo` | `x` | number | 0 | How far right of the box the shadow is, in world units |
| `Halo` | `y` | number | -2 | How far up; below the box is negative. `x` and `y` 0: a glow all round |
| `Halo` | `blur` | number | 8 | How soft its edge is, in world units, as CSS's `box-shadow` blur. 0 is sharp |
| `Halo` | `spread` | number | 0 | How much larger than the box the shadow is on every side (inset: smaller) |
| `Halo` | `inset` | true or false | false | True: the shadow is inside the box, over its fill: a well |
| `Halo` | `ring_width` | number | 0 | A sharp band this wide outside the box's edge: a focus ring. 0: none |
| `Halo` | `ring_color` | whole number | `0xffffff` | The ring's colour |
| `Halo` | `ring_alpha` | number | 1 | How much of what is behind it the ring covers |
| `Gradient` | `to` | whole number | `0x000000` | The colour at the far end |
| `Gradient` | `alpha` | number | 1 | How much the far end covers: 0 fades the fill out towards it |
| `Gradient` | `via` | whole number | -1 | A third colour as `0xRRGGBB`, at the middle. Below 0: none, two colours |
| `Gradient` | `angle` | number | 270 | Which way it runs, in degrees anticlockwise from the right: 270 top to bottom |
| `Gradient` | `radial` | true or false | false | True: round a point instead, from `color` at the point to `to` at `r` |
| `Gradient` | `x` | number | 0.5 | The point, from the box's left edge (0) to its right (1) |
| `Gradient` | `y` | number | 0.5 | The point, from the box's bottom (0) to its top (1) |
| `Gradient` | `r` | number | 1 | How far it reaches `to`, in parts of the way from the point to the box's furthest corner |
| `Backdrop` | `blur` | number | 12 | The blur's radius, in world units; the frame's strongest sets it for all |
| `Backdrop` | `saturate` | number | 1.4 | How many times as vivid what shows through is: 1 as it is, 0 grey |
| `Repeat` | | | | Repeats the sprite's picture where its part (`src_x` to `src_x + src_w`, and down) runs past the picture's edge, instead of stretching the edge: a scrolling belt, a tiled floor. Move `src_x` to scroll it. The whole picture repeats, not a frame of it |
| `Font` | `style` | text | `""` | The text style the entity's `Text` is written in: a name under `[fonts]` in the project file. `""` is the built-in font |
| `Wrap` | `w` | number | 0 | The entity's `Text` starts a new line before a word that would pass this width, in units. 0: it does not |
| `Wrap` | `ellipsis` | true or false | false | Truncate each explicit line to `w` with `...` instead of wrapping; dots shorten when the width cannot fit them |
| `Skin` | `of` | text | `""` | The skin, by its name under `[skins]` in the project file. Empty draws nothing |
| `Skin` | `layer` | whole number | 0 | Drawing order, shared with the others |

- **Axes.** A game sees its
  whole frame, with the origin at the bottom-left corner, x growing to the right and y
  growing up, and one world unit to one pixel of the frame (`[window] size`, 960 by
  540 when left out).
- **Anchor.** `Transform` is the centre of a rectangle and of a sprite: each covers
  `x - w/2` to `x + w/2` and `y - h/2` to `y + h/2`. For text it is the middle of the
  block's height, and `align` says where along a line it is. There is no scale. The
  engine's own font is drawn pixel for pixel, never smoothed, so each letter is put on
  whole pixels of the picture it is drawn into: in a picture smaller or larger than the
  frame (a window of another size, `[ui] fit`) a text keeps every stroke down to one
  picture pixel to a font pixel. Below that (a text of size 1 at
  half size) a picture cannot hold its strokes: give the text a larger `size`, or a `Font`.
- **Order.** Lower layers first; layers may be negative. Within one layer the order
  is by entity slot, which a game does not choose, unless `Order` or `YSort` says. An entity with several of the three is drawn rectangle, sprite, then text.
  A project may name its layers (`[layers]`: `actors = 3`); a scene then writes
  `layer = "actors"` or `layer = 3`, the same thing. Scripts write the number.
- **Colour.** sRGB bytes, written to the picture unchanged: `0xf2364b` reads back from
  a captured frame as exactly (0xf2, 0x36, 0x4b). A picture's own alpha is respected.
  A colour has no alpha of its own: see-through is the entity's `Opacity`.
- **Rotation.** An entity with `Rotation` draws its rectangle and its sprite turned by
  `angle` about their centre: 90 stands a bar on end, a negative angle turns clockwise.
  Text and tilemaps are not turned. To point one thing at another:
  `set(e, "Rotation", "angle", math.deg(math.atan2(dy, dx)))` for a picture drawn facing
  right. A `Collider` on the entity is turned with it (see Physics), and physics gives
  a body that turns a `Rotation` of its own; a script that tests overlaps itself decides
  what a turned thing touches. Like `Opacity`, a script cannot add
  it later: give `Rotation = {}` in the scene file or when spawning. The engine's tests draw
  the same picture, pixel for pixel, on Metal and in both web builds; a turned edge falls
  between pixels, so that is measured there and not promised for every graphics adapter.
- **Shadow.** An entity with `Shadow` draws its text twice: first a copy in the shadow's
  colour, moved by `x` and `y`, then the text over it, so a banner stands off whatever is
  behind it without a second entity kept in step. It does nothing for a rectangle, a
  sprite or a tilemap. Give it in the scene file or when spawning: `Shadow = {}` is black,
  2 right and 2 down.
- **Pivot.** A rectangle or a sprite stands with its centre on `Transform`. With `Pivot`
  another point of it does, and `Rotation` turns it about that point: `Pivot = { x = -10 }`
  on a bar 20 long holds it by its left end, like an arm at the shoulder or a door at
  its hinge. The point is counted on the picture as drawn before it is turned.
  It is in units, not a share of the size, so it does not follow a size that changes:
  for a bar that empties towards one end, hold it by that end with `Pivot` once and
  shrink it with `Scale.x` (0 to 1), rather than writing `Rect.w` and `Pivot.x` together.
- **Skins.** `Skin = { of = "arm" }` draws the project's `[skins.arm]`: a picture, points
  on it, and triangles between them. Each point lists the bones that move it, with its place
  in each bone's own units and a `weight` (adding up to 1), and is drawn at the weighted sum
  of where they put it: a point moved by two bones bends the picture smoothly between them.
  Bones are things under things, moved by clips of keys (see Bones), found from the
  thing as a clip finds its own: `hero/upper` for a skin on `hero`, or else `upper`.
  `Opacity`, `Tint` and `Blend` apply. A skin the project has not, or a bone no thing is,
  stops the load with `E0608`.
- **Blend.** An entity with `Blend` is added to what is behind it: its colours make the
  picture lighter and hide nothing, which is how a glow, a flame, a spark or a beam of
  light is drawn. Black adds nothing, so a picture of light on black needs no alpha.
  `add` between 0 and 1 mixes adding with covering; `Opacity` still scales how much is
  drawn. Draw order is unchanged: layers, then entities.
  A tint can only darken a picture. To flash a sprite bright when it is hit, spawn a
  second entity on it with the same `Sprite` and `Blend = {}` for a few steps: the
  picture is added to itself, towards white. It is not a flat white shape.
- **Scale.** An entity with `Scale` draws everything it draws that many times larger,
  across (`x`) and up (`y`), about the point that stands on `Transform`: a rectangle or
  a sprite about its centre or its `Pivot`, a text from where it starts, a tilemap from
  its corner. Below 0 mirrors. It is how a thing pops, squashes or breathes without its
  `w` and `h` being touched: `set(coin, "Scale", "x", 1.3)`.
- **Slice.** A sprite with `Slice` is cut in nine: the four corners are drawn one unit
  a pixel, the edges stretch along their length and the middle fills the rest. One small
  picture of a frame then makes a panel, a button or a speech bubble of any `w` and
  `h`. `src_*` still picks the part of a sheet, and flips and `Rotation` work as on any
  sprite.
- **YSort.** In a game seen from above, who is in front depends on who stands lower.
  Entities with `YSort` in one layer are drawn from the highest to the lowest, by
  `Transform.y + foot`, after the layer's entities that have none (the floor). Give a
  tall sprite its feet: `YSort = { foot = -12 }`.
- **Mask.** A thing with `Mask` is a window the things under it (`Parent`) are seen
  through: its own rectangle and sprite are not drawn, and what is under it is drawn
  only where they cover, and of a sprite only where its picture's alpha (times `Opacity`)
  is half or more: a picture whose edge fades is cut where it is half faded, never
  blended. A mask in a mask shows what is in both. A mask gathers its things as a group
  does (`Order`). One that draws nothing shows nothing. What it hides is not there to
  `frame.at` and `blame.pixel` (the same half alpha), to `frame.in` beyond the mask's box,
  nor to an outline pass, which rings what is seen; the pointer presses a node under a
  mask only inside the mask's box (a node's, or a `Rect`'s or `Sprite`'s on the screen):
  the interface reads no picture's alpha. Cost: two draws more for each
  run of a mask's things in drawing order; nothing for a game with none. An exported game
  has masks, and `Order`, when a scene gives a thing one: a game whose scripts alone make
  them gives one thing in a scene `Order = {}` (or a `Mask = {}` with nothing under it).
- **Order in a layer.** Within a layer, things are drawn by `Order.at`, then `YSort`, then slot.
  `Order = { group = true }` on a parent gathers everything under it: in each layer its
  parts follow one another at the parent's place (its `at`, its `YSort`), sorted among
  themselves by their own; groups nest. Two knights of three parts each, grouped, overlap
  whole, never arm through body. Layers still come first: a part on another layer is drawn
  with that layer.
- **Opacity.** Everything drawn (rectangle, sprite, text, tilemap, 3D `Mesh`) uses
  its picture's alpha times `alpha` times every ancestor's `Opacity` (`Parent`): one
  root write fades a figure's parts. Below 1, 3D things join the see-through ones
  after opaque things, farthest first, revealing what's behind; shadows stay whole.
  Hide with `set(e, "Opacity", "alpha", 0)`;
  restore to 1. Hidden entities cost nothing to draw but still move, collide and
  can be found. Without `Opacity`, an entity draws in full. Scripts cannot add it
  later: give anything that will fade or hide `Opacity = {}` in its scene or when spawning.
- **Numbers.** A number field is a 32-bit float. A scene file or a script may give it
  any number and gets the nearest 32-bit float back (0.1 reads back as
  0.10000000149011612). A whole-number field holds 32 bits with a sign and refuses a
  fraction.
- **Camera.** With no `Camera` the world and the frame are the same: the origin is
  the frame's bottom-left corner. An entity with a `Camera` and a `Transform` is the
  camera: its `Transform` is the world point at the middle of the frame, and `zoom`
  scales the world about that point. With several, the one in the lowest entity slot
  is used; in a game for several players each has their own (`For = { player = 1 }`), seen
  through by that player alone. The camera is world state like any other: a script moves it
  with `set`.
  The renderer does not round: for sharp pixel art keep the camera, and what moves,
  on whole units, or draw the game pixel-perfect (`[window] pixel = true`), which does.
- **Screen.** A score, a title or a backdrop that must stay put has `Screen`: its
  `Transform` is then in frame units from the frame's bottom-left corner, whatever
  the camera does. Layers order world and screen entities together.
- An entity without a `Transform` is not drawn. A rectangle or sprite with a width or
  height of zero draws nothing.

In a scene file:

```toml
[player]
Transform = { x = 120, y = 118 }
Rect = { w = 36, h = 36, color = 0xf2364b, layer = 2 }

[coin]
Transform = { x = 300, y = 200 }
Sprite = { image = "art/coins.png", src_w = 16, src_h = 16, w = 32, h = 32, layer = 3 }

[score]
Transform = { x = 480, y = 500 }
Text = { text = "0", size = 4, color = 0xd9b98a, layer = 9 }
```

### Sprites

A sprite's picture is a PNG or a JPEG file (`.jpg`, `.jpeg`) named by its path, relative
to the project file. Every sprite of one picture shares it. A JPEG is baseline or
progressive, 8 bits a channel, told by its first bytes, drawn as stored (EXIF orientation
is not applied); one that cannot be read is `E0534`. `frost export` ships it as the file it
is, and the game's player then has the JPEG reader (43 KB of a page with gzip). A `.ktx2`
(Basis Universal) ships as it is, at most 8192 a side; `E0538`: it cannot be read; `E0539`:
the project's `[pictures]` asks for plain ones. One too
large for the memory left ends the game. Animation is a script changing `src_x` and `src_y` to
another part of one sheet. Pictures are sampled the way the project file's
`[window] filter` says, the same for all of them: `"nearest"` for pixel art, which is the
default, or `"linear"`.

**Materials on sprites.** In a game whose frame graph draws no meshes, `Material = { of =
"flash", p0..p7 }` on a thing draws every quad it draws (its Sprite, Rect, letters or tiles;
not a Shape) through that material's `fragment`, with the thing's own numbers:
`[render.materials] flash = { fragment = "flash.wgsl" }` (no `vertex` or `light` there).
`fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32>`: `uv`
is the point on the quad, 0, 0 at its top left to 1, 1; `color` its picture there times
its tint and opacity; `p` the numbers. It returns the colour drawn, straight alpha.
`clock()` is the step's seconds, so a replay draws the same; `texel(dx, dy)` is the
picture's texel that far from the pixel's, clear outside the part shown (an outline).
`pictures` (at most 2) are `picture_0` and `picture_1`, as in 3D: `textureLoad` reads
them whole, the same on every device. A hit flash: `return vec4<f32>(select(color.rgb,
p[0].yzw, p[0].x > 0.5), color.a);`. Drawn unlit, not pixel-snapped, and plain inside a
`Mask`. A material's file saved is drawn from the next frame. `E0437`: a material
undeclared; `E0456`: one that does not compile, here or in a browser, at its file and line.

### Atlases

`NAME.atlas.toml` puts pictures on pages of at most 4096 by 4096, each a frame with a
name: `pictures = ["hero/*.png"]` packs the PNG files its patterns match (`*` is any run
of a file's name in one folder; `hero/run_0.png` is the frame `run_0`), or `sheet =
"coins.png"`, `grid = [8, 8]`, `names = [...]` cuts one sheet. `trim = true` cuts clear
borders off, `rotate = true` lets a frame lie turned, `page = 1024` sizes the pages; a
frame keeps its first size, so nothing moves. `[pivots]` gives frames (by name or
pattern) the point that stands on `Transform`, in pixels from the top left: `"run_*" =
[8, 22]`. A clip plays frames by name (Animation). Errors: `E0530` a frame larger than a
page, `E0532` a pattern that matches nothing, `E0533` a `frame` on a sprite with a
`Repeat`, `E0557` a `Repeat` past a side of a picture in blocks that is no multiple of 4
pixels.

### Tilemaps

A tilemap draws a level from text. Its `Transform` is the bottom-left corner of the
grid (not its centre): the last line of `rows` is the bottom row, and each character
is one square of `tile` units, or `tile` wide and `tile_h` high when `tile_h` is set
(bricks: `tile = 16`, `tile_h = 8`).

```toml
[ground]
Transform = { x = 0, y = 0 }

[ground.Tilemap]
image = "tiles.png"
tile = 16
legend = "#=^"
rows = """
..........
....C.....
...===..^.
##########
"""
```

Here `#` draws the first cell of `tiles.png`, `=` the second and `^` the third. `.`
and `C` are not in the legend, so they draw nothing: a game's script can read `rows`
(it is a field like any other) and put a coin where it finds a `C`, test what
character is under a foot, or change a character with `set` to break a block. Lines
may differ in length. A character is any one, past ASCII too (`é`, `水`), so a legend
names as many kinds as its picture has cells. Only the tiles the camera sees are sent to
the device, and a whole map is one draw call.

**Turned tiles.** `turns` turns or mirrors the tile in the same place, one character a
cell, so one picture of a corner draws all four. Here `r` is a corner whose arms reach
right and down, `-` the top edge and `|` the left edge:

```toml
legend = "r-|"
rows = """
r--r
|..|
r--r
"""
turns = """
...3
...4
1662
"""
```

`1`, `2` and `3` turn the corner into the other three; `4` mirrors the left edge into the
right one, `6` (mirrored, then a half turn) the top edge into the bottom one. A tile turns
about its cell's middle; one that is not square, turned a quarter, reaches past its cell.
A turn changes what is drawn, not a `TileCollider`; a script reads and writes `turns` as
it does `rows`.

**Animated tiles.** `clips = "~ = water"` draws every `~` of the map as the clip `water`
of `[clips]` shows it now, whatever the legend says of `~`, all in step on the game's
clock: the seconds of the step drawn, so a recording, a seek and a snapshot draw the same
frame, and a paused game holds it. A clip with no `image` is cells of the map's own
picture (`water = { frame = [16, 16], at = [0, 32], count = 4, fps = 6 }`); one on an atlas
plays its frames. Its `order` and `loop` hold (a clip that does not loop stays on its last
frame); its events are a `Clip`'s alone. A `turns` character turns a clip's tile too.

**Terrains.** A character the project's `[terrains]` gives the map's picture is a terrain:
it draws the tile the cells round it call for. The set's `keys` are the picture drawn again
in characters, a block a cell in its own layout (one space between blocks, one empty line
between block rows, `---` a cell that is no terrain tile). `match = "both"` (47 tiles): 3 by 3 blocks, the middle the terrain, each neighbour it or
`.`, a corner read only when both sides beside it are the terrain; `"sides"` (16): corners
not read; `"corners"` (16 a pair of terrains): 2 by 2 blocks of a tile's corners, drawn on
the points between cells, so terrains meet along the cells' edges. Past the map's edge its
edge cells go on (no rim; for one, leave a row of empty cells). A legend character is the
legend's tile. Several tiles with one key are variations, picked by the cell's place; an
arrangement no key has draws the nearest key's, and `frost check` names it (W1206). Tiles
are picked once and kept; a write to `rows` picks again only the lines round it. How-to:
the Terrains guide.

**Lights in 2D.** `Light = { kind, color, energy, range, inner, outer, shadows, height, from, to }`
lights the layers `from` to `to`, both included (left out: every one). A light with
`shadows = true` is stopped by a thing with `Occluder = { shape }`: `"collider"` its collider,
`"alpha"` its picture, `"auto"` (left out) the first of the two it has. The Lights in 2D guide.

### Text

One font is built in: 5 by 8 pixels a glyph, the printable ASCII characters, drawn
for this engine (760 bytes). A character it does not have is drawn as `?`. It has one
width for every glyph, 6 font pixels from one to the next, and lines are 10 apart.
`size` is a whole number, and each line starts on a whole unit, so in a frame with one
unit to a pixel every font pixel is a sharp square. This is enough for a score and a
title.

**A game's own fonts.** The project file names *text styles* under `[fonts]`: each is a
size in pixels and one or more TrueType or OpenType files (`.ttf`, `.otf`). A `Text`
on an entity that also has `Font = { style = "body" }` is written in that style:

```toml
# game.toml
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }

# a scene
[greeting]
Transform = { x = 160, y = 90 }
Text = { text = "Hello, 你好" }
Font = { style = "body" }
```

- Each character is drawn from the first file of the style that has it, so a second
  file adds an alphabet the first lacks. One that none has is the first file's sign
  for a missing glyph (often a box).
- The style's `size` is the height of the font's em in pixels, 4 to 200, as in a
  drawing program. `Text.size` multiplies it and stays a whole number: 1 is the style
  as it is, sharp; 2 is the same glyphs drawn twice as large and blended. For large
  sharp letters make a second style at the larger size.
- A style with `field = 8` keeps its glyphs as distance fields reaching 8 pixels from
  their edges (1 to 16) in place of coverage. Its letters are sharp at any `Text.size`,
  `Scale` and zoom, and they take an `Outline = { color = 0x000000, width = 3 }` (the
  edge moved out, drawn under the letters) and a soft `Shadow` (`blur`; with
  `x = 0, y = 0` a glow): shadow, then outline, then letters, each the whole text. A
  width or half a blur past the field's reach, divided by `Text.size`, stops there. In
  any other style, and in the built-in font, an `Outline` draws nothing and a shadow
  is sharp. Such a text is the same picture on every device to within a level at its
  edges, not to the bit; its place and its measure are exact.
- A style sets how its letters are set: `slant = 0.2` leans each letter's top right by
  that part of its height (an italic drawn from the font's own outlines, -1 to 1),
  `spacing = 0.3` adds that many ems between two letters (-0.5 to 2), and `line = 1.5`
  sets the baselines that many times the font's distance apart (0.5 to 4).
- A text in one of the game's styles reads markup. `<color=ffcc00>` (eight digits: the
  last two the alpha) colours the letters after it, `<size=1.5>` makes them that many
  times the text's size (up to 16; sharp in a style with a `field`, blended in any
  other), `<style=bold>` writes them in another of the game's styles (its own glyphs,
  slant and pixels), and `</>` ends the last of these. `<icon=coin.png>` puts a picture
  on the line, as high as the letters reach above the baseline and standing on it, in
  its own colours; `<icon=items.atlas.toml:coin>` is a frame of an atlas. An icon's
  picture is loaded when a scene's text names it or `images` lists it; one not loaded
  draws nothing. A larger run makes its line taller. A shadow and an outline are of the
  whole text, in their own colours, without its icons. `<>` draws nothing, so
  `<<>color=…>` writes a mark's text as letters; any other `<` is a letter, as is a
  mark in the built-in font. Measuring and `Wrap` count what is drawn, never the marks.
- Letters have their own widths and pairs like `AV` close up (kerning). Lines are the
  font's own distance apart. `align`, `color`, `layer`, `Shadow`, `Opacity` and `Scale`
  work as for the built-in font, and each glyph stands on whole pixels.
- Not here: joining letters (Arabic, Devanagari), right-to-left
  lines, emoji in colour, and marks that combine with the letter before them.
- A glyph is drawn once, the first time a text shows it, and kept: a page of 512 by
  512 pixels holds a few hundred letters at 24 pixels, and more pages are made as
  needed (1 MB each). A game that shows thousands of different large characters
  uses memory for each.
- Fonts are the game's own files and ship with it. Never let a player or a server
  supply one: the reader (stb_truetype) trusts what a font file says about itself.
- A game with no `[fonts]` is exported without any of this.

### Meshes

In 3D (`space = "3d"`), the frame graph draws lit, depth-tested meshes, then layers over
them. Without `[render]`, these passes are `meshes` then `layers`, preceded by `sky`
when a scene entity has `Sky`.

- `Mesh = { file = "racers/halo.glb", tint = 0xffffff }` draws the named `.glb` or
  `.gltf` scene's meshes (a script's: page `render`; a `.shape.toml`: page `shapes`), cooked at load (`E0436`: unreadable;
  `E0537`: a damaged meshopt view), placed by the entity's
  and parents' `Transform`. Its pictures are PNG, JPEG or KTX2, inside it or beside it
  (`E0534`: a JPEG that cannot be read; `E0538`: a KTX2). Corner colour is `COLOR_0` times material base colour and
  base colour picture times entity and ancestor `Tint`, as in 2D. Write `Tint`;
  legacy `Mesh.tint` still multiplies it.
  Linear lighting uses metal, roughness, normal, occlusion and glow pictures and factors;
  occlusion may share the metal/roughness picture or have its own. Normals follow
  an uneven scale, also under joints. An odd number of scales below 0 draws the thing's
  mirror image (`sz = -1`), lit as one. All pictures use the
  base colour picture's `KHR_texture_transform`. Masked materials omit pixels below
  their cutoff; blended ones use alpha, drawn after opaque things, farthest position
  first. A thing's faces are unsorted; intersecting see-through things draw in
  position order, not intersection order. All faces draw; double-sided materials
  light backs like fronts. Under a `Sky`, metal reflects only its zenith,
  horizon and ground, in the metal's colour, blurred by roughness: no sun or surroundings,
  no reflection without Sky. Unread, each said by `frost check` (W0460) with what it
  looks like: a third uv set, second colours, lines, other extensions.
  `frost run --shot F.png --beside REF.png` writes the frame beside a reference picture.
  `Mesh.far` is the draw distance from the eye in metres (0: the project's `[lods] far`):
  a brazier's fire can outlive nearby crates. The thing, its shadow and what it holds
  fade out there in a quarter of a second; the world is unchanged.
  Override the model's look by setting `Mesh.roughness` and `Mesh.metallic` (0 to 1;
  below 0, the default, uses the model's) and `Mesh.blend` (`"blend"`, `"add"`,
  `"premultiplied"`, `"opaque"` or `""`: see See-through meshes, page `render`), like any value. `Mesh.u` and `Mesh.v`
  are added to each corner's uv before its pictures are read: one model shows any cell of
  a face sheet, `set(e, "Mesh", "u", 0.5)` (C#: `World.Set`) moves it to the next, and things
  in different cells still draw together. `Opacity` fades 3D as in 2D
  (see Opacity). Exports carry and draw cooked models (`NAME.vmsh`).
  `Tints = { list = "wax_seal = 0xff3020, #2 = 0x2050ff" }` beside `Mesh` multiplies
  named material parts by colours over `tint` and `Tint`, leaving others unchanged.
  Name materials as in the file (bare or double-quoted), or by zero-based `#` index.
  Colours are `0xRRGGBB`; use `Opacity` for alpha. Invalid tints or unknown materials raise
  `E0483`. Update with `set(e, "Tints", "list", "...")` (C#: `World.Set`). Differently
  tinted things still draw together.
  Model pictures over 2048 on a side are halved until they fit on the web (`W0455` names
  them): the same checksums, other pictures. `frost test` compares shots natively alone.
- **See-through meshes.** Blended model materials or `Mesh.blend` make a mesh see-through.
  Coverage is the alpha its material's `fragment` returns (see Materials). `color.a`
  holds corner-colour alpha times picture alpha: return it unchanged, or vary it for
  angle-dependent glass. Opaque meshes ignore this alpha.
  `Mesh.blend` says how (the table under this). Into a 16-bit float target shown through
  `aces`, added light adds up above white before the tone curve, in a browser too (WebGPU
  and WebGL 2, which blends into such a target wherever it can draw into one).
  A see-through thing is tested against depth and writes none: what is whole and
  nearer hides it, and two that cross are each seen through the other.
  `Mesh.depth = "write"` has it write depth as a whole thing does. One blended over what
  is behind it is drawn far side first, then near side (by which way its faces wind), so
  a closed one is not seen inside out. A thing faded by `Opacity` alone writes depth.

  | `Mesh.blend` | The thing is |
  | --- | --- |
  | `""` | as its model's material says |
  | `"opaque"` | whole |
  | `"blend"` | over what is behind it by its alpha |
  | `"premultiplied"` | the same, its colour taken as already times its alpha (alpha 0 adds) |
  | `"add"` | added, as a 2D thing's `Blend` adds: its light times its alpha, and what is behind it stays whole (a beam, a flame). It fades into haze, casts no shadow and leaves no ambient occlusion |
- **Meshes a script builds.** `mesh.make(name, parts)` keeps a mesh in the world as
  `name`, which a `Mesh.file` names in place of a model file (any name not ending in
  `.glb` or `.gltf` that is no shape). It is game state: a snapshot, a seek, a rollback and the
  checksum hold it as they hold `state`. Build it in
  `on_scene` or a step. Drawn white and rough, by its corners'
  colours, `Tint` and `Mesh.material` (its `uv` is the mesh's uvs), lit on both sides;
  normals left out are made from its triangles, smooth where corners are shared.
  `mesh.rewrite` writes new places into its buffers on the device: a rope or a ribbon
  rewritten every step makes no new buffer. `Collider = { shape = "mesh" }` or `"hull"`
  beside it collides with it as with a model's (page `physics`), made again when it is
  written. At most 65,536 corners and 131,072 triangles a mesh, 256 meshes; a `Mesh`
  naming one no script built is E0438. C#: `Mesh.Make` and `Mesh.Rewrite`, corners
  counted from 0, done when the step returns.
- **Shapes.** `Mesh = { file = "box" }` draws a built-in `"box"`, `"sphere"`, `"plane"`,
  `"capsule"` or `"cylinder"`. Each is centred, one metre across, sized by its thing's scale
  like a `Collider` of 1: a box is 1 each way; a plane lies flat facing up; spheres and
  upright cylinders are 1 high; capsules are 2 high, matching
  `Collider = { shape = "capsule", w = 1, h = 2 }`. White and rough, coloured by `tint`.
  They need no file: every player makes them.
  `assets.cooked {path = "box"}` reads their parts.
- `Emission = { color = 0xffffff, strength = 0 }` beside `Mesh` adds linear colour times
  strength, independent of lighting, plus every ancestor's emission (`Parent`). Flash all
  parts from the root: `set(e, "Emission", "strength", 2)`, then back to 0.
  Above 1, colour saturates. A blooming `[render]` graph (`bright`, default threshold 0.6,
  then `blur` and `add`) spreads a halo. Default 0 adds nothing; 2D ignores `Emission`.
  As with `Opacity`, declare `Emission = {}` in the scene or when spawning.
- **Outlines.** `Outline = { color = 0x000000, width = 2 }` beside `Mesh`, or on a thing it
  is under (the nearest wins), draws a line round it in `color`, `width` units of the
  frame wide (`[window] size`: a pixel at the frame's own size) however near, so the same
  share of a picture of any size, on any screen and at any `[render] scale`: its back
  faces drawn again, pushed out along normals the cook
  smooths (a script's mesh too), so hard edges keep the line whole and even, and a part
  before another is lined there too. The line runs along where a thing meets the floor;
  what stands before it hides it. Poses, instances and a material's `vertex` move it; haze
  and fog fade it. See-through, faded, masked parts and grounds have none. Change it as
  any value: `set(e, "Outline", "width", 0)` hides it. A game whose scenes or scripts name
  `Outline` also draws how far ahead every surface is (shared with `ao`): 0.2 ms of the card's
  time a frame for eight outlined things and a walker (960 by 540, M4 Max). A game with none pays nothing.
- **The lens.** `Camera = { focus = 3, blur = 0.01 }` in 3D keeps what is `focus` metres ahead
  sharp and spreads what is nearer or farther into discs. `blur` is how wide the disc of
  something very far is, as a share of the picture's height, so a picture of any size looks
  the same: 0.01 behind a face, 0.03 for a toy town, held to 0.06. What is half as far as the
  focus is as blurred as the very far, what is nearer more.
  `focus_on = "hero"` focuses on the thing of that name, where it is drawn, and `focus` is not
  read: `set(camera, "Camera", "focus_on", "door")` changes the subject in one frame, writing
  `focus` over many steps pulls it. With `blur = 0` (the default), or nothing in focus
  (`W0468`), all is sharp. Hair and whiskers in focus keep their edge. See-through things and
  specks are as blurred as what is behind them. It runs before `taa` and a game's own passes;
  the editor's eye and a film's own cameras have none. 0.4 ms of the card's time at 1920x1080
  (M4 Max), and the distances (shared with `ao`, `taa` and `Outline`). A game whose scenes and
  scripts give no `blur` pays nothing.
- `Camera = { zoom = 1, fov = 60, near = 0.1, far = 0, focus = 0, focus_on = "", blur = 0 }` is
  the eye: it looks along its turn's -z, `fov` degrees from the frame's bottom to its top, from
  `near` to `far` (0: no far end). `focus` and `blur`: its lens (page `render`).
  The lowest entity with a Camera and a Transform sees; one `For` the player shown, first.
- `ViewModel = { fov = 55 }` on a held rig's root: drawn over the world at its own `fov`,
  never cut by walls; casts no shadow; no fog or AO. One to a player: with several, each
  has the `For` of its own (`E0449`).
- `Light = { kind = "point", color = 0xffffff, energy = 1, range = 10, inner = 20, outer = 30, fog = 0 }`:
  `"ambient"` everywhere, `"sun"` along local -z, `"point"` from its place fading to
  nothing at `range`, `"spot"` likewise in a cone along local -z: whole within `inner`
  degrees, fading to nothing at `outer`. Each frame lights the points/spots that give
  the view the most light, up to 144 (`[render] lights`; brightness, nearness to the eye
  for the range); off ones and ones reaching nothing in view take no place; ties go to
  the lower entity; the 16 strongest alone cast shadows. With more, the last fade out.
  `fog = 1` has a point or spot light the fog round it (`Sky.fog`, or `Fog`): a glow round
  a street lamp, a beam under a spot. 1 is what fog that thick sends on; 2 or 3 suits a thin
  mist. It ends at the surface seen and at no other wall: keep an indoor lamp's `range` to its
  room. No cookie is in it. `frame.at` says each lamp's share (`fog_light`), `W0467` a lamp
  with no fog. 40 such spots in view take 0.5 ms, 40 points 0.9 (1920x1080, M4 Max).
  A sun with `shadows = true` first draws a 2048² map of the ball `range` units round
  the point `range` ahead of the Camera, soft over one map pixel at shadow edges.
  `cascades = 2` to `4` (default 1: the one map) splits the same `2 × range` ahead (no further than the Camera's `far`)
  into that many 1024² maps, each reaching three times as far as the one before, steady
  as the Camera moves and turns, so edges do not crawl. A point reads the nearest cascade
  holding it and fades into the next over its outer tenth, and past the last into no
  shadow. An eye with no perspective keeps the one map. A shadowing spot uses a 1024²
  perspective map of its cone to `range`, equally soft. Among the lights drawn,
  the lowest entity spot requesting shadows with `0 < outer < 90` wins.
  Its near plane is range/100; closer casters are clipped.
  Other drawn points and spots with `shadows = true` share one 2048² atlas, the same on
  every device: a point six 512² faces, a spot 1024², two points and a spot at most;
  those giving the view most light first, the rest unshadowed, each fading as it nears
  the best left out. A map is drawn again only where its light or a caster moved.
  `Mesh.cast = false` leaves a thing out of every shadow map (the sun's, a spot's, the
  atlas): drawn, lit and shaded as before, and it still takes shadows (a vault over a road).
  Off by default: no extra pass. A `Sky` controls its sun's shadows.
  The winning spot's `cookie = "art/mask.png"` projects a PNG across its cone (top at
  local +y), multiplying linear RGB and alpha with the picture filter. `""` (default)
  skips sampling; other lights ignore cookies. `frame.at` names the cookie unread.
  A point/spot with `night = true` shines as the Sky's sun goes down: none while a little
  up, all just under the horizon, smoothly. Its `energy` stays as written; only the
  picture follows time. Without Sky it always shines.
- `Sky = { time = 12, turn = 0, shadows = false, reach = 30, haze = 0, haze_far = 0 }`:
  `time` is hours modulo 24 (scripts may add forever), determining sun direction, colour
  and strength, sky colours and ambient light (added to any `"ambient"` Light), without
  a picture. The sun rises along +x at 6, stands 50 degrees up towards -z at 12 and sets
  along -x at 18. `turn` rotates that path about +y in degrees. At night a dim blue moon
  shines from the opposite side. Sky replaces a `"sun"` Light and its shadows.
  `shadows = true` casts its sun/moon's shadows as that light does, `reach` replacing
  `range` and `cascades` (default 1) as the light's: the same maps, moving with time.
  With `haze_far > haze`, meshes and ground fade smoothly into the current horizon
  colour from `haze` units from the eye to fully at `haze_far`. Below the horizon the
  sky becomes horizon colour too, melting the world's edge into it.
  `fog = 0.01, fog_height = 30` adds ground fog to either sky: `fog` thick per unit at
  y = 0, thinning by e each `fog_height` units up, met only past `haze` from the eye, so
  low ground and far valleys fill with the horizon's colour (the physical sky's air) while
  heights and what is near stay clear. Default `fog = 0`: none.
  A `draw = "sky"` pass draws horizon, zenith, ground and sun disc over its whole target,
  before meshes. Games whose scripts alone make Sky, or with their own `[render]`,
  name that pass: `{ name = "sky", draw = "sky" }`. A scene's Sky with explicit passes
  but no sky pass is `W0458` (check and load): lit, unseen.
  The lowest entity's Sky wins. A script moves it: `set(find("sky"), "Sky", "time", 18)`.
  **Physical sky (base tier, all backends):** opt in with
  `Sky = { model = "physical", look = "desert", time = 17.75 }`.
  A nonempty `look` or `picture` opts in too; with all three empty the sky is the plain one.
  Presets are `clear` (default), `desert`,
  `alpine`, `overcast`, `storm`; e.g. `Sky = { look = "alpine", time = 9 }`.
  The atmosphere, twilight, sun, phased moon, stars and two cloud sheets are worked out by
  portable CPU maths. `frame.at` names sky light,
  moonlight, cloud transmission and aerial perspective. Low cumulus is a 600-metre slab
  for ground views (not for flying through); cirrus a thin sheet; the ground is shaded by
  the cloud above it. Wind and twinkle follow the saved step. The sun stays HDR for bloom.

  More fields (each with `model = "physical"` or a `look`):

  | Field | Meaning and one-line example |
  | --- | --- |
  | `turbidity` | Aerosol multiplier, 1..10; `turbidity = 5` for dust. |
  | `albedo` | Ground reflectance, 0..0.95; `albedo = 0.4` for pale sand. What lights things from below under an overcast sky. |
  | `tint` | sRGB tint of atmosphere/clouds; `tint = 0xffd8bb`. Default white. |
  | `altitude` | Ground elevation in metres, added to camera y; `altitude = 2000`. Default 0; view altitude clamped 1..50000. |
  | `cloud_coverage` | Low-sheet coverage, 0..2; `cloud_coverage = 0.6`. Over 1 it closes the sun too: at `2` (`overcast`, `storm`) no sun, moon, star or shadow is left and the sky is grey, brightest overhead. With a `picture` it does nothing up to 1 (`W0458`); over 1 it closes sun, moon and shadows and leaves the picture and its light. |
  | `cloud_density` | Low-sheet optical thickness, 0..4; `cloud_density = 1.4`. How dark an overcast day is: `0.5` pale (`overcast`), `1.5` heavy (`storm`). |
  | `cloud_height` | Low sheet above world y=0, metres, 100..20000; `cloud_height = 1800` (default). |
  | `clouds` | Form of the low sheet; `clouds = "soft"`: rims that thin out, bodies lit by the sun with depth, seen from the side too. Default `""`: the slab. |
  | `land_shadow` | `true`: the world's grounds shade the land and all that stands on it past `reach`, softly, as a mountain does its valley at evening; `Sky = { look = "clear", time = 17, shadows = true, land_shadow = true }`. All of them together, each unturned one. Default `false`. |
  | `cirrus_coverage` | High-sheet coverage, 0..1; `cirrus_coverage = 0.3`. |
  | `cirrus_density` | High-sheet optical thickness, 0..4; `cirrus_density = 0.3` (default). |
  | `cirrus_height` | High sheet above world y=0, metres, 100..20000; `cirrus_height = 8000` (default). |
  | `wind_x` | Cloud drift in metres/second along x; `wind_x = 8` (default). |
  | `wind_z` | Cloud drift in metres/second along z; `wind_z = -2` (default +2). |
  | `seed` | Integer stellar/noise seed; `seed = 1` (default). |
  | `moon_phase` | Orbit fraction, 0 new, .25/.75 quarter, .5 full; `moon_phase = 0.5` (default). |
  | `night_light` | How bright the night is: moonlight and the night sky's glow, and the light they give things, 0..4; `night_light = 0.3` lets lamps carry a night scene. Default 1. |
  | `air` | How many times the air before a thing; `air = 8`: a 4 km world's far range fades into the sky's own colour, warmer toward the sun, as a 32 km view does. Default 1. |
  | `picture` | Equirectangular LDR PNG, +x at its middle, y up; `picture = "art/sky.png"`. `turn` rotates it. The sky's light and reflections come from it; clouds and stars are not drawn. The sun still shines at its `time`: `cloud_coverage = 2` closes it, for a painted overcast. Size: `[render.sky]`. |

  `turbidity`, `albedo`, both coverages and `cloud_density` default to -1 (preset);
  nonnegative overrides clamp to the ranges above. Clear defaults: 2, .2, .35, .25, 1
  respectively. Shadows follow the sun (moonlight casts none). RGB aerial transmission
  replaces flat haze before sRGB encoding. `haze_far`: sampled distance (default 100000 metres); `haze`:
  un-fogged distance before it.
  Sun moves over 0.3 degrees, 20-metre altitude-band crossings or atmosphere edits rebuild
  in slices (`sky.slice`), one a step, fading over 30 steps. Captures settle exactly.

- `Fog = { color = 0x000000, density = 0 }`: without Sky, the lowest entity's Fog fades
  lit meshes and ground towards its sRGB colour by `1 - exp(-(density * distance)^2)`,
  distance from the eye in world units. 0 is none; try `0.058`. A Sky's own `fog` stands
  in its place. The background stays as it is: set it to the fog's colour if wanted. Lamps
  light it with `Light.fog`.
- `Ground = { file = "art/hill.ground.toml", color = 0x7c8a5c }` is a height field, drawn
  lit in one colour where its thing's Transform puts its middle (its turn and scale are not
  read). The file is a few lines of TOML: `heights = "hill.png"` (a grey PNG beside it,
  16 bits a sample or 8, square, its side from 4 to 4096 samples, row 0 at -z),
  `size = [64, 64]` (metres across x and z), `low = 0` and `high = 4` (the heights of
  black and white). The cook makes it into metres once (`frost export` ships it cooked,
  `NAME.vgrd`); each cell is two triangles split from its corner nearest -x and -z. It is
  drawn in tiles of 64 by 64 cells, each only when its box is in the view (one draw a
  tile, which `render.passes` counts; the sun's shadow pass draws those the sun sees), with
  every corner, every second or every fourth: the fewest that move its surface less than
  half a pixel from where the eye sees it (a coarser tile hangs a skirt a metre down its
  edges, so no crack shows beside a finer one; `[lods] ground` says how many pixels). In a
  world of 64 tiles or more those wholly behind its hills are left out of the picture, and
  still cast their shadows. A ground of more than 1024 samples a side
  (4 km of land a metre a sample is one file of 4081) is kept in wider squares too, 2 by 2
  tiles, 4 by 4 and so on, each one draw of 16 by 16 cells chosen by the same half pixel,
  so land far off costs a few draws; `ground.at` and the physics read every sample
  whatever is drawn. Each corner keeps its normal in two 16-bit
  numbers and its place is worked out on the device, so a ground's picture may differ by
  one level in up to about one pixel in a thousand from the same ground drawn as one mesh.
  The
  protocol's `ground.at {x, z}` says the height and the slope there. `E0490`: a ground the
  cook cannot read. `W0459` (`frost check`, `frost export web`): a ground over 512 samples a side, said
  with what its tiles hold on the device with every level: about 12 MB of buffers at 1024
  (one mesh of it would hold 80 MB) and 190 MB at 4096, which a phone or a browser may need for the rest of
  the game. A `Collider = { shape = "ground" }` beside it makes the 3D physics
  collide with it (Jolt's height field, each height kept to 8 bits within its 2 by 2
  block, so it is off what `ground.at` says by at most a 510th of how much the block's
  heights differ).
  `layers = [{ image = "grass.png", tile = 4 }, { image = "rock.png", tile = 6, slope =
  [25, 38] }, { image = "snow.png", tile = 8, height = [15, 17] }]` (at most 16) draws it in
  pictures, each repeating every `tile` metres over x and z, in place of its `color`: the
  first everywhere, each later one over those before it from none at its first number to
  all at its second (smoothly), by the slope in degrees (of the drawn surface, its normal
  mixed across each triangle) or by the height in the world. Its pictures are cooked into
  the ground with every level. `ground.at` says each layer's weight there by the same rule.
  A ground is painted when it has more than 4 layers or any of these: a layer's `mask =
  "path.png"` (a grey PNG of the heights' size: how much it covers there, in place of a
  slope or height), `normal = "rock_n.png"` (tangent space, green up) and `surface =
  "rock_s.png"` (occlusion, roughness and height in red, green and blue), each picture
  of every layer one size, and `triplanar = true` (read from three sides, for a cliff);
  the file's `blend = 0.2` (how deep the pictures' heights blend the layers' edges, 0 to
  1), `variation = 0.3` (how much the colour varies over tens of metres, against
  tiling) and `wide = 8` (2 to 64: from afar each layer's pictures are read that many
  times as wide, mixed in from where a pixel holds more than one of a picture's own to
  where it holds `wide`, and from there again, four times over, so a far hillside is not
  one tile over and over; a layer read twice where two widths mix) and `tints = [[0.6,
  0.85, 0.6], [1.5, 1.3, 0.8]]` (its colour times the first to the second, red, green and
  blue each from 0 to 2.55, in patches tens of metres across: a meadow from deep green to
  yellow green, its `Grass` with it; a layer with `tinted = false` keeps its own colour). Its weights are worked out once, as it cooks, its `height` rules by its own
  heights as if it stood at 0 (placed higher or lower, it keeps them); each point is
  drawn in its four strongest layers, a tile to 204.7 metres. Several painted grounds in a
  frame are each drawn in their own layers, in a flat mirror (`[render] mirror`) too.
- `Scatter = { file = "art/meadow.scatter.toml" }` draws rocks, bushes, trees and flowers
  over a ground as data, not as things: no place is a thing of the world, none moves a
  checksum, none is a collider. The file names its ground (`ground = "hills.ground.toml"`,
  beside it, placed in the thing's frame: give it the Ground's Transform), a `seed` and a
  `cell` (metres, 16), and `kinds = [{ model = "Rock_3.glb", density = 2, slope = [0, 40],
  sink = 0.2, tilt = 1, scale = [0.6, 1.4], far = [90, 110] }, ...]`. The cook places each
  kind cell by cell, `density` places a hundred square metres, and keeps one only where
  the ground's slope is within `slope` (degrees), its height within `height` (metres) and
  the summed weight of its `layers` (the ground's layers named by their pictures,
  `layers = ["grass.png"]`) is at least `least` (0.5; thinned toward it); it turns it
  about up by `turn` (degrees, `[0, 360]`), sizes it by `scale` and its height by `tall`
  (ranges), leans it toward the ground's normal by `tilt` (0 to 1), sinks it `sink` metres
  times its size, multiplies its colours by `tint` (0xRRGGBB) and lets a `Wind` sway it by
  `sway` (0 none, to 4: a flower 1, a tree 0.2). With `drift = 20` a kind stands only in
  drifts some 20 metres across (1 to 1000; patches of its own, thinned toward their edges),
  and where it stands it is where it was without. Every number comes from a seeded hash and
  + - * / alone, so a file is the same places on every machine (`frost export` ships it
  cooked, `NAME.vsct`). A kind may be placed by hand or by a tool instead:
  `{ model = "Pine.glb", places = "pines.places", far = [300, 340] }` reads its places from
  that text file beside the scatter, a line a place in the thing's frame, numbers with
  spaces between: `x y z`, then its turn `x y z w` (none: upright), then its size, one
  number or along `x y z` (none: 1); `#` starts a comment. Such a kind has no `density` or
  rules (only `far`, `cast`, `tint`, `sway`, `material`, `p`, `impostor`, `depth`), any order of lines draws, and a
  scatter whose kinds all have `places` needs no `ground`. `material = "leaves"` draws a kind
  with that material of `[render.materials]`, as `Mesh.material` draws a thing, and
  `p = [a, b, c, d]` are its own four numbers (`thing`). Each kind is drawn out to `far = [start, end]`
  metres from the eye, thinning out place by place over the band (none: always), into
  shadows unless `cast = false`, a see-through model's parts writing no depth unless the kind
  says `depth = "write"` (as `Mesh.depth`: water, for `taa` to steady); one instanced run a mesh, culled against the view on the
  device. A kind's model with levels beside it (`Pine.lod1.glb`, `Pine.lod2.glb`) is drawn
  at the level each place's size in the picture asks for, by `[lods] sizes` and `band` as a
  thing with a `Mesh` is: from one to the next in a quarter of a second, so nothing pops.
  A place too small in the picture for its model is its far picture (Far pictures, below);
  `impostor = 0.03` says under what part of the picture's height for this kind, whatever its
  model's triangles, and `impostor = 0` has none. A kind drawn so shrinks into the ground
  over its `far` band in place of that; with no `far` it goes on to the horizon.
  Places
  are gone through a `cell` at a time: a cell out of the picture, past its kind's `far` and
  in no shadow's view costs one test, so a land of 135,000 places costs what the picture
  holds (a flat mirror shows the places the picture or a shadow holds). `E0590`: a scatter
  the cook cannot place.
- Ground cover, too dense to keep a place of, is a scatter's kinds with `grown = true`: `{ model =
  "turf.glb", grown = true, density = 620, far = [18, 30], by = "sown.png", thin = 0.4, blend = 0.5,
  sway = 0.6 }`. The graphics card grows such a kind round the eye as it goes, by the same keys
  (`density`, `layers`, `least`, `slope`, `height`, `drift`, `scale`, `tall`, `turn`, `tilt`, `sink`,
  `tint`, `sway`, `material`, `p`, levels beside its model), casting no shadow unless `cast = true`,
  out to `far` (`[30, 40]`; it must end). `near = [22, 40]` fades it in from there, so a clump of
  wide blades takes over where a fine tuft ends: overlap one's `near` with the other's `far`. `by`
  is a grey picture over the whole ground, its first row at -z: as thick as it is white, none
  outside `band = [least, most]` (0 to 1); a placed kind takes `by` too. `thin` (0.6) is how tall
  it is where it stands thinnest, `blend` (0 to 1) how much of the ground's own colour and slope it
  takes, more with distance: 0 for a flower, 0.8 for far grass that must not end in a line. The
  file's `budget = 1000000` is the most triangles its kinds are together all round the eye where
  they are thickest (a view holds about a third): past it all thin alike, the rest wider
  (`cover_kept_percent` of `frost bench --draw` says how many are left). A phone sees 0.6 as far, a
  quarter of the budget. Up to 15 kinds. A model of 10 to 60 triangles is right, with levels of
  fewer beside it (`turf.lod1.glb`): a tuft is small, so write `[lods] sizes = [0.06, 0.025]`, and
  smooth its blades (`taa` or `msaa = 4`). The scene has the `Ground` the scatter names. Nothing is
  placed at load and none is a thing.
  Past where they end a painted ground of up to 12 layers is of its cover's own colour, as thick as
  `by` and the rules say and in grains, so a drift of poppies is red on a far hill: a kind with a
  `near` stands there for the others and adds none.
  A picture of density from another tool has no scale of its own: it covers the ground's `size`
  whatever its pixels, so give `size` the metres it was painted over (its units a hundredth where they
  are centimetres; one of a larger land is cut to the ground's part) and turn it so its first row is
  at -z. One plant a square metre is `density = 100`; a density given for 1,000 by 1,000 centimetres
  is the same number here.
- **Far pictures** need no art and no key: the cook draws a model from 64 sides into two
  pictures (`NAME.vfar`), and where it is under 0.05 of the picture's height it is drawn as
  one square with them, lit by the sun, the sky and the lamps as the model is, in its fog, in
  the sun's shadows and its own shade; it casts from a flat card turned to the sun. A model
  has them that has over 4,096 triangles and either a `Scatter` strews it or the scenes begin
  with 8 things or more of it, or that has over 512 and, at its last level, a million in all
  its places. `[lods] impostor = 0.05` sets the size for every model (0: none has any), a
  scatter's kind its own, whatever its model's triangles. The model and its picture change
  places pixel by strewn pixel, so nothing pops: a thing's in a quarter of a second, a scatter's
  within `[lods] band` of that size while the eye moves, and whole once it rests. Far places
  of a scatter are drawn a block at a time and cost the processor nothing a place. A far one
  does not sway and casts no shadow from a lamp. A thing is itself however far where its parts
  are tinted apart, see-through or outlined. A model no pictures can be made of is `W0471` and
  drawn as it is. A model's take 2.8 MB on the card, 0.5 to 0.7 MB in an export and a second
  or two of cooking.
- **Far pictures and materials.** A material's `fragment` and `light` run on the square with
  what they read on the model: `world` (its surface, about), `origin`, `thing`, `p`, `clock()`,
  `uv2.y`, the normals, and as `color` and `corner_color` the model's own colour there with its
  pictures in it. What a square has not is the part's own pictures, `uv`, `uv2.x`, a colour's
  alpha (the model's mean stands for it) and the slope of `world` (`dpdx`). A model drawn with
  a material that reads one, or has a `vertex`, is drawn as itself however far, and so is one
  that glows or is see-through in part or has bones: far pictures never change a game's
  picture for the worse unasked. A scatter's kind that says `impostor` has them all the same
  and `frost check` says what it loses (`W0466`). Its pictures are of the model as its file
  paints it, and `base_picture` is white there: `textureSample(base_picture, paint_sampler,
  uv) * corner_color` comes out right, and one that samples it elsewhere, or not on every
  part, has the file's colours far off and its own near by.
- `Grass = { layers = "0", density = 60, tall = 0.45, far = 40 }` beside a painted `Ground`
  grows blades on it near the eye, drawn and not things: none moves a checksum, none is a
  collider, none casts a shadow. `layers` are the ground's layers it grows on, by their
  places in the ground file (`"0 1"`; none: the first), as thick as they weigh there
  (none on the path a mask paints); `density` blades a square metre where they weigh all,
  `tall` metres high, coloured as the first layer's picture times `color` (0xRRGGBB).
  Fewer and wider with distance, gone by `far` metres; `budget` (300,000) is the most
  blades it may draw, and makes `far` shorter where needed. A phone draws a blade as one
  triangle, 0.6 as far and a quarter of the budget. One instanced draw a 4-metre patch.
  Things on one ground file grow the first one's `density` and `tall`.
- `Flowers = { colors = "0xd8362a 0xf4f1e4 0xf0c62e 0x6f86e8", shares = "3 4 4 1", talls =
  "0.75 0.6 0.55 0.7", drifts = "9 14 14 0", density = 12, size = 0.09 }` beside a `Grass`
  grows flowers among its blades: up to 8 kinds, each a colour of `colors`, its share of
  the flowers (`shares`; none: equal), its height in metres (`talls`; none: 1.3 times the
  grass's, at most 2) and how many metres across its drifts are (`drifts`; 0: that kind
  everywhere; none: the one before's, 12 for the first). A kind grows only inside its own
  drifts, thick there and none between, `density` flowers a square metre where every
  kind's drift is thickest (at most 4,096 a 4-metre patch). A flower is a stem and a head
  `size` metres across: petals cut out of two crossed squares (4 to 8 by its kind) with a
  warm eye, open to the sky and the sun, lit as the blades, swaying with the `Wind`; fewer
  and larger with distance as blades are, a fleck of its colour from afar. In the grass's
  one draw: none is a thing, none moves a checksum. Things on one ground file grow the
  first one's flowers.
- `Blades = { soft = 0.7, through = 0.5 }` beside a `Grass` lights its blades softly:
  `soft` (0 to 1) brings them nearer one brightness with lighter, yellower tips, keeps a
  far field as covered as a near one (blades widen as fast as they thin out) and shortens
  them over the last of `far`, so the field's far edge sinks into the ground and is no
  line; `through` (0 to 1) is how much of the sun comes through a blade seen against it.
  Without it blades are lit as they always were.
- `Wind = { turn = 60, strength = 3, gusts = 0.5 }` (the lowest thing's) blows the way a
  thing turned `turn` degrees about up faces (0: toward -z), `strength` metres a second,
  its gusts (`gusts`, 0 steady to 1, none to twice as strong) rolling along it: grass
  bends with it, a scatter's kinds lean with it by their `sway`, shadows too, and specks
  are carried as far as it blew where they are over their age. Drawing alone, one formula
  on the CPU and the device (`frost_core::Wind`): no checksum moves. Clouds keep the
  Sky's `wind_x` and `wind_z`.
- `Fur = { length = 0.02, comb = "art/cat.comb.png", wet = 0.0 }` beside a `Mesh` grows
  hair on its model, thousands of fine strands rooted on its skin, bent by its joints as a
  `Pose` plays, blown by the `Wind`, coloured by the model's own picture under each root.
  `length` is the longest hair (metres); `density` (1) how many of a coat's tufts, `thick`
  (1) how thick a hair, `lie` (0.6) how flat (0 stands, 1 lies), `curl` (0.1) and `clump`
  (0.4) how much it winds and gathers in locks. `wet` (0 to 1) lays it flat in dark, shining
  points, clear drops at the tips of a few long hairs round its edge, and darkens the skin
  too: a script writes it as rain falls (`set(cat, "Fur", "wet", 0.6)`).
  With no `comb` hair lies away from the nose (the farthest corner toward +z) and a little
  down, its length times the corner colour's alpha (a `.shape.toml` part's `fur`, 0 to 1).
  A `comb` picture says it over the model's uv: red and green the way along u and up v (128
  none), blue how long (of `length`), alpha how thick, 0 none (eyes, a nose): 256 to 512 pixels
  across hold all a coat reads of one, a sixteenth of the memory of 2048. It grows then
  only on parts painted with a picture, and shortens by itself toward bare skin. Lit as a
  mesh is, and by light from behind; its body casts the shadow, and a flat mirror shows the
  body. A coat is grown over some frames as it is first seen; an export grows those its
  recorded run (`replay`) shows ahead, so have every furred thing in it. Fewer, wider tufts as it is smaller on the screen, none where hair is under two
  pixels. Drawing alone: no checksum moves. 3D games only. What reads how far ahead a pixel
  is (`ao`, `taa`) sees a coat whose hair is over 50 pixels long (10 with `blur`), else its
  body; where two animals' hair overlaps it sees the one drawn last, which may be the farther.
  Fur is seen through glass, plastic or water as it is beside it: a see-through thing round a
  coat (a visor, a bubble) is drawn in two pieces, behind the hair and before it. It is cut
  for one coat, the largest in the picture; a `Scatter`'s places and what writes depth are not cut.
  With no graphics card: where each hair stands at a step (`frame.in` with `hairs: true`), and how
  many tufts each thing draws, which is what a coat costs by (`profile.summary`'s `fur`).
- `Swing = { joints = "ear.l, ear.r, tail", stiff = 3 }` beside a skinned `Mesh` lets what
  hangs from those joints swing by itself: hair, ears, a tail, a cape, a gown. It lags behind
  the clips' pose, swings past and settles, blows in the `Wind`, and never enters what `hold`
  names nor the ground. Drawing alone: no checksum, `bone` or `Parent.joint` has it. Another
  on the same model stands on a thing of its own, with `of`. 3D games only.
- Fur, and hair, ears, tails and capes that swing: the page `hair`.
- The 2D layers are drawn over the meshes as in a 2D game: seen from the Camera's `x`
  and `y` with its `zoom`; a `Screen` thing stays where the frame puts it. `zoom` never
  touches the meshes: move the Camera or change `fov`.
- **Materials.** `Mesh = { ..., material = "road" }` draws with a material that
  `[render.materials]` declares: `road = { vertex = "road.wgsl", fragment = "sea.wgsl" }`,
  any of `vertex`, `fragment` and `light`, each file one WGSL function. `fn vertex(world: vec3<f32>, p:
  array<vec4<f32>, 2>) -> vec3<f32>` moves a point already placed in the world; `fn
  fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p:
  array<vec4<f32>, 2>) -> vec4<f32>` is a surface's colour before it is lit. `p` is
  `Material = { of = "road", p0..p7 }` on one thing, which a script writes (`p8..p15`:
  `more()`); a Mesh's own `p0..p3` are `thing` (a `vec4<f32>`). `clock()` is the step's
  seconds, so a replay draws the same. A click finds a thing where it is, not where a
  material draws it. At most 8. `E0437`: an undeclared material, or two things giving
  one its numbers. `W0470`: one asks for what WebGL2 has not (`countOneBits`, `textureGather`, `ldexp`); what a
  browser refuses is drawn plain, or left out if an effect, and named on the page's console.
- **A material on a part.** `leaves = { light = "leaves.wgsl", on = ["Leaf"] }` draws every
  part whose own material has that name in its model's file (`frost cook MODEL.glb` lists
  them), of a `Mesh` or a `Scatter`, wherever that names no `material`: the stone stays stone.
  One material a name; `W0472`: no model has it. A model whose parts differ so
  has no far pictures unless its kind asks.
- **A material's own pictures.** `pictures = ["art/water.png"]` (at most 2) gives it
  `picture_0`, `picture_1` and a repeating `picture_sampler`; read them at the top of
  `fragment` or `light`. `uv2`: a model's `TEXCOORD_1`, else its first uvs.
- **What a material reads and writes.** Beside `thing`, `uv2` and `clock()`: `origin`, where
  the drawn thing stands, and `chance(at)`, four numbers from 0 to 1 that belong to a place
  (a sixteenth of a unit a cell), the same on every device: `chance(origin)` gives each tree
  its own hue, size and timing. `wind_at(world.xz, clock())` is the `Wind` there, units a
  second over x and z. In `vertex`: `corner_uv` and `corner_color` (the model's colour times
  the tint, sRGB), so a banner hangs from where `corner_uv.y` is 0, its shadow with it. In
  `fragment`: `corner_color`, `face_normal` (before the normal picture), and the part's own
  pictures at any uv, read at its top: `textureSample(base_picture, paint_sampler, at)`,
  `normal_picture` (`normal_sampler`), `surface_picture`, `glow_picture`,
  `occlusion_picture` (with a material's own 2 that is 7,
  and no slot of WebGL2's 16 is left). `fragment` may write what the
  light reads: `lit_normal` (one long), `lit_rough`, `lit_metal`. `behind(world)` is how
  far behind a see-through surface the whole one at its pixel is (a water's depth, its foam
  at the shore; 1000000 for none). `linear(c)` decodes sRGB. In `light`, `reflected(n, seen,
  towards, radiance, base, metal, rough)` is the engine's own, to add to (light through a leaf).
- **Materials that light themselves.** `toon = { light = "toon.wgsl" }` gives `fn light(n:
  vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base:
  vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32>`: what one light gives the surface, in
  place of the engine's own. It is called for the sun, for each light near and for the
  moon, so a material writes no loop. `n` is the normal, `seen` and `towards` point to the
  eye and to the light, `radiance` is the light as it arrives with nothing in its way (its
  colour, its fade with distance, a spot's cone and cookie), `reach` how much of it gets
  past what casts shadows (0 to 1; 1 where nothing does), and `base` the surface's colour
  (`fragment`'s, when it has one); all in linear light. A cel look bands the two together,
  so a cast shadow ends as the band on a ball does: `return base * radiance * mix(p[0].x,
  1.0, smoothstep(0.32, 0.38, max(dot(n, towards), 0.0) * reach));`. Cut a band with
  `smoothstep` a few hundredths wide, never `step`, which turns a card's own rounding into a
  whole band. The light that is everywhere (`ambient`, the sky's), a thing's `Emission`, haze,
  fog and an `Outline` stay the engine's; `roughness` and `metallic` are not this
  function's to read, a Mesh's own `p0..p3` are, as `thing`. What it returns is added as
  it is, below 0 too: a shadow may take away what `fragment` lit. `frame.at` names such a pixel's light function as unread and gives
  no colour it did not work out.
- Two surfaces at one depth (a pillar standing exactly on a floor, along its foot) are a tie
  that each graphics backend may break its own way, so a picture can differ there by a pixel. Sink a thing a little
  into what it stands on (a hundredth of a unit) to have one picture everywhere.
- With `[render] msaa = 4`, a pixel on a smoothed edge may be one level (of 255) off in WebGL2,
  which averages the four samples itself. Nothing else differs.
- On Apple's cards a masked part (`alphaMode` `MASK`) may differ in a few pixels from one
  drawing to the next; with `msaa = 4` it does not.
- **Masked leaves.** A masked material's picture is averaged into its smaller levels, so
  what is cut out thins with distance, and a picture beside a `.gltf` has one level alone:
  far leaves sparkle and go sparse. A glTF material with `"alphaMode": "MASK"` and
  `"extras": {"coverage": true}` has its base colour picture's levels made to keep the
  share of the picture its `alphaCutoff` lets through (each level's alpha scaled, whole
  numbers, the same on every machine; inside the model or beside it), so a far crown is
  as full as a near one. For a crown lit as one shape and not card by card, a material
  bends `lit_normal` toward the way out of its middle and lets the sun through.
- A model only a script names goes in the project's `models` (`E0438`: a Mesh names one
  not loaded; `frost check` says `E0439` of a script naming one).

### Cost

The whole world goes to the device as one batch: quads that follow each other in
drawing order and share a picture, or have none, are one draw call. The frames of one
atlas are one picture; other pictures interleaved on one layer cost a call each.

## Animation

Three components move things without a line of script per step. All are stepped after
the scripts, so what a script decides in a step is on the frame drawn after it.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Clip` | `name` | text | `""` | The clip to play, by its name under `[clips]` in the project file. Empty plays nothing |
| `Clip` | `time` | number | 0 | Seconds into the clip. Set it to 0 to start again |
| `Clip` | `speed` | number | 1 | How fast time passes: 0 holds the frame, 2 plays twice as fast. Less than 0 is 0 |
| `Clip` | `frame` | whole number | 0 | The frame showing, counted from 0 (its place in the clip's `frames`). Written by the engine: read it, do not write it |
| `Tween` | `slot` | whole number | 0 | With `generation`, the entity whose field changes. `tween()` fills both |
| `Tween` | `generation` | whole number | 0 | See `slot` |
| `Tween` | `component` | text | `""` | The component that holds the field |
| `Tween` | `field` | text | `""` | The field: a number or a whole number (which gets the nearest) |
| `Tween` | `from` | number | 0 | The value it starts from |
| `Tween` | `to` | number | 0 | The value it ends on, exactly |
| `Tween` | `time` | number | 0 | Seconds since it began |
| `Tween` | `seconds` | number | 1 | How long it takes. 0 or less is at once |
| `Tween` | `ease` | text | `"linear"` | How it gets there: see Easings |
| `Tween` | `loop` | text | `""` | `""` once, `"restart"` from the start again for ever, `"pingpong"` there and back for ever |
| `Tween` | `done` | text | `""` | The event sent, about the changed entity, when it ends. Empty sends none |
| `Reach` | `target` | text | `""` | The thing to reach, by its name (found as a clip's bone is) |
| `Reach` | `bend` | number | 1 | Which way the elbow bends: 0 or more anticlockwise, less than 0 clockwise |
| `Reach` | `weight` | number | 1 | How much of the reach is taken over the clips' pose, 0 to 1: fade it in and out |

- **Clips.** A clip is a run of frames on one picture, equal cells from left to right,
  declared once in the project file:
  `run = { image = "art/hero.png", frame = [16, 16], at = [0, 16], count = 6, fps = 12 }`.
  An entity with a `Sprite` and `Clip = { name = "run" }` shows it: the engine writes the
  sprite's `src_x`, `src_y`, `src_w`, `src_h` (and its `image`, when the clip names one)
  each step. Or it is frames of an atlas by name, and the engine writes the sprite's
  `frame`: `walk = { image = "art/hero.atlas.toml", frames = "walk_*", fps = 12 }`, where
  `frames` is a pattern (in counting order), a range (`"walk_7..0"`) or a list of them;
  one the atlas has not stops the load with `E0453`. `order = "reverse"` plays it
  backwards, `"pingpong"` there and back (each end once). A clip loops unless it says
  `loop = false`; then it stays on its last frame (the first, there and back). To change clip, set `name` and set `time` to 0; setting only `name` carries on
  from the same moment, which is how a run and a run-with-sword stay in step. A name
  that is no clip stops the step with `E1001`.
- **Bones.** A 2D skeleton is things under things: each bone a thing with a `Transform` and
  a `Rotation` under its parent (`Parent = { of = "hero" }`), and what hangs from a bone
  (a `Rect`, a `Sprite`) a thing under it, drawn where the bone puts it. A clip of `keys`
  moves bones: `sway = { keys = [{ bone = "arm", field = "Rotation.angle", at = [0, 0.5, 1],
  to = [-10, 10, -10] }] }`, each key a number field at its times, in a straight line
  between, the clip as long as its last key. `Clip = { name = "sway" }` on the skeleton's
  top thing plays it; its bone `arm` is the thing named `hero/arm` (the player's name, a
  slash, the bone's), or else `arm`, so one clip moves every skeleton with those bones. The
  pose is the bones' fields: the checksum, a snapshot and a recording hold it. A bone no
  thing is stops the load with `E1005`.
- **Reach.** `Reach = { target = "ball" }` on the end of an arm (a hand under the lower
  bone, under the upper) turns the two bones' `Rotation` each step, after the clips, so the
  hand lands on the target, or the arm points straight at it when it is out of reach. The
  bones' lengths are where their children are. `weight` mixes it with the clips' pose,
  the shorter way round. An arm missing a bone, a `Transform` or a `Rotation`, or a target
  no thing is, stops the load with `E1006`.
- **Slots.** A key's `to` may be texts: `{ bone = "hand", field = "Sprite.frame", at = [0, 1],
  to = ["open", "fist"] }` swaps the picture a part of the skeleton shows (a `Sprite`'s
  frame, or a `Skin`'s `of`). A text and a whole number hold each key until the next, with
  no line between, so keys of `Sprite.layer` (or `Order.at`) change the draw order at their
  times.
- **Faces.** A 3D face is a clip, `face.NAME`: `Pose = { clip = "face.smile" }`, or on a thing of
  its own with `Layer = { of = "hero", additive = true, weight = 0.7 }` over the body's clip and
  over other faces, faded by `Pose.fade`. A model with shapes (morph targets; the 12 that weigh most
  are drawn) has one for each (`face.jawOpen`), those its VRM file says, and where they are named as
  face capture names them (`mouthSmileLeft`): smile happy angry sad relaxed surprised aa ih ou ee oh
  blink blinkLeft blinkRight lookUp lookDown lookLeft lookRight. A rig file (`art/hero.rig.toml`)
  says or changes any, with joints too, from rest, along the model's axes: `[faces.smile]`,
  `shapes = { mouthSmileLeft = 1 }`, `bones.jaw = { turn = { x = 4 } }` (degrees),
  `bones.brow_l = { move = { y = 0.004 } }` (metres). `W0473` for a clip or a face the model has not,
  `W0475` for a scene's faces that together weigh more than 12. Two nodes whose shapes have one name
  and one weight at rest share them: they move as one. A head and eyes that look, and blink, are
  `Gaze`.
- **States.** `Acts = { name = "hero" }` beside the `Clip` lets the project's
  `[acts.hero]` choose the clip instead of a script: each state plays the clip of its name
  (or its `clip`), and goes to another when a transition's conditions hold, a field
  (`Hero.vx != 0`), an event about the entity this step (`on jump`) or its clip played to
  its end once (`done`), checked each step before the clips play. The state is in the
  world (`Acts.state`), so a recording replays it (the project page's `[acts]`).
- **Clip events.** A clip may send events as frames come up:
  `events = [{ frame = 2, name = "footstep" }]` sends `footstep` about the entity, with
  the frame as its value, each time frame 2 comes up. `end = "landed"` on a clip that
  does not loop sends `landed` once, when its last frame has had its time. Scripts read
  them with `events("footstep")` in the next step, since animation runs after scripts.
- **Tweens.** A tween changes one number of one entity from a value to another over a
  time. Start one with `tween(entity, "Transform", "x", 200, 0.5, { ease = "out_quad" })`
  (see the script API). It is an entity of its own with a `Tween`, so an entity can have
  several at once, they are in the checksum, and `despawn` on what `tween` returned
  stops one. When it ends it writes `to`, sends its `done` event if it names one, and
  is gone. A tween whose entity is gone goes too. Two tweens on one field both write,
  and the later-made one wins.
- **Easings.** `linear`, `in_quad`, `out_quad`, `in_out_quad`, `in_cubic`, `out_cubic`,
  `in_out_cubic`, `out_back` (past the end, then back) and `out_bounce`. `in` starts
  slow, `out` ends slow. Another name stops the step with `E1002`.

### Scripted joints

A 3D `Bone` overrides a model node after clip blending, or its rest without `Pose`.
Ordinary `set` writes it in Luau and C#; removing it restores clip/rest. Overrides are
world components: checksum, snapshots and replay keep them. `bone(thing, "hand")`
reads the world pose; `world.bone` reads it over the protocol. `Parent.joint` attaches
a tool using its Transform as the socket offset. Unevenly scaled turns have Parent's
usual shear limitation.

Things with overrides or joint attachments advance their model clips before scripts;
their clip events are therefore readable then. They draw the exact pose before shadows,
without crowd rounding or rest-box culling. First adding one during a step holds its
clip clock until the next step. Other clips retain their normal stage. Reads see all
writes made so far; later scripts, tweens, Spin or Follow can still move things.

## Physics

An entity with a `Transform` and a `Collider` is in the simulation. What moves it is
decided by what else it has: nothing (it never moves: ground, walls), a `Body` (the
simulation moves it), or a `Mover` (a script walks it: a character). A `TileCollider`
on a tilemap's entity makes its tiles solid, and a `Joint` joins a body to another. Each fixed step runs physics first, then the
scripts, so a script reads where the step left things and what touched in it.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Body` | `kind` | text | `"dynamic"` | `"dynamic"`: moved by gravity and by what it hits. `"kinematic"`: moves by its own `vx`, `vy` and `spin`, and nothing pushes it back (a lift, a paddle). `"static"`: never moves |
| `Body` | `vx` | number | 0 | Velocity to the right, in units a second. Read it, or write it to throw the body |
| `Body` | `vy` | number | 0 | Velocity upwards |
| `Body` | `spin` | number | 0 | How fast it turns, in degrees a second, anticlockwise |
| `Body` | `gravity` | number | 1 | How much of the project's gravity pulls on it: 0 floats, 2 falls twice as hard |
| `Body` | `damping` | number | 0 | How quickly it loses speed to nothing in particular, like air. 0 never |
| `Body` | `fixed` | true or false | false | It never turns: a crate that slides but does not tumble |
| `Body` | `bullet` | true or false | false | Checked along its whole path against bodies that move: for a shot, which could pass through a thin crate between two steps. Static colliders stop everything either way |
| `Collider` | `shape` | text | `"box"` | `"box"`, `"circle"`, `"capsule"` or `"polygon"`, centred on `Transform`. In a 3D game: `"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ground"`, `"mesh"` or `"hull"` (from its `Mesh`'s model) |
| `Collider` | `w` | number | 16 | Width in units, times the thing's scale (see Scale, below). A circle's diameter |
| `Collider` | `h` | number | 16 | Height. A capsule taller than wide stands up; wider than tall lies down. Not used by a circle |
| `Collider` | `points` | text | `""` | A polygon's corners about `Transform`, as `"x,y x,y x,y"`: 3 to 8, convex |
| `Collider` | `sensor` | true or false | false | It stops nothing and reports what is inside it |
| `Collider` | `senses` | text | `"moving"` | What a sensor reports. `"moving"`: dynamic and kinematic bodies and movers. `"all"`: static colliders and tilemaps too, so one on a floor reports the floor in its first step |
| `Collider` | `one_way` | true or false | false | A platform a `Mover` jumps up through and lands on. Other bodies meet it as solid |
| `Collider` | `layer` | whole number | 1 | Which of 16 layers it is on, as a bit: 1, 2, 4, 8 and so on up to 32768 |
| `Collider` | `mask` | whole number | 65535 | The layers it meets, as bits added together. Two colliders meet when each is on a layer the other's mask has |
| `Collider` | `friction` | number | 0.6 | 0 is ice |
| `Collider` | `bounce` | number | 0 | 1 keeps all its speed in a bounce |
| `Collider` | `density` | number | 1 | Mass for its size: a body of twice the density is twice as hard to push |
| `Collider` | `surface` | number | 0 | A belt: the speed its surface runs at, clockwise round it, so its top goes right. Bodies and movers on it are taken along |
| `TileCollider` | `solid` | text | `""` | The characters of the tilemap's `rows` that are solid |
| `TileCollider` | `one_way` | text | `""` | The characters that are one-way platforms, solid along their top |
| `TileCollider` | `layer` | whole number | 1 | As `Collider.layer`, for every tile |
| `TileCollider` | `mask` | whole number | 65535 | As `Collider.mask` |
| `TileCollider` | `friction` | number | 0.6 | As `Collider.friction` |
| `TileCollider` | `bounce` | number | 0 | As `Collider.bounce` |
| `Mover` | `vx` | number | 0 | The velocity the script wants this step. After the step: what was left of it (0 against a wall) |
| `Mover` | `vy` | number | 0 | The same upwards. The script adds its own gravity and jump |
| `Mover` | `grounded` | true or false | false | Written by the engine: it stands on something |
| `Mover` | `crushed` | true or false | false | Written by the engine every step, with or without a script: true while a kinematic body squeezes it against what does not give (a lift under a ceiling, a ram against a wall) or is inside it, false once it is free. Nothing moves it out: that is the script's. Never from dynamic bodies |
| `Mover` | `slope` | number | 50 | The steepest ground it walks on, in degrees. Steeper is a wall |
| `Mover` | `step` | number | 0 | The highest ledge it walks up, and kerb it walks down, without leaving the ground: stairs |
| `Mover` | `air` | number | 0 | Written by the engine: the seconds since it last stood. 0 on the ground |
| `Mover` | `push` | number | 1 | How hard it shoves dynamic bodies in its way, as a density. 0: they stop it like walls |
| `Mover` | `mass` | number | 1 | Its weight on the dynamic body it stands on, as a density: at 1, what a body of its capsule and a `density` of 1 weighs. 0: none |
| `Mover` | `drop` | true or false | false | While true it falls through one-way platforms |
| `Joint` | `kind` | text | `"revolute"` | `"distance"`: a rod, or a spring or a rope, between two points. `"revolute"`: a hinge. `"prismatic"`: a slider along a line, which does not turn. `"weld"`: stuck together. `"wheel"`: a wheel that spins freely on an axle that slides along a line. In a 3D game `"ball"` (turns every way about a point) is there and `"wheel"` is not |
| `Joint` | `from` | text | `""` | The name of the entity the joint holds. Empty: the entity the `Joint` is on. An entity can be nothing but a joint between two others, which is how one body gets several |
| `Joint` | `to` | text | `""` | The name of the entity it is joined to. Empty: the world |
| `Joint` | `x` | number | 0 | Where the joint holds the `from` entity, from its `Transform`, turning with it |
| `Joint` | `y` | number | 0 | The same upwards |
| `Joint` | `to_x` | number | 0 | A distance joint only: where it holds the `to` entity, from that entity's `Transform` (from 0, 0 of the world when `to` is empty). The other kinds hold the `to` entity where the `from` entity's point is when the joint is made |
| `Joint` | `to_y` | number | 0 | The same upwards |
| `Joint` | `angle` | number | 0 | The direction of a slider's or a wheel axle's line, in degrees, turning with the `to` entity: 0 to the right, 90 up |
| `Joint` | `length` | number | 0 | A distance joint's length. 0: as far apart as its two points are when it is made |
| `Joint` | `limit` | true or false | false | Whether `min` and `max` hold |
| `Joint` | `min` | number | 0 | The least a hinge turns (degrees), a slider or an axle moves along its line, or a distance joint's length is (units). Turning and moving count from how the two were when the joint was made |
| `Joint` | `max` | number | 0 | The most |
| `Joint` | `speed` | number | 0 | The speed its motor drives at: degrees a second for a hinge or a wheel, units a second for a slider or a distance joint |
| `Joint` | `power` | number | 0 | The most the motor can do to get there. 0: no motor. A force (a mass times units a second squared) for a slider or a distance joint, a turning force (that times units) for a hinge or a wheel; a body's mass is its area in square metres times its density. A motor far stronger than its load pushes a little past `limit` (500 N·m on a door of 0.2 kg: 7.5° in 3D, 11.6° in 2D) |
| `Joint` | `spring` | number | 0 | Springiness, in swings a second. 0: rigid (a slider and a hinge then have no spring; a weld and a rod do not give). For a wheel it is the axle's suspension: at 0 the axle is rigid, held where it was made, unless `limit` gives it a range to slide in. For a hinge it is a spring towards how it was made, or in 3D towards `target` |
| `Joint` | `damping` | number | 0 | How quickly the spring stops swinging: 0 never, 1 without a swing |
| `Joint` | `collide` | true or false | false | Whether the two joined bodies still collide with each other |
| `Vehicle` | `forward` | number | 0 | The throttle, -1 (backwards) to 1. Asked the other way while it rolls, it brakes first |
| `Vehicle` | `right` | number | 0 | Steering, -1 (left) to 1: that share of `steer` |
| `Vehicle` | `brake` | number | 0 | The brakes on all four wheels, 0 to 1 |
| `Vehicle` | `handbrake` | number | 0 | The handbrake, on the back wheels, 0 to 1 |
| `Vehicle` | `speed` | number | 0 | Written by the engine: units a second along its front, negative backwards |
| `Vehicle` | `revs` | number | 0 | Written: the engine's revolutions a minute |
| `Vehicle` | `gear` | whole number | 0 | Written: -1 reverse, 0 none, 1 to 5 |
| `Vehicle` | `touching` | whole number | 0 | Written: how many wheels are on something |
| `Vehicle` | `wheel`, `width`, `track`, `front`, `back`, `hang`, `travel`, `spring`, `damping`, `steer`, `drive`, `torque`, `rpm`, `brakes`, `handbrakes` | number, `drive` text | 0.3, 0.2, 1.6, 1.25, -1.25, -0.2, 0.2, 1.5, 0.5, 35, `"front"`, 500, 6000, 1500, 4000 | What it is made of, in its own frame, never scaled with the thing (changing one makes it again): a wheel's radius and width; from the left wheels to the right; the front and back axles' z; a wheel's middle y with its spring in, and how far it hangs below that; the springs' swings a second and damping; the most it steers, in degrees; the driven wheels, `"front"`, `"back"` or `"all"`; the engine's most turning force (a mass times units squared a second squared) and revolutions a minute; the most the brakes and the handbrake do |

| In a script | Does |
| --- | --- |
| `physics.linecast(x1, y1, x2, y2, mask?, ignore?)` | The first collider on the line from the first point to the second: `{ entity, x, y, nx, ny, fraction }` (where, the surface's direction there, and how far along the line from 0 to 1), or nil |
| `physics.raycast(x, y, dx, dy, distance, mask?, ignore?)` | The same along a ray: from a point, along a direction (any length; Luau vectors too: `physics.raycast(origin, direction, 100)`) for `distance`. In 3D `x, y, z, dx, dy, dz, distance` |
| `physics.ray(...)` | `physics.linecast`'s name before: it works for one more release, with a warning (W0314) |
| `physics.cast(x, y, w, h, dx, dy, mask?, ignore?)` | The first collider the box centred on `x, y` meets when moved by `dx, dy`: the same answer as a ray, with `x, y` where they touch and `fraction` how much of the move it made first (0 when it touches something where it starts), or nil |
| `physics.overlap(x, y, w, h, mask?, ignore?)` | A list of the entities whose colliders touch the box centred on `x, y` |
| `physics.ground(mover)` | The entity a `Mover` stood on at the end of the last physics step, or nil in the air |
| `physics.mass(entity)` | The mass of an entity's dynamic body, or nil when it has none. A box 32 by 32 with a `density` of 1 has a mass of 1 |
| `physics.impulse(entity, x, y, px?, py?)` | Pushes a dynamic body once: its velocity changes by `x, y` divided by its mass. Made at the point `px, py` of the world it turns the body too. False for an entity with no dynamic body |
| `physics.force(entity, x, y, px?, py?)` | The same for a push kept up: call it every step it lasts. An impulse of `x, y` times the step's length |
| `physics.pause(on)`, `physics.paused()` | Holds the simulation or lets it go on, and whether it is held |
| `nav.request(x1, y1, x2, y2)` | Asks for a path from the first point to the second round the colliders that never move, and gives the ask's number. The answer comes at a later step: see Navigation. In a 3D game each point has three numbers: `nav.request(x1, y1, z1, x2, y2, z2)` |
| `nav.path(id)` | Two values: the path, a list of points `{ x, y }` (in a 3D game `{ x, y, z }`) to walk through in order, the first where it starts; and whether it is partial (it ends at the place nearest the goal that was reached). Nil while the path is not found yet. Handed over once: keep the list |
| `nav.cancel(id)` | Forgets an ask, answered or not. False when there is none |
| `events("contact_enter")`, `events("contact_exit")` | Two colliders began or stopped touching this step, one or both on a dynamic body: `{ entity, other }`. Named as `sensor_enter` and `sensor_exit` are; `contact` and `contact_end`, their names before, are read as these for one more release, with a warning (W0314) |
| `events("sensor_enter")`, `events("sensor_exit")` | Something came into or left a sensor: `entity` is the sensor, `other` the visitor. A static collider or a tilemap is no visitor unless the sensor's `senses` is `"all"` |

- **Units.** Sizes and places are world units, the same as what is drawn; angles are
  degrees. `[physics]` in the project file sets gravity (980 units a second squared
  downwards when left out), how many units are a metre to the simulation (32) and the
  solver's sub-steps (4). The simulation is tuned for moving things between a tenth of
  a metre and ten metres across: 3 to 320 units at 32 to the metre. For a game of small
  pixels, lower `unit`.
- **What is written.** After each step a body's `Transform`, `Body.vx`, `vy` and `spin`
  hold where it is and how it moves, and a body that has turned is given a `Rotation`.
  Writing `Transform` or `Rotation` puts the body there; writing the velocity sets it.
  Changing a `Collider` or `Body.kind` makes the body again with the new shape.
- **Scale.** A collider's shape is its written size times its thing's scale in the
  world: its own (`Scale` in 2D; `sx`, `sy`, `sz` in 3D) times that of each parent that
  has a `Transform`. A box and a polygon take any scale. A circle, a sphere and a
  capsule take only one that is alike along every axis, and a cylinder one alike along
  x and z; any other, and a scale of 0, is `E0471`: at the load, at the step after a
  script wrote it, and at a `world.set`, which then changes nothing. Below 0 mirrors: a
  polygon's corners are mirrored and the other shapes are as they were. A
  `TileCollider` grows with its tiles from the map's corner, by scales above 0 only. A
  changed scale makes the body again where it is, moving as it moved: `density` stays,
  so its mass follows its area (in 3D its volume), and what touched it sends
  `contact_exit`, then `contact_enter` again. So to pop or squash a picture, scale a thing
  under the one that has the `Collider`, not that one. A `Mover`'s capsule is scaled,
  its speeds and `step` are not; a `Vehicle`'s body is, its wheels are not.
- **Pushing a body.** `physics.impulse` and `physics.force` add to `Body.vx`, `vy` and
  `spin` at once, by the mass the last physics step knew, so they are recorded like any
  write. A body spawned this step is pushed from the next. A force of
  `physics.mass(entity) * 980` upwards holds a body up against gravity.
- **Pausing.** After `physics.pause(true)` no body or mover moves and no event is sent
  until `physics.pause(false)`; scripts, the interface and tweens go on, for a menu over
  a game that holds still. Bodies go on with the speed they had. What a script spawns,
  moves or despawns meanwhile is still seen by questions. The pause is in the checksum
  and the recording, and outlasts `scene.load`.
- **Navigation.** Paths are found on a grid of square cells baked from the solid
  colliders that never move: static ones, with no `Body` or `kind = "static"`, and a
  `TileCollider`'s solid tiles. Sensors, one-way platforms and bodies that move are not
  in it. `[navigation]` in the project file sets `cell` (8 units a side), `radius` (8:
  how far a walker's middle stays from a collider; a cell is closed when a collider
  comes nearer than that to any point of it, so a gap must be `2 * radius` wide and a
  cell more) and `budget` (4096). The grid is baked in tiles of 32 by 32 cells as
  searches reach them, and a tile is baked again after a collider under it was made,
  moved, changed or despawned, or a tile of a map written: the next path asked sees the
  open door. A path asked in one step is answered in the physics of a later one, oldest
  ask first: each search is whole within a step and looks at `budget` cells at most (it
  then gives a partial path, as it does to a goal that cannot be reached: walk it and
  ask again), and a step starts no search once its searches have looked at `budget`
  cells. The step an answer comes at so follows from the asks and the colliders alone,
  never from the machine: the same game has the same paths at the same steps
  everywhere, in a replay and after a snapshot is put back, and the asks and answers
  waiting are in the checksum. A path starts at the point asked from and ends at the
  point asked for (or, from or to a place too near a wall, at the middle of the open
  cell nearest it); between, it turns at cell middles, and every straight piece keeps
  `radius` clear. Steering along it, and round what moves, is the game's.
- **Navigation in 3D.** A 3D game finds paths when its project file has a `[navigation]`
  table (an empty one will do; without it `nav.request` is refused in a sentence, and
  `frost export` builds 3D navigation into the player only of a game with it). The
  calls and the rule for an answer's step are 2D's; what paths are found on is a mesh
  of flat polygons, baked from the triangles of every solid collider that never moves
  (a box, a ball, a capsule, a cylinder, a ground) wherever an agent can stand: an
  agent `height` tall (1.8) and `radius` wide (0.3), on ground no steeper than `slope`
  (40 degrees), over steps no higher than `climb` (0.45). The world is cut into cells
  `cell` across (0.2) and half that high, so a size is good to a cell: `climb` is 0.4
  with these numbers, a point of a path lies up to a cell's height above the ground,
  and ground that rises more than `climb` over two cells is not walked whatever
  `slope` says. `budget` (4096) counts polygons looked at. The mesh is baked in tiles
  of 32 by 32 cells, all of them before the first answer and a tile again after a
  collider that reaches it was made, moved, changed or despawned; baking is not
  counted, so it makes that step longer and no answer later. A path has a point where
  it turns and wherever it crosses onto ground at another height, so walking straight
  from point to point follows the stairs. It starts at the
  place on the mesh nearest the point asked from, within `radius` and two cells
  sideways and `height` up or down (with none there, the answer has no points and is
  partial), and ends at the one nearest the point asked for (with none so near, at
  the place the mesh comes nearest, partial). A mesh holds 4096 tiles: colliders that
  cover more ground get warning `W1117` and no paths, until `cell` is larger.
- **Static.** A `Collider` with no `Body` is static. Moving its `Transform` moves it,
  but it carries and pushes nothing on the way: for a platform that moves, use a
  kinematic `Body` and set its velocity.
- **Layers.** `mask` in a question is the layers to look at; left out, all. Sensors are
  never returned by a question. One-way platforms and movers are.
- **Ignoring the one that asks.** A ray or a cast that starts inside a collider meets
  it first, at `fraction` 0. `ignore` is one entity whose colliders the question passes
  over: `physics.linecast(x, y, x, y - 40, nil, hero)` is the ground under `hero`.
- **When questions are answered.** `physics.linecast`, `physics.raycast`, `physics.cast` and `physics.overlap` see the bodies
  as the physics step left them: what a script moves or spawns is seen from the next
  step, and what it has despawned is left out. In `on_scene` they see nothing of the scene
  that is starting: its bodies are made when every `on_scene` has run, so a ray asked
  there meets none of its walls. Ask from the first step on (a camera kept out of walls is
  a `Follow`, which the engine places against the new walls before the first picture).
- **Order.** Events come sorted by kind, then by the two entities' slots, `entity` being
  the lower slot for a contact; a list from `physics.overlap` is in slot order. The same
  game gives the same events in the same order on every machine and in a browser.
- **Joints.** A `Joint` joins `from` to `to`: put it on the entity it holds and name the
  other, or, for a second joint on the same body (a chain, a bridge fixed at both
  ends), on an entity of its own that names both. Both ends need a `Collider`, and
  neither is a `Mover`. It is made where the two are when both have
  bodies, and made again from where they are then when a `Collider`, a `Body.kind` or
  any of its own fields but `speed` and `power` changes: those two a script writes
  freely, to drive a motor, without its limits moving. When either end is despawned
  the joint goes with it: the `Joint` is taken off its entity and the game is told
  once, as a warning (`W1112`).
- **A car.** In a 3D game a `Vehicle` beside a `Collider` and a dynamic `Body` is a car,
  its front its own +z: its wheels are the physics' own, on springs, with an engine and
  gears. The defaults fit a `Collider` of 1.8 by 0.6 by 4 at `density` 280, in metres. A
  script drives it by `forward`, `right`, `brake` and `handbrake`, and draws its wheels
  where `physics.wheels(car)` says. Anything else stops the load or the step with what
  to do: a 2D game (`E0459`), a body that is not dynamic (`E0460`), no `Collider`
  (`E0461`), a field no car has (`E0462`).
- **Joints driven and read, in 3D.** `spring`, `damping` and `target`
  change a hinge's or a slider's motor in place, as `speed` and `power` do, so a servo is
  `spring`, `damping` 1 and a `target` written when it should move: Jolt's own position
  motor, within `power`. `physics.joint(entity)` reads it back from Jolt's state, which a
  snapshot keeps, so a put-back game reads what it read. A joint made with limits that do
  not hold how it was made is warned of (`W1119`), and so is a moving body held between
  two that both outweigh it more than 3 times (`W1118`), which may shake: the guide
  "Joints a controller drives and reads" has the rest.
- **Mistakes.** A collider that cannot be made (`E1101` to `E1108` and `E1113`: an
  unknown shape or kind, a size of 0, a polygon that is not 3 to 8 corners or not convex, a layer
  outside 16 bits, a `Mover` whose collider is not an upright capsule or that also has
  a `Body`, a `TileCollider` without a `Tilemap`, a `senses` that is neither word) or a
  joint that cannot (`E1110`, `E1111`) stops the load or the step with the entity's
  name and what to write. A joint between two things that never move is made, with a
  warning (`W1114`).

### A character

A `Mover` is a character that goes where the script says and is stopped by what is
solid. It needs a `Collider` that is a capsule taller than wide, and no `Body`. Each
step the script writes the velocity it wants; the engine slides it along walls and
ground, keeps its full speed up and down slopes no steeper than `slope`, lands it on
one-way platforms, and says whether it stands. Gravity and jumping are the script's:

```luau
function step(dt)
    local hero = find("hero")
    local vy = get(hero, "Mover", "vy")
    if get(hero, "Mover", "grounded") then
        vy = if input.held("jump") then 400 else 0
    else
        vy = math.max(vy - 1200 * dt, -600)
    end
    set(hero, "Mover", "vx", input.get("move") * 110)
    set(hero, "Mover", "vy", vy)
    set(hero, "Mover", "drop", input.held("down"))
end
```

```toml
[hero]
Transform = { x = 40, y = 44 }
Collider = { shape = "capsule", w = 12, h = 24 }
Mover = {}

[level]
Transform = { x = 0, y = 0 }
TileCollider = { solid = "#", one_way = "-" }

[level.Tilemap]
image = "tiles.png"
legend = "#-"
rows = """
........
..---...
########
"""
```

Solid tiles that touch are joined into one outline, so a mover or a rolling body does
not catch on the seams between tiles. A mover held up by dynamic bodies on both sides
with nothing under its feet counts as standing, so it can jump out. It pushes dynamic
bodies and is seen by sensors (`sensor_enter` with the mover as `other`); it sends no
`contact_enter` events: ask `physics.overlap` what is around it. To a question it is a
collider like any other: a ray from inside the mover meets the mover, so give it as
`ignore`.

Standing, its feet are exactly on the ground (a capsule 24 high on a floor whose top
is at 16 is at 28), and `physics.ground(mover)` is that ground. A body it stands on
carries it, across, up and down, and round as it turns, on top of its own move; the
capsule stays upright. A kinematic body carries it exactly; a dynamic one by the speed
it has, above 1.6 units a second. On a dynamic body it has weight, `Mover.mass`: a
seesaw goes down and a rope bridge sags as under a body of its size.

Nothing takes a mover through a static collider, whatever pushes it. A dynamic body
pushes a mover that is free to go. Where it cannot go (a floor or a wall is behind it,
or it stands on something) the body is stopped as by a wall: a crate that falls on its
head lies there, and falls when the mover walks from under it. So `crushed` comes from
kinematic bodies only. A limit: a body deeper in the capsule than half its width is
not put out; that takes one made there, or one faster than two capsule widths a step.
`frost new NAME --template platformer` is a whole game made with it.

## Interface

Menus and controls are entities in the scene file. An entity with a `Node` is a box;
boxes sit in boxes; a `Button`, a `Slider`, a `Choice` or a `Toggle` on a node is used
by a person, and a `Bar` shows a number. The engine lays the boxes out and drives them
from input actions each step, before the scripts, which read what was pressed in that
step.

Set `[ui] fit = 720` to author the interface at a design height of 720. Layout,
Anchor offsets, Node sizes, Stack/Grid spacing, and `ui.tree` use design units.
Everything with `Screen` (including text, shapes and Slice borders without a Node)
is drawn at frame height / 720 in both 2D and 3D. The pointer uses the same layout.
Omit `fit` to keep pixel units. `frame.size()` still reports frame pixels.

`local width, height = ui.measure("Hello", "body")` measures text in a declared font
style, in design units at Text.size 1. Omit the style for the built-in pixel font.
Multiply both results by Text.size for a larger text. Unknown styles are errors.
`Wrap = { w = 240 }` wraps text; `Wrap = { w = 240, ellipsis = true }` truncates each
explicit line with `...`, shortened further if even the dots cannot fit.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Node` | `parent` | text | `""` | The node this one is in, by name. Empty: the frame. `despawn` of a node despawns the nodes in it |
| `Node` | `w` | number | 0 | Its box's width. 0: that of its `Text`, or of what its `Stack` or `Grid` holds |
| `Node` | `h` | number | 0 | Its box's height, the same way |
| `Node` | `order` | whole number | 0 | Its turn in its stack or grid, lower first; equal ones go by name |
| `Node` | `shown` | true or false | true | False hides it and every node in it |
| `Node` | `focus` | true or false | true | False: keys and a gamepad cannot reach it, only the pointer |
| `Node` | `min_w` | number | 0 | The least width of its box |
| `Node` | `min_h` | number | 0 | The least height |
| `Node` | `back` | text | `""` | The event sent, about this node, on back with the focus on or in it |
| `Node` | `modal` | true or false | false | True: while shown, only nodes in it can be used |
| `Node` | `locked` | true or false | false | True: it takes the focus and refuses to be used |
| `Node` | `up` | text | `""` | The node, by name, the focus goes to going up. Empty: the rules say |
| `Node` | `down` | text | `""` | Going down |
| `Node` | `left` | text | `""` | Going left |
| `Node` | `right` | text | `""` | Going right |
| `Node` | `pointer` | true or false | true | False: the pointer goes through it, and a press on it is the game's |
| `Node` | `turn` | number | 0 | How far it is turned about its box's middle, with every node in it, in degrees anticlockwise: a tilted card |
| `Anchor` | `x` | number | 0.5 | Which point of the node sits on the same point of what it is in: 0 left edges, 0.5 middles, 1 right edges |
| `Anchor` | `y` | number | 0.5 | The same from the bottom: 0 bottom edges, 1 top edges |
| `Anchor` | `dx` | number | 0 | Units right of there |
| `Anchor` | `dy` | number | 0 | Units up from there |
| `Anchor` | `stretch_x` | true or false | false | True: from the left edge of what it is in to the right, less `dx` at each end |
| `Anchor` | `stretch_y` | true or false | false | The same from bottom to top, less `dy` at each end |
| `Anchor` | `bleed` | true or false | false | A node in nothing is placed by the whole frame, under a phone's notch and home bar: a backdrop's. Left false, by the frame's safe part (`frame.safe()`), so a HUD keeps clear of them |
| `Anchor` | `to` | text | `""` | A thing of the world, by name: the node is placed on the point where the camera shows it, in place of what it is in, and hidden while it is not seen |
| `Stack` | `dir` | text | `"down"` | Which way its nodes follow one another: `"down"`, `"up"`, `"right"` or `"left"` |
| `Stack` | `gap` | number | 0 | The space between one and the next |
| `Stack` | `pad` | number | 0 | The space kept clear inside its edges |
| `Stack` | `align` | number | 0.5 | Where each sits across the stack: 0 left or bottom, 0.5 middle, 1 right or top |
| `Stack` | `stretch` | true or false | false | Stretches across each node of no own size there |
| `Stack` | `pad_left` | number | -1 | Its left padding; below 0, `pad` |
| `Stack` | `pad_right` | number | -1 | Right |
| `Stack` | `pad_top` | number | -1 | Top |
| `Stack` | `pad_bottom` | number | -1 | Bottom |
| `Grid` | `columns` | whole number | 2 | Cells in a row. They share the width equally |
| `Grid` | `row` | number | 0 | A row's height |
| `Grid` | `gap` | number | 0 | The space between cells, both ways |
| `Grid` | `pad` | number | 0 | The space kept clear inside its edges |
| `Button` | `event` | text | `""` | The event sent, about the button, when it is used |
| `Button` | `off` | true or false | false | True: it cannot be used or take the focus |
| `Slider` | `value` | number | 0 | Where it stands, `min` to `max` |
| `Slider` | `min` | number | 0 | Its least value |
| `Slider` | `max` | number | 1 | Its greatest |
| `Slider` | `step` | number | 0.1 | How far apart its values are. 0: any value, and a key moves it a tenth of the way |
| `Slider` | `event` | text | `""` | The event sent, with its new value, when a person moves it |
| `Slider` | `fill` | text | `""` | A node, by name, kept as wide as the slider is full |
| `Slider` | `label` | text | `""` | The entity, by name, whose `Text` reads the value, with the decimals of `step` |
| `Choice` | `options` | text | `""` | What can be chosen, `\|` between: `"Low\|Medium\|High"` |
| `Choice` | `index` | whole number | 0 | Which is chosen, from 0 |
| `Choice` | `event` | text | `""` | The event sent, with the new `index`, when a person changes it |
| `Choice` | `label` | text | `""` | The entity, by name, whose `Text` reads the chosen option. Empty: the choice's own `Text` |
| `Toggle` | `on` | true or false | false | Whether it is on |
| `Toggle` | `event` | text | `""` | The event sent, with the new `on`, when a person switches it |
| `Toggle` | `mark` | text | `""` | A node, by name, shown only while it is on: a tick |
| `Bar` | `value` | number | 0 | What it shows, `min` to `max` |
| `Bar` | `min` | number | 0 | The value at which it is empty |
| `Bar` | `max` | number | 1 | The value at which it is full |
| `Bar` | `fill` | text | `""` | A node, by name, kept as wide as the bar is full |
| `Inherit` | `alpha` | number | 1 | The interface's to write: what a node takes from those it is in. Multiplies its `Opacity`; 0 while hidden |
| `Inherit` | `x` | number | 1 | Multiplies its `Scale.x` |
| `Inherit` | `y` | number | 1 | Multiplies its `Scale.y` |
| `Inherit` | `turn` | number | 0 | How far it is drawn turned about its `Transform`, in degrees anticlockwise: its `Node.turn` and that of every node it is in |
| `Inherit` | `clip_x` | number | 0 | The middle of the rectangle the views it is in show it in, across |
| `Inherit` | `clip_y` | number | 0 | Its middle, up |
| `Inherit` | `clip_w` | number | -1 | Its width; below 0, it is in no view |
| `Inherit` | `clip_h` | number | -1 | Its height |
| `Inherit` | `clip_r` | number | 0 | The radius of its corners: the `Corners.r` of the view whose box it is. 0: square |
| `Scroll` | `x` | number | 0 | How far what is in it is moved left, kept to how far that reaches past its box |
| `Scroll` | `y` | number | 0 | How far it is moved up: 0 shows the top of a list, more shows further down |
| `Scroll` | `axis` | text | `"y"` | Which way it moves: `"y"`, `"x"` or `"both"` |

- **Boxes.** A node's box has its middle on the node's `Transform` and is `w` by `h`.
  Its `Rect` or `Sprite` is drawn that size (with a `Slice`, a panel of any size):
  write the size once, in `Node`. A button's words are its own `Text`. An icon inside a box is a node of its own with the box as its `parent`.
  Give interface entities `Screen`, so the camera does not move them.
- **Sizes nobody writes.** A node with a `Text` and no `w` or `h` is as big as its
  words are drawn (`Wrap = { w = 120 }` breaks them into lines), so an `Anchor` places
  it by its edges. A `Stack` or `Grid` with none is as big as what is shown in it.
- **Where a node goes.** Where the `Stack` or `Grid` of what it is in puts it; else
  where its `Anchor` says; else where its `Transform` is. A node in nothing is anchored
  to the frame: `Anchor = { x = 1, y = 1, dx = -8, dy = -8 }` is eight units in from
  the top right corner.
- **On a thing of the world.** `Anchor = { to = "hero", y = 0, dy = 6 }` keeps a node's
  bottom edge six units above where the hero is drawn, wherever the hero and the camera
  go: a name, a health bar, a prompt over a door. It is placed each step on the point the
  camera shows the thing at (`x` and `y` say which point of the node, `dx` and `dy` how
  far from it), drawn on top of the world, and hidden while the thing is not seen (behind
  a 3D camera, or gone). The node is `Screen` like any other; what it holds is placed in
  it as ever.
- **Stretching.** `Anchor = { stretch_x = true, dx = 8 }` makes a node as wide as what
  it is in, less eight units at each side; with `stretch_y` too it fills the box: a
  backdrop is a node in nothing with both, and `pointer = false` unless it should
  swallow presses. A node stretched across its stack fills it from pad to pad, those
  stretched along it share what the rest leave, and one in a grid fills its cell.
- **Online, at each screen's edges.** With a `[net]` table and `fit = "fill"` every player
  has one frame, and a screen that shows more draws anchored nodes at its own edges and
  takes a press there as the node's. Only the picture: a script reads the node where the
  frame has it. What it places by hand from `screen.project` or `frame.size()` stays in
  the frame; an `Anchor` does not.
- **Stacks and grids.** A stack puts its nodes one after another by their `order`,
  from the edge its direction leaves. Give each its `order` (1, 2, 3): a scene file's
  entities are kept by name, not as written. A grid fills rows from the top, left to
  right, each node in the middle of its cell. A node that is not shown takes no room.
- **Showing and hiding.** `set(find("pause"), "Node", "shown", true)` shows a menu and
  everything in it. A node's `Opacity` and `Scale` are its children's too. What a
  script changes is laid out, and the
  focus given, at the end of that step.
- **Turning.** `Node = { turn = -1.5 }` stands a card a degree and a half clockwise
  about its middle, and every node in it with it: they are laid out as in a level
  card, then drawn turned, their `Rect`, `Sprite` and `Text` alike, and the pointer
  presses each where it is drawn. A turn in a turned node adds to it (a stamp on the
  card). A script sets it or tweens it like any field, in a 2D game and a 3D one. A
  `Tilemap` on a node is not turned.
- **Views.** A node with `Scroll = {}` and a size (`Node = { w = 240, h = 300 }`) is
  a view: the nodes its `Stack`, `Grid` or their `Anchor` place are laid out as ever,
  moved up by its `y` (left by its `x`), and drawn and pressed only inside its box, with
  every node in them. `y` stays between 0 and how far what it holds reaches below its
  box (less its `pad`), so a list that fits does not move: a panel that only clips is a
  view with nothing to scroll. A script sets `y` to jump, or tweens it; the field says
  where it stands, so a recording plays it back. When a direction or `ui.focus` brings
  the focus to a node out of sight, its views move by as little as shows it. A quad
  wholly outside a view is not drawn, so a long list costs what it shows. A view in a
  view shows what both do; a turned view clips by the upright box round it.

- **Focus.** One node that can be used has the focus. A direction moves it to the
  nearest node that way: one level with it first, else one no further to the side
  than ahead. With none, a node of a stack that runs that way goes round to the
  stack's other end, and any other stays. In a grid it goes along the row or the
  column, past cells that cannot be used, and leaves by an edge only for a node beyond
  it; coming back, it returns to the cell it left. Where these guess wrong, a node
  names its neighbour: `up`, `down`, `left`, `right`. A held direction counts again
  after 24 steps and then every 7. An axis counts past 0.5; a stick pushed both ways
  goes the way it is pushed further.
- **Where it starts.** When nothing has the focus, the node
  that last had it among those usable now takes it: a screen shown again is where it
  was left. Else the `[ui]` `start` node, else the highest usable node, the leftmost
  of those level. `ui.focus(entity)` gives it to a node that can be used, and
  `ui.focused()` answers which node has it (nil when none), as the interface keeps it.
- **Modal nodes.** While a node with `modal = true` is shown, only the nodes in it can
  be used. Of several, the one with the highest `order` has the interface. It opens as new each time; when it is
  hidden the focus is back where it was.
- **Using a node.** The accept action uses the node with the focus: a button sends its
  event, a choice goes to its next option, a toggle switches. Left
  and right move a slider by its step and turn a choice; up and down still move the
  focus. The pointer gives the focus to the node it moves onto; a press takes hold of
  that node and letting go on it uses it, so sliding off first cancels. A pressed
  slider follows the pointer until it lets go. The pointer finds only nodes with
  `Screen`. A node with `locked = true` takes the focus and is not used: `ui_locked`
  is sent about it instead. An `off` button is not there at all.
- **A press on the interface is the interface's.** When the pointer's press begins on
  a shown node's box (any with a `w` and an `h`), or anywhere while a
  modal node is shown, scripts read the `[ui]` `press` action as 0 until it is let go.
- **Bars.** A `Bar` is a slider nobody moves: a script sets its `value` and its `fill`
  node follows, hidden when the bar is empty. A fill with an
  `Anchor.dx` keeps that much clear at both ends.
- **Events.** A use sends the event the node names, about the node, and scripts read
  it in the same step with `events`. A slider's event
  carries its value, a choice's its index and a toggle's whether it is on. `ui_moved`
  is the engine's: about the node a person just moved the focus to. A
  script that sets a `value`, an `index` or an `on` sends nothing.
- **Going back.** The back action sends the event named by the `back` of the node
  with the focus, else of the nearest node it is in that names one, about that node:
  give a menu `back = "closed"` and every control in it goes back the same way. With
  none, `ui_back` is sent about the node with the focus.
- **Own colours.** `Look = { normal, focus, pressed, off, text, text_focus, text_pressed,
  text_off, label }` colours a control by state in place of `[ui.theme]` (-1: none);
  `ring`, `ring_focus`, `ring_pressed`, `ring_off` are its `Halo.ring_width` in each.

- **Colours.** With a `[ui.theme]`, a usable node takes the colour of its state each
  step: in its `Rect.color`, else its `Sprite.tint`, else its `Text.color`.
- **Errors** are `E1301` to `E1306`. `E1306`: a tween cannot move the `Transform` of
  a node the interface places; tween its `Anchor.dx`, `Scale` or `Opacity`.

A menu in the middle of the frame, in a scene file:

```toml
[menu]
Transform = {}
Screen = {}
Node = {}
Anchor = {}
Stack = { gap = 4 }

[start]
Transform = {}
Screen = {}
Node = { parent = "menu", w = 120, h = 28 }
Rect = { color = 0x334455, layer = 10 }
Text = { text = "START", layer = 11 }
Button = { event = "start" }
```

## The project file

`game.toml` is everything about a game that is not a scene or a script. Every key, with
what it means:

```toml
# Paths are relative to the folder the project file is in.
scene = "demo.toml"            # required: the scene to load
space = "2d"                   # or "3d" for a 3D game (see 3D). Left out: "2d"
# Where the game is played: its defaults for what this file leaves out (anything written
# wins). "desktop" (left out): letterbox. "phone": fill. "web": fill, and meant for a
# browser as with [web]. "handheld": fill, landscape. Every game gets touch controls made from its actions (see [input]);
# `frost check` says in one line what the profile gave.
profile = "phone"
scripts = ["demo.luau"]        # Luau scripts, stepped in this order
# A saved test (a copy of a project file with its own recording) says which game it tests:
# `frost test --write` writes it. It plays nothing differently. Left out: the folder's game.toml.
# test_of = "game.toml"
# Optional: more scenes, which a script starts with scene.load("level2.toml"). `scene`
# itself can be loaded the same way, to start it again.
scenes = ["level2.toml"]
# Optional: the game's own card for a script's error, a scene like the others. An exported
# game shows it in place of its scene when a step fails, a `Text` with `source = "error"`
# saying the error; a tap, click, key or pad button starts the game again, saves kept.
# frost run, test and dev stop at the error. Left out: the exported game pauses there.
# fatal = "fatal.toml"
# What the game's saves are kept under on a player's machine: 1 to 64 of a to z, digits,
# `-`, `_` and `.`. Changing it orphans players' saves. Left out: an export warns
# and uses the folder's name.
id = "com.example.demo"
# A scene file may begin with `include = ["common.toml"]`: it starts with those
# scenes' entities (paths from this folder), then adds its own. A name written in
# both is an error (E0106), and an included scene includes nothing itself (E0426).

# Optional: Luau files the scripts share. A script takes one in by the path written
# here: local kit = library("lib/kit.luau").
libraries = ["lib/kit.luau"]
# Optional: TOML files of values the scripts read, a level or a list of waves, each as
# a new plain table: local level = data("levels/one.toml"). Read when the game loads;
# a change starts the game again. A date, or an integer past 2^53, is E0408.
data = ["levels/one.toml"]
title = "Night Signal"         # optional: the game's name, on its window, tab and exported program
seed = 0                       # where `math.random` starts: 0 to 4294967295. Left out: 0
# Pictures (PNG or JPEG files) to load besides those the scene's sprites name: the ones only
# a script puts in a `Sprite.image`. A sprite can show loaded pictures only.
images = ["art/coin.png"]
# Models (.glb, .gltf) only a script puts in a `Mesh.file`, loaded with the game.
models = ["kit/drum.glb"]

# Optional: the sounds scripts play, each a WAV or Ogg Vorbis file named by its path
# from this file. A script names a sound by the same path: sound.play("sfx/hit.wav").
# With [web], a sound over 3 minutes is a warning (W0437): a browser holds it whole,
# 21 MB a stereo minute.
sounds = ["sfx/hit.wav", "music/theme.ogg"]

# Optional: the frames the game is judged by. Each is the picture after `step` fixed
# steps of the recorded input, kept as `shots/NAME.png` beside this file; a name is
# letters, digits, `-` and `_`. `frost check --shots` takes them again and says which
# changed. `frost test --write` takes a shot's first picture when none is kept; a kept
# one that changed it leaves, writing the frame now beside it as `shots/NAME.new.png`,
# and fails: `frost test --write --accept-shots` or `frost check --shots --write-shots`
# writes over it, the game maker's yes. With `player = 1` a shot is what player 1 sees
# (`For`). With `overlay = "physics"` a shot has every collider, joint and contact
# drawn over it (as `frame.capture` draws them, and `frost run --overlay physics` at any `--size`): a
# picture of what collides. In a 3D game, each collider as the lines of its shape.
shots = [{ name = "title", step = 60 }, { name = "mid-level", step = 1960 }]
# Optional: what the recorded game comes to. `frost test` plays the recording for `steps`
# steps and requires this checksum: 16 hex digits that sum the whole run, the world
# before the first step and after every one. `frost test --write` writes it, and beside
# it `checkpoints`: the same sum at every 256th step and at each step a scene started
# (none, `[]`, for a run under 256 steps in one scene), so a test that fails says
# between which two the game first went another way. Write
# neither by hand. With no `checkpoints`, `checksum` is the world's own after the last
# step, as `frost run` prints it: all an older project says, and all it is held to.
# `engine`, which it writes too, is the engine that played it.
# Left out: the game has no recorded run, and `frost test` says so (`no recorded run`,
# `state: "no_replay"` with `--json`): it has not passed, and nothing failed.
replay = { steps = 3509, checksum = "89573f90dd5c32f7" }
checkpoints = [[256, "0f5c1d2e3a4b5c6d"], [512, "7e8f9a0b1c2d3e4f"]]
# Optional: the scripts' work on the way, [step, loop turns and calls since the game
# loaded] at each checkpoint and at the end, the same on every machine. `frost test` holds
# the run to it: work that differs while every checksum holds fails, at the first step
# that differs and the lines whose work changed. `frost test --write` writes it; write
# it not by hand. Left out: the run's work is held to nothing.
work = [[256, 21504], [512, 43008]]

# Optional: whether the game can still be won. `frost playtest` (`game.playtest`) plays the
# game from its start and answers won, lost or stuck by this table. A condition is what
# `game.step`'s `until` takes: `{ field = "Component.field", op, value, entity }`,
# `{ state = "key", op, value, script }`, `{ event = "NAME" }` or `{ scene = "FILE" }`; `op`
# is one of = != < <= > >= and = when left out, `entity` and `script` any when left out.
# `frost check` holds the table and the pilot to the game. An export has neither.
[playtest]
# Who plays: a Luau script, for a game in C# too, that reads the game from beside it and
# holds its inputs. Left out: the project's recording plays, which goes on as it was made
# whatever the game does now.
pilot = "pilot.luau"
# What winning is. One that holds before the first step is E0613, and so is a `lose`.
win = { field = "Game.mode", value = "won" }
# What losing is. Left out: the game cannot be lost. A step that does both is lost.
lose = { field = "Game.mode", value = "over" }
# What getting on is: at most 8 values, each a condition with no `op` and no `value`. Name
# those that move only when the game does. Left out: a play is never said to be stuck.
progress = [{ field = "Game.level" }, { field = "Game.score" }]
# After how many steps with no change to any of `progress` the game is stuck. Left out: 1800.
stuck = 1800
# The most steps of a play, 36000 at most and when left out.
steps = 36000

# Optional: the numbers the game is tuned by. A script reads `tuning.jump`; a name the
# project does not have is an error in a script, not nil, and a script cannot write one.
# An entry is a number, or a table with `value` and any of `min` and `max` (a value set
# outside them is E0435), `step` (how far apart the values worth trying are) and `about`
# (one line: what it changes). A switch is an entry of 0 and 1 with `about`.
# `frost run --set jump=300` (and `frost test` and `frost bench` with `--set`) and the
# protocol's `tuning.set` change one without touching a file; `frost check --tuning`
# lists them. A value set stays set
# through a reset and a seek, which load the game with it in place, so a script that
# copies it as it loads (`local JUMP = tuning.jump`) reads the one set; set while the game
# runs, it reaches such a copy at the next load. The values are not in the checksum; what
# they change in the world is. `input.history` and a run's `--record` list every one set;
# a picture taken says those not at their default in its PNG text `frost set`.
# `frost run --compare NAME=VALUE` plays the run again with one flipped and writes each
# `--shot` as both frames and where they differ, saying whether the checksum moved.
[tuning]
jump = { value = 280, min = 100, max = 500, step = 20 }
gravity = 900
soft_shadows = { value = 0, min = 0, max = 1, step = 1, about = "the soft sun shadows (1) or the hard ones (0)" }

# Optional: names for the drawing layers. A layer is a whole number (the `layer` of a
# `Rect`, `Sprite`, `Text`, `Tilemap`, `Shape` or `Emitter`); a name is a way to write
# one: a scene may say `layer = "actors"` for `layer = 3`, and the game is the same
# game, checksum and all. A number has one name (E0408); a name no layer has is E0108.
# Scripts write the number. `game.info` lists them for an editor.
[layers]
backdrop = 0
actors = 3

# The game's own components: a name and its fields with their defaults. The default
# fixes the field's type, as in a scene: 0.0 is a number, 0 a whole number, true or
# false a boolean, "" a string. For f64/u32 see Numbers; wrappers also fit `value`. `{ color = 0xRRGGBB }` is a whole number that an
# editor shows as a colour. `{ entity = "" }` is a string that names an entity: an editor picks one, and `frost check` warns of a scene where it names none (W0436). `{ value = 0.5, min = 0, max = 1, step = 0.1 }` is a number with the
# range it is meant to stay in (`step` is optional): an editor makes it a slider and
# `frost check` warns of a scene that leaves it (W0427); a script may write any value. The engine declares its own (`Transform`, `Sprite` and the rest of this page); a scene's word that is none of a field's (`Mesh.blend = "alpha"`) is `W0428`.
# An editor shows the `#` lines above a component, or a field under
# `[components.Player]`; nothing checks them.
[components]
Player = { vy = 0.0, grounded = false, glow = { color = 0xffec27 }, health = { value = 3, min = 0, max = 5 } }
Note = {}

# Optional: text styles, which a text is written in with `Font = { style = "body" }`
# beside its `Text`. A style is a size in pixels (4 to 200) and one to eight TrueType or
# OpenType files; each character is drawn from the first that has it. The files ship
# with the game. Left out: every text is in the built-in pixel font. `field` (1 to 16)
# keeps the style's glyphs as distance fields reaching that many pixels: sharp at any
# size, and such a text can have an `Outline` and a soft `Shadow`. A field style drawn
# larger than its size (`[ui] fit`, a phone's pixels) keeps its fields as many times finer,
# up to 128 pixels to the em, and sets its letters (kerned by the font) on those finer
# pixels: a small style is whole and evenly spaced drawn large. `slant` leans each
# letter's top right by that part of its height (-1 to 1; 0.2 an italic), `spacing` adds
# ems between letters (-0.5 to 2) and `line` sets baselines that many times the font's
# apart (0.5 to 4). A text in a style reads markup (`<color=ffcc00>`, `<size=1.5>`,
# `<style=italic>`, `<icon=coin.png>`, `</>`). See Text.
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }
title = { files = ["fonts/Inter.ttf"], size = 64, field = 8 }
italic = { files = ["fonts/Inter.ttf"], size = 24, slant = 0.2, spacing = 0.05, line = 1.4 }

# Optional: terrains, each a tileset picture's set: a character of a map that draws the
# picture, not in the map's legend, is a terrain, and draws the tile the cells round it
# call for. One set a picture, at most 8 terrains a set. A mistake in its keys is refused
# at its line, and `frost check` names an arrangement a map has and no key has (W1206).
# See Terrains under Tilemaps.
[terrains]

# One set: its name, then its picture, its match and its keys.
[terrains.shore]
image = "art/shore.png"   # the tileset picture, as maps name it in `image`
match = "corners"         # "corners" (16 tiles, on the points between cells), "sides" (16) or "both" (47)
# `keys`: the picture drawn again in characters, a block a cell in its own layout, blocks one
# space apart and block rows one empty line apart: a corner set's block its tile's four
# corners, each a terrain or `.`; a "sides" or "both" set's 3 by 3, the middle the terrain and
# each neighbour it or `.`; `--` (or `---`) a cell that is no terrain tile.
keys = """
ss sw ws ww
ss ss ss ss
"""

# Optional: the actions that drive the game's menus and controls, each one of the
# `actions` under `[input]`, and each optional. `x` and `y` are axes that move the
# focus (and a slider), `accept` uses the node with the focus, `back` goes back out of
# a menu, and `press` is the pointer's button; the pointer's place is
# `[input] pointer`'s. Each player's drive the nodes `For` them, player 0's all others too. The game may play with the same actions. `[ui.theme]` gives the colours (0xRRGGBB) a usable node takes: `normal`,
# `focus`, `pressed`, `off` and `locked`; one left out is not written. `start` names
# the node a menu opens on, if it is shown then; left out, the highest. Only a game with this table, or with a `Node` in a scene, has the
# interface's components. See Interface.
[ui]
# fit = 720 # Optional design height: screen-space drawing scales with the frame.
x = "move_x"
accept = "jump"
start = "play"

[ui.theme]
focus = 0xf2a53b

# Optional: animation clips, which an entity plays with `Clip = { name = "run" }`. A clip
# is `count` frames of `frame` image pixels each, left to right from `at` on `image`
# (left out: the sprite's own picture), or the `frames` of an atlas `image` by name: a
# pattern (`"run_*"`, as a person counts: `run_10` after `run_9`), a range (`"run_5..0"`)
# or a list of names, patterns and ranges. Shown at `fps` a second (left out: 10), in its
# `order` ("forward", "reverse" or "pingpong", there and back; left out: forward). It loops
# unless `loop = false`. `events` are sent as a frame comes up, and `end` when a clip
# that does not loop is over. A clip of `keys` moves a 2D skeleton's bones instead: each key
# a bone's `field` (as "Rotation.angle") at the times `at` (seconds, from 0, growing)
# taking the values `to`, in a straight line between (texts and whole numbers, as a slot's
# "Sprite.frame" and "Sprite.layer", hold each key until the next); it lasts until its last key, and takes
# `loop` and `end` alone. A bone is a thing under the one playing it, named after that one
# and a slash (`hero/arm`) or named as the key says, so one clip moves every skeleton with
# those bones (E1005 names a missing one). See Animation.
[clips]
run = { image = "art/hero.png", frame = [16, 16], at = [0, 16], count = 6, fps = 12, events = [{ frame = 2, name = "footstep" }] }
land = { frame = [16, 16], at = [0, 32], count = 3, loop = false, end = "landed" }
wave = { image = "art/hero.atlas.toml", frames = "wave_*", fps = 8, order = "pingpong" }
sway = { keys = [{ bone = "arm", field = "Rotation.angle", at = [0, 0.5, 1], to = [-10, 10, -10] }] }

# Optional: 2D skins, which a `Skin` draws: a picture bent by a skeleton's bones. Each point
# is a place `at` on the `image` (in pixels) and the `bones` that move it: each bone's name,
# the point's place in its units (`x` along it, `y` across; left out: 0) and its `weight`
# (left out: 1), the weights adding up to 1. `triangles` are three points each, by their
# place among the points from 0. See Skeletons.
[skins.arm]
image = "art/arm.png"
points = [
    { at = [0, 0], bones = [{ bone = "upper", y = 8 }] },
    { at = [0, 8], bones = [{ bone = "upper", y = -8 }] },
    { at = [24, 0], bones = [{ bone = "upper", x = 48, y = 8, weight = 0.5 }, { bone = "lower", x = 24, y = 8, weight = 0.5 }] },
]
triangles = [0, 1, 2]

# Optional: what a model's clip sends as a 3D thing's `Pose` plays it, by the clip's name:
# each event's name and the moment of the clip it is sent at (`at`, in seconds), about the
# thing, with the moment as its value; read by scripts in the next step with
# `events("step")`, in Luau and C# alike (a script plays a sound on it). `seconds` is the
# clip's length in the model (`assets.picture` lists it), and `loop` whether it goes round
# (left out: true; one that does not sends nothing once it holds its end), in every model
# the game loads with a clip of that name, whatever the cook found: a model's clip goes
# round when each joint ends within a millimetre, two degrees and a thousandth of its size
# of where it began, and is bent so it ends there exactly (no tick as it starts again). A game that loads a model whose clip of that name lasts another length
# is refused (E0486). `frost check` says (W0461) of a clip a `Pose` plays that holds its end
# though it nearly goes round (no joint off by more than ten times that), which joint and
# how far: a cycle exported a little off, which a line here has go round.
# An entry with `clips` is a blend a `Pose.clip` may name: its clips placed at one number or
# two, mixed by where `Pose.x` (and `y`) falls among them (linear between neighbours; over
# any layout in two), each at the same part of its own length so feet stay in step, every
# one said here with its `seconds`. `by` names the fields copied into `Pose.x` and `y` each
# step (left out: a script writes them). A blend's `time` counts rounds; its heaviest clip
# sends its events. `phase_by` makes it go round by the ground covered, not by time, so
# feet keep to the ground at any mix and speed, two or four of them: a clip's `speed` is
# the metres a second its feet stand still at as it was made, its stride that times its
# `seconds` (none said: 0, an idle), the mix's stride its clips' weighted (`Pose.stride`),
# and each step the time goes on by the metres a second the field `phase_by` names (either
# way) times the step, over that stride; by time while no clip of the mix goes anywhere.
# `root` names the joint whose way over the ground (across, not up) moves the thing playing
# the clip (root motion: a lunge, a start or a stop that goes as far as it was made to): the
# clip is drawn in place and each step the thing goes as far as the joint went, turned and
# sized as the thing is, a blend's clips by their weights, a fade's two by its share. A
# `Mover` asks for it as its `vx` and `vz` (the physics moves it next step, colliding);
# any other thing's `Transform` moves. E0574 for a model with no joint of that name.
# `from` borrows a clip of another model file (loaded with the game) for every model that
# has none of its name: bound once by joint names (or `[rigs]`), each joint turned in the
# model as the clip's turns from its rest, the hips' move scaled by their height at rest;
# both rigs must stand alike at rest. E0604 for a file with no such clip.
[poses]
walk = { seconds = 1.0, speed = 1.4, events = [{ at = 0.25, name = "step" }, { at = 0.75, name = "step" }] }
run = { seconds = 0.6, speed = 4.0 }
move = { by = "Gait.speed", phase_by = "Gait.speed", clips = { walk = 1.4, run = 4.0 } }
strike = { seconds = 1.5, loop = false, from = "art/library.glb" }
lunge = { seconds = 0.9, loop = false, root = "Hips" }

# Optional: a file clips are borrowed from, and the name each of its joints has in the
# models that borrow them, where they differ.
[rigs]
"art/library.glb" = { pelvis = "Hips", spine_03 = "Torso" }
# A rig file fits a whole library to a model as it is cooked, at no cost while playing:
# `art/hero.rig.toml` beside `art/hero.glb`, saying `clips = "library.glb"` (a path from its
# folder), gives the model every clip of that file it has none of, rewritten for its joints.
# Joints are paired by role, guessed from their names and the tree (Mixamo, Unreal, Rigify,
# VRM, KayKit; two legs or four), or said: `family` ("humanoid", "quadruped"), `root`, `hips`,
# `head`, lists `spine`, `neck`, `tail`, and for `left_` and `right_`: `shoulder`,
# `upper_arm`, `lower_arm`, `hand`, `upper_leg`, `lower_leg`, `foot`, `toes` (a quadruped's
# front legs are its arms), lists `thumb`, `index`, `middle`, `ring`, `little`. "" says a
# model has none; `rig = "shared.rig.toml"` takes roles from a file several models share;
# a library may have a rig file too. The two may rest differently (A or T, other axes,
# another facing) and differ in joints: twist joints share the roll, others keep their rest.
# The hips move and the feet are placed by the ratio of the legs' lengths (`hands = true`:
# the hands too, by the arms'), and a `Gait` and a blend by the ground take such a clip's
# `speed` times that ratio, so longer legs take longer strides and feet do not slide.
# `frost cook FILE.glb` prints the roles of both. E0609 for a rig file that is wrong; W0464
# (`frost check`) for roles the library moves and the model has no joint for.
# A face is a clip too, `face.NAME`: `frost reference skeletons`.

# Optional: a thing's acts, which `Acts.name` names: each state a clip or blend (`clip`, the
# state's name when left out; "" nothing, for a layer) at `speed`, entered from its start,
# `send` an event about the thing as it is. Each step after the scripts, a thing takes the
# first transition whose conditions all hold, of `any` (to another state) then its state's
# `go`, and fades over its `fade`. A condition: `Comp.field` (true, not 0), `not Comp.field`,
# `Comp.field > 2` (`< <= > >= == !=`, or text in quotes), `on jump` (an event about the
# thing this step: a trigger), `done` (the clip has played to its end once; needs its
# `[poses]` seconds, or a sprite's clip of `[clips]`). Beside a sprite's `Clip` (2D) a state
# plays the clip of `[clips]` it names on the sprite, from its first frame, at its speed,
# with no fade. A field is the thing's, or that of the thing its `Layer` is over: a
# thing with a `Pose` of its own (and acts, if it likes) and a `Layer` lays that pose over
# the joints of the thing `of` names from `from` down, after its pose and before its `Bone`s.
[acts.hero]
start = "move"
any = [{ to = "fall", when = "not Hero.grounded", fade = 0.2 }]
states.move = { go = [{ to = "jump", when = "on jump", fade = 0.1 }] }
states.jump = { clip = "walk", send = "jumped", go = [{ to = "move", when = ["done", "Hero.grounded"], fade = 0.2 }] }
states.fall = { clip = "run", speed = 0.5, go = [{ to = "move", when = "Hero.grounded" }] }

# Optional: levels of detail and the far cut, the picture's alone (no checksum moves). A
# model `x.glb` with `x.lod1.glb` and `x.lod2.glb` beside it (either may be left out: the
# nearest present is drawn) is drawn at level 1 below the first of `sizes` (parts of the
# picture's height, by the longest side of its box at rest, however it lies or is looked
# at) and level 2 below the second (left out: 0.25 and 0.08). Nothing pops and nothing stays
# half faded: past a size by `band` (a part of it; left out 0.10; 0 changes level at once) a
# thing goes to the other level in a quarter of a second, the two drawn through one screen
# door, and back only as far past it the other way; shadows and ambient occlusion draw both
# whole. A shot or a `frame.capture` has each thing whole, by its size alone. Nothing farther
# than `far` metres from the eye is drawn, nor its shadow, nor what it holds (0, or left out:
# no cut): it goes out through the door as well.
# `shadows` true: each of the sun's shadow maps draws a scatter's models at the level their
# size as a part of that map's asks for, by `sizes`, in place of the picture's level. A
# tree beside the eye is then its lowest level in a far cascade, whose pixels are metres
# wide, and a sun's shadows over a forest cost a fraction of their triangles, for more
# draws on the processor: for a game the card bounds. A shadow's edge is that level's
# (left out or false: the picture's level in every map). A `Ground`'s squares are drawn into
# each map as finely as its pixels ask for, too.
# A rigged level must have its model's joints (E0491); `frost check` says (W0462) of a level
# painted with other materials than its model, and (W0469) of a file called like a level
# that is never read (`gun-far.glb`, `gun.lod3.glb`).
# `impostor`: under what part of the picture's height a model of many triangles is drawn from
# pictures the cook makes of it (`frost reference ground`, Far pictures; 0: never).
# `ground`: how many pixels of the picture a coarser square of a `Ground` may move its
# surface (left out: 0.5). At 1 a rough land has up to a quarter fewer triangles.
[lods]
sizes = [0.25, 0.08]
far = 120
band = 0.10
impostor = 0.05
ground = 0.5

# Optional: which picture is shown where there are two of one. A model's texture may name a
# KTX2 picture (KHR_texture_basisu) and a plain one (PNG or JPEG). `use = "ktx2"`, or the
# table left out: the KTX2 one, held in the device's blocks, a quarter of the graphics
# memory. `use = "plain"`: the plain one, the pixels as drawn; no `.ktx2` file is loaded or
# exported and the player carries no reader for them. `plain` and `ktx2` say it for one
# file whatever `use` says: a model, or a sprite's `.ktx2` picture. A KTX2 picture with no
# plain one, where plain is asked, is E0539: give it one, or name its file in `ktx2`.
# `frost export` and `frost check --costs` say what the pictures take either way.
[pictures]
use = "plain"
ktx2 = ["art/hull.glb"]
# Optional: "blocks" cooks every sprite's and tilemap's picture and every atlas into a KTX2
# file of blocks, made into the device's own as the game loads (ASTC, BC7, ETC2): a quarter
# of the graphics memory. Kept as its pixels: a picture blocks would change visibly (40 dB
# with `filter = "linear"`, 8 levels with "nearest", which keeps pixel art crisp), one
# `plain` names, one a lit game draws with its normal map, a light's cookie or a sky, and
# one a scene's `Repeat` runs past a side of that is no multiple of 4 pixels; `ktx2` makes
# one into blocks whatever they change (a `Repeat` past such a side of it is then `E0557`,
# as is one a script adds). Left out: the same, but a picture under 256 by 256 pixels keeps
# its pixels, so a game of small pictures ships no KTX2 reader. "plain": every picture's
# pixels. A `.ktx2` picture is always held as its blocks.
# sprites = "plain"
# Optional. "blocks" cooks each PNG or
# JPEG picture inside a model into a KTX2 file of blocks with every level (a colour in sRGB;
# a normal map, metal and roughness, occlusion as linear data), made into the device's own as
# the game loads: a quarter of the graphics memory. Kept as its pixels: a picture blocks
# would change past 40 dB, one whose side is no multiple of 4 pixels, and every picture of a
# model `plain` names (or all with `use = "plain"`); a web or phone export ships a JPEG so
# kept as the JPEG it is, and any other, or one over 2048 on a side, as a PNG. Each is held
# to it by what it is: a colour at 40 dB, a normal map within 2 degrees on average, other
# data at 36 dB. "small": the same, but its colour pictures in ETC1S, a fifth of the bytes
# to download or less and visibly blockier (smudged 4 by 4 squares on flat colour; held at
# 30 dB). Left out: "plain".
# models = "blocks"

# Optional: which compiler an export takes C# to. Left out: .NET (Fusion's speed is still
# to be measured). `fusion = "native"`: Fusion's code, with no .NET in the game, for a
# game Fusion compiles whole (every method of every script: `frost check` says), and on a
# desktop a mixed game's marked `[FusionCompile]` scripts; `FROST_FUSION_NATIVE=1` for one
# export. `fusion = "dotnet"`: .NET for every export, the web too; `FROST_FUSION_NATIVE=0`.
# `web`: how a web export makes C# that .NET runs in the page. Left out:
# compiled ahead of time when .NET's tools for WebAssembly are here (`--fetch` gets them),
# interpreted otherwise. "interpreted" always interprets (as `FROST_CSHARP_AOT=0`), "ahead"
# is an error without the tools (as `FROST_CSHARP_AOT=1`), "simd" is "ahead" with .NET's
# code for WebAssembly's SIMD kept (0.3 MB more with gzip).
[csharp]
fusion = "native"
web = "interpreted"

# Optional: the picture. Left out: 960 by 540 and 0x15171c. A window may be any size: the
# frame keeps its shape, with the background beside it. A recording says the frame it was
# made in (`[input] frame`), so it comes to the same checksum anywhere.
[window]
# Optional: the most pictures drawn a second, 1 to 240; left out, or 0, as many as the
# display shows. Steps stay 60 a second; no run with no window and no checksum changes.
# A script reads and asks it with `frame.fps`. A phone shows a game at most 60 a second
# unless this asks for more, up to 120.
fps = 30
# Optional: false shows a picture as soon as it is drawn, with no wait for the display
# (the cap, if any, then paces them). Left out: true. A browser tab always waits.
vsync = true
# The frame in pixels, each side from 1 to 4096; one world unit is one pixel, the origin
# is the bottom-left corner, x grows to the right and y grows up.
size = [960, 540]
# The colour behind everything, as 0xRRGGBB.
background = 0x15171c
# How every picture is sampled when a sprite shows it at another size than its own:
# "nearest" keeps pixels sharp, for pixel art; "linear" blends them. Left out: "nearest".
filter = "nearest"
# How a phone holds the game: "landscape", "portrait" or "any"; left out, landscape when
# the written frame is wider than tall.
orientation = "landscape"
# What the frame does on a screen of another shape: "letterbox" (the desktop profile's)
# keeps `size`, with background bars beside it; "fill" takes the screen's shape (a phone's
# safe part), the height kept and the width grown, or a tall frame's width kept.
# `frame.size()` reports that frame; anchored UI follows its edges and cameras see more. With a
# `[net]` table it is `size` on every screen, and "fill" draws the world on round it.
fit = "letterbox"
# Where the frame stands on a phone: "inside" (the desktop's) keeps it inside the safe
# area, clear of the notch, island and home bar, the background colour beside it; "under"
# (the phone profile's) makes it the whole screen: the world and screen things run under
# them, `frame.safe()` says how far in they reach (in the frame's units, input as the frame
# is: `[input] safe`; taken when the game starts, not again when the phone turns), and
# anchored UI keeps clear of them unless `Anchor.bleed`.
safe = "inside"
# Optional: true draws the world pixel-perfect, `size` being its pixels: the frame is
# shown at a whole number of the screen's pixels to each of its own, the background
# beside it, and every thing without `Screen` as at the frame's own pixels, its camera
# and edges on whole units, turned and scaled sprites stepped there. `Screen` things are
# drawn at the screen's pixels. Not with `fit = "fill"`, nor in 3D. Left out: false.
pixel = false
# Whether an exported game starts with "Made with Coldwave": the engine's mark for 1.5
# seconds, which a tap or a key skips, fading into the game's first frame. The game is
# not stepped under it, so no checksum changes; `frost dev` and `frost run` never show it. Left out: true.
splash = true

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

# Optional: what only an iOS app says. `local_network` is the sentence iOS shows when a
# game with [net] first reaches another device on the local network
# (NSLocalNetworkUsageDescription); left out, "NAME plays with other players on your
# network.". `icon` is a layered icon made with Icon Composer, the `.icon` folder it saves,
# which the iPhone shows in place of [export] icon, in each of its looks; Android still
# shows [export] icon.
[ios]
local_network = "Find a friend's phone on this Wi-Fi to duel."
icon = "art/AppIcon.icon"

# Optional: the key `frost store build android` signs the .aab and the apk with, which
# Google Play knows the app by: the keystore's path from the project file's folder (keep
# it outside the game's folder, and keep a copy: a lost key loses the app) and the key's
# alias. Its password is never written here: the signing tools read it from
# FROST_KEYSTORE_PASSWORD.
[android]
keystore = "../keys/release.keystore"
key = "release"

# Optional: how the game is played over a network by rollback (the
# protocol's net.host, net.join and net.run). How many players it has is
# [input] players, 2 to 8 for a network, 16 through a relay. Left out: as written here.
[net]
delay = 2        # how many steps a player's input waits before its step, 0 to 8
window = 8       # how many steps may be played on predicted input and so played again, 1 to 16
sync_every = 30  # how many steps apart the peers compare the world's checksum, 1 to 600
wait_ms = 10000  # how long a silent player is waited for, 1000 to 60000
# start = "court.toml"          # the first scene
# address = "192.168.1.7:7170"  # with no relay: the host's
# begin_with = 2                # players in when it begins. Left out: all
# Over the internet, and in a browser: the relay whose rooms `net.host()` makes and
# `net.join()` finds. Needs the project's `id`.
# relay = "wss://relay.example.com"   # its address; a desktop reaches it by UDP 7777
# relay_key = "64 hex digits"         # its public key, which `frost relay --public-key` prints
# late_ms = 100   # how long the relay waits for a player's input once the others' is there, then takes what they held last: 20 to 10000

# Optional 3D `sound.play` range for `at`, linear between the two. Per-play `near` and
# `far` override these defaults.
[sound]
near = 2   # full within this many metres of the viewing camera
far = 30   # silent past this many metres
# Optional, in any game: a limiter on everything heard. Many sounds at once are turned
# down together for as long as they would sum past this part of full scale, where with
# no limit a sum over 1 is cut off, which crackles (`W0438`). The sum is then heard 5 ms
# later. Left out: no limiter. A browser's page has none yet and plays the sum as it is.
# limit = 0.8

# Optional: physics. Left out: as written here.
# A game has the physics when it has this table (empty will do) or a scene gives an
# entity one of its components. One whose scripts alone make colliders needs the table.
[physics]
gravity = [0, -980]  # pulls on dynamic bodies, in units a second squared
# How many world units are a metre to the simulation, 1 or more (lower it for a game of
# small pixels).
unit = 32
# How many smaller steps the solver takes in one fixed step, 1 to 16 (more is stiffer and
# slower).
substeps = 4
# A 3D game's only, 0 to 16 (left out: 0): how many worker threads a step's physics runs
# on beside the stepping thread, the same bits on any number. They are the program's one
# pool of workers, shared with everything else that uses threads. A step uses as many of
# them as its work fills (its awake bodies and their contacts), and a small one runs on the
# stepping thread alone, as workers would slow it. A
# machine with fewer cores runs on its cores less one, and `frost check` says so. A web
# export gets a threaded player beside the plain one, which a page its host serves
# cross-origin isolated plays on its threads, any other on one. Measure with the
# `workers` example of frost_physics. `FROST_PHYSICS_WORKERS=N` overrides this
# in the CLI with N total threads, including the stepping thread.
# threads = 0

# Optional: navigation, the grid `nav.request` finds paths on, baked from the colliders
# that never move. Left out: as written here. A game with this table has the physics.
[navigation]
cell = 8       # how many world units a cell of the grid is across
radius = 8     # how far a walker's middle stays from a collider, in world units
budget = 4096  # how many cells the searches of one step look at, and one search at most
# A 3D game's table is what gives it paths at all: with it (an empty one will do) the
# game has a mesh baked from its colliders, and `frost export` builds 3D navigation into
# its player. There a cell is 0.2 across (and half that high), `radius` is 0.3, `budget`
# counts the mesh's polygons, and three more keys say what an agent is:
# height = 1.8  # how tall an agent is: it walks only where that much is free overhead
# climb = 0.45  # the highest step an agent walks up or down
# slope = 40    # the steepest ground an agent walks, in degrees from level, 0 to under 90

# Optional frame graph. Omitted: all layers into `frame` in 2D; sky if present,
# meshes, then layers in 3D. Named `targets`: `format` "rgba8" (default), "rgba16f"
# or "depth"; `size` "frame" (default), "frame/N" (N 2..16), or a pixel side length.
# Each named pass writes `into` a target (default `frame`) and either draws or runs
# an effect on its `read` targets. Draws: "layers", from `from` to `to` inclusive
# (default all); in 3D, "meshes" (lit, tested against its `depth` target) or "sky"
# (the world's Sky over the target; put before meshes). First writes clear; work
# never reaching `frame` is dropped. `render.passes` lists the running graph.
# "outline": a ring round what layers `from` to `to` draw, laid over its target; put it
# before the pass that draws them (a 2D game's High contrast). `ink` is the colour of its
# line (0x14151c). `rim` is the colour round the ink (0xffffff). `widths` is how far the
# ink and the rim reach out, in points at any zoom ([2.5, 4]). A shape fainter than its
# `threshold` (0.55) gets none. A `Pass` gives it `strength` alone, 0 to 1: at 0 it draws
# nothing.
# Effects: "copy"; "resample" (copy to another size, smoothly); "bright", above `threshold` (0.6); "blur"; "add", second target
# added `strength` times (1) to first (float targets keep values above 1); "panini", distance `strength` (0 none),
# bending a wide 3D view to fill, keeping its middle. A `Pass` sets numbers each frame.
# `bright` into rgba16f keeps radiance above a nonnegative threshold, including 1.
# Into rgba8 its threshold must be below 1; it normalizes by (1 - threshold).
# Between rgba8 targets (those read and the one written) bright, blur and add count in whole
# levels (0..255), so the bytes are the same on every GPU and in a browser. `bloom` is such a
# graph. add's strength is then held to -64..64. With a float target they keep
# floats, and add reads between pixels.
# "aces": exposure `strength` (default 1, nonpositive 0), then ACES fitted curve,
# then sRGB. Requesting it enables linear mesh/sky output above 1 into rgba16f,
# including emission, fog and blending. Without it, existing graphs stay unchanged.
# Draw sky/meshes into rgba16f, read that with aces, draw layers afterward (UI/text
# unchanged). WebGL2 needs renderable/filterable/blendable
# half-float support (E0208 otherwise). frame.at names presentation unread.
# `materials` (alone or with passes): `vertex`, `fragment` and/or `light` WGSL
# files for Mesh (see Meshes); in a graph with no meshes, a `fragment` alone for the
# things with a `Material` (see Sprites). One not compiling here or in a browser
# (`a * b ^ c` needs brackets there) is refused at load (E0456). A name a file declares is its
# own, even one of the engine's. `on = ["Leaf"]`: the models' own materials whose parts it
# draws where nothing names it one. `reach` (metres, with a `vertex`): how far the `vertex` moves a
# point at most; a mesh that far out of the picture or a shadow map is then left out of it,
# as every other mesh is. With none, a mesh drawn with a `vertex` is in every one, wherever
# it is (a `Scatter`'s cells go by their models at rest): give it in a large world.
# `bloom = { threshold = 0.85, strength = 1.5 }` (defaults; alone or with materials)
# softens brightness above threshold (0..1), adding it strength times. Generated
# passes `bright`, `soften`, `bloom` accept Pass numbers. All 2D blooms; in 3D,
# sky/meshes bloom, overlay layers do not. Custom passes cannot use this shorthand:
# place bright/blur/add there yourself.
# `ao = { radius = 1, strength = 1 }` (defaults; 3D, alone or with any of the above,
# custom passes included): ambient occlusion. Where surfaces within `radius` metres
# (0..100] close a point in (a corner, a crate on a floor), the ambient light and the
# sky a metal mirrors darken, up to `strength` (0..1). Sun, lamps, shadows, emission
# and layers are untouched. It adds passes `ao_seen`, `ao_occlude` (a Pass sets radius
# and strength) and `ao_soften` before the first meshes pass, with targets `ao`,
# `ao_distance`, `ao_depth`, `ao_rough` (`ao` and `ao_rough` half the frame each way,
# brought back to each pixel by its distance). `ao_seen` fills the meshes' own depth, not
# `ao_depth`, unless `msaa = 4`: what it hides is not lit. Fixed sample pattern: no shimmer, one
# picture every run. Screen-space: what is hidden or off screen shades nothing; see-through and
# masked parts shade nothing. frame.at names it unread.
# `taa = { strength = 1 }` (defaults; 3D, alone or with any of the above, custom passes
# included): temporal anti-aliasing, which stops small lights and lines thinner than a
# pixel flickering as the camera moves. Each frame is drawn a part of a pixel aside
# (eight places), and pass `taa` mixes it into what it kept, found again by each surface's
# own motion (the camera's, a script's, a pose's, a swing's, fur with its skin), held to the
# colours round it, and let go when the camera cuts, for a thing that just came and for what
# one uncovers as it moves on; `strength` (0..1) is how much of it stays (1: a thirty-second new
# where things stand, up to 0.15 where they move). Adds `taa`
# after the first meshes pass (target `taa_steady`, which later passes read in its
# place), `taa_seen` (target `taa_distance`, `taa_depth`) unless `ao` gives the distance,
# and, for meshes drawn into `frame`, `taa_scene` and the copy `taa_shown`, to the
# engine's passes or the game's own alike: a game does not place `taa` by hand (its
# passes cannot draw a `distance`, but read one: see `effects`). What a material's
# `vertex` moves by the clock is followed too; see-through things, specks and rain have no
# motion of their own and are kept shorter. Nothing to declare; at most 4,095 posed parts a
# frame are followed, the rest by the camera alone.
# `ssr = {}` (3D, beside `taa`): screen-space reflections. Each lit surface smoother than
# roughness 0.6 follows its reflection through the picture `taa` kept the frame before,
# tested against that frame's distances, and shows what it hits in place of the sky's
# reflection, softer as it is rougher, fading at the screen's edges and where it misses
# (off screen, behind what nothing shows): there the sky stays. Adds no pass or target. A
# material with pictures of its own traces none, nor a painted ground.
# `baked = { spacing = 1, rays = 256, glows = 256, bounces = 3, from, to, moving = [] }` (3D): light
# bounced round the still meshes (sun, lamps, sky, ambient, glowing materials), baked at
# load into probes `spacing` metres apart (box `from`/`to` [x, y, z], else round the meshes)
# added to the ambient light and the sky's, those times the share a probe sees; `moving`
# names things left out; what stands nearer a lamp than a hundredth of its range, as its
# bulb does, shades none of its light;
# `boxes = [{ from, to, spacing }]` (up to 3) are denser grids where the camera goes.
# `reflections = [{ at, from, to }]` (up to 8) or `"auto"`: reflection probes, each what
# is seen from `at` in every way, baked with the light, in four levels from sharp to rough,
# and read box-projected onto its box `from`/`to` (`at` inside it), the smallest box first,
# fading over its edge; a smooth surface shows them where `ssr` finds nothing (off screen,
# behind) and in place of the sky's reflection without `ssr`. `"auto"`: one a denser box,
# then the grid in cells up to 8 m, larger when that is more than the eight in all.
# `live = { probes = 64, rays = 128 }`: the light kept up as the game plays, `probes`
# traced again a step (1..4096; rays 16..1024) with the lights, sun and sky of the frame
# and the `moving` things where they stand, each half way to what it found, and a
# reflection probe four rows a step: a lamp moved or a door opened changes the room's
# bounced light over a few rounds. On the card where the device has compute (desktop,
# WebGPU), on the processor in WebGL2; never the checksum. `render.reflections` traces
# every reflection probe again at once.
# `visibility = true`: each probe keeps the face it sees each way (an 8 by 8 octahedral
# map), and a point weighs the eight probes round it by whether they can see it, so light
# does not leak through a wall thinner than `spacing`, nor under its foot. 512 bytes a
# probe more; off unless asked.
# Open land (a `Ground` or a `Scatter`, no box written): nothing is baked before play; the light
# is worked out round the eye in four grids, the finest `spacing` apart, each 4 times the last
# (`live` says how much a step); `visibility` and `reflections` want a box.
# Kept in the cook cache by everything it read; `frost export` writes `SCENE.baked`.
# frame.at names its share `baked`, and reflection probes unread. Over 256, 64 and 256
# probes along x, y and z (with `visibility`, about 50 by 50 along x and z): E0484.
# `mirror = { y, materials = ["floor"], size = "frame/2" }` (3D, alone or with
# any of the above): a flat mirror in the plane at height `y`. The parts painted with the
# models' `materials` (by their files' names) that lie in it (within 2 cm) facing up show
# what stands above it, in place of the sky's reflection, by their colour, metal and roughness at the angle seen; softer as they
# are rougher (for near-mirrors, roughness up to about 0.1). Adds pass `mirrored` (the
# meshes from the eye mirrored in the plane, one sample, no ao, no specks; what is under
# the plane cut away) before the first meshes pass, targets `mirror` (`size`) and
# `mirror_depth`. Only the plane facing up. A part drawn with a material with pictures of its
# own shows none. frame.at names it unread. `Pass = { of = "mirrored", on = false }` rests
# it as a script says.
# `effects` (up to 8): `name = { file = "x.wgsl", reads = 1 }` (1 or 2). The file's
# `fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32>`
# returns colour at pixel centre `at` in target `size` (pixels), in the target's encoding.
# Read helpers: one(px), two(px) (whole pixels, same bytes across backends),
# under_one(at), under_two(at), one_size(), one_soft(uv), two_soft(uv) (between pixels:
# devices may round a level apart), lens(). `read = ["scene", "distance"]` (3D, `distance`
# last, not one of your `targets`): ahead_at(under_two(at)) is how many metres ahead the
# surface at `at` is, a thousand million where there is none: for a mist or a
# scan. Fade over a stretch of metres, never cut hard at one distance: with `taa` it moves by
# part of a pixel each frame. See-through things and specks are not in it. `ao`, `taa` or an
# `Outline` draw it already; without them pass `effect_seen` draws the meshes once
# more (0.3 ms in a field of reeds at 1920x1080, M4 Max). Constants: WHOLE_LEVELS (the targets read
# and written are all rgba8), BRIGHT_FLOAT (the one written is float). No clock: animate via Pass numbers;
# `numbers()` gives its `p0..p7` as two vec4s. `pictures = ["art/lut.png"]` (up to 2):
# its own pictures, read as picture_0, picture_1 (picture_sampler repeats), as a material's;
# textureLoad reads whole texels, the same bytes on every backend. Compilation errors, a
# browser's too, name file/line (E0456).
[render]
# HDR resolves rgba16f before aces, then UI.
# msaa = 4        # default 1; sky/meshes first, resolve before effects/UI. 
# scale = 0.75   # 0.5 to 1; default 1. A 3D game's scene is drawn at that much of the frame each
#                # way and brought to it smoothly; a last pass of layers (interface, text) stays at
#                # the frame's pixels. Targets sized by the frame
#                # follow; picks stay in the frame's units. A script reads and asks it: `frame.scale`
#                # A window past 2560 by 1440 pixels (a page, a desktop player's) draws the scene
#                # with no more, and fewer while the card is behind; `frame.scale` reads what was asked
# shadows = false # no light casts a shadow, whatever its `shadows` says. Left out: true
# cascades = 2    # a sun's map is split into this many cascades at most (1 to 4), whatever
#                 # its light says. Left out: as the light says
# lights = 32     # point and spot lights a frame is lit by at most (1 to 144), the most
#                 # light first; past 16 each pixel adds only those that reach it, and only
#                 # the 16 strongest cast shadows. Left out: 144
# cull = true     # follow glTF sides. Left out: false
# samplers = true # follow glTF filters. Left out: false
# sky = { size = 512 } # texels a side a pictured sky (Sky.picture) is seen at, 64 to 1024 and no
#                      # more than half its width. Left out: 512. Its light is the same
#                      # whatever this is. The sky's float atlas on the device: 1.5 MB with no
#                      # picture, 5.8 MB at 512, 19.9 MB at 1024, and twice that again in memory
#                      # for each sky held.

targets = { scene = {}, glow = { size = "frame/4" }, soft = { size = "frame/4" } }
passes = [
    { name = "world", draw = "layers", to = 99, into = "scene" },
    { name = "bright", effect = "bright", read = ["scene"], into = "glow" },
    { name = "soften", effect = "blur", read = ["glow"], into = "soft" },
    { name = "bloom", effect = "add", read = ["scene", "soft"] },
    { name = "ui", draw = "layers", from = 100 },
]

# Quality tiers: each a name for keys of this file written otherwise for the game drawn in
# it. A game starts in none; a script asks for one, all its keys at once, with
# `frame.tier("low")`, and a player's choice is a name in a save. At most 16. In no checksum
[tiers.low]
fps = 30         # `[window] fps` in this tier
scale = 0.75     # `[render] scale` in this tier
msaa = 1         # `[render] msaa` in this tier
bloom = false    # false: the file's `[render] bloom` is not drawn in this tier. Left out: it is
ao = false       # false: the file's `[render] ao` is not drawn in this tier. Left out: it is
shadows = false  # `[render] shadows` in this tier: false, no light casts a shadow
cascades = 1     # `[render] cascades` in this tier: a sun's map in one, its cascades left out
lights = 32      # `[render] lights` in this tier

[input]
actions = ["move_x", "jump"]   # the names scripts read input by
players = 2                    # how many players have input, 1 to 16. Left out: 1
# Optional recorded input. Each stretch lasts `steps` fixed steps and holds the listed
# actions at the given values, from -1 to 1; an action left out is at rest (0).
# `player` says whose input it is; left out, player 0. Each player's stretches are
# played in the order written, one after another, from step 0, alongside the other
# players'. After a player's last stretch that player's actions are at rest.
# To replay binding hints, player = { id = 0, device = "pad" } selects pad labels;
# a numeric or omitted player selects keyboard labels. The last device stays held.
# `captured = true` in that table: the device held the player's pointer captured.
# `person = false` there: nobody played the player, as an online seat no one has
# (`input.person`); left out, player 0 and each player a key, a finger or the pointer is
# bound to has a person, and no other.
# `input.history` returns a played session in exactly this form.
recording = [
    { steps = 20 },
    { steps = 55, move_x = 1.0 },
    { steps = 2, move_x = 1.0, jump = 1.0 },
    { player = 1, steps = 77, move_x = -1.0 },
]
# Optional: the saves the recording starts from, each slot with its table.
saves = { profile = { best = 120 } }
# Optional: the frame the recording was made in, when that is not `[window] size` (a game
# that fills, played on a phone): it is replayed in that frame, and `input.history` writes
# it. Left out: `[window] size`.
frame = [1060, 540]
# Optional: the frame's safe insets the recording was made with (left, right, top,
# bottom, in its units; `frame.safe()`), written by a run under a phone's notch and
# `frost run --safe`. Left out: none.
safe = [62, 62, 0, 21]
# Optional: what the system said to the run, at the steps that read it; input.history
# writes these too. Step numbers start at 1, in order; several events may share a step.
# "away" and "back": focus or visibility lost and back. "reshaped": a phone turned, with
# the frame's safe insets from that step on (`safe`, as above). "memory": the system
# warned that memory is low. "pad_came" and "pad_gone": a gamepad came to a player's seat
# or went from it (`player`, from 0). "page": the web page of a player said `name` with the
# value `said` (`events("page")`); "token" with `{ user, owned }` is what a relay says of a
# player's connect token.
activity = [{ step = 10, event = "away" }, { step = 20, event = "back" }, { step = 30, event = "reshaped", safe = [0, 62, 0, 21] }, { step = 40, event = "pad_gone", player = 0 }, { step = 50, event = "page", player = 0, name = "colour", said = { hue = 3 } }]
# Optional: script reloads, each after the steps run before it, with the script's new
# code; input.history writes these, and a replay swaps the code in before the next step.
reloads = [{ step = 120, script = "main.luau", source = "function step(dt) end" }]
# Or the name of a file that holds those keys and nothing else, as `input.history`
# returns it: recording = "run.toml". It is read when the game is first stepped on
# its recording (`frost run`, a test) and by `frost check`; a window or a web page plays
# live input and never reads it, and an export does not copy it.

# Optional: the keys that drive the actions when the game runs in a window (`frost dev`,
# the player) or in a browser. A key is named by what a US keyboard prints on it:
# "A" to "Z", "0" to "9", "Space", "Enter", "Tab", "Escape", "Left", "Right", "Up",
# "Down", "PageUp", "PageDown", "Home", "End", "Insert", "Delete", "Backspace", "F1" to
# "F12", "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft",
# "AltRight", "CapsLock", "BracketLeft", "BracketRight", "Semicolon", "Quote", "Comma",
# "Period", "Slash", "Backslash", "Minus", "Equal", "Backquote", "Numpad0" to "Numpad9",
# "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal",
# "NumpadEnter" (a key's place, whatever the layout prints on it, as a browser's
# KeyboardEvent.code; one the system or the browser keeps, as F5, Ctrl+W, Cmd+Q or
# Alt+F4, may never reach the game), and the
# pointer's buttons "MouseLeft", "MouseRight", "MouseMiddle" (a finger
# on a touch screen is "MouseLeft"). "Back" is Android's Back, its button or a swipe in
# from the screen's edge: a game that binds it stays, one that does not is left,
# as by any app's Back. A gamepad is written the same way: its buttons
# are "PadA", "PadB", "PadX", "PadY" (A at the bottom), "PadL1", "PadR1", "PadL2",
# "PadR2", "PadSelect", "PadStart", "PadL3", "PadR3" (the sticks pressed), "PadUp",
# "PadDown", "PadLeft", "PadRight", and a stick is an axis by its name alone:
# "PadLeftX", "PadLeftY", "PadRightX", "PadRightY", with right and up as 1. The
# pointer's motion this step is "MouseWheel", "MouseWheelX" (notches) and "MouseDeltaX",
# "MouseDeltaY" (the frame's pixels), each an axis by its name alone, not held. A player's
# pad is the one with the player's number. A key name alone is a button for player 0: 1 while the key is down. A table
# is a button (`key`) or an axis (1 while `positive` is down, -1 while `negative`
# is), for `player` (left out: player 0). A list of them binds it for several players
# on one keyboard, or gives one player several keys: any of them
# presses a button, and an axis is the sum of its bindings, held to -1 to 1. Over a network
# a player with nothing bound to them (no key, pointer or finger) has player 0's bindings at
# their own machine: bind for player 0 alone and everyone online plays with the same keys.
#
# An action bound to nothing here gets keys by its name: move_x/x/turn A,D, Left,Right,
# PadLeftX; move_y/y/walk S,W, Down,Up, PadLeftY; jump Space, PadA; fire/shoot/attack J,
# PadX; use/interact E, PadY; dash/run/sprint ShiftLeft, PadB; pause/menu Escape,
# PadStart, Back; start Enter, PadStart; accept/confirm Enter, PadA; back/cancel
# Backspace, PadB, Back. A game that binds Back nowhere has it added to its pause or menu
# action with keys of its own (else `[ui] back`'s, else back or cancel), so a phone's Back
# pauses a game that rebinds pause.
#
# Optional, beside `actions`: the two actions that are told where the pointer is (the
# mouse, or a finger): pointer = { x = "aim_x", y = "aim_y" }, for `player` (left out:
# player 0). Each is an axis like any other: x is -1 at the frame's left edge and 1 at its right, y is -1 at the
# bottom and 1 at the top, and a pointer outside the frame is at the nearest edge. In
# frame units that is (x + 1) / 2 * width and (y + 1) / 2 * height.
#
# Touch controls with nothing written: made from the actions and their keys, the same
# every time. Axes (two keys, or a pad's stick) are a stick on the left (`_x` with `_y`,
# else one across with one up), a second stick on the right; a `pointer` with an action
# on "MouseLeft" an aim pad on the right; the mouse's motion (`MouseDeltaX`, `MouseDeltaY`)
# the right half a look surface, a finger dragged there the mouse moving, its buttons a row
# above it; other buttons large ones on the right; pause
# (or menu) a small button in a top corner, placed clear of what the screen shows; [ui]
# accept and back the same, only while a menu's button shows; other menu actions (start,
# restart...) none. Drawn once a finger touches (from the start on a phone). A finger on
# one is not the pointer; one on a shown UI node is the pointer's. Move one with
# `[input.touch]`: `jump = "left"`, "right", "corner" or "none"; `tint = "#88c0d0"`
# colours them all. `frost check
# --explain-touch` prints them as `fingers`; `frost run --touch` draws them on shots.
#
# Optional: finger slots for a touch screen, up to 8 (in place of the made ones;
# `fingers = []` for none), each a `region` and three declared
# actions: fingers = [{ region = { x = -1, y = -1, w = 1, h = 2 }, x = "move_x",
# y = "move_y", press = "move" }] (that region is the left half), for `player` (left out:
# player 0). A region is in the units of the pointer's place: x, y its corner nearest -1,
# -1, then its width and height, the whole frame being 2 by 2; the frame is the game's own,
# as the pointer's is, and a finger over the bars beside it is at its nearest edge. A
# finger that comes down takes the first free slot, in the list's order, whose region holds
# its place (regions may overlap), and keeps it until it lifts, wherever it goes: the slot's
# `x` and `y` hold its place, -1 to 1 like the pointer's, and `press` is 1 while it is down.
# A finger in no free slot's region is no slot's, nor, in a game with a `pointer`, is one
# that lands on a shown `Button`: that finger is the pointer's alone (with no `pointer`
# the slot keeps it, its one way into the game). Slots are actions, so a recording, a test
# and a protocol client play them as they play keys. The first finger is still also the
# pointer with "MouseLeft": a panel under a slot's region sees both.
# With `stick = 0.2` a slot's `x` and `y` are how far the thumb is from where it came
# down, over that fraction of the frame's height, kept within a unit circle; lifted, both
# are 0 (`press` may be left out). A slot with no `x` and `y` is a button: `press` alone.
# With `look = true` (no `x` and `y`) a slot is a look surface: its finger's way is the
# mouse's motion (`MouseDeltaX`, `MouseDeltaY`, in the frame's pixels), as a first-person game
# looks by dragging; a `press` is held while the finger is down.
# `shown = true` draws the slot: a disc with its `label` on it (left out: the name of its
# `press` action), or a stick's ring and the knob that follows the thumb, resting in the
# region's lower outer corner. A shown control is the size of a thumb, in points, inside
# the screen's safe area, translucent at rest and brighter while pressed, and never over
# a UI node that shows. It is part of the player's picture and of nothing else: no
# entity, not in the world, a checksum or a shot. `while_hidden = "panel"` draws a slot
# and gives it touches only while the node of that name is hidden, and `while_shown` only
# while it shows (a title's START, the stick of the play under it).
# `[input] controls = { color = 0xffffff, alpha = 0.35, size = 64 }` styles every slot:
# `size` is a button's width in points, and `alpha = 0` hides them all.
[input.keys]
jump = "Space"
move_x = [
    { negative = "A", positive = "D" },
    { player = 1, negative = "Left", positive = "Right" },
]
[input.touch]
jump = "left"
```

A file whose top-level `scene` key is not a table is a project. Any other file is a
bare scene: it is loaded with no scripts, no input actions and no components of its own.

Every game has parts of the engine's own besides those above: what a thing is under, which player it is shown to, what turns at a steady rate, and in a 3D game what follows another (a third-person camera), and how its model is posed.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Parent` | `of` | text | `""` | The name of the entity it is under. Under one with a `Transform` its own `Transform` is local to that one's; under a group (a named entity with no `Transform`) or nothing, in the world. Despawning that entity despawns this one. The tree shows siblings in the order the scene writes them; scripts walk things in the order they were made, and what is drawn over what is `layer`'s to say, never the tree's. Where it is in the world is drawn, picked, looked from (a `Camera` under a parent), heard (`sound.play` at it) and read by `placed` and world.entities; `get` reads its own fields. Under a parent flipped by a negative scale its turn is mirrored too. A `Collider` with no `Body` is held there too, moved and turned with its parents each step (its size is not scaled). A `Body`, `Mover` or UI `Node` under a thing with a `Transform` is refused, by the scene and at the next step after a script or an edit puts it there |
| `Parent` | `joint` | text | `""` | Local to this model node of `of`; empty keeps ordinary parenting. E0574 for a missing or ambiguous joint as a project loads; later it hangs from `of` itself (`W0474`). Uses the current pose, including Bone overrides |
| `For` | `player` | whole number | -1 | The one player it is shown to, from 0; -1: everyone |
| `For` | `except` | whole number | -1 | With no `player`: the one player it is not shown to (the body their camera is in) |
| `MouseLook` | `right` | text | `""` | The action that turns it right (E0617 if the game has none such) |
| `MouseLook` | `up` | text | `""` | The one that turns it up |
| `MouseLook` | `right_degrees` | number | 0.1 | Degrees for 1 of `right`; less than 0 turns left |
| `MouseLook` | `up_degrees` | number | 0.1 | Degrees for 1 of `up`; less than 0 turns down |
| `MouseLook` | `lowest` | number | -89 | The least pitch the script allows, degrees |
| `MouseLook` | `highest` | number | 89 | The most |
| `MouseLook` | `around` | text | `""` | The thing it goes round, by name; empty: turns on the spot |
| `MouseLook` | `height` | number | 0 | Metres above that thing's place it goes round |
| `MouseLook` | `walls` | whole number | 65535 | Collider layers it stays in front of as it goes round |
| `MouseLook` | `on` | true or false | true | False while the script does not turn it by the look |
| `AtOnce` | `player` | whole number | 0 | Whose press, from 0 |
| `AtOnce` | `action` | text | `""` | The action whose press shows it (E0617 if the game has none such) |
| `AtOnce` | `sound` | text | `""` | The sound the script plays with it, of the project's `sounds` (E0617); empty: none |
| `AtOnce` | `volume` | number | 1 | That sound's volume at the press |
| `AtOnce` | `steps` | whole number | 3 | How many steps the script shows it, fewer than pass between two shots |
| `AtOnce` | `ready` | true or false | false | Your script writes it each step: whether a press would fire now |
| `Bone` | `of` | text | `""` | Skinned thing's name. One override entity per joint; give it Parent.of too to despawn it with that thing |
| `Bone` | `joint` | text | `""` | Unique model node name, including unweighted sockets; duplicates or matrix-only nodes are refused (E0574) as a project loads. While a game runs, a part that names a thing or joint not there never stops it: it is left out until it is, and `game.info` warns (`W0474`) |
| `Bone` | `qx` | number | 0 | Absolute local quaternion x; finite components, nonzero quaternion, normalised when sampled |
| `Bone` | `qy` | number | 0 | Quaternion y |
| `Bone` | `qz` | number | 0 | Quaternion z |
| `Bone` | `qw` | number | 1 | Quaternion w |
| `Bone` | `translation` | true or false | false | Override local translation too; otherwise keep the clip/rest translation |
| `Bone` | `x` | number | 0 | Absolute local translation x, metres; finite |
| `Bone` | `y` | number | 0 | Translation y |
| `Bone` | `z` | number | 0 | Translation z |
| `Tags` | `list` | text | `""` | The words, apart by commas or spaces: `"pushable, heavy"`. A tag is one whole word of it |
| `Spin` | `rate` | number | 0 | Degrees a second, anticlockwise seen from the end of its axis. In 2D it turns `Rotation.angle`, kept from 0 to 360 |
| `Spin` | `axis_x` | number | 0 | In 3D, the axis it turns about, in its own frame: x |
| `Spin` | `axis_y` | number | 0 | Its y |
| `Spin` | `axis_z` | number | 1 | Its z: about its own z, the way a 2D thing turns |
| `Follow` | `of` | text | `""` | The name of the thing it follows. Empty, or a name no thing has: it stays where it is |
| `Follow` | `back` | number | 6 | How far behind the thing it is, in metres |
| `Follow` | `up` | number | 3 | How far above the thing's place it is |
| `Follow` | `aim` | number | 1 | How far above the thing's place the point it looks at is: its shoulders, not its feet |
| `Follow` | `speed` | number | 5 | How much of the way to its place it closes in a second: 5 is a fifth of a second's lag. 0: at once |
| `Follow` | `walls` | whole number | 65535 | The collider layers it is kept in front of: a solid one between the point it looks at and its place puts it 0.2 in front at once, not eased (a ray; sensors and the thing it follows are not seen). 0: none |
| `Follow` | `x` | number | 0 | 2D: right of the thing |
| `Follow` | `y` | number | 0 | 2D: above the thing |
| `Follow` | `speed_y` | number | -1 | 2D: `speed` up and down, so a jump need not drag the frame: below 0 as `speed` |
| `Follow` | `dead_w` | number | 0 | 2D: the dead zone's width: the point framed moves this much about the frame's middle before the camera does |
| `Follow` | `dead_h` | number | 0 | 2D: the dead zone's height |
| `Follow` | `soft_w` | number | 0 | 2D: the soft zone's width: the point framed never leaves it, the camera moved at once if it would. 0: none |
| `Follow` | `soft_h` | number | 0 | 2D: the soft zone's height |
| `Follow` | `ahead` | number | 0 | 2D: seconds of its own motion the point framed is led by, eased by `speed`: the frame looks where it runs |
| `Follow` | `lead_x` | number | 0 | Engine-written lead along x, with `ahead`. Game state, in the checksum |
| `Follow` | `lead_y` | number | 0 | Engine-written lead along y |
| `Follow` | `was_x` | number | 0 | Engine-written x of the point framed a step before, with `ahead` |
| `Follow` | `was_y` | number | 0 | Engine-written y of the point framed a step before |
| `Follow` | `seen` | true or false | false | Engine-written: `was_x` and `was_y` hold a step's place |
| `Follow` | `within` | text | `""` | 2D: a thing whose `Collider` box or polygon (grown by its `Scale`, not turned) the frame is kept inside: a level's outline, a sensor that meets nothing. Wider than it, the frame is at its middle |
| `Follow` | `tag` | text | `""` | 2D: every thing whose `Tags` hold this word is framed with `of`: the camera frames the middle of them all |
| `Follow` | `fit` | number | 0 | 2D: eases the `Camera`'s `zoom` to keep `of` and those tagged `tag` in the frame with this margin, in units. 0: the zoom is the game's |
| `Follow` | `fit_most` | number | 1 | 2D: the most `fit` zooms in |
| `Shake` | `trauma` | number | 0 | 0 to 1. Set it on a hit: 0.3 a knock, 1 a blast |
| `Shake` | `recover` | number | 1 | Trauma lost a second |
| `Shake` | `most` | number | 8 | Units the picture moves at a trauma of 1 (3D: degrees turned) |
| `Shake` | `rate` | number | 15 | Turns a second |
| `Shake` | `seed` | whole number | 0 | Picks the shake: equal seeds shake alike |
| `Shake` | `time` | number | 0 | Engine-written seconds shaken, 0 if still |
| `Shake` | `x` | number | 0 | Engine-written: how far the picture is moved right |
| `Shake` | `y` | number | 0 | Engine-written: how far the picture is moved up |
| `Pose` | `clip` | text | `""` | The clip, by its name in the model (`assets.picture` lists them). Set it to play another: `set(thing, "Pose", "clip", "run")`, read it to know which plays. Empty, or a name the model has not, is the rest |
| `Pose` | `time` | number | 0 | Seconds into the clip. Set it to 0 to start again; left, a new clip goes on from the same moment. A clip that ends where it began goes round (each joint within a millimetre, two degrees and a thousandth of its size; `[poses]` `loop` says otherwise), any other holds its end, in the picture and in the joints `bone` reads and a `Parent.joint` hangs from alike |
| `Pose` | `speed` | number | 1 | How fast its time passes: 0 holds it. Less than 0 is 0 |
| `Pose` | `fade` | number | 0 | Seconds a change of clip mixes the pose it was in into the new one; 0 changes at once |
| `Pose` | `from` | text | `""` | Written by the engine: the clip a fade is from, empty when none runs |
| `Pose` | `from_time` | number | 0 | Written by the engine: that clip's time, going on under the fade |
| `Pose` | `blend` | number | 1 | Written by the engine: how far the fade has gone, 1 done |
| `Pose` | `was` | text | `""` | Written by the engine: the clip it played last step, which a change is seen against |
| `Pose` | `under` | text | `""` | Written by the engine: what a fade that another cut short still shows, under the clip `from`: a line a clip, the oldest first, of how much the next covers it, its time past `from_time`, and its name. Empty where a fade is let end |
| `Pose` | `then` | number | 0 | Written by the engine: the time it ended the last step at, which a fade starts from |
| `Pose` | `x` | number | 0 | Where in the blend its `clip` names it is: what the blend's `by` names, copied each step, or a script's |
| `Pose` | `y` | number | 0 | And the second number, for a blend by two |
| `Pose` | `stride` | number | 0 | Written by the engine for a blend with `phase_by`: the metres of ground a round of its mix covers, its clips' `speed` times `seconds` weighted |
| `Gait` | `idle` | text | `"idle"` | The clip below `walk_at` |
| `Gait` | `walk` | text | `"walk"` | The clip from `walk_at` |
| `Gait` | `run` | text | `"run"` | The clip from `run_at` |
| `Gait` | `walk_at` | number | 0.3 | Metres a second from which it walks |
| `Gait` | `run_at` | number | 3 | Metres a second from which it runs |
| `Gait` | `walk_speed` | number | 1.4 | Metres a second the walk clip was made to go at |
| `Gait` | `run_speed` | number | 4 | Metres a second the run clip was made to go at |
| `Gait` | `fade` | number | 0.2 | Seconds each change of clip fades over |
| `Gait` | `x` | number | 0 | Written by the engine: where it was last step, across |
| `Gait` | `z` | number | 0 | Written by the engine: and in depth |
| `Gait` | `seen` | true or false | false | Written by the engine: whether it has been seen a step yet |
| `Gait` | `speed` | number | 0 | Written by the engine: metres a second it went over the ground this step |
| `Foot` | `of` | text | `""` | The name of the posed thing whose foot it is |
| `Foot` | `joint` | text | `""` | The foot's joint in its model; the two above it are the leg |
| `Foot` | `weight` | number | 1 | How far the leg is bent to where the foot is put: 0 leaves the clips' pose, 1 is all the way |
| `Foot` | `lock` | true or false | true | Whether the foot is held where it touched down; false only puts it on the ground |
| `Foot` | `contact` | number | 0.12 | Metres over the thing's floor under which the clips have the foot on the ground |
| `Foot` | `still` | number | 0.6 | Metres a second under which a foot on the ground stands; faster, the clips are dragging it. For feet to stand while the body turns on the spot, more than the turn carries them at: 3.7 at 420 degrees a second, half a metre out |
| `Foot` | `hold` | number | 0.3 | Metres the body may leave a held foot behind before it is let go (a turn on the spot, a cut). Still held down by the clips, it steps after the body: lifted a quarter of this at most, it stands again where they put it |
| `Foot` | `ease` | number | 0.15 | How soon a foot let go goes back to where the clips put it: each step it closes the step's share of these seconds of what it is still off by |
| `Foot` | `drop` | number | 0.3 | Metres the body may be lowered so this foot reaches ground under the floor |
| `Foot` | `x` | number | 0 | Written by the engine: where the foot is put, across |
| `Foot` | `y` | number | 0 | Written by the engine: and up |
| `Foot` | `z` | number | 0 | Written by the engine: and in depth |
| `Foot` | `nx` | number | 0 | Written by the engine: the ground's up there, across |
| `Foot` | `ny` | number | 1 | Written by the engine: and up |
| `Foot` | `nz` | number | 0 | Written by the engine: and in depth |
| `Foot` | `cx` | number | 0 | Written by the engine: where the clips put it on the ground this step, across |
| `Foot` | `cy` | number | 0 | Written by the engine: and up |
| `Foot` | `cz` | number | 0 | Written by the engine: and in depth |
| `Foot` | `planted` | true or false | false | Written by the engine: whether it is held where it touched down |
| `Foot` | `seen` | true or false | false | Written by the engine: whether it has been seen a step yet |
| `Foot` | `stepping` | true or false | false | Written by the engine: whether it is stepping after a body that left it behind |
| `Hand` | `of` | text | `""` | The name of the skinned thing whose hand it is |
| `Hand` | `joint` | text | `""` | The hand's joint in its model; the two above it are the arm |
| `Hand` | `mark` | text | `""` | The node under it that lies on the point, such as one in the palm; empty, the joint itself |
| `Hand` | `to` | text | `""` | The name of the thing it holds; empty, `x`, `y`, `z` is a point of the world. One that is not there is refused (`E0574`) as a project loads, unless `weight` is 0, and let go while the game runs (`W0474`) |
| `Hand` | `on` | text | `""` | A joint of that thing's model to hold it by |
| `Hand` | `x` | number | 0 | Where on it, in its own frame (its scale too), across |
| `Hand` | `y` | number | 0 | And up |
| `Hand` | `z` | number | 0 | And in depth |
| `Hand` | `qx` | number | 0 | How the mark is turned on it, a quaternion: `qw = 1` alone, as the thing is turned; all 0, the wrist stays as the pose holds it to the forearm |
| `Hand` | `qy` | number | 0 | The same |
| `Hand` | `qz` | number | 0 | The same |
| `Hand` | `qw` | number | 0 | The same |
| `Hand` | `weight` | number | 1 | How far it goes there; set 0 to let go |
| `Hand` | `ease` | number | 0.15 | Seconds it takes to close from 0 to 1 and to open; 0, at once |
| `Hand` | `elbow` | number | 0 | Degrees the elbow is swung round the line from the shoulder to the hand |
| `Hand` | `stretch` | number | 1 | How many times as long both bones may get for a point out of reach: 1.1 is hardly seen |
| `Hand` | `held` | number | 0 | Written by the engine: how much of `weight` it has closed to |
| `Gaze` | `of` | text | `""` | The skinned thing whose head it is; empty, the thing itself |
| `Gaze` | `to` | text | `""` | The thing it looks at. One that is not there is refused (`E0574`) as a project loads, unless `weight` is 0, and let go while the game runs (`W0474`); empty, `x`, `y`, `z` is a point of the world, or with all three 0 it looks ahead |
| `Gaze` | `on` | text | `""` | A joint of that thing to look at. `E0574` for one it has not |
| `Gaze` | `x` | number | 0 | Where on it, in its own frame, across |
| `Gaze` | `y` | number | 0 | And up |
| `Gaze` | `z` | number | 0 | And in depth |
| `Gaze` | `most` | number | 65 | Degrees it turns to a side at most, and three fifths of it up and down; 0, it only blinks |
| `Gaze` | `turn` | number | 0.6 | The head's share of the way; the eyes do the rest. 0, the eyes alone |
| `Gaze` | `ease` | number | 0.4 | About how many seconds the head takes |
| `Gaze` | `weight` | number | 1 | How much of the turning is done; 0 leaves the pose as it is, and begins no blink |
| `Gaze` | `blink` | number | 4 | About how many seconds from one blink to the next; 0, none. When, and where the eyes wander, is each thing's own chance, the same in a replay: `World.Random` and `math.random` roll what they roll without it |
| `Gaze` | `yaw` | number | 0 | Written by the engine: where the eyes point from the head's pose, in degrees to its left |
| `Gaze` | `pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `head_yaw` | number | 0 | Written by the engine: how much of it the head has done |
| `Gaze` | `head_pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `yaw_speed` | number | 0 | Written by the engine: how fast the head goes |
| `Gaze` | `pitch_speed` | number | 0 | Written by the engine: and up |
| `Gaze` | `off_yaw` | number | 0 | Written by the engine: how far the eyes wander from it |
| `Gaze` | `off_pitch` | number | 0 | Written by the engine: and up |
| `Gaze` | `off_for` | number | 0 | Written by the engine: for how many seconds yet |
| `Gaze` | `blinked` | number | 0 | Written by the engine: seconds since the last blink began, less than 0 until the next |
| `Gaze` | `seen` | true or false | false | Written by the engine: whether it has looked a step yet |
| `Gaze` | `aimed` | true or false | false | Written by the engine: whether it looked at a point of the world last step, so that one that goes through 0, 0, 0 is not lost |
| `Acts` | `name` | text | `""` | Which `[acts.NAME]` it plays |
| `Acts` | `state` | text | `""` | The state it is in, written by the engine; write it to go there at once |
| `Acts` | `was` | text | `""` | Written by the engine: the state it was in last step |
| `Acts` | `since` | number | 0 | Written by the engine: seconds in this state |
| `Layer` | `of` | text | `""` | The thing's name; give the layer `Parent.of` too to despawn it with that thing |
| `Layer` | `from` | text | `""` | The joint it starts at: that joint and all under it (E0574 if the model has none). Empty: every joint |
| `Layer` | `weight` | number | 1 | How much of it is laid over |
| `Layer` | `additive` | true or false | false | Add the clip's change from its first moment (a breath, a recoil), not its pose |
| `Swing` | `joints` | text | `""` | Where its chains begin, commas between: `"ear.l, ear.r"` |
| `Swing` | `stiff` | number | 3 | Swings a second about the clips' pose: 0 hangs free, a cape 0.5, hair 2.5, ears 3, a belly 4 |
| `Swing` | `damp` | number | 0.3 | How soon it rests: 0 swings on, 0.25 is still after about two swings, 1 never swings past |
| `Swing` | `heavy` | number | 1 | How much of its weight pulls it down; less than 0 floats up. Hair modelled as a closed helmet: 0.1, `stiff` 1; at 0.5 it hangs straight down out of its shape |
| `Swing` | `cloth` | true or false | false | The chains hold each other, each the one named next, as a sheet; a ring of them (a gown) closes |
| `Swing` | `hold` | text | `""` | What nothing of it enters: joints with a radius in the model's metres, each a rod to the joint above, `"head 0.16, chest 0.2"`. A joint its model has not is one of the thing it hangs from (`Parent`), or of what that one does: hair that is a model of its own keeps out of its wearer's shoulders, and hung from nothing, out of nothing of theirs (`frost check` warns, `W0474`). One neither has is `E0574` as a project loads, and left out while a game runs. The body's own radius and half the cloth's thickness. For a helmet of hair, just less than its joints rest from the middle of the head: smaller, and the cheeks come through |
| `Swing` | `of` | text | `""` | The name of the thing whose model it swings; empty, its own |
| `Emitter` | `fired` | whole number | 0 | Engine-written total specks emitted, used to number them. Game state, in the checksum |
| `Emitter` | `seed` | whole number | 0 | Picks speck directions and speeds: equal seeds emit equal patterns |
| `Emitter` | `life` | number | 1 | Seconds a speck lives |
| `Emitter` | `speed` | number | 3 | Initial speck speed, units a second: between half and all of this value |
| `Emitter` | `spread` | number | 30 | Maximum degrees from the thing's up at emission: either side in 2D, all around in 3D. 180: every way |
| `Emitter` | `gravity` | number | 0 | Units a second squared a speck falls by along y: below 0 falls |
| `Emitter` | `size` | number | 0.2 | Initial speck width and height, in units |
| `Emitter` | `size_end` | number | 0 | Its size at the end of its life, grown or shrunk evenly to it |
| `Emitter` | `add` | number | 1 | How much a speck adds its light to what is behind it rather than covers it, 0 to 1 |
| `Emitter` | `fade` | number | 0 | How much of a speck is faded out by the end of its life, 0 to 1: 1 for a puff of smoke that thins away |
| `Emitter` | `soft` | number | 0 | 3D: 0 a square; above 0 round, its rim faded over that part of the way in: 1 for soft smoke |
| `Emitter` | `color` | whole number | `0xffd080` | Its colour as it leaves |
| `Emitter` | `color_end` | whole number | `0x000000` | Final colour: black fades an added speck out |
| `Emitter` | `layer` | whole number | 0 | 2D speck draw layer |
| `Emitter` | `model` | text | `""` | 3D: a model each speck is drawn as, in place of the square: its +z faces the eye, its picture is read, unlit |
| `Emitter` | `rate` | number | 0 | Specks it lets go by itself a second, a burst each step: no script. Past the most alive at once, fewer |
| `Emitter` | `owed` | number | 0 | Engine-written part of a speck `rate` has not yet let go. Game state, in the checksum |
| `Emitter` | `shape` | text | `""` | Where specks set off: `"point"` (empty) its place; `"circle"` in a disc `w` across and `"ring"` on its rim, going out from the middle within `spread`; `"box"` in `w` by `h`; `"line"` along `w`. In 3D flat about its up. `E0563`: another word |
| `Emitter` | `w` | number | 0 | The shape's width or diameter |
| `Emitter` | `h` | number | 0 | A box's height (depth in 3D) |
| `Emitter` | `drag` | number | 0 | How much of its speed a speck loses a second, smoothly: 4 stops a spark in about a second |
| `Emitter` | `radial` | number | 0 | Units a second squared out from the emitter's place, along where it set off (or the way it went): below 0 pulls in, and on through |
| `Emitter` | `vortex` | number | 0 | Degrees a second a speck's path turns about the emitter's place, anticlockwise (about its up in 3D): below 0 clockwise |
| `Emitter` | `turn` | number | 0 | A speck starts turned 0 to this many degrees (in 3D about the eye's line) |
| `Emitter` | `spin` | number | 0 | Degrees a second it turns, half to all of this, either way |
| `Emitter` | `trail` | number | 0 | Seconds of where it was drawn behind it, a ribbon thinning and fading to its tail (in 3D facing the eye). 0: none |
| `Emitter` | `depth_fade` | number | 0 | 3D: units before the surface behind a speck over which it fades out, so smoke meets a floor or wall with no hard line. Above 0 the game draws how far ahead each surface is. 0: none |
| `Emitter` | `glow` | number | 1 | 3D: its light times this; above 1 it glows in an HDR graph's bloom |
| `Emitter` | `lit` | number | 0 | 3D: how much it shows the light that reaches it in place of its own, 0 to 1: 1 for rain, snow, dust or smoke, bright in a lamp's light and dark out of it. From the sky, the sun and the view's 16 strongest lamps, with no shadows. 4,700 raindrops under six lamps: 0.3 ms of the card or less at 1920x1080 (M4 Max) |
| `Emitter` | `core` | number | 0 | 3D: how much its effect sheet's hot core (green) whitens it |
| `Emitter` | `shade` | number | 0 | 3D: how dark its sheet's halo (alpha) lies under it, 0 to 1, so a pale shape reads on pale ground |
| `Emitter` | `erode` | number | 0 | 3D: how much of it its sheet's dissolve map (blue) has eaten at its start, 0 to 1 |
| `Emitter` | `erode_end` | number | 0 | 3D: and at its end. Any of `core`, `shade`, `erode` set reads `image` as an effect sheet (red its shape) |
| `Emitter` | `face` | text | `""` | 3D: `"eye"` (empty) faces the camera; `"velocity"` runs along its flight; `"ground"` lies on the surface under it, its `turn` about up. `E0563`: another word |
| `Emitter` | `stretch` | number | 0 | With `face = "velocity"`: seconds of its flight it spans, tail to head |
| `Emitter` | `preset` | text | `""` | Starts it as an engine effect: `fire`, `embers`, `sparks`, `impact`, `scorch`, `dissolve`; what is written beside it changes it. `E0109`: another |
| `Emitter` | `sizes` | text | `""` | Its size over its life, keys spread evenly from start to end, straight between: `"2 6 0"`. Empty: `size` to `size_end`. At most 32 keys (`E0563`) |
| `Emitter` | `colors` | text | `""` | Its colour over its life, the same way: `"0xffffff 0xff8000 0x200000"`. Empty: `color` to `color_end` |
| `Emitter` | `alphas` | text | `""` | How much of it is left over its life, 0 to 1: `"0 1 0"` fades in and out. Empty: by `fade` |
| `Emitter` | `speeds` | text | `""` | Its launch speed over its life, as a share: `"1 0"` slows to a stop. Gravity and `radial` are not scaled |
| `Emitter` | `image` | text | `""` | A picture, or an atlas, each speck is drawn as, `size` wide, tinted by its colour (`0xffffff` leaves it). In 3D the speck square painted with it, unlit; `model` comes first. `"effects"`: the engine's effect sheet, frames `disc`, `flame`, `spark`, `streak`, `ring`, `crack`, `puff`, `burst` |
| `Emitter` | `frame` | text | `""` | The frame of the atlas `image` it shows |
| `Emitter` | `clip` | text | `""` | A clip of the project's `[clips]` each speck plays from its start, at the clip's `fps`, round again or held on its last |
| `Emitter` | `cells_across` | whole number | 1 | A sheet of cells in what a speck shows (its `image`, its frame or clip, or its `model`'s picture, whose uvs cover the top left cell), this many across and `cells_down` down, played once over its life, left to right and then down |
| `Emitter` | `cells_down` | whole number | 1 | The sheet's cells down, beside `cells_across` |
| `Burst` | `first` | whole number | 0 | First speck's number: emitter's `fired` at emission |
| `Burst` | `count` | whole number | 0 | Speck count |
| `Burst` | `seed` | whole number | 0 | The emitter's `seed` |
| `Burst` | `time` | number | 0 | Seconds since emission, engine-written |
| `Ribbon` | `to` | text | `""` | 3D: a `Ribbon` leaves a strip where its thing was. With `to`, between this thing and that one, each anywhere or under a model's joint (`Parent.joint`): a blade's grip and tip. Empty: `width` wide, facing the camera: a bolt's tail |
| `Ribbon` | `on` | true or false | true | Whether it takes where it is each step. Off, what is left fades out; on again starts a strip of its own. A thing put somewhere else is swept to: turn it off for that step |
| `Ribbon` | `life` | number | 0.3 | Seconds a part of it lasts: its length. At most 64 steps are kept |
| `Ribbon` | `width` | number | 0.2 | Its width in units, without `to` |
| `Ribbon` | `taper` | number | 1 | How much narrower its tail is, 0 to 1: toward `to`, or about its middle without one |
| `Ribbon` | `color` | whole number | `0xffffff` | Its colour at the thing |
| `Ribbon` | `color_end` | whole number | `0xffffff` | Its colour at its tail |
| `Ribbon` | `fade` | number | 1 | How much of it is faded out at its tail, 0 to 1 |
| `Ribbon` | `add` | number | 1 | How much it adds its light rather than covers, 0 to 1 |
| `Ribbon` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Ribbon` | `soft` | number | 0 | How much of its width fades out toward its two edges, 0 to 1 |
| `Ribbon` | `depth_fade` | number | 0 | Units before a surface behind it over which it fades out, as `Emitter.depth_fade` |
| `Ribbon` | `image` | text | `""` | A picture of the project's `images` laid on it: u along its age (0 at the thing, 1 at its tail), v across it. Its alpha shapes it |
| `Ribbon` | `time` | number | 0 | Engine-written: its clock, in seconds. Game state, in the checksum |
| `Ribbon` | `points` | text | `""` | Engine-written: where its edges were at each step kept. Game state, in the checksum |
| `Decal` | `w` | number | 1 | Its length in units, along its thing's own x |
| `Decal` | `h` | number | 1 | Its width in units, along its thing's own z |
| `Decal` | `reach` | number | 0.5 | How far above and below its thing a surface still shows it, in units, to a 16th; it fades out over the last quarter |
| `Decal` | `color` | whole number | `0xffffff` | Its colour, times its picture's |
| `Decal` | `alpha` | number | 1 | How much of it shows, 0 to 1: fade a mark in and out with it |
| `Decal` | `add` | number | 0 | How much it adds its light rather than covers, 0 to 1 |
| `Decal` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Decal` | `soft` | number | 0 | How much of it fades out toward the box's four edges, 0 to 1 |
| `Decal` | `image` | text | `""` | A picture of the project's `images`, u along `w`; its alpha shapes the mark. `"effects"`: the engine's effect sheet, a glowing shape with a hot core. Empty: the whole box in its colour |
| `Decal` | `frame` | text | `""` | A frame of the picture's atlas, or a shape of the effect sheet: `ring`, `disc`, `crack`, `burst` |
| `Decal` | `repeat` | whole number | 1 | How many times the picture is laid along `w`, 1 to 255: arrows along a path |
| `Decal` | `u` | number | 0 | How far along the picture is moved, in pictures. Game state, in the checksum |
| `Decal` | `scroll` | number | 0 | Pictures a second `u` moves by itself: arrows that run. Negative: the other way |


### Streaming cells

A project may add one grid, active in every scene:

```toml
[stream]
folder = "cells"
cells = ["0_0.toml", "1_0.toml"] # explicit finite manifest; missing files are errors
size = 64                         # world units, positive
load = 1                          # square radius in cells, default 1
drop = 2                          # hysteresis radius, >= load, default 2
followers = ["hero"]              # union; omitted/empty: lowest placed Camera
budget = 256                      # things entered per step, default 256
reach = 600                       # view ring: units from the eye within which a model's picture is as fine as the frame reads it; "all": however far
keep = 1.25                       # view ring: a picture keeps its levels out to keep x reach, 1 to 60, default 1.25
ahead = 2.0                       # view ring: seconds along the eye's flight that are asked for before it is there, default 2
memory = "512MiB"                 # view ring: most bytes of pictures decoded and waiting for the graphics device; a whole number, text with a unit, or "all"
device = "768MiB"                 # view ring: most bytes of model pictures on the graphics device; a whole number, text with a unit, or "all"
first = "floor"                   # view ring: the first frame waits for each picture's small levels, or with "whole" for its whole view
```

The six keys from `reach` on are the view ring's, and need none of the grid's (a table with
only them has no cells). With any of them, a model's picture is on the graphics device only
as fine as a frame reads it: its levels of 128 pixels and smaller always (its floor), finer
ones while something painted with it is within `reach` and near enough to show them and
`device` has room, the largest on the screen first. They arrive behind the frames of a
played game, which never waits for one and draws the level it has; a picture a tool takes
(`--shot`, a test's shots, `frame.capture`) is drawn from what its own view settles on,
waited for, so it is the same picture whatever was drawn before. Whole whatever the view:
a picture a sprite or a sky reads too, one beside its model whose levels keep a cut-out's
cover (`coverage`), and in a web or phone export a PNG or JPEG inside its model, which is
packed there to be a small download. That last is not counted in `device`; beside its
model, or in blocks (`[pictures]`), it comes by level there too. The ring is never in the
world: a game plays the same steps with any of these values, and scripts cannot read it.
With none of the six, every picture is on the device whole, as before. `E0597`: `device` is
smaller than the floors. `W0465` (`frost check`): one picture's floor is over a sixteenth of
a budget. `stream.read` says what the ring holds, and `stream.await` waits for it.

Each cell is an ordinary scene with globally unique thing names and world coordinates.
`X_Z.toml` names its signed grid coordinate (X_Y in 2D); floor(position/size) selects it,
including negative positions. Only listed cells exist; gaps are empty world. Cell files
cannot include scenes. Each cell's things must fit the budget; split a larger cell or
raise it. Connected things (Parent, Joint, Node) belong in the base scene in this version.
Cell assets follow the existing scene cook; cell text and assets are read at game load,
including on the web. Cells bound live things and bodies, not asset memory or I/O.

After input, before physics, cells enter in coordinate order, static things before bodies,
names sorted within each group. A whole cell enters or waits for the next step's budget.
Physics waits while any requested cell is pending; scripts still run and may gate travel
on `stream.loaded`. An initial scene has no cells until step 1. Followers are read at the
start of the step, so script movement affects the next boundary. Missing followers fail
(E0577); keep them in the base scene. A teleport may show queued cells for several steps.

Changes and deletions of owned things are kept when their cell drops, including Body
velocities. Dormant bodies do not simulate; re-entry rebuilds their physics from those
fields (solver contacts and sleeping timers start fresh). A thing crossing its cell's
boundary becomes world-owned permanently, never duplicated on re-entry. Its current cell
and immediate neighbours stay required, even off camera. Script-spawned things are always
world-owned. Crossing the finite manifest's edge has no ground guarantee. Ground geometry
must cover the cell and bodies must fit the loaded margin; choose radii for their speed.

`cell.enter` and `cell.leave` are ordinary events with the string `"X,Z"` as `value`, no
entity, visible to scripts in that step. Enter means all rows exist; leave means they have
been saved and removed. Use `find` again after re-entry: old entity handles are dead.
`stream.loaded(x,z)` queries residency; `stream.hold(x,z,on?)` keeps/releases a cell.
C#: `Scene.Loaded`, `Scene.Hold`, and `Events.Count`/`Events.At` read the same events.
Holds, ownership and deltas are in world state: replay, snapshots and moments preserve
them. `scene.load` resets them with the world. `stream.read` reports that state; the
`stream` profiler span times the boundary, `stream.cells` and `stream.entered` count work.

Errors: E0576 invalid grid/cell content (fix the named file); E0577 absent/unplaced
follower or nonfinite/out-of-range position (keep followers placed inside the grid);
E0578 a name collision at entry (use unique spawned names); E0579 holding an undeclared
cell (add it to the manifest). Ordinary scene/type/file errors retain their existing codes.
