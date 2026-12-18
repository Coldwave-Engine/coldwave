//! Scripts: swapping their code, their kept state, and what they print.

use super::*;

pub(super) const SCRIPT_RELOAD: Command = Command {
    name: "script.reload",
    summary: "Use to try new script code in a trusted game while preserving the world and script state. Runs supplied code; does not save it to disk.",
    about: "Swaps one script's code while the game runs, keeping the world and the script's state.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        field("name", Kind::Text, "The script's name, as game.info lists them."),
        field("source", Kind::Text, "The new source: Luau, or C# for a script whose name ends in .cs. If it does not load, the old code stays, and the error's data has its line and column."),
    ],
    result: &[
        field("name", Kind::Text, "The script that was swapped."),
        STEP,
        field("queued", Kind::Scalar, "false: the code is swapped. true: the debugger holds a script stopped, and the code is swapped when that step is over; script.reloads then says whether it loaded."),
    ],
    run: run::script_reload,
};

pub(super) const SCRIPT_STATE: Command = Command {
    name: "script.state",
    summary: "Use to inspect the plain state tables scripts kept at the end of the last step.",
    about: "Reads what scripts keep between steps: each script's `state` table, as it was stored with the world at the end of the last step.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("name", Kind::Text, "Only this script. Left out: every script.")],
    result: &[
        STEP,
        field("states", Kind::Record, "Each script's name with its state. A Luau table with keys 1 to n is a list; any other table is an object, a number key written as text; an empty table is always {}. An entity is the number generation * 4294967296 + index, a whole number below 2^53 (4294967299 is e3.1). A number that is not finite is the text \"Infinity\", \"-Infinity\" or \"NaN\"."),
        field("kinds", Kind::Record, "What a kept value is, where it is more than the plain value it reads as: a script's name with {key: kind} for each such key of its state, a key inside a table written with dots (\"boss.target\"). A key that is not here is a plain value, and a script with none is not here: {} for a game of Luau scripts, whose values say what they are. The one kind is \"thing\": a C# script's `Thing` field, whose number is an entity as above, or -1 for no thing."),
    ],
    run: run::script_state,
};

pub(super) const SCRIPT_RELOADS: Command = Command {
    name: "script.reloads",
    summary: "Use after saving a script to check reload errors and the time until the new code ran or reached the screen.",
    about: "Lists the latest script reloads: which worked, which failed and why, and how long each took to reach the screen.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[field(
    "reloads",
    Kind::Records,
    "Up to 32, oldest first: {number, script, step, source, ok, error, ms_to_step, ms_to_screen, ms_from_save, ms_compile, state}. source is \"file\" for a saved file and \"command\" for script.reload. A reload is finished when ok is false or ms_to_step is a number: a step has run the new code, in that time from the change being noticed. ms_to_screen and ms_from_save (from the save itself) are null until a window has shown a frame that ran the new code, which a hidden or covered window does not do; wait on ms_to_step, not on them. ms_compile is the C# compiler's time inside ms_to_step, for a reload that took or was refused (null for Luau); state names each field of a C# script's [State] struct the new code let go, started again or converted (empty when it kept all).",
    )],
    run: run::script_reloads,
};

#[cfg(feature = "script")]
pub(super) const LOG_SINCE: Command = Command {
    name: "log.since",
    summary: "Use to read script prints and warnings since a step, with their source locations.",
    about: "Reads what the game said in every step after a given one: the lines its scripts printed, each with the file and line of the `print`, and the warnings game.info lists, each once when it first appears. Scripts print to standard error, which a client does not read; this is the same text. Lines printed by a script the debugger holds stopped are there at once, so a client that polls while stopped passes `after`. The log is of one line of time: game.reset starts it again, empty, and it keeps the latest 4096 lines.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("step", Kind::Integer, "Lines of steps after this one are returned: pass the step of the last answer you had. Left out: every line the log keeps, those the scripts printed while loading (step 0) among them."),
        optional("after", Kind::Integer, "Only lines whose `n` is greater: pass the `made` of the last answer you had to get each line once, whatever the step. When `made` comes back smaller than the one you hold, the game was loaded again: start from 0."),
    ],
    result: &[
        STEP,
        field("from", Kind::Integer, "The step the answer starts after: the one asked for (0 when none was), or a later one when the log does not go back that far."),
        field("made", Kind::Integer, "How many lines the game has said since it was loaded: the `n` of the newest."),
        field(
            "lines",
            Kind::Records,
            "One {n, step, kind, file, line, text} per line, in the order said. n counts the lines from 1. step is how many steps had run when the step that said it ended. kind is \"print\" or \"warning\". file and line are where the `print` was called, a script or a library of the game; null for a warning.",
        ),
    ],
    run: crate::printed::log_since,
};

/// What every answer of the two below says of how it was read.
#[cfg(feature = "script")]
const READ: Field = field(
    "read",
    Kind::Text,
    "How the answer was read: \"text\", the scripts' text and the scene and project files, not the values it runs with. A call to the engine through another name (`local f = get; f(e, \"Body\", \"vx\")`) is not seen, and a local that shadows an engine function is taken for it.",
);
#[cfg(feature = "script")]
const COLUMNS: Field = field(
    "columns",
    Kind::Text,
    "The unit columns count in: \"utf16\", UTF-16 code units from 1, as an editor's text model and the Language Server Protocol count them (a letter outside the Basic Multilingual Plane is two). Lines count from 1.",
);

#[cfg(feature = "script")]
pub(super) const GRAPH_USES: Command = Command {
    name: "graph.uses",
    summary: "Use before changing a component, field, entity, event, action, tuning key or clip to find its textual uses.",
    about: "Finds every place the game names a part, a field, a thing, an event, an input action, a tuning key or a clip: each call of a script or library that names it to the engine with a string (get, set, has, each, spawn, find, send, events, tween, input.get, input.held, and tuning.NAME), and each line of a scene or the project file that declares or uses it. A clip's uses are who plays it: the [clips] key that declares it, each scene thing whose Clip starts with it, and each script line that sets a Clip's name to it or spawns a thing with it, where the name is written out; a name that comes through a variable is not found. For a rename's dry run, the uses of a name, and the game graph's text edges. It reads the files as they are and changes nothing.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("kind", Kind::Text, "What the name is: part, field, thing, event, action, tuning or clip."),
        field("name", Kind::Text, "The name, as written."),
        optional("part", Kind::Text, "For a field, the part it is of. Left out: the field of any part."),
    ],
    result: &[
        field("uses", Kind::Records, "One {file, line, column, how} per place, scripts and libraries first, then the project file, then the scenes: file from the project file's folder, the line and column where the name's text begins, and how it is named there: the engine function a script passes it to (\"get\", \"input.held\", \"tuning\"), \"scene\" or \"project\"."),
        READ,
        COLUMNS,
    ],
    run: crate::intel::graph_uses,
};

#[cfg(feature = "script")]
pub(super) const SCRIPT_COMPLETE: Command = Command {
    name: "script.complete",
    summary: "Use when writing a script to discover game-specific names valid at the cursor, including an unsaved buffer.",
    about: "Says what names the engine knows go at a place in a script: inside the quotes of a name passed to the engine (a part, a field of the part before it, a thing, an event, an input action, a sound, a scene, a library) or after `tuning.`, those of this game that begin with what is written. For an editor's completion as a person types, and for an agent writing a script. Reads `source` when given, so a buffer not yet saved is answered; nothing changes.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("file", Kind::Text, "The script, from the project file's folder: what is read when `source` is left out."),
        optional("source", Kind::Text, "The script's text as it is in the editor now. Left out: the file's."),
        field("line", Kind::Integer, "The line of the place, from 1."),
        field("column", Kind::Integer, "The column of the place, from 1, in UTF-16 code units: the place is before the character there."),
    ],
    result: &[
        field("from", Kind::Integer, "The column where the name being written begins: a completion replaces from there to the place."),
        field("items", Kind::Records, "One {label, kind, detail, about} per name that fits: label the name, kind part, field, thing, event, action, tuning, sound, scene or library, detail what it is (a part's fields; a field's part, type and default as a script writes it, \"Foe.health: whole number = 3\"; a tuning value), about one sentence. None where the engine knows no names go."),
        READ,
        COLUMNS,
    ],
    run: crate::intel::script_complete,
};
