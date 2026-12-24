//! `frost_remote` is layer 4 of Coldwave: the running game, and the running game as a server.
//!
//! A [`Session`] is one game: the world, the scripts, the input and the clock. It is
//! loaded from files ([`Session::load`]) or from texts already in memory
//! ([`Session::from_files`], which is how a browser, with no file system, gets its game);
//! both go through the same parsing and the same checks. `frost run` steps a session
//! directly. [`Play`] runs one in real time from the keyboard: it is the loop of `frost dev`
//! and of `frost_player`. [`Server`] puts a session behind a protocol, so the command line,
//! an editor and an AI agent all drive the game through the same commands.
//!
//! # Features
//!
//! The crate is the place where the engine's parts are put together, so its Cargo
//! features are what a shipped game chooses from. `frost_player` forwards them.
//!
//! | Feature | Adds | Without it |
//! | --- | --- | --- |
//! | `protocol` | [`Server`], the catalogue, MCP, `frame.capture`; `serde_json` and `png` | A session that can be loaded, stepped and drawn, and nothing that serves it |
//! | `script` | The Luau host | A project that names a script is refused (`E0407`) |
//! | `debug` | The script debugger and the `debug.` commands; needs `protocol` and `script` | No command stops a script |
//! | `render` | Drawing the world, and reading the PNG pictures of its sprites; `miniz_oxide` | [`Session::present`] draws nothing |
//! | `wgpu`, `webgpu` | The graphics backend; see `frost_gfx` | One of the two is needed |
//!
//! All but `webgpu` are on by default, which is what `frost_cli` uses. `frost_player` has no
//! feature that turns `debug` on, so no exported game has the debugger.
//!
//! This page is the protocol's reference. The commands themselves are listed, one line
//! each, in `protocol.snap` at the top of the repository (print it with `frost protocol`;
//! `frost protocol NAME` describes one command in full). Every command is declared once, in
//! [`CATALOGUE`]; the dispatch, the MCP tools and their schemas, and that listing are all
//! derived from the declaration.
//!
//! # The protocol
//!
//! JSON-RPC 2.0, one JSON object per line, UTF-8. A request names a command and gives its
//! parameters as an object; the reply carries the result object.
//!
//! ```text
//! -> {"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":60}}
//! <- {"jsonrpc":"2.0","id":1,"result":{"checksum":"fee2b8c94fc971ef","step":60}}
//! ```
//!
//! - Parameters are named. A parameter the command does not declare, a missing one, or
//!   one of the wrong type is refused before the command runs.
//! - A request with no `id` is a notification: it is carried out and never answered.
//! - Batches (a JSON array of requests) are not supported.
//! - Requests are carried out in the order they arrive and answered in that order.
//!   Several may be written before a reply is read (pipelining), by this rule: **keep
//!   the requests that are not yet answered under 4 KB in all, or read replies while
//!   you write.** The server reads a request only when it has written the reply to the
//!   one before, and holds nothing back in memory, so a client that writes on and
//!   reads nothing stops for good once the pipes between the two are full: the server
//!   waiting to write a reply, the client waiting to write a request. 4 KB is the
//!   smallest pipe among the platforms (Windows; Linux gives 64 KB, macOS 16 to 64),
//!   and requests that fit the pipe are always taken. Measured on macOS only: `frost
//!   serve` on standard streams stopped after 390 to 1,093 small requests with no
//!   reply read, and a local port after 10,000 to 16,600. One request at a time is
//!   always safe, and a round trip on a local pipe took 0.02 ms (median; 0.2 ms at
//!   the 95th percentile on a busy machine), where 60 requests written ahead came to
//!   0.04 ms each: pipelining is for a client whose round trips are dear, not a way
//!   to go faster here. A search plays a branch in one request with `game.try`.
//! - An entity is addressed by its scene name (`"player"`) or by its id (`"e3.0"`: slot
//!   3, generation 0). An id is never reused for a different entity.
//! - The checksum is 16 hex digits as text. Equal checksums mean equal worlds.
//! - The checksum covers the whole simulation: entities, components, what scripts keep
//!   in `state`, the random source, and a scene a script asked for that the next step
//!   starts (one `on_scene` asked for). `world.checksum` with parts sums the world alone. `script.state` reads the scripts' `state`.
//! - Input is live: `input.set` holds a value until it is set again, and `game.step`
//!   reads what is held. A value is from -1 to 1 (an axis, or 1 and 0 for a button);
//!   anything outside is refused with `E0413` and nothing changes. A served game never
//!   plays the project's recorded input; that is what `frost run` does. Replaying the
//!   recording through `input.set` and `game.step` gives the same checksums as `frost run`.
//! - The other way round: `input.history` returns the input of every step so far as a
//!   project file's `recording` key, whole: its text starts with `recording = [`. It is
//!   pasted under `[input]` as it is, never after a `recording =` of the client's own,
//!   and covers every player. Saved into the project,
//!   `frost run` plays the session again to the same checksum, given the same seed. Only
//!   input is recorded: a session that was also changed with `world.set`, `world.spawn`,
//!   `world.despawn`, `world.insert`, `world.remove`, `world.apply` or `script.reload`
//!   does not replay from its input alone.
//! - `world.spawn` and `world.despawn` make and remove an entity in the running game, so
//!   an editor shows a change to a scene without loading the game again. They write no
//!   file: the scene file stays the truth, and `game.reset` is the scene file again. A
//!   spawn is held to what a scene is held to (a picture, a clip and a text style the
//!   game loaded, a collider the physics can make, a tween of a number field); one that
//!   is refused leaves the world as it was, checksum and all.
//! - `world.insert` and `world.remove` put a component on an entity and take one off,
//!   and the entity keeps its id. An insert is held to what a spawn is held to. A remove
//!   takes the tweens of the component's fields with it, and is refused when something
//!   else needs the component (a joint, a tile collider, a node in it), with that
//!   system's code. A script sees what it sees of any entity without the component.
//! - `world.apply` makes several of those writes as one: in order, all or none. A refused
//!   write puts the world back to before the first, and its error keeps its own code and
//!   names its place (`writes[N]`). A write names an earlier one's entity as `"$N"`.
//! - Random numbers come from a seeded source. The seed is the project's `seed` key (0
//!   when left out); `game.reset` takes another for one run, and `game.info` and
//!   `input.history` say which is in use.
//! - `game.info` lists `warnings`: what is probably a mistake although the game loaded,
//!   such as a script with no `step` function (`W0308`). `frost run` and `frost dev` print
//!   the same lines on standard error. `game.check` and `frost check` also read each
//!   script for what it keeps where no snapshot holds it (`W0309`: a `local` outside
//!   its functions that a function writes, with the line of the write).
//! - `game.check` loads the game's files a second time, beside the running game, and
//!   lists every error loading would stop at and every warning ([`Session::problems`]).
//!   `frost check` prints the same list for a game that is not running ([`Session::check`]).
//! - `game.playtest {steps?, goals?, budget?}` says whether the game can still be won: the
//!   pilot of the project's `[playtest]` plays it from its start in a game loaded aside, and
//!   the answer is won, lost or stuck, at which step, with what changed last, a picture and
//!   a recording that plays it again with no pilot. It also has what else the play met:
//!   steps that failed with their file and line, sound over full scale (`W0438`) or none at
//!   all, actions no binding reaches, and goals neither the play nor a search of
//!   `game.try`s reaches (`playtest.rs`; `frost playtest`).
//! - Blame answers why a value is what it is. `blame.on` has the world keep who writes
//!   each field and who makes each entity: a line of a scene file, a line of a script
//!   and the function it is in, one of the engine's systems (`ui`, `physics`,
//!   `animation`) or a client of this protocol. `blame.value` then gives a field's last
//!   writer with the steps it wrote in and the value before, and up to 8 runs of writes
//!   back; `blame.entity` gives who made an entity. It is for looking, so read trust is
//!   enough, and it is no part of the game: checksums and frames are the same with it
//!   on (a test plays every fixture both ways). A game that has only played its
//!   recording is played again when it is turned on, so the answers go back to the
//!   scene files; after a client's change they go back to the step it was turned on,
//!   until `game.reset` or `game.seek`. Measured on Cinder, a release build: 3,509
//!   steps in 0.43 s without it and 0.46 s with it, and about 60 KB kept at the end.
//!   A script's line is the line that called the engine, and `callers` are up to two
//!   functions that called that one, so a write through a helper names who used the
//!   helper. The callers cost a run of writes no memory: a writer is a number that
//!   names the whole way to the write, kept once. Physics says `physics`, and for a mover
//!   that stood on something, `on`: the entity it stood on, or null once that entity
//!   is gone, whatever has its slot since. It does not say what a
//!   body hit. `blame.pixel` asks from the other end: which entities draw at a pixel
//!   of the frame, the one in front first, who made each and who last wrote its place
//!   and its layer. What is drawn there is `frame.at`'s answer, which needs no blame.
//!   `blame.value {step}` answers at another step of the recording than the one the game
//!   stands at, blame on or off: the keyframe at or before it (kept with its writers
//!   while blame is on, proven on the way as a seek back proves one) is put back in the
//!   session's own game, the recording played to the step, the answer read there and
//!   the game put back as it stood (step, checksum, world, blame); with no keyframe to
//!   use, a game loaded aside with blame on plays from step 0. Each run says `old_step`,
//!   the step the value before it was written in. Measured, release, Ballast, load 19:
//!   a step within the kept window 5.4 ms (median of 21), at worst 9 to 25 ms.
//!   `blame.input {step?}` needs no blame on: it says where each input that changed at
//!   a step went (an action the scripts read, the interface that took the pointer's
//!   press with the node and the events it sent, a captured pointer, a key bound to
//!   nothing, a paused clock), from the input's history, the event log and what
//!   `went.rs` keeps once a press.
//! - `frame.at {x, y}` says what is drawn at a pixel of the frame, the one in front
//!   first: the entity, the component it draws there with, a tile's column and row,
//!   whether it is an interface node, its layer, how much it covers and how clear its
//!   picture is there, how much of the frame it fills, the upright `box` around all it
//!   draws and, for a turned thing, the box along its own sides with its `angle`
//!   (`turned`): its outline. `frame.in {x, y, w, h}` says the same of a box, by boxes
//!   only. Both ask the batch a frame is drawn from: no picture is taken, no graphics
//!   device is needed, and nothing is kept between two asks but the batch itself, which is
//!   built again only when what it is built from changed. They are how an editor picks
//!   what is under the pointer. `frame.in {entities}` answers only the things named (by
//!   name or id, as `world.get` takes one), the same hits the whole box gives them: where a
//!   picked thing is drawn, found by its own quads, at the same cost in a world of any size
//!   (about 0.15 M instructions at 1,000 things and at 100,000). Without a `limit`
//!   `frame.in` answers at most 10,000 hits, saying in `more` how many it left out only
//!   when it cut, and only the hits answered are written out: its work is linear in the
//!   quads drawn and the hits answered. `frame.view` says the frame's size and the part of
//!   the world it shows, as the camera looks: how an editor puts a point of the world
//!   on the picture. `frame.capture` answers the same `view` with its picture; given a
//!   `view`, a rectangle of a 2D world, it draws that instead, with the interface on
//!   the camera's rectangle, and `frame.at`, `frame.in` and `blame.pixel` count the
//!   pixels of that picture. In a 3D game both also ask the things themselves
//!   (`commands/solid.rs`): `frame.at` each thing the ray through the pixel meets, by its
//!   collider as the physics holds it or else the box around its mesh's model, the
//!   nearest first, with the `point` met and its `distance`; `frame.in` each thing whose
//!   box, as the camera projects it, touches the box asked. Such a hit says
//!   `projected`, and its `box` is that projection; a `frame.at` hit by a mesh also says
//!   the `part` of the model the ray meets: its place among the parts drawn, the mesh and
//!   primitive of the file, the material's name there (`Painter::part_met`), or null where
//!   the ray is in the box and meets no triangle. `frame.capture`, `frame.at`,
//!   `frame.in` and `frame.view` take an `eye` in a 3D game, `{at, turn, fov?, near?,
//!   far?, ortho?}`: the game is drawn, picked and measured from there in place of its
//!   camera, for that answer only, with what the layers draw left out. With an eye,
//!   `width` and `height` are the picture's size, exactly, and the matrix has that shape
//!   (fov and `ortho` are held from bottom to top); `ortho` is a picture with no
//!   perspective, that many world units high. An eye's capture has `view` null, and is
//!   not for a graph `target`. Nothing is written or kept.
//! - A client that plays the game through the door, a step and a picture in turn, asks
//!   for what it shows and no more (`session/screen/shot.rs`): `game.step {checksum:
//!   false}` leaves the checksum out, which reads the whole world and in a large one
//!   takes longer than its step; `frame.capture {fast: true, behind: true}` draws the
//!   frame and answers the picture of the capture before, read back, written and made
//!   text on another thread while the game stepped, so it waits for neither the card nor
//!   the PNG (`step` says which step it shows; a capture without `behind` when play stops
//!   shows the game as it stands); `frame.capture {unless: id}` sends no PNG for the
//!   picture the client holds. None changes a pixel, the game or its checksum.
//! - `render.passes` says, for each pass, the `draw_calls` it made in the last picture
//!   drawn (null before one). No pass has a time: a frame's passes are submitted together.
//! - A script's `print` goes to standard error. No command returns it.
//! - Under `frost serve` and `frost mcp`, time moves only when `game.step` is called. Under
//!   `frost dev` the game also runs by itself, sixty steps a second, and `game.step` adds
//!   steps on top. `game.time` sets how fast it runs by itself: `{"rate":0}` pauses it,
//!   `{"rate":0.25}` is slow motion, `{"rate":1}` plays; a paused game moves by
//!   `game.step`. A browser tab of `frost dev --web` takes the same two messages on its
//!   socket. Sound is left alone: what is playing plays on at its own speed, and a
//!   paused game asks for nothing new.
//! - `sim.start {worlds, seed_from?, threads?, checksum?}` loads a batch of worlds of the
//!   game as its files are on disk, world i from seed `seed_from + i` (the project's seed
//!   when left out), each a whole game of its own on the project's recording, spread over
//!   threads by world; `sim.step {steps}` steps every world, `sim.read` answers each
//!   world's step and checksums and `sim.drop` lets the batch go. The served game is not
//!   touched. `src/sim.rs` says how; `frost sim` is the same from a shell.
//! - `game.snapshot` keeps the game as it stands in the server's memory and gives it an
//!   id; `game.restore` puts the game back to it and `game.forget` lets go of it. That is
//!   how a search tries many inputs from one moment without playing the way there each
//!   time. A game put back goes on bit for bit as it did the first time: the snapshot
//!   holds the world, the physics' own memory, the clock and the input, held and so
//!   far. It does not hold what a script keeps in a `local`, the scripts' code, or
//!   sound. Snapshots do not outlive the game as loaded: `game.reset`, a `game.seek`
//!   that loads the game again and a changed project or scene file forget them all, and
//!   at most 4096 of them and 512 MiB are kept (`E0434`). A seek back that goes by a
//!   keyframe keeps them. A moment kept of one game is also that moment in another game
//!   loaded from the same files: put there, it goes on bit for bit as the first did.
//!   `game.restore` says what it does not undo: `edits_after`, the steps of a client's
//!   changes made since the snapshot (a write to the world, `scene.load`, `saves.set`,
//!   `debug.evaluate`), which playing on does not make again, and `code_changed`, the
//!   scripts reloaded since, which run as they are now. `input.history` lists the
//!   changes of the line of time the game is on as `edits`. `changes` names the
//!   command and the hand of each, and `again: true` makes them again in the moment
//!   put back, all or none (`edits.rs`).
//! - `world.series {entity, component, field, from?, to?, buckets?}` reads one field's
//!   value at every step of a stretch of the recording (`values`, at most 3,600), or the
//!   least, the most and the last of each of N stretches (`buckets`): a timeline's lane
//!   of a value over time. Blame's runs cannot say it, so the stretch is played again
//!   aside, from a proven keyframe in the game's own session and put back after, or from
//!   step 0 in a game loaded for it (`played_from` says which), and the game asked of is
//!   as it was: world, snapshots, keyframes, logs, sound, saves, blame, step records
//!   (see `series.rs`). It costs playing that far: Plumb's 23,872 steps from 0 in 2.5 s.
//!   `run` reads another of the game's recorded runs instead, and `against: "accepted"`
//!   the game or that run as accepted, each played aside from step 0; `events.since`
//!   takes the same two.
//! - `game.seek` back goes by keyframes: while a seek plays the recording the session
//!   keeps the game every 300 steps, and a seek behind the game puts the nearest one
//!   back and plays on, where that is the game a load would make (see `keyframes.rs`).
//!   Its answer says what is kept: `keyframes: {every, kept, bytes, most_bytes}`.
//! - `game.try` is one branch of a search in one call: put the game back to a snapshot
//!   (`from`), play `inputs` (stretches as a project's `recording` writes them, as
//!   JSON: `[{"steps":30,"move":1},{"steps":1,"move":1,"jump":1}]`), stop at a goal
//!   (`until`) when one is given, answer the `read` commands where the game then
//!   stands, and keep that moment as a new snapshot (`keep`). The game stays where the
//!   try ended. A try that is refused has run no step: the game is as it was, or at
//!   `from` when the refusal is of the goal.
//! - A goal is one shape wherever a command takes one, the `until` of `game.step` and
//!   of `game.try`: `{"scene":"room2.toml"}`, `{"event":"won"}`,
//!   `{"field":"Transform.x","op":">","value":400,"entity":"hero"}` or
//!   `{"state":"room","op":">=","value":2,"script":"main.luau"}`. It is looked at after
//!   each step, never before the first, and the answer says `reached`. `game.info`
//!   says the `scene` the game is in.
//! - `tuning.set` sets one number of the project's `[tuning]` table, which scripts read
//!   as `tuning.NAME`, without touching a file; `game.info` lists them with their
//!   ranges. What was set stays set through `game.reset` and `game.seek`, which load
//!   the game with it in place, so the same recording can be played once for each
//!   value: a sweep. A snapshot holds the values. They are not in the checksum; what
//!   they change is. `input.history` answers every value set, with its step.
//! - `world.checksum` answers the checksum of the whole world, or of the parts named:
//!   `{"without":["state:main.luau:steps","Particle","random"]}` is the same for two
//!   moments that differ only in those, which is how a search knows it has been here
//!   before. A part is `"Component"`, `"Component.field"`, `"state"`,
//!   `"state:SCRIPT"`, `"state:SCRIPT:KEY"`, `"entities"`, `"names"`, `"random"`, `"captures"` or `"meshes"`;
//!   `only` keeps the parts it lists and `without` leaves out the parts it lists.
//! - `events.read` answers for the last step; `events.since` for every step after the
//!   one given, each event with its step, so a request that ran many steps loses none.
//!   The log is of one line of time: a reset starts it again at step 0 and a restore
//!   at the snapshot's step, and `from` in the answer says where it starts.
//!   Each event has a number, `n`; `made` is the newest's and `after` asks for those
//!   past one, as `log.since` does for lines.
//! - `profile.frame` returns the timed spans of the last finished frame. Under `frost dev` a
//!   frame is one picture in the window. With no window it is one request: the frame is
//!   whatever the request before did.
//! - `profile.steps` cuts the same measurements by step instead, whoever stepped the
//!   game and however many steps a request ran: `steps` is one `{step, ms, replayed}`
//!   for each step of a range (the last minute when none is asked), and `worst` names
//!   the slowest of it with their spans: the step's stages, each script, and what was
//!   drawn of the step before the next began. It is always kept, at about 0.1
//!   microseconds a step (see `frost_profile`); a shipped game keeps none. Time is in no
//!   checksum and no snapshot. Each step is kept by its number: where its time went for
//!   the last 3,600 step numbers (a minute; 57,600 bytes for each span or counter), and
//!   its time for the last 216,000 (an hour; 3,456,000 bytes, grown as the run grows),
//!   so an older step is told `{step, ms, replayed}` with `spans: null`. The answer's
//!   `kept` says the same and what is held now. A step played is kept over whatever
//!   was in its place, so a step played again is told as it last ran. A step the
//!   engine plays again on the way to another (`game.seek`, `blame.on`) says
//!   `replayed` (nothing was drawn of it) and is kept over anything but the same step
//!   as it was played: a step played more than a minute ago and sought to again has
//!   its spans from the replay, while its row keeps the time it was played. A
//!   step of a `game.try` from a kept moment is a search's and is not kept; a try from
//!   where the game is plays the game on. Steps past the one the game is at are of a
//!   run it came back from: they are told, while they stand, only to a `to` past it.
//!   A step a debugger stopped a script in says `stopped`: the wait is in no span, so
//!   its time is what it computed. With `buckets: N` a range of any length is cut into
//!   N stretches, each with its slowest step, in place of the list: a cost row of a
//!   whole run, one stretch a column.
//! - `script.reloads` lists the latest reloads, by command or from a saved file, with the
//!   error of each one that failed, the time until a step ran the new code and, under
//!   `frost dev`, the time each took to reach the screen. A window that is hidden, covered
//!   or minimised shows no frames; the game steps, answers and reloads all the same, so
//!   wait for a reload on `ms_to_step` and never on the screen.
//!
//! # The debugger
//!
//! The `debug.` commands stop a script part way through its `step` and show where it
//! stands. They are in `frost` (`frost dev`, `frost serve`, `frost mcp`) and never in an
//! exported game. The server sends nothing by itself: a client asks `debug.state`.
//!
//! ```text
//! -> {"jsonrpc":"2.0","id":1,"method":"debug.attach"}
//! -> {"jsonrpc":"2.0","id":2,"method":"debug.breakpoints","params":{"file":"walk.luau","lines":[26]}}
//! <- {"jsonrpc":"2.0","id":2,"result":{"breakpoints":[{"asked":26,"line":26}],"file":"walk.luau"}}
//! -> {"jsonrpc":"2.0","id":3,"method":"game.step","params":{"steps":30}}
//! <- {"jsonrpc":"2.0","id":3,"result":{"checksum":"...","step":1,
//!     "stopped":{"file":"walk.luau","line":26,"reason":"breakpoint"}}}
//! -> {"jsonrpc":"2.0","id":4,"method":"debug.state"}
//! <- {"jsonrpc":"2.0","id":4,"result":{"attached":true,"state":"paused","reason":"breakpoint",
//!     "file":"walk.luau","line":26,"last_entity":null,"last_entity_name":null,"error":null,
//!     "named":true,"note":null,"stops":1,"errors":"stop","pending_reload":[],"step":1}}
//! ```
//!
//! - A script stops at a breakpoint, after `debug.pause` (at the first line that runs
//!   next), after `debug.step`, and where it raises an error that no `pcall` of its own
//!   catches: there the stack is still whole, so `debug.stack` and `debug.scope` show
//!   the functions and the locals that led to it, each frame with its line and column (the
//!   stop's for the innermost, the line's first code for a caller). `debug.continue` then lets the step
//!   fail as it would have, and that error is the reply to `debug.continue`.
//!   `{"errors":"pass"}` on `debug.attach` turns the stop at errors off, `"stop"` on.
//! - `stops` counts every stop. A client that polls compares it with the one it has: a
//!   script that went on and stopped again on the same line between two polls is seen.
//! - `debug.expand` answers 100 entries of a table; `from` reads on after them.
//! - `log.since` reads what scripts printed, with the file and line of each `print`,
//!   while stopped too: the lines of the step that is part way are there. It needs no
//!   debugger, and is not a `debug.` command.
//! - A stop is inside a step. The stages before the scripts (input, the interface,
//!   physics) have run; the scripts after the stopped one, animation and the end of the
//!   step (sounds, a scene change) have not. `step` already counts the step that is
//!   part way. When the script goes on, the rest runs once: a game debugged this way
//!   comes to the same checksums as one that was never stopped.
//! - `game.seek`, and the replay `blame.on` makes, are the engine putting the game at
//!   a step, not a run: nothing stops in them, at a breakpoint or at an error. The
//!   breakpoints are set again once the game is there.
//! - A stop is everyone's: `game.info` answers every client with `stopped`, null or
//!   `{file, line, reason}`, so a program that steps the game while another debugs it
//!   knows why its `game.step` is refused, and can say where the game stands.
//! - While a script is stopped the game does not step: `game.step`, `game.seek` and
//!   `scene.load` are refused with `E0441`, and `frost dev`'s clock runs no step.
//!   `game.step` asked for more steps than ran returns when a script stops, with the
//!   steps so far.
//! - New code that arrives while a script is stopped waits: a script saved under
//!   `frost dev`, or sent with `script.reload` (which answers `queued: true`), is
//!   swapped in when the stopped step is over, the last one sent for each script.
//!   `debug.state` lists them as `pending_reload`, the stopped step finishes on the
//!   code it started with, breakpoints are set again in the new code, and
//!   `script.reloads` says how each reload went.
//!   Everything that reads is answered: the world as the script has left it so far,
//!   `script.state`, `frame.capture`. `world.set` is allowed. `game.reset` drops the
//!   stopped step and starts again, debugger and breakpoints still there.
//! - Values come as text, a table as a `ref` for `debug.expand`: a hundred entries at
//!   a time, and good until the script goes on.
//! - `debug.evaluate` runs the text it is given in the stopped script's place. It can
//!   do what a script of the game can do, so it is in the class `script.reload` is in.
//! - `last_entity` is the entity the script last read, wrote or removed in the step:
//!   one of the many it may touch, and for an error the one in the error's `data`.
//! - Scripts are compiled exactly as an exported game compiles them unless a debugger
//!   is attached: what `frost run` and `frost test` ran is what a player runs. While one
//!   is attached, scripts are compiled with the names of their locals, which is what
//!   `debug.scope` shows. `debug.attach` to a game nothing has moved yet (step 0)
//!   loads it again that way, so everything has names; attached to a game that has
//!   run, it leaves the loaded code alone, because compiling a script again runs its
//!   top level again and what the script keeps in local variables of its own would
//!   start over. Such code stops and steps like any other and shows no local names
//!   (`named` is false) until it is loaded again: by a reload, by `game.reset`, or at
//!   once with `{"scripts":"reload"}` on `debug.attach`, for whoever accepts a reload
//!   of every script. `debug.detach` is the same the other way round. While code has
//!   no names, `debug.attach`, `debug.state`, `debug.stack`, `debug.scope` and
//!   `debug.evaluate` answer a `note`, a sentence for the person that says so and what
//!   to do, and text that fails in `debug.evaluate` fails with `E0444`, which says it
//!   too: a local it named read as nil. A scene loaded later compiles nothing.
//! - A script holds an entity as a number. A value that is the number the scripts
//!   were given for a living entity has its id in `entity` and its scene name in
//!   `entity_name`; so has a count that happens to equal one.
//! - `game.step` returns as soon as a script stops, and says where in `stopped`.
//! - What does not stop: code at the top of a script as it loads, `on_scene`, a
//!   coroutine a script made, and a function `table.sort` is calling to compare (Luau
//!   cannot leave one and come back). A breakpoint there is passed. A script that runs
//!   out of time or memory fails as without a debugger; it does not stop first.
//! - With no debugger attached, `debug.state` answers (`attached` false) and the other
//!   commands are refused with `E0440`. Those that need a stopped script are refused
//!   with `E0442` while the game runs, and a frame or a reference the stopped script
//!   does not have with `E0443`.
//! - A game runs the same with a debugger attached that stops nothing as with none:
//!   the same checksum at every step and the same frames.
//!
//! # Errors
//!
//! An error reply carries the engine's stable code in `data.code`, and the file and line
//! when they are known. A script that failed while running also gives the entity it had
//! last read, written or removed (`data.entity`, as `"e1.0"`, and `data.name`, its name or
//! null): most often the one the failing code was about, for a tool to select. It also
//! gives the column on its line (`data.column`, from 1 in UTF-16 code units) and, for a
//! nil it indexed or called, or gave to an operator, `data.nil`: `{name, how, key, op,
//! also, since, last_written}`, the expression that was nil as written (`state.boss`,
//! `t.go`, `t:go`), how it was used (`"index"`, `"call"`, `"arithmetic"`, `"compare"`,
//! `"concatenate"`, `"length"`), the key it was indexed with, the operator (for
//! arithmetic Luau's word, `add`, `sub`, `mul`, `div`, `idiv`, `mod`, `pow`, `unm`; a
//! comparison as written, `<`, `<=`, `>`, `>=`; `..`; `#`; null for an index or a call),
//! the other expressions of the line it may have been (Luau names no variable and
//! keeps no column: the line's text is read, `frost_script::fault`; for an operator its
//! message says which side was nil), since which step it has been nil, and the line
//! that last wrote it, `{file, line, step}`. `since` is known for a field of the failing
//! script's `state` written as plain names, by playing the game's own input again aside
//! from step 0 (`crates/frost_remote/src/nil.rs`); it is null for a local, a global, any
//! other table, a key named by a variable, and a game that input alone does not make
//! again (a client's write, a reload, a tuning value set, another seed).
//! `last_written` is the line of step `since` after which the field was there no
//! longer, a script's or a library's, found by running that one step aside a line at a
//! time with the script debugger; it is null whenever `since` is null or 0 (it never had
//! a value), when `on_scene` or a script's top level let it go, in a game with a script
//! that is not Luau, and in a program built without the debugger.
//! A `find(name)` that gave nil is `blame.gone`'s. `debug.state`
//! says `column` and `nil` the same way for a stop: a breakpoint, a step or a pause at
//! its line's first code, an error where on the line it failed. The message says what
//! happened and what to try.
//!
//! ```text
//! <- {"jsonrpc":"2.0","id":2,"error":{"code":1,"message":"E0414: no living entity has ...",
//!     "data":{"code":"E0414"}}}
//! ```
//!
//! | JSON-RPC `code` | Means | `data.code` |
//! | --- | --- | --- |
//! | -32700 | The line is not JSON | `E0410` |
//! | -32600 | It is JSON but not a request | `E0411` |
//! | -32601 | No command has that name | `E0412` |
//! | -32602 | The parameters do not match the declaration | `E0413` |
//! | -32603 | The command panicked; the server caught it | `E0419` |
//! | 1 | The command ran and the engine refused | Any other code: `E00xx` world, `E01xx` scene, `E02xx` graphics, `E03xx` script, `E04xx` this crate |
//!
//! After any error the session is still usable, and nothing the failed command was asked
//! to change has changed, with two exceptions: `game.step` keeps the steps that ran
//! before a script failed, and a script that fails part way through its step keeps what
//! it wrote before failing.
//!
//! # Trust
//!
//! Each command has a class: `read` looks, `write` changes the running game, and
//! `trusted-project-only` runs code the client supplies (`script.reload`) or writes the
//! project's files (`project.add`, `project.remove`, `project.rename` and its
//! `project.undo` and `project.redo`).
//! `debug.evaluate` runs a line of the client's in a stopped script and is in that class too. A [`Server`]
//! is given the class its clients are granted, and the check runs in the one function
//! every transport goes through ([`call`]). In this version `frost serve` and `frost mcp`
//! grant every class to whoever connects, which is why they listen only on this machine.
//! Two commands write the project's files: `project.add`, a new scene or script from the
//! engine's stub (or a scene as a copy of one of the game's, `from`; or a script with
//! nothing in it, `empty: true`), named in the project file edited in place, as one
//! change `project.undo` takes back, and `project.remove`, that
//! taken back while the file is still the stub, or any file removed that nothing names
//! (`{file}`: a change `project.undo` takes back, the file kept in `.frost/removed/N/`;
//! `unlist: true` takes it out of the project file's keys too, and `maybe: true`
//! removes it although a script's call that is not followed may name it).
//! `project.rename {from, to}` moves one file and writes its new name over the old at
//! every place `project.refs` lists, each between its own quotes and in the spelling it
//! had, and answers `{from, to, rewrote, left, moved, runs, change}`; `dry: true` answers
//! the same, plays no run and changes nothing. A renamed script or picture keeps its
//! recorded runs: each that held before is written with what it comes to under the new
//! name, and the game as accepted with it, in the same change (`runs`; `rename/runs.rs`).
//! A picture's run is summed with each text the rename writes over read as now
//! (`World::checksum_retexted`: a `Sprite`'s `image`, a text in `state`), and only when
//! no place was `left`. A game served by a bare file name (`frost serve game.toml`) has the
//! empty path for its folder, read as the folder the program runs in. It is one change, numbered by `change`: `project.undo` puts
//! every file back byte for byte and `project.redo` makes it again, while the files are
//! as the change left them (`E0470` otherwise). The session keeps its latest 64 changes
//! and loads the game again from its files after each, as `game.reset` does. Refused in
//! words, with nothing changed: a name that is taken (`E0463`), no such file or a folder
//! (`E0464`), a path outside the game or not plain (`E0465`), another ending (`E0466`), a
//! place that names the file and cannot be written over, such as a name a script makes
//! as it runs (`E0467`; `force: true` renames and answers those as `left`), the project
//! file itself or a saved test into another folder (`E0468`), a game with no files
//! (`E0469`). Turning an agent's writes
//! into a changeset the user accepts or rejects, and trusting a project explicitly, are
//! later work.
//!
//! # Transports
//!
//! - `frost serve GAME.toml`: standard input and output. Nothing but protocol lines is
//!   written to standard output.
//! - `frost serve GAME.toml --port N`: a TCP socket on 127.0.0.1, never another address.
//!   Port 0 picks a free port; the port is printed with a token, and every connection
//!   sends the token first (see [`Listener`]). One client is served at a time, and the
//!   game keeps its state between clients.
//! - `frost mcp GAME.toml`: the Model Context Protocol over standard input and output.
//!   `frost mcp --join` speaks it for a session another process serves: [`mcp_answer`]
//!   with [`McpTools`] that carry each call out on that session's port.
//!
//! Each connection may say who it is (`session.hello`); what it writes then names that
//! hand, whatever the transport (see `hands.rs`). A name is only said: the right to change
//! the game is held per hand by a token of its own, which the editor asks for
//! (`session.token`, a join file for that hand alone) and whose hand it puts into
//! planning and lets out again (`session.mode`). The engine refuses a planning hand's
//! writes (`E0447`) on every connection that came by its token, open or made later.
//! - `frost dev GAME.toml [--port N]`: the game in a window, and the same TCP socket beside
//!   it. Any number of clients may connect. Their requests are queued by an [`Inbox`] and
//!   carried out between frames on the thread that runs the game, so a command never
//!   sees half a step.
//!
//! A line may be [`LINE_MAX`] bytes long, on every transport; a longer one is refused
//! with `E0425` and ends the connection.
//!
//! All of it is blocking `std` I/O. The game and every command run on one thread; under
//! `frost dev` further threads only read and write the clients' lines. A copy of the game
//! (below) runs on a thread of its own, and its commands there.
//!
//! # Copies
//!
//! `copy.make {name?, for?, mode?, at?, about?}` (the session's owner only: its standard
//! streams or its own token, `E0474` from anyone else) copies every file of the game into
//! `.frost/copies/NAME/` beside the project file and loads that folder as a game of its own,
//! on a thread of its own, from the person's game as it stands (put in as `game.restore`
//! puts a moment back) or at step `at` of the recording. With `for: TAG` it makes that
//! tag's hand a token of its own, as `session.token` does (mode `trial` unless `mode`
//! says), and the hand is in the copy: every command a connection that came by that token
//! sends is answered by the copy, with no new parameter; a tag whose hand works in another
//! copy is refused (`E0480`, naming that copy), as `copy.give` refuses it, and nothing is
//! made. The owner sends `copy: NAME` on
//! any command instead; it is taken off before the command sees it. `copy.*`,
//! `session.*` and `change.test` are always the session's own. A file saved in a copy's
//! folder is taken in at the copy's next command (a script swapped, keeping its state; a
//! picture shown; anything else the copy's game loaded again). `copy.list` says where
//! each stands and what its folder changed from what was copied, line by line;
//! `change.test {copy}` plays exactly those changes over the game as served, and `with:
//! [{copy}]` another copy's under them; `copy.drop` stops it and removes its folder, and
//! its hand is refused from then on (`E0473`), never let into the person's game.
//! Refused: no copy of that name (`E0473`, naming those there are), a hand in a copy
//! naming another or anyone but the owner naming one (`E0474`), the debugger in a copy
//! (`E0475`), a copy that cannot be made (`E0476`: a game handed to the program, a name
//! taken or its folder there already, a copy that does not load). Nothing a copy does
//! moves the person's game: its step, checksum, snapshots, keyframes, log, hands or files.
//! A copy has no save place and no sound. When the session ends, the copies' games stop
//! and their folders stay. `copy.list` never waits for a copy busy with a long command:
//! it answers where the copy last stood, with `busy`. The session's join files are never
//! copied into a copy.
//!
//! `copy.land {copy?, says?}` merges what a copy changed since its base onto the game's
//! files as they are now, line by line; lines changed on both sides are refused naming
//! them (`E0477`), nothing written. The merge is played over the game beside it on the
//! recording and held to what it says, as `change.test` holds a folder; a part said both
//! by it and by a landing since its base must also be what it is in the copy played
//! alone, or the landing is held with the step and both values. A change that passes is
//! written as one change `project.undo` takes back byte for byte, with the run it now
//! comes to and the shots it changed accepted; each saved test of the game is held the same way on
//! its own recording and its new run written in the same change (one whose run did not hold
//! before is left as it was, one that moves unsaid holds the landing); a copy's hand lands its own only in mode
//! `free`, and is otherwise told it `waits` for the person. `copy.rebase` puts a copy on
//! what has landed (a copy never takes a landing in by itself); `copy.landed` is the log
//! of landings and of those held. `E0478`: nothing to land, or a file not written.
//!
//! Any hand may name `copy: "stage"` on a command that reads or plays: the Stage, one world of
//! no hand that shows every copy's changes at once, landed or not, made at the first ask and
//! kept up with each save. `copy.stage` says who changed what, what waits and why, and where
//! several copies changed one place. It lands nothing, and is never landed, rebased, queued or
//! given, nor sent a command that writes files (`E0615`).
//!
//! A copy is kept. Idle ten minutes (looked at as each request is taken in), made room
//! for when a seventeenth would be live, or at `copy.park {copy?}`, it is parked: its game
//! let go, its folder, its base and one moment kept (under 100 KB beyond its folder), and
//! the next command that reaches it wakes it from that moment, so it goes on as it would
//! have. 256 copies are kept at most, live and parked (`E0479`, naming the one idle
//! longest). `copy.give {copy, to, mode?}` gives a copy to the hand of a tag; the hand it
//! had is refused from then on (`E0480`). Each copy's base, what it is about and where it
//! last stood are kept on disk beside its folder (`.frost/copies/NAME.json`, no token in
//! it), and the landing log in `.frost/landings.json`: a game served again finds its
//! copies, parked (woken at their step, played on the recording), and numbers its
//! landings on. A folder there with no record is listed and never woken, landed or
//! rebased (`E0481`) until it is dropped; a copy busy with a command is not parked
//! (`E0481`), and is dropped without waiting for it. No join file, the session's or one
//! left by another, is copied into a copy, landed or rebased.
//!
//! # Net
//!
//! A game of 2 to 8 players (16 through a relay) is played with other peers by rollback on its inputs
//! (`docs/multiplayer.md`): `net.host` opens a session on a UDP socket (127.0.0.1 unless
//! another address is given) as peer 0, `net.join {address}` joins it and answers the
//! player this peer owns once the host has every player, and `net.run {steps, input}`
//! plays, predicting what has not come and rolling back when it comes otherwise, until
//! the steps are confirmed on every peer or two worlds were found to differ. Only inputs
//! travel, in the recording's own form. `net.status` reads the counters and the first
//! difference (`desync`: the step, the part as `world.checksum` names parts, the thing
//! and both values; code `E0542`); `net.condition` and `net.desync` make a link or a
//! world worse on purpose, for tests; `net.leave` closes the socket. After a session
//! `input.history` is every player's confirmed input, a recording `frost test` holds.
//! `net.run` blocks the connection that sent it, as `game.step` does. Refusals are
//! `E0540` to `E0549` and `E0565` to `E0570`.
//!
//! # Cell residency
//!
//! `stream.read` returns the current step and streaming world state: `active` cells,
//! `holds`, dormant `saved` rows, world-owned `escaped` handles and `ready`. `null` in
//! a game without `[stream]`. E0576 refuses malformed grids or unsupported connected
//! cell things; E0577 an absent/unplaced follower or invalid coordinate; E0578 a name
//! collision on entry; E0579 a hold for an undeclared cell. Errors name the file and
//! the repair. `frost reference project` describes the grid, events and ownership rules.
//!
//! # An exported game
//!
//! An exported player serves no protocol. What it can be held to is its recording:
//! export with `--recording`, and the player started with `--hold N` (a desktop export:
//! `DIR/NAME --hold N`; a web export: the page opened as `/?hold=N`) plays the recording
//! for N steps, stands still and prints `frost_player: holding at step N checksum X`, on
//! standard output or the browser's console. X is the world's checksum at that step, the
//! one `frost run --headless --steps N` prints and `game.info` reports, not the checksum
//! of the whole run that `frost test` holds a project's `replay` to. The page takes
//! `&backend=gl` or `&backend=gpu` to pick its build, `&size=WxH` for the canvas, and
//! `&report=/path` to POST the held frame as a PNG to that path on the host that served
//! it, with every printed line in the header `X-Frost-Lines` (percent-encoded, a line
//! feed between lines) and the build in `X-Frost-Backend`. `frost test` does not do this
//! itself: it would need a browser.
//!
//! # MCP
//!
//! Bundled instructions are read with `skills.search {query, limit?}` and
//! `skills.get {name, page?}` (read trust, no game state changed). Search ranks names,
//! descriptions and headings; get pages through SKILL.md and its companion files,
//! returning `{name, page, pages, file, text}`. Page numbers start at zero. Concatenate
//! each file's text to recover its bytes. Both answers stay under 4 KB, including MCP
//! wrapping; use the command declarations for limits and errors.
//!
//! Revision 2026-07-28 ([`MCP_REVISION`]): `server/discover`, `tools/list` and
//! `tools/call`. A request names the revision it speaks in its parameters, under
//! `_meta`, with the key `io.modelcontextprotocol/protocolVersion`:
//!
//! ```text
//! {"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}
//! ```
//!
//! The key is checked on every request that carries it: any other revision is refused
//! with -32022 (`E0418`) and the supported list. A request without the key is taken to
//! speak this revision and is answered. The `initialize` handshake of
//! the revisions up to 2025-11-25 is answered as well, for clients that have not moved.
//!
//! Each command is one tool. The tool's name is the command's with `_` for the dot
//! (`game_step`), because many clients do not accept a dot. Its description, input schema
//! and hints (`readOnlyHint`, `destructiveHint`) come from the declaration, and a
//! write-class tool says so at the start of its description. A result is returned as
//! `structuredContent` and as the same JSON in a text block; a picture
//! (`frame.capture`) is returned as an image block. A command that refuses is a result
//! with `isError: true` whose text is the error message.
//!
//! # Project files
//!
//! The file a session loads is described at the top of `project.rs`.

#[cfg(feature = "protocol")]
mod ab;
// Quality that adapts to the card (`[tiers] adapt`): what a player draws, never the world.
#[cfg(feature = "adapt")]
mod adapt;
// UI 2: screens in TSX, compiled as a game loads; the tools' alone.
#[cfg(feature = "protocol")]
mod about;
#[cfg(feature = "protocol")]
mod accepted;
mod activity;
#[cfg(feature = "protocol")]
mod add;
mod blame;
mod bones;
#[cfg(feature = "protocol")]
mod catalogue;
#[cfg(feature = "protocol")]
mod change;
#[cfg(feature = "protocol")]
mod change_page;
#[cfg(feature = "protocol")]
mod change_values;
#[cfg(feature = "protocol")]
mod check;
#[cfg(feature = "protocol")]
mod commands;
#[cfg(feature = "protocol")]
mod cooked;
#[cfg(all(feature = "protocol", feature = "render"))]
mod cooking;
#[cfg(feature = "protocol")]
mod copies;
mod data;
#[cfg(feature = "protocol")]
mod doctor;
#[cfg(feature = "protocol")]
mod edit;
mod edits;
mod error;
#[cfg(feature = "protocol")]
mod events;
#[cfg(all(feature = "protocol", feature = "render"))]
pub mod film;
#[cfg(feature = "protocol")]
mod flame;
mod game;
#[cfg(feature = "protocol")]
mod goal;
#[cfg(feature = "protocol")]
mod hands;
#[cfg(feature = "protocol")]
mod held;
#[cfg(feature = "protocol")]
mod inspect;
#[cfg(all(feature = "protocol", feature = "script"))]
mod intel;
#[cfg(all(feature = "protocol", feature = "script"))]
mod kept;
#[cfg(feature = "protocol")]
mod keyframes;
mod later;
#[cfg(feature = "protocol")]
mod loading;
mod looked;
#[cfg(feature = "protocol")]
mod mcp;
#[cfg(feature = "net")]
mod net;
#[cfg(feature = "protocol")]
mod next;
#[cfg(all(feature = "protocol", feature = "script"))]
mod nil;
#[cfg(all(feature = "protocol", feature = "dotnet"))]
pub use inspect::Inspected as FusionInspected;
#[cfg(feature = "protocol")]
pub use inspect::{next as fusion_next, said as fusion_said};
#[cfg(feature = "protocol")]
mod optimize;
#[cfg(all(feature = "protocol", feature = "physics"))]
mod overlay;
mod owned;
mod pace;
#[cfg(feature = "page")]
mod page;
#[cfg(feature = "protocol")]
mod page_script;
mod parents;
mod parts;
#[cfg(feature = "protocol")]
mod picture;
#[cfg(all(feature = "protocol", feature = "render"))]
mod pictured;
#[cfg(feature = "protocol")]
mod playtest;
#[cfg(feature = "screens")]
mod screens;
#[cfg(feature = "protocol")]
mod went;
/// The name a game's screens (UI 2) have among its scripts, and under which they keep their
/// state in the world. The engine runs them from their form (`.frost/ui/screens.form`) and
/// no Luau file of this name is made any more: the name is kept because the state's name
/// is in every recorded run's checksum, which a new name would move.
pub const SCREENS_SCRIPT: &str = ".frost/ui/screens.luau";
/// Where what a game's screens compiled to is kept in the tools, and where an export keeps
/// it: a web host need not serve a hidden folder.
pub const SCREENS_MADE: (&str, &str) = (".frost/ui/", "screens/");
#[cfg(feature = "tsx")]
mod tsx;
#[cfg(all(feature = "protocol", feature = "render"))]
pub use pictured::{pictures_report, Pictured};
mod placed;
mod play;
#[cfg(all(feature = "protocol", feature = "script"))]
mod printed;
#[cfg(feature = "protocol")]
pub mod profiling;
mod progress;
mod project;
#[cfg(feature = "protocol")]
mod prove;
#[cfg(feature = "protocol")]
mod prove_shots;
#[cfg(feature = "protocol")]
mod query;
#[cfg(feature = "protocol")]
mod record;
#[cfg(feature = "protocol")]
pub mod reference;
#[cfg(all(feature = "protocol", feature = "script"))]
mod refs;
mod reloaded;
mod reloads;
#[cfg(all(feature = "protocol", feature = "script"))]
mod rename;
#[cfg(feature = "render")]
mod ring;
#[cfg(feature = "protocol")]
mod rpc;
mod runs;
mod saves;
#[cfg(feature = "protocol")]
mod scale;
mod schedule;
#[cfg(feature = "protocol")]
mod search;
#[cfg(feature = "protocol")]
mod series;
#[cfg(feature = "protocol")]
mod server;
mod session;
mod settle;
mod shipped;
#[cfg(all(feature = "protocol", feature = "render"))]
mod shots;
#[cfg(feature = "protocol")]
mod sim;
#[cfg(feature = "net")]
mod snapshot;
mod sound;
mod source;
#[cfg(feature = "protocol")]
mod sources;
mod splash;
mod strays;
#[cfg(feature = "protocol")]
mod studio;
#[cfg(feature = "protocol")]
mod sum;
#[cfg(feature = "protocol")]
mod tools;
mod tuning;
#[cfg(feature = "protocol")]
mod watching;
/// The server side of a WebSocket: what `frost dev --web` and a relay speak to a browser.
#[cfg(feature = "protocol")]
pub mod web_socket;
#[cfg(feature = "protocol")]
mod written;

#[cfg(feature = "protocol")]
pub use about::About;
#[cfg(feature = "protocol")]
pub use add::{add, add_libraries, add_page_script, remove, Added, Removed, Start};
#[cfg(feature = "protocol")]
pub use catalogue::{call, describe, find, listing, Command, Field, Kind, Trust, CATALOGUE};
#[cfg(all(feature = "protocol", feature = "render"))]
pub use check::roles_lacked;
#[cfg(feature = "protocol")]
pub use check::{Declared, Problem};
#[cfg(feature = "protocol")]
pub use commands::{base64, bindable, check_report};
pub use error::{AtlasError, RemoteError};
/// The sealed pack an export writes (`frost_assets::pack`): what a player opens and checks,
/// then loads with [`Session::from_pack_keeping`].
pub use frost_assets::pack::{Pack, PackError, NAME as PACK};
/// The file beside an exported game's project that says which of its files a web page
/// fetches while it plays (`later.rs`).
pub use later::FILE as LATER;
/// The size, deflated, at or under which a file a web export ships is fetched first.
#[cfg(feature = "protocol")]
pub use later::SMALL;
#[cfg(feature = "protocol")]
pub use mcp::{answer as mcp_answer, Tools as McpTools, REVISION as MCP_REVISION};
pub use play::{Control, ControlKind, Play};
pub use progress::{watching, Progress};
pub use project::{
    display_asked, named, outline, pictures_in, pictures_of, profile_report, recorded, recording_replay,
    test_of, with_replay, ControlsLook, FingerSlot, KeyBinding, Pictures, Profile, ProjectError, Replay,
    RunSum, Shot, Web, WebLoader,
};
pub use source::listed;
#[cfg(all(feature = "protocol", feature = "render"))]
pub use studio::{stills, VIEWS as STILL_VIEWS};
#[cfg(feature = "protocol")]
pub use tools::{list_every_tool, CORE};
#[cfg(feature = "protocol")]
pub mod schema;

/// The project file's format, as a game's author reads it, in Markdown: every key with
/// what it means. The `project` module's documentation includes it and `frost reference`
/// prints it.
pub const REFERENCE: &str = include_str!("../reference.md");
#[cfg(feature = "protocol")]
pub use accepted::{accepted_files, accepted_folder, accepted_hash, accepted_name, AcceptedFile};
pub use activity::Freed;
#[cfg(feature = "protocol")]
pub use change::{serve_change_test, ChangeTest, Folders};
#[cfg(all(feature = "protocol", feature = "render"))]
pub use cooking::{
    atlas_in_blocks, cook_pictures, cooked_aseprite, cooked_atlas, cooked_model, grounds_over_the_cap,
    model_profile, model_shipped, over_the_web_cap, picture_in_blocks, pictures_cooked,
    tell_when_cooking_is_slow,
};
#[cfg(feature = "protocol")]
pub use doctor::{serve_doctor, Doctor};
/// What a game's menu is told of the network, and where it stands (`net.state`).
#[cfg(feature = "net")]
pub use frost_core::{NetPhase, NetState};
#[cfg(all(feature = "protocol", feature = "script"))]
pub use kept::kept_problems;
#[cfg(feature = "relayed")]
pub use net::invite;
#[cfg(feature = "relay")]
pub use net::relay::relay;
#[cfg(feature = "net")]
pub use net::{Counters, NetHands, NetMet, NetReport, Rollback, MOST_WINDOW};
#[cfg(all(feature = "render", feature = "basis"))]
pub use parts::basis::Picture;
#[cfg(feature = "render")]
pub use parts::meshes::model_pictures_decoded;
pub use parts::{scene_scale, SCENE_SCALES};
#[cfg(all(feature = "protocol", feature = "render"))]
pub use picture::{smaller_png, text_of, with_text, SET};
#[cfg(feature = "protocol")]
pub use prove_shots::evidence as proof_evidence;
#[cfg(feature = "protocol")]
pub use record::Record;
pub use reloads::{Changed, Reload};
pub use saves::{id_from, is_id, MOST_BYTES, MOST_SLOTS};
#[cfg(feature = "protocol")]
pub use server::{Dialect, Inbox, Listener, Server, LINE_MAX};
#[cfg(all(feature = "dotnet", feature = "protocol"))]
pub use session::recall::KeptLoad;
#[cfg(feature = "protocol")]
pub use session::shadow_maps_copied;
#[cfg(all(feature = "dotnet", feature = "fusion-native"))]
pub use session::ship::fused_copy;
#[cfg(feature = "protocol")]
pub use session::Frame;
pub use session::Session;
pub use settle::{Settle, Settling};
#[cfg(feature = "protocol")]
pub use shipped::with_tag_clips;
pub use shipped::{shipped_project, Shape};
#[cfg(all(feature = "protocol", feature = "render"))]
pub use shots::{compare, difference, side_by_side, Compared};
#[cfg(feature = "protocol")]
pub use sim::{Batch, Checksum, Plan, World as SimWorld, MOST_THREADS, MOST_WORLDS};
#[cfg(feature = "net")]
pub use snapshot::PutBack;
#[cfg(feature = "protocol")]
pub use sources::{credits, Sourced};
pub use splash::{SplashClock, SPLASH_SECONDS};
#[cfg(feature = "protocol")]
pub use sum::{parts_of, parts_overlap, same_paired};

mod stream;
/// The screens compiler measured as the tools run it (`examples/screens_speed.rs`).
#[cfg(feature = "tsx")]
#[doc(hidden)]
pub use tsx::speed::screens_speed;

// Last, so a player without the timings keeps every line above where it was.
#[cfg(feature = "timings")]
mod timings;
#[cfg(feature = "timings")]
pub use timings::timed_project;
