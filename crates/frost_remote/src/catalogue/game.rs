//! The game as a whole: where it stands, stepping it, its input and its scene.

use super::*;

const CSHARP: Field = field("csharp", Kind::Record, "null for a game with no C# script, and for an engine built without C#. For a game with one: {solution, dotnet, compiler}. solution is the path of the file a C# language server is started on for this game (game.slnx, in the engine's cache: the engine writes it and the project beside it whenever the game is loaded or checked, and an editor writes neither); dotnet is the major version of the .NET the engine runs scripts on, as text (\"11\"); compiler is the version of the engine's C# compiler (\"5.12.0\"), which a language server's own must not be older than. game.info adds scripts: each C# script's name with \"ahead\" when it runs compiled ahead of time (an exported game's, from its csharp/ folder) or \"runtime\" when the .NET runtime runs it, compiled as the game loaded.");

pub(super) const GAME_INFO: Command = Command {
    name: "game.info",
    summary: "Use to identify the loaded game and inspect its current step, checksum and warnings.",
    about: "Describes the loaded game and where its simulation stands.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("project", Kind::Text, "The file the game was loaded from, as the engine was given it, with / between its parts."),
        field("title", Kind::Text, "What the game is called: the project's `title`, or null when it gives none."),
        STEP,
        CHECKSUM,
        field("scripts", Kind::Texts, "The scripts' names: their paths as the project wrote them."),
        field("scenes", Kind::Texts, "The scenes scene.load can start: the project's `scene`, then its `scenes`."),
        field("scene", Kind::Text, "The scene the game is in now, by its name in scenes. Empty for a bare scene file, which has no name."),
        field("tuning", Kind::Records, "One {name, value, default, min, max, step, about} per number of the project's [tuning] table, in name order: what a script reads as tuning.NAME now, what the project file says, the least, the most and the spacing the project gives it, and its one line saying what it changes, each null when it gives none."),
        field("poses", Kind::Records, "One {clip, seconds, loops, events: [{at, name}]} per clip of the project's [poses], in name order: what a model's clip of that name sends as a Pose plays it (each event's name and the moment of the clip it is sent at), with the clip's length and whether it goes round, as the project file says them (the length as the models the game loads have it: E0486 otherwise; whether it goes round the project's word, over the models'). [] for a project with none. Here beside tuning because it is the project's, not a model's: one entry serves every model with a clip of that name."),
        field("layers", Kind::Records, "One {name, number} per name of the project's [layers] table, lowest number first: the names the game gives its drawing layers, for a tool to offer a thing's layer as a choice of names and say which layer it is on. A layer is the whole number in the `layer` of a Rect, Sprite, Text, Tilemap, Shape or Emitter (world.set writes the number); a name is a way to write it in a scene file. [] for a project with none."),
        field("actions", Kind::Texts, "The input actions input.set accepts."),
        field("players", Kind::Integer, "How many players have input. They count from 0."),
        field("seed", Kind::Integer, "The seed the random source started from at step 0."),
        field("width", Kind::Integer, "The frame's width in pixels; one world unit is one pixel."),
        field("height", Kind::Integer, "The frame's height in pixels."),
        field("window", Kind::Record, "The window the game is drawn into, {pixels: [w, h], points: [w, h], scale, vsync}: the pixels drawn, the window's size in the screen's points, pixels to a point (2 on a Retina screen: a 960 by 540 window draws 1920 by 1080 pixels), and whether its frames wait for the display (false under frost dev --uncapped). null with no window (frost serve, frost mcp: pictures are drawn at the frame's size)."),
        field("display", Kind::Record, "What the game asks of the display now, {fps, scale, tier}: the most pictures drawn a second (0: as many as the display shows), how large a 3D game's scene is drawn, of the frame each way (1: its own pixels), and the quality tier it is drawn in by its name in the project file's `[tiers]` (null: as the file is written), as the project file says (`[window] fps`, `[render] scale`) or a script asked since (`frame.fps`, `frame.scale`, `frame.tier`). Never the world's: no checksum has it. Said with no window too: a picture drawn off-screen is drawn at this scale."),
        field("background", Kind::Integer, "The colour behind everything, as 0xRRGGBB: the project's `background` under `[window]`."),
        field("filter", Kind::Text, "How pictures are sampled at another size: \"nearest\" or \"linear\", the project's `filter` under `[window]`."),
        field("warnings", Kind::Texts, "What is probably a mistake though the game loaded, each line starting with a code."),
        STOPPED,
        field("failed_step", Kind::Integer, "The step that failed when the last step did (a script's error, E0302 and the like): `step` is then that one, counted though it did not finish, and the step before it was the last good one. null when the last step finished, and after the game is put back to a moment (game.seek, game.restore, game.reset) that has none."),
        field("whole", Kind::Scalar, "true when the world is as a step left it whole; false when it is as the failed step left it part way, its later stages not run: game.seek {step: failed_step - 1} brings back the last good world where the game is on its recording."),
        CSHARP,
        field("cooked", Kind::Record, "What loading the game cooked, and drawing it (a model's pictures are cooked at the first frame), as {fresh, cached, ms, why}: fresh is how many models, pictures and atlases were cooked now, cached how many were taken from the cook's cache, ms how long the load and the draws that cooked took in milliseconds. why says why any were cooked now, one of \"importers\" (the engine's importer for them changed since a program last cooked in this cache, so each is cooked again once), \"files\" (the game's files are new or changed), \"first\" (the cache is new) or \"off\" (there is no cache: FROST_CACHE=off); null when none were. A reset or a reload does not change it."),
        field("taken_in", Kind::Records, "The latest files of the game saved while frost serve or frost mcp served it, which the session took in by itself before the next command, oldest first (at most 32): {file, what, step, ms, error}. what is \"reloaded\" (a script's code swapped, its state kept), \"waiting\" (swapped once the step the debugger holds is over), \"redrawn\" (a picture shown as it is now), \"swapped\" (what is only drawn or heard taken in place: a material's or effect's WGSL, a model or a file beside it, a sound, a project file changing only its [render], bloom, ao, background, replay, shots or [playtest]; or a save of what the game was told already: a scene whose every difference is a field last set to that value with world.set, a [tuning] number set with tuning.set, a script's code handed over with script.reload; the world untouched), \"restarted\" (the game loaded again from its files: step 0) or \"refused\" (it does not load; the game runs on as it was, error says why with its file and line, and it is tried again once saved again). step is where the game stood after it, ms how long taking it in took. Empty under frost dev, which takes saves in itself, and for a copy, whose copy.list says its last_change."),
        field("saves", Kind::Record, "Where an exported game keeps its saves on a phone, for a game whose scripts name save. (null otherwise): {id, ios, android, backup}. id is the project's (null when it gives none, and the paths then say ID: the export names the folder from the game's folder, W0452); ios and android are the folders in the app's own; backup is [export] backup, whether a phone backs the saves up and brings them to a new phone (an iPhone does whatever it says; docs/export.md, Saves and backup)."),
        field("acts", Kind::Records, "The project's acts ([acts]), each a graph of states an Acts plays, for an editor to draw: {name, start, any, states}. states are {name, clip, speed, send, go} in the order of their names; go and any are transitions {to, when, fade}, when the conditions as the project writes them (\"Hero.vx != 0\", \"on jump\", \"done\"). The state each thing is in is its Acts.state, in the world. Empty with none."),
        field("terrains", Kind::Records, "The project's terrain sets ([terrains]), in the order of their names, for a brush that paints them: {name, image, match, terrains}. image is the tileset picture the set is drawn on; match is \"both\", \"sides\" or \"corners\"; terrains is the set's terrain characters, in the order its keys first name them, each one a map's rows may hold (frame.at's tile says which a cell draws). Empty with none."),
    ],
    run: run::game_info,
};

pub(super) const GAME_CHECK: Command = Command {
    name: "game.check",
    summary: "Use after editing game files to find load errors and warnings without changing the running game.",
    about: "Checks the game's files as they are now, without touching the running game: what loading them would refuse, and what it would warn of. The files are loaded into a second game that is thrown away, which runs what a load runs: each script's top level, and on_scene for the scene the game starts in. When that game loads with no error, its first second (60 steps) is played on its recording, or at rest where the recording is not in the project file, and the first step that fails is one more error, saying its step. No sound is played and no file is written. What only running the game finds (W1112, a joint that lost an end to a despawn) is in game.status, and frost run and frost test print it.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("errors", Kind::Integer, "How many problems would stop the game from loading."),
        field("warnings", Kind::Integer, "How many are probably mistakes though the game loads."),
        field(
            "problems",
            Kind::Records,
            "Errors first: {severity, code, file, line, message}. severity is \"error\" or \"warning\"; file is the file's path from the project file's folder, with / between its parts on every system; file and line are null when the problem has none; message is what loading the game would say: it carries the code and what to do. A project file and a scene file are each read up to their first mistake.",
        ),
        CSHARP,
        crate::next::NEXT,
    ],
    run: run::game_check,
};

pub(super) const GAME_PLAYTEST: Command = Command {
    name: "game.playtest",
    summary: "Use after a change to learn whether the game can still be won: its pilot plays it from the start, and one answer says won, lost or stuck, at which step and what changed last, with a picture.",
    about: "Plays the game from its start, in a game loaded aside from its files (the game served is not touched), until the project's [playtest] table says how it ended: won or lost (its win or lose held after that step), stuck (nothing of its progress changed for so many steps), out_of_steps, or failed (a step of the game failed). Who plays is the table's pilot, a Luau script that reads the game and holds its inputs, or with none named the project's recording, which goes on as it was made whatever the game does now. What was held is kept as a recording that plays again with no pilot, to the same checksum. The answer also has what else the play met: steps that failed, sound over full scale (W0438) or a game with sounds that makes none, actions no key, button, stick, pointer or finger slot reaches, and goals given that neither the play nor a search reaches (game.try from step 0, with nothing held and then each action held alone, each for budget steps, at most 32 tries a goal). A project with no [playtest] gets that much of a play of its recording to its end, and next has the table to write. A win or lose that holds before the first step is refused (E0613), and so is a pilot that cannot play or fails (E0614), which says nothing of the game. The text of the answer is at most 4096 bytes. frost reference playtest has the table and a pilot to start from.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("steps", Kind::Integer, "The most steps to play, at most 36000. Left out: the table's steps for a pilot, and for a recording to the end of it and of its replay."),
        optional("goals", Kind::Records, "At most 8 goals to look for on the way, each as game.step's until is written. Left out: none."),
        optional("budget", Kind::Integer, "How many steps each try of a goal's search plays, from 1 to 36000. Left out: 600."),
    ],
    result: &[
        field("outcome", Kind::Text, "\"won\", \"lost\", \"stuck\", \"out_of_steps\" or \"failed\"; null for a project with no [playtest]."),
        field("step", Kind::Integer, "The step the play ended at."),
        field("line", Kind::Text, "The play in sentences: how it ended and why, who played, and what else has to be known to believe it, such as a pilot that held nothing."),
        field("played_by", Kind::Text, "The pilot's file, or \"recording\"; null when there was neither and nothing was held."),
        field("progress", Kind::Records, "One {read, now, since} per read of the table's progress: what it stood at in the end (at most three values when several things have it), and the last step that changed it, 0 for none."),
        field("changed", Kind::Records, "The values of the game's own that changed last, at most five, the latest last: {step, what, was, now}. They are the fields of the project's components, the plain values at the top of each script's state, and the scene. A value that changes step after step is a motion and left out, and so is a component more than 64 things have."),
        field("recording", Kind::Text, "The file that plays this again with no pilot (frost run --headless --steps STEP --input FILE GAME.toml): .frost/playtest/NAME.toml beside the project file, NAME.toml being the project file's own name. The next play writes over it. null for a project with no [playtest], and for a game that is not on disk."),
        field("checksum", Kind::Text, "The world's checksum after that step, in hexadecimal, as frost run prints it. null when the step failed, which leaves the world part way."),
        field("still", Kind::Text, "The file of the picture, beside the recording, at most 480 pixels a side. null when none was written."),
        field("png", Kind::Png, "The picture: the game as the play left it. null for a project with no [playtest], and where line says why there is none."),
        field("printed", Kind::Records, "The last five lines the pilot printed: {step, file, line, text}, step the one it was about to play."),
        field("failed", Kind::Integer, "How many steps failed. With a [playtest] the first ends the play."),
        field(
            "items",
            Kind::Records,
            "What is wrong, each {kind, step, said, next, ...}: kind \"failed\" (a step that failed: code, file and line, each place once), \"sound\" (what: \"over\" with moments and peak, said the W0438 warning, step the first over; or \"silent\", a game with sounds whose play makes none, step the last), \"action\" (an action no input of a person reaches: action, and recorded, true when the play held it all the same, step the first it did, else null) or \"goal\" (a goal nothing reached: goal, tried, the tries made, at_end, where its field or key stood when the play ended, step the budget). said is the same in words; next is one {tool, args, why}, tool an MCP tool with args ready to send or null for a step outside the protocol.",
        ),
        field("goals", Kind::Records, "One {goal, reached, step, by, inputs} per goal: by is \"pilot\", \"recording\" or \"search\" and step the first step it held; inputs the try's stretch that reached it, for a search; null for those not reached."),
        crate::next::NEXT,
    ],
    run: crate::playtest::game_playtest,
};
pub(super) const GAME_WARM: Command = Command {
    name: "game.warm",
    summary: "Use to have the graphics device build the game's pipelines before the first picture, and to see how far it is.",
    about: "Opens the graphics device, has it begin building every pipeline the game is drawn with, and says how far it is: ready of of are built. They are built on threads beside the session, so it answers at once, and asked again it begins nothing more and says how far it is now: what an editor's progress bar polls. frost serve begins them itself once its first request is answered. A picture asked for before ready is of waits for the rest: seconds the first time a machine sees the game's shaders, since its system compiles each, and a fraction of one after. How far it is depends on time, so it is here and not in game.info, whose answer is the same for the same game at the same step. Fails with E0201 on a machine with no graphics adapter.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("ready", Kind::Integer, "How many of the pipelines asked for are built by now."),
        field("of", Kind::Integer, "How many pipelines the device was asked for: the game's, and any a picture asked for since."),
    ],
    run: run::game_warm,
};

pub(super) const GAME_STEP: Command = Command {
    name: "game.step",
    summary: "Use to play fixed steps with the live input held by input_set. Use game_seek to play the project's recording instead.",
    about: "Advances the simulation by fixed steps of 1/60 s, using the input held by input.set, not the project's recording: game.seek plays the recording to a step, as frost run and frost test do, so the same step of the two can show the game at different places. When a debugger stops a script it returns at once, with the steps so far and `stopped` saying where.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("steps", Kind::Integer, "How many steps to run, from 1 to 36000. Left out: 1."),
        optional("until", Kind::Record, search::UNTIL),
        optional("checksum", Kind::Scalar, "false: the answer's checksum is null and is not worked out, for a client that plays the game and shows it: the checksum reads every value of the world, which in one of 87,000 things takes as long as its step (9 ms). Past the end of the recording, the hand's last_run (session.hands) then has a null checksum too, except at the recording's last step itself. game.info and the next game.step without this give it as ever. Left out: true."),
    ],
    result: &[STEP, CHECKSUM, search::REACHED, STOPPED],
    run: run::game_step,
};

pub(super) const GAME_SEEK: Command = Command {
    name: "game.seek",
    summary: "Use to inspect a step of the project's recorded playthrough or compare a change on the same input. Moves the game and discards snapshots when rewinding.",
    about: "Puts the game at a step of the project's recording, as frost run --steps reaches it: for scrubbing a recorded game, and for showing a change before and after on the same input. A game only its recording has moved runs on from where it is; going back, or after game.step, world.set, scene.load, script.reload or a seeded reset, the game is put back to a moment of the recording the server kept on an earlier seek (one every 300 steps) and played on from there, or else loaded again from its files (a script changed with script.reload is then the file's again). It is loaded whenever that could make another game: a file of the game changed, or since the last load there was a script.reload, a tuning.set or blame.on, or a debugger is attached. Put back, the game's snapshots are kept, events.since starts at that moment and not at step 0 (from says where), and log.since has the lines printed before it.",
    trust: Trust::Write,
    read_only: false,
    params: &[field("step", Kind::Integer, "The step to stand at, from 0 to 36000. Past the end of the recording every action is at rest.")],
    result: &[
        STEP,
        CHECKSUM,
        field("keyframes", Kind::Record, "What the server keeps of the recording to go back by: {every, kept, steps, bytes, most_bytes}. A keyframe is taken every `every` steps (300) while a seek plays the recording; once they would take more than most_bytes (64 MiB) every other one goes and every doubles. kept is how many there are now, steps their steps in order (what a timeline marks as the places a seek starts from) and bytes about what they take: each is a snapshot of the game, game.snapshot's bytes. None are kept while one could be another game (see above)."),
        field("from", Kind::Integer, "The step this seek played on from: where the game stood, a keyframe's step, or 0."),
        field("started", Kind::Text, "How it got to `from`: \"here\" (it ran on from where it stood), \"keyframe\" (put back to a keyframe) or \"load\" (the game loaded again from its files)."),
        field("replayed", Kind::Integer, "How many steps it played from `from`: what the seek cost, with ms."),
        field("ms", Kind::Number, "How long the seek took, in milliseconds of the server's clock. Not part of the game: it differs from run to run."),
    ],
    run: run::game_seek,
};

pub(super) const GAME_TIME: Command = Command {
    name: "game.time",
    summary: "Use to pause or change playback speed in a host with a clock, such as frost dev. A stdio session still advances only when stepped.",
    about: "Sets how fast the game runs by itself, where a clock runs it (frost dev, a browser tab): 1 is sixty steps a second, 0 is paused, 0.5 is half speed. game.step steps a paused game. Sound is never slowed or paused. Where time moves only by game.step (frost serve, frost mcp) the rate is kept and changes nothing.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("rate", Kind::Number, "0 to pause, or from 0.1 to 4. Left out: the rate stays as it is.")],
    result: &[STEP, field("rate", Kind::Number, "The rate now.")],
    run: run::game_time,
};

pub(super) const GAME_RESET: Command = Command {
    name: "game.reset",
    summary: "Use to reload the game's files and return to step zero with input released. Forgets snapshots; keeps saves.",
    about: "Loads the game again from its files: step 0, the scene as written, every input at rest. Saves are kept: a game whose saves have a place (frost dev) starts from what is kept there, any other from the saves its recording declares. To empty a slot, save.set with no data.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional(
            "seed",
            Kind::Integer,
            "Where the random source starts, from 0 to 4294967295. Left out: the project's seed.",
        ),
        optional(
            "width",
            Kind::Integer,
            "With `height`: the frame's size from now on, in place of the project's, each from 1 to 4096. To see a game's interface at another shape. Left out: the size it has.",
        ),
        optional("height", Kind::Integer, "See `width`."),
    ],
    result: &[STEP, CHECKSUM, field("seed", Kind::Integer, "The seed the game now runs from.")],
    run: run::game_reset,
};

pub(super) const INPUT_SET: Command = Command {
    name: "input.set",
    summary: "Use to hold a player's action value before stepping or playing the game. It remains held until set again.",
    about: "Holds one player's value for an input action until it is set again. With actions in place of action and value, holds several at once, as a stretch of game.try's inputs or a project's recording writes them: {player?, actions: {move_x: 1, jump: 1}}.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("player", Kind::Integer, "The player, counting from 0. Left out: 0."),
        optional("action", Kind::Text, "An input action name, as game.info lists them. With value; or give actions."),
        optional(
            "value",
            Kind::Number,
            "An axis from -1 to 1, or a button: 1 held, 0 released. A value outside -1 to 1 is refused, but for an action bound to the pointer's motion (MouseWheel, MouseWheelX, MouseDeltaX, MouseDeltaY), which takes any finite value: notches, or pixels of the frame.",
        ),
        optional("actions", Kind::Record, "In place of action and value: each action's name and its value, as game.try's inputs write a stretch ({move_x: 1, jump: 1}), each held as value would be. All are checked before any is held."),
    ],
    result: &[
        field("player", Kind::Integer, "The player."),
        field("action", Kind::Text, "The action; with actions, the last of them by name."),
        field("value", Kind::Number, "The value now held; with actions, the last one's."),
        field("actions", Kind::Record, "With actions: each action's value now held. null without."),
    ],
    run: run::input_set,
};

pub(super) const INPUT_CAPTURE: Command = Command {
    name: "input.capture",
    summary: "Use to stand in for the device's answer to a game that asks for the pointer to be captured, before stepping.",
    about: "Holds whether the device holds a player's pointer captured, as recorded input: what a game reads with input.captured (Input.Captured in C#) until it is set again. What the game asked (input.capture) is world state and is answered too.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("player", Kind::Integer, "The player, counting from 0."),
        field("granted", Kind::Scalar, "true: the pointer is captured, as a system or a browser grants it; false: it is not."),
    ],
    result: &[
        field("player", Kind::Integer, "The player."),
        field("granted", Kind::Scalar, "What is held now."),
        field("asked", Kind::Scalar, "Whether the game asks for the player's pointer to be captured: world state, in the checksum."),
    ],
    run: run::input_capture,
};

pub(super) const INPUT_PAGE: Command = Command {
    name: "input.page",
    summary: "Use to say to the game what the web page around it would (events(\"page\")), before stepping.",
    about: "Says a name and a value in the stead of a player's web page, as recorded input: the next step reads it as a row { player, name, said } of events(\"page\"). With peers a relay gives it a step, the same on every machine. The name `token` is what a relay says of a player, { user, owned }, and may be said only to a game played alone.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("name", Kind::Text, "What it is about, 1 to 64 letters."),
        optional("said", Kind::Record, "The value: an object of numbers, strings, true or false, lists and objects; with its name at most 512 bytes as TOML. Left out: an empty one."),
        optional("player", Kind::Integer, "Whose page, counting from 0; left out, the player shown. With peers, only that one."),
    ],
    result: &[
        field("player", Kind::Integer, "The player."),
        field("name", Kind::Text, "The name said."),
    ],
    run: run::input_page,
};

pub(super) const INPUT_KEYS: Command = Command {
    name: "input.keys",
    summary: "Use to discover the game's action bindings, pointer actions and supported key or gamepad names.",
    about: "Lists the keys the project binds to input actions, and every key name the engine knows.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field(
            "keys",
            Kind::Records,
            "One {action, player, key, negative, positive} per binding, as the project file writes them under [input.keys]. A binding that names a gamepad's button or stick is read from the pad with the player's number. A button has key (the action is 1 while it is down) and null for the other two; an axis has negative and positive (-1 and 1 while each is down) and null for key. A name is given as written, also one that is not a key.",
        ),
        field(
            "names",
            Kind::Records,
            "Every key name there is, one {name, code}: name is what a project file writes (\"A\" to \"Z\", \"0\" to \"9\", \"Space\", \"Enter\", \"Tab\", \"Escape\", \"Left\", \"Right\", \"Up\", \"Down\", and the pointer's buttons \"MouseLeft\", \"MouseRight\", \"MouseMiddle\"; a finger on a touch screen is \"MouseLeft\"; a gamepad's sixteen buttons \"PadA\" to \"PadRight\"; the rest of a keyboard named as KeyboardEvent.code names it, \"PageUp\" to \"NumpadEnter\" (paging and editing keys, \"F1\" to \"F12\", \"ShiftLeft\" and the other modifiers by side, \"CapsLock\", punctuation such as \"BracketLeft\" and \"Backquote\", the number pad), and \"Back\", Android's Back; then the four directions of its sticks, \"PadLeftX\", \"PadLeftY\", \"PadRightX\", \"PadRightY\", each an axis by itself with right and up as 1; and last the pointer's motion this step, axes with no end: \"MouseWheel\" and \"MouseWheelX\" (the wheel's notches, away from the person and to the right as 1), \"MouseDeltaX\" and \"MouseDeltaY\" (how far it moved in the frame's pixels, right and up)) and code is what a browser reports for that key in KeyboardEvent.code (\"KeyA\", \"Digit0\", \"Space\", \"ArrowLeft\"; a button's code is its name).",
        ),
        field(
            "pointer",
            Kind::Record,
            "The {x, y, player} the project writes as pointer under [input]: the two actions that are told where the pointer (the mouse, or a finger) is, x from -1 at the frame's left edge to 1 at its right and y from -1 at its bottom to 1 at its top, and the player they are set for. null when the project names none. A client moves the pointer with input.set on those two actions.",
        ),
        field(
            "fingers",
            Kind::Records,
            "One {region, x, y, press, player, stick, shown, label, made} per finger slot, in the order a finger looks for a free slot: the project's `fingers` under [input], or, when it writes none, the touch controls made from its actions (made true; `frost check --explain-touch` says why each). region {x, y, w, h} is the part of the frame a finger takes the slot in, in the units of the pointer's place (-1 to 1, y up); x and y are the actions that hold the slot's finger's place (either may be null), press the action that is 1 while it is down (null for a stick that has none). Empty when there are none. A client plays a finger with input.set on those actions.",
        ),
    ],
    run: run::input_keys,
};

pub(super) const INPUT_HISTORY: Command = Command {
    name: "input.history",
    summary: "Use after playing to obtain the input recording for saving and replaying that run.",
    about: "Returns the input of every step so far in the form a project file records it, to save and replay.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        STEP,
        field("seed", Kind::Integer, "The seed the session started from; a replay needs the same one."),
        field("recording", Kind::Text, "The whole key as a project file writes it under `[input]`, from `recording = [` to the closing `]`, after a `saves` line when the session started from saves: paste it there as it is, or save it alone in a file for frost run --input and for `recording = \"run.toml\"`. With it and the seed, frost run reaches this step with this checksum, unless world.set changed the game on the way. A script reloaded since the game was loaded (a saved file taken in, or script.reload) is in it too, as `reloads = [{step, script, source}]` before `recording`: the steps run before the new code first ran, the script and its whole code; a replay swaps the same code in at the same step, so a run made while editing comes to the same checksum."),
        field("tuning", Kind::Records, "One {step, name, value} per tuning value set since the game was loaded, in order; one set before the game was loaded again is at step 0. Empty for a game on the project's own values. A replay sets them again: frost run --set tuning.NAME=VALUE for those at step 0, tuning.set at its step for one set later."),
        field("edits", Kind::Integers, "The step count at each change a client made to the game that is not input (a write to the world, scene.load, saves.set, debug.evaluate), oldest first, on the line of time the game is on: one made after a snapshot that game.restore put back is not here. The recording does not hold them: a replay of it goes another way from the first of these steps on. Empty when the recording is the whole of the run."),
        crate::next::NEXT,
    ],
    run: run::input_history,
};

pub(super) const SCENE_LOAD: Command = Command {
    name: "scene.load",
    summary: "Use to jump to another scene now while keeping script state and calling on_scene. Replaces the current entities; does not edit files.",
    about: "Starts one of the game's scenes now, as a script's scene.load does: the entities are replaced, scripts keep their state and have on_scene called. For jumping to a level; a replay of input.history does not repeat it.",
    trust: Trust::Write,
    read_only: false,
    params: &[field("name", Kind::Text, "The scene, as game.info lists them.")],
    result: &[field("scene", Kind::Text, "The scene that started."), STEP, CHECKSUM],
    run: run::scene_load,
};

pub(super) const CHANGE_PROVE: Command = Command {
    name: "change.prove",
    summary: "Use to make a change and prove it in one call: edits played aside, held to what they say, both runs played to the end, with how the run's ending changed and the next call.",
    about: "A change and its proof in one ask. The change is edits ({path, find, replace} or {path, text}, played from a folder of their own: the game's files are not written), or as change.test takes it (folder, copy, before, with, against). It is held to what it says as change.test holds it, and both games are then played to the end of the change's recording beside each other: differs_all names every part they differ in that it did not say, outcome how each run ends where they differ (the fields of the game's own components, the plain values at the top of each script's state, the scene), and expect holds the change's run to what it must still come to. passes is the test's verdict and every expect held. line leads with the run's ending; next is the ask to make after it. A test against a commit is not played to its end (why_no_outcome says so). Nothing of the game is written; the edits are kept in .frost/prove/edits until the next prove.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("after", Kind::Integer, "Unexpected-part offset from next.args.after. Replays the comparison; keep its files unchanged between pages. A record that cannot fit 4096 bytes with its context comes whole, alone on its page."),
        field("says", Kind::Texts, "What the change changes, as change.test takes it: parts as world.checksum names them (hero.Transform, Game.score, state:main.luau, entities), each PART or PART@STEP. May be empty with edits, a folder, a copy or before: the change says it changes nothing the run shows."),
        optional("edits", Kind::Records, "The change as edits to the game's files, in order, each {path, find, replace} (find must be in the file once) or {path, text} (the whole file). Not with folder, copy, before or against."),
        optional("expect", Kind::Records, "What the change's run must still come to where it ends, each {field: \"Game.mode\", entity?, op?, value} or {state: \"deaths\", script?, op?, value}; op is one of = != < <= > >= (= when left out)."),
        optional("folder", Kind::Text, "As change.test: a folder of changed files over the game's."),
        optional("copy", Kind::Text, "As change.test: a copy's changes."),
        optional("with", Kind::Records, "As change.test: changes both sides have."),
        optional("before", Kind::Record, "As change.test: {folder}, the game unchanged."),
        optional("against", Kind::Text, "As change.test: a commit. Its run's ending is not told."),
    ],
    result: &[
        field("remaining", Kind::Integer, "On a paged answer, the number of unexpected-part records still to read; next gives the call."),
        field("total", Kind::Integer, "On a paged answer, the number of unexpected-part records found."),
        field("passes", Kind::Scalar, "Whether the change differs only where it said and every expect holds."),
        field("line", Kind::Text, "In words, the run's ending first, then the test's line."),
        field("test", Kind::Record, "The test's verdict: {passes, differs, said, failed (the stage that failed), shots (the changed ones), behind}."),
        field("differs_all", Kind::Records, "Each part the two runs differ in that the change did not say, {part, first, writer}, writer the first differing field’s location when known, in the words says takes, earliest first, whole records fitting a 4096-byte default answer; next reads the rest. Explicit with comparison histories are additional. Null when the run was not played to its end."),
        field("outcome", Kind::Records, "How the two runs end, where they differ: {what, thing?, script?, was, now}, at most 12; empty when they end alike."),
        field("expect", Kind::Records, "Each expect, {expect, holds, now}."),
        field("steps", Kind::Integer, "The step the change's run ended at."),
        field("why_no_outcome", Kind::Text, "Why the runs were not played to their end, or null."),
        field("next", Kind::Records, "The asks to make next, the likeliest first, each {tool, args, why}."),
        field("ms", Kind::Number, "How long it took in the engine."),
    ],
    run: crate::prove::change_prove,
};

pub(super) const CHANGE_TEST: Command = Command {
    name: "change.test",
    summary: "Use to check that file changes affect only the declared parts and shots on recorded input. Plays comparisons aside from the running game.",
    about: "Holds a change to what it said it changes, as `frost test --says` does: the game's files on disk are played beside the same game at a commit, on the recorded input, step by step, and may differ only in the parts said, each from its step on, and in no shot but where a said part differs. With folder, no commit and no repository: the folder's files, read over the served game's files (a file it lacks is the game's), are played beside the game's own; with, folders of changes both sides have under it; before, a folder holding the whole game unchanged, played in place of the game's own files, which are then the changed side. With copy, a copy's changes (copy.make), played as such a folder; a hand in a copy that gives no folder tests its own. A copy behind a landing that changed a file it changed too is told so first (behind: {base, landings, files}): its own files lack what landed, so copy.rebase it before the test means anything there. For an editor's landing line and an agent's report without a shell: the same answer either way. It reads the files, not the running game (a script.reload not saved is not in it), plays the reference and changed recordings beside each other, and changes nothing. With with, a first differing component field also reports each change alone and a five-step value history (differs.comparison); each returned run is replayed only after that difference is known, only to that step and without pictures. A folder that cannot be one of these is refused in words (E0472).",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("after", Kind::Integer, "Unexpected-part offset from next.args.after. Replays the comparison; keep its files unchanged between pages. A record that cannot fit 4096 bytes with its context comes whole, alone on its page."),
        field("says", Kind::Texts, "What the change changes: parts as world.checksum names them (Transform.x, state:ball.luau, entities, or one thing's, ball.Transform.x), each as PART or PART@STEP, from its step on. With copy, a part said covers no value a part said by another copy's landing since the copy's base holds from the step it first differed there, unless said as written over it, PART@STEP! (the refusal names the landing). With folder or before it may be empty: the change says it changes nothing the run shows."),
        optional("against", Kind::Text, "The commit to hold the change against. Left out: HEAD. Not with folder or before."),
        optional("folder", Kind::Text, "A folder of changed files, each at its path from the project file's folder (scripts/go.luau): the change, tested against the game as served with no repository."),
        optional("copy", Kind::Text, "A copy of the game (copy.list names them): its changes, every file it changed or added since it was made, played over the game as served, as a folder would be, and every file it took away taken away; the copy then keeps what it said and what the test came to (copy.list's says and test). Not with folder or before. Left out by a hand in a copy that gives neither folder nor before: its own copy. Another copy than its own is refused (E0474)."),
        optional("with", Kind::Records, "Changes the test plays on both sides, under folder (or the copy): each {folder: PATH} or {copy: NAME}, a copy's changes, each on top of the ones before it. To ask whether two changes that pass alone pass together."),
        optional("before", Kind::Record, "{folder: PATH}: the game unchanged, whole, with its project file, played as the unchanged side in place of the game's files on disk (an editor's game as last kept)."),
    ],
    result: &[
        field("remaining", Kind::Integer, "On a paged answer, the number of unexpected-part records still to read; next gives the call."),
        field("total", Kind::Integer, "On a paged answer, the number of unexpected-part records found."),
        field("baseline", Kind::Text, "Which baseline was used: a commit, accepted files, or a served folder."),
        field("differs_all", Kind::Records, "The first occurrence of each unexpected part across the recording, earliest first: whole records fitting a 4096-byte default answer, each with its step and writer when known. Explicit with comparison histories are additional. next reads the rest."),
        field("says", Kind::Text, "Comma-separated parts for --says for this page if every reported difference is intended; review every page before accepting."),
        field("passes", Kind::Scalar, "Whether the game differs only where it said."),
        field("said", Kind::Records, "One {part, from, first_differs} per part said: first_differs the first step it differed at, null when it never did (a warning: the change did less than it said)."),
        field("differs", Kind::Record, "The first difference where nothing was said: {step, entity, component, field, value, was, writer}, or null. For a component field with with, adds comparison: {window: 5, from, to, alone, together, extra_steps}. from = max(0, step - 4), to = step; each run has {present, value, writer, samples, error}, samples at most five {step, present, value, writer} in step order, including step 0 when in range. Scalars have the same JSON types as world.get; writer is blame.value's structured writer, or null when unknown or absent. present false means the thing, component or field is absent; null with error means that standalone run could not load or reach the step, or its own replay ends earlier (samples empty). alone is in hands order, each with folder or copy and who, each on its OWN recording; with changes alone use before when supplied, otherwise the served game; the final hand uses the served game plus folder; together is the changed test run. These observations do not certify that an alone test passes: read its own change.test verdict. was remains the test reference, never a substitute for alone. Passing tests take no field snapshots. After a field difference, each returned run is replayed once through to with writer tracking, sampling only that field in the window; extra_steps counts all attempted comparison steps, at most (hands + 1) * to. At most five samples and one final value/writer per returned run are retained; one replay session is live at a time. No history is cached across requests. No comparison for non-field differences, a passing test or a test without with."),
        field("shots", Kind::Records, "One {name, step, changed, passes} per shot taken beside the commit's."),
        field("game", Kind::Text, "The project file, as `frost test` names it."),
        field("line", Kind::Text, "The line `frost test --says` prints: \"differs from the game as committed only where it said: ...\" or what failed; of a folder, \"differs from the game as served ...\"."),
        field("warnings", Kind::Texts, "Its warnings: a part said that never differed."),
        field("stages", Kind::Records, "Of folders only (a test against a commit does not answer it): {name, passes, line} for loads (the changed files load), plays (no step of the change fails), said (it differs only where it said) and pictures (each shot as said), in that order; passes null for a stage the test did not reach."),
        field("steps", Kind::Integer, "Of folders only (a test against a commit does not answer it): the steps of the recording played."),
        field("on", Kind::Record, "Of folders only (a test against a commit does not answer it): {landing, with}: what the change was played on top of, with the folders of with as given and a copy by its name; landing the number of the game's last landing (0 before any; copy.landed)."),
        field("hands", Kind::Records, "Of folders only (a test against a commit does not answer it): {folder, lines: [{path, from, to}]} for each of with and then folder (or the copy), or {copy, who, lines} for a copy, who its hand's name: the lines each changed, by its file's lines against the files under it (from and to null for a file that is not text; a file a copy took away is {path, from: null, to: null, gone: true}). With before and no folder, the game's own files against before."),
        field("ms", Kind::Number, "Of folders only (a test against a commit does not answer it): how long the test took in the engine."),
        crate::next::NEXT,
    ],
    run: crate::change::change_test,
};
