# The script API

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

# The language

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

# Input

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

# `state`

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
number of physics threads, which is what a recording, `frost test`'s checksum and a
network game rely on. That covers the scripts (no clock: `dt` is the fixed step; no files
or network), `math.random` (the project's `seed`), all of `math`, 2D and 3D physics,
navigation (counted, never timed), tweens, animation and the interface. Not in it, and free
to differ: what is drawn and heard (no picture or sound is in the checksum), the frame
rate (`frame.fps`), and the time a step takes. Three things break it: `^` with a power
other than `2`, `3` or `0.5` (use `math.pow`), a `local` outside a script's functions that
a function writes (W0309: a snapshot does not hold it; keep it in `state`), and a value a
protocol client sets that no recording keeps.

# Saves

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

# Sound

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

# Haptics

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

# The display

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

# Scenes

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

# Libraries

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

# Data files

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

# `print`

`print` is for the author, not for the game: its output is not part of the simulation
and no command returns it. It goes to standard error, one line per call, values
separated by tabs: the terminal the program was started from (for an MCP client,
wherever it shows a server's error stream), or a browser's console. Standard output is
never written, because `frost serve` and `frost mcp` speak their protocol there.

# Warnings

`frost check` lists warnings: what is probably a mistake though nothing failed, like
`W0308`, a script with no global `step` function, which loads and never runs.
`W0315`: a function another engine calls by its name (`update`, `start`,
`onCollisionEnter`) and this one never does, with what does. `W0314`: a name from before
a rename (`physics.ray`, `events("contact")`, `input.get(0, "jump")`), which still works for one
release; the warning names the new one.

# From another engine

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

# 3D

The `screen` calls use y down, while `[input] pointer` actions use y up.
Negate the pointer y when calling `screen.ray`, or negate the y returned by
`screen.project` when comparing it with pointer input.

A game is 3D when its project file says `space = "3d"` (left out, or `"2d"`: 2D, as
always). Then its one `Transform` has ten fields: where (`x` right, `y` up, `z` towards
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

The `quat` functions work out each number from the same 64-bit arithmetic on every
machine and in a browser, and `place` rounds to the field's 32 bits as `set` does.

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
