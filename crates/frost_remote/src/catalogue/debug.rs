//! The script debugger.

use super::*;

const STATE_FIELDS: &[Field] = &[
    field("attached", Kind::Scalar, "true when the debugger is attached, false when not."),
    field("named", Kind::Scalar, "true when every loaded script is compiled with the names of its locals, so debug.scope can show them: it was loaded, reloaded or reset while the debugger was attached. false otherwise, and when no debugger is attached."),
    field("process", Kind::Integer, "The engine's own process id on this machine: where the game's scripts run, for a debugger of the machine to attach to. `frost dev` prints the same number on the line after the one that says where it listens, as `process PID`."),
    field("state", Kind::Text, "\"running\", or \"paused\" while a script is stopped part way through a step."),
    STEP,
    field("reason", Kind::Text, "Why it stopped: \"breakpoint\", \"step\", \"pause\" or \"error\". null while running."),
    field("file", Kind::Text, "The script or library it is stopped in, as the project names it. null while running."),
    field("line", Kind::Integer, "The line it stands on, which has not run yet; for an error, the line that raised it. null while running."),
    field("column", Kind::Integer, "The column on that line, from 1 in UTF-16 code units: the line's first code, as Luau stops at lines; for an error, where on the line it failed (the name that was nil, the call to error or assert). null while running."),
    field("nil", Kind::Record, "For an error that indexed or called a nil, or gave one to an operator: {name, how, key, op, also, since, last_written}, the expression that was nil as written (\"state.boss\", \"t.go\", \"t:go\"), how it was used (\"index\", \"call\", \"arithmetic\", \"compare\", \"concatenate\" or \"length\"), the key it was indexed with or null, the operator or null (for arithmetic Luau's word: add, sub, mul, div, idiv, mod, pow, unm; a comparison as written: <, <=, >, >=; \"..\"; \"#\"), the other expressions on the line it may have been, and since and last_written (null here: a failed game.step says them). null otherwise."),
    field("last_entity", Kind::Text, "The id of the entity the script last read, wrote or removed in this step, like \"e3.0\": one of the many a script may touch, and most often the one an error is about. null when it touched none, and while running."),
    field("last_entity_name", Kind::Text, "That entity's scene name, or null."),
    field("error", Kind::Text, "The error's message when the reason is \"error\", else null."),
    field("stops", Kind::Integer, "How many times a script has stopped since this server started: it counts up at every stop, so a client that polls can tell a new stop from the one it knew, though file and line be the same."),
    field("errors", Kind::Text, "\"stop\": a script stops where it raises an error. \"pass\": the error ends the step as with no debugger. null when no debugger is attached."),
    field("note", Kind::Text, "null, or a sentence to show the person: the scripts were loaded before the debugger attached, so their locals have no names, and what to do about it."),
    field("pending_reload", Kind::Texts, "The scripts whose new code waits for the stopped step to end: saved, or sent with script.reload, while a script was stopped. Empty otherwise."),
];
const SCRIPTS_PARAM: Field = optional(
    "scripts",
    Kind::Text,
    "\"keep\" (the default): the code that is loaded runs on untouched. \"reload\": every script is compiled again now, as script.reload would, so its top level runs again and what it keeps in local variables of its own starts over.",
);

pub(super) const DEBUG_ATTACH: Command = Command {
    name: "debug.attach",
    summary: "Use to enable script breakpoints and stopping on runtime errors before debugging a trusted game.",
    about: "Attaches the script debugger: from then on breakpoints, debug.pause and an error a script raises stop the scripts' `step`, part way through the game's step. A game runs the same, checksum for checksum, with a debugger attached that stops nothing. Scripts are compiled with the names of their locals only while it is attached: a game nothing has moved yet (step 0) is loaded again that way at once; one that has run keeps its code, and `named` is false until its scripts are loaded again. It stays attached, with its breakpoints, across game.reset. Not in an exported game.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        SCRIPTS_PARAM,
        optional("errors", Kind::Text, "\"stop\" (what it is when first attached): a script stops where it raises an error nothing catches. \"pass\": such an error ends the step as it does with no debugger. Left out: as it was. Attach again to change it."),
    ],
    result: STATE_FIELDS,
    run: run::debug_attach,
};

pub(super) const DEBUG_DETACH: Command = Command {
    name: "debug.detach",
    summary: "Use to end script debugging and forget breakpoints. A stopped script finishes its current step first.",
    about: "Detaches the debugger and forgets its breakpoints. A stopped script first runs to the end of its step; if that step fails, this fails with its error and the debugger is detached all the same. Scripts loaded from then on are compiled exactly as an exported game compiles them; those already loaded run on as they are until then.",
    trust: Trust::Write,
    read_only: false,
    params: &[SCRIPTS_PARAM],
    result: STATE_FIELDS,
    run: run::debug_detach,
};

pub(super) const DEBUG_BREAKPOINTS: Command = Command {
    name: "debug.breakpoints",
    summary: "Use to replace one script file's breakpoints and learn which lines can stop.",
    about: "Makes the given lines the breakpoints of one file, in place of those it had, and says where each was set. They are kept and set again when the file is reloaded and when the game is reset.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("file", Kind::Text, "A script's name as game.info lists it, or a library's as the project lists it."),
        field("lines", Kind::Integers, "The lines to stop at, from 1. An empty list clears the file's breakpoints."),
    ],
    result: &[
        field("file", Kind::Text, "The file."),
        field("breakpoints", Kind::Records, "One {asked, line} per line asked for, in order. line is where the breakpoint is: asked itself, or the next line that has code when asked has none (a comment, a blank line), or null when no code follows or no loaded code is from that file."),
    ],
    run: run::debug_breakpoints,
};

pub(super) const DEBUG_PAUSE: Command = Command {
    name: "debug.pause",
    summary: "Use to request a stop at the next script step so you can inspect execution. The game must step before the stop happens.",
    about: "Asks the scripts to stop at the first line of a `step` that runs next. Nothing stops until the game steps: by itself under frost dev, by game.step elsewhere.",
    trust: Trust::Write,
    read_only: false,
    params: &[],
    result: STATE_FIELDS,
    run: run::debug_pause,
};

pub(super) const DEBUG_CONTINUE: Command = Command {
    name: "debug.continue",
    summary: "Use to resume a stopped script until another stop or the end of the game step.",
    about: "Lets the stopped script run on. It returns when a script stops again or the step is over: the scripts after it and the rest of the step (animation, sounds, a scene change) then run once, and what the step fails with is this command's error.",
    trust: Trust::Write,
    read_only: false,
    params: &[],
    result: STATE_FIELDS,
    run: run::debug_continue,
};

pub(super) const DEBUG_STEP: Command = Command {
    name: "debug.step",
    summary: "Use to advance a stopped script by one source line while debugging.",
    about: "Runs the stopped script to its next line and stops it there. When the script's `step` ends first, the game's step finishes as after debug.continue and the scripts stop at the first line that runs next.",
    trust: Trust::Write,
    read_only: false,
    params: &[field("kind", Kind::Text, "\"over\": the next line of this function, running what the line calls. \"into\": the next line, inside a function the line calls. \"out\": the line this function returns to.")],
    result: STATE_FIELDS,
    run: run::debug_step,
};

pub(super) const DEBUG_STATE: Command = Command {
    name: "debug.state",
    summary: "Use to poll whether a script is stopped, where it stopped and why, or obtain the process id for a native debugger.",
    about: "Says whether the game is running or a script is stopped, and where and why. The server sends nothing by itself: ask again to follow the game.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: STATE_FIELDS,
    run: run::debug_state,
};

pub(super) const DEBUG_STACK: Command = Command {
    name: "debug.stack",
    summary: "Use while a script is stopped to inspect its call stack, innermost function first.",
    about: "Lists the functions the stopped script is in, the innermost first.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: &[
        field("frames", Kind::Records, "Up to 64 {frame, file, line, column, function}: frame is the number debug.scope and debug.evaluate take, from 0; column is where on its line, from 1 in UTF-16 code units: the stop's for the innermost (debug.state's column), the line's first code for the others (Luau keeps no column of a call); function is the function's name, or null for one without a name. The engine's own functions are left out."),
        field("note", Kind::Text, "null, or a sentence to show the person: the scripts were loaded before the debugger attached, so their locals have no names, and what to do about it."),
    ],
    run: run::debug_stack,
};

pub(super) const DEBUG_SCOPE: Command = Command {
    name: "debug.scope",
    summary: "Use while a script is stopped to inspect a function's locals and captured variables.",
    about: "Lists the local variables in scope in one function of the stopped script, and the variables of enclosing functions it uses.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("frame", Kind::Integer, "The function, as debug.stack numbers them. Left out: 0, the innermost.")],
    result: &[
        field("frame", Kind::Integer, "The function."),
        field("locals", Kind::Records, "One {name, type, value, ref, entity, entity_name} per local in scope, those of the innermost block first. entity is null, or for a number that is the handle of a living entity, its id like \"e3.0\", with its scene name or null in entity_name: a script holds an entity as a number, so a plain number that happens to equal a handle shows one too. type is the Luau type; value is the value as text, a string quoted and cut at 200 characters; ref is a number for debug.expand when the value is a table, else null."),
        field("upvalues", Kind::Records, "The same for the variables of enclosing functions that this function uses."),
        field("note", Kind::Text, "null, or a sentence to show the person: the scripts were loaded before the debugger attached, so their locals have no names, and what to do about it."),
    ],
    run: run::debug_scope,
};

pub(super) const DEBUG_EXPAND: Command = Command {
    name: "debug.expand",
    summary: "Use while a script is stopped to inspect entries of a table returned by the debugger.",
    about: "Lists the entries of a table of the stopped script, by the reference it was handed out under.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        field("ref", Kind::Integer, "The ref of a table, from debug.scope, debug.expand or debug.evaluate since the script last stopped."),
        optional("from", Kind::Integer, "How many entries to pass over first: the `from` of the last answer plus the entries it held, to read on where it ended. Left out: 0."),
    ],
    result: &[
        field("ref", Kind::Integer, "The reference."),
        field("from", Kind::Integer, "How many entries were passed over."),
        field("entries", Kind::Records, "Up to 100 entries as {name, type, value, ref, entity, entity_name}, in the order Luau walks the table: name is the key, a key that is not a string in square brackets."),
        field("more", Kind::Scalar, "true when the table has entries after these, else false."),
    ],
    run: run::debug_expand,
};

pub(super) const DEBUG_EVALUATE: Command = Command {
    name: "debug.evaluate",
    summary: "Use to evaluate Luau in a stopped script's scope in a trusted project. Runs supplied code and may change the game.",
    about: "Runs Luau where the stopped script stands and returns what it gives. The text sees the function's locals and upvalues and everything the script sees, and may call the script API and change the game; assigning to a local changes a copy, not the script's variable. It runs under a script's limits of time and memory.",
    trust: Trust::Trusted,
    read_only: false,
    params: &[
        field("text", Kind::Text, "An expression, or statements (their `return` gives the value)."),
        optional("frame", Kind::Integer, "The function whose variables it sees, as debug.stack numbers them. Left out: 0."),
    ],
    result: &[
        field("type", Kind::Text, "The Luau type of the first value it gave; \"nil\" when it gave none."),
        field("value", Kind::Text, "The value as text."),
        field("ref", Kind::Integer, "A number for debug.expand when the value is a table, else null."),
        field("entity", Kind::Text, "null, or the id of the living entity the value is the handle of, as debug.scope says it."),
        field("entity_name", Kind::Text, "That entity's scene name, or null."),
        STEP,
        field("note", Kind::Text, "null, or a sentence to show the person: the scripts were loaded before the debugger attached, so a local named in the text read as nil. Text that fails then fails with E0444, which says the same."),
    ],
    run: run::debug_evaluate,
};
