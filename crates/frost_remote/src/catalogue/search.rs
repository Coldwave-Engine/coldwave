//! The commands a search over a game's futures is made of, declared here and listed
//! in [`super::CATALOGUE`] in their places: a moment kept and put back, a stretch
//! tried, the goal a run stops at, the values a game is tuned by.

use serde_json::{Map, Value};

use super::{field, optional, Args, Command, Field, Kind, Trust, CHECKSUM, STEP};
use crate::commands as run;
use crate::error::RemoteError;
use crate::search;
use crate::session::Session;

pub(super) const UNTIL: &str = "A goal to stop at, looked at after each step: {scene: NAME} (the game is in that scene), {event: NAME} (the step sent that event), {field: \"Component.field\", op, value, entity} (an entity's field compares so; entity left out: any entity's) or {state: \"key\", op, value, script} (a key of a script's state compares so, with dots for keys inside tables; script left out: any script's). op is one of = != < <= > >= and may be left out for =. Left out: every step is run.";
pub(super) const REACHED: Field = field(
    "reached",
    Kind::Scalar,
    "true when the goal of until was met: the stepping stopped there, and step is the step that met it. false when the steps ran out first, or no goal was given.",
);

pub(super) const SNAPSHOT: Command = Command {
    name: "game.snapshot",
    summary: "Use before trying alternate inputs to keep the current world, physics, input and saves in memory. Script code and outer locals are not saved.",
    about: "Keeps the game as it stands, in the server's memory, to go back to with game.restore or to play from with game.try: for trying many inputs from one moment without playing the way there each time. It holds the world, the physics' own memory, the clock, the held input and the input so far, so a game put back goes on bit for bit as it did the first time. It does not hold what a script keeps in a `local` (keep what the game is in the world or in `state`), the scripts' code, or sound. The server keeps at most 4096 snapshots and 512 MiB of them (E0434 past either); game.reset, a game.seek that goes back and a changed project or scene file forget them all.",
    trust: Trust::Write,
    read_only: false,
    params: &[],
    result: &[
        field("id", Kind::Integer, "What game.restore, game.try and game.forget know the snapshot by. Ids count from 1 and are never given twice."),
        field("bytes", Kind::Integer, "About how many bytes the server uses to keep it."),
        STEP,
        CHECKSUM,
    ],
    run: search::game_snapshot,
};

pub(super) const RESTORE: Command = Command {
    name: "game.restore",
    summary: "Use to return to a kept snapshot before another trial. Reloaded code stays current; again optionally reapplies later edits.",
    about: "Puts the game back to a snapshot, which stays kept: the step, the world, the physics, the held input and the input so far are the snapshot's, and so are the game's saves (where the session keeps them in a place on disk, the place follows at the next step). What a client changed after the snapshot was taken is not made again by playing on with the same input (edits_after), and a script reloaded since then runs as it is now, never as it was (code_changed): a tool that scrubs takes a snapshot after each change it makes. With again, the changes are brought into the moment put back, as one: each command that made them is made again in it, in order, by the hand that sent it.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("id", Kind::Integer, "A snapshot's id, from game.snapshot. E0433 when none has it."),
        optional("again", Kind::Scalar, "true: makes the changes of edits_after again in the moment put back (a change no command made, like one a refused command left, is left out). An entity a change made is named by its new id in the changes after it. When one is refused now, the answer is its refusal and the game is as it was before the restore, to the bit. Left out: false."),
    ],
    result: &[
        STEP,
        CHECKSUM,
        field("edits_after", Kind::Integers, "The step count at each change a client made after the snapshot was taken that is not input: a write to the world (world.set, world.spawn, world.despawn and the like), scene.load, saves.set, debug.evaluate. Empty when stepping on with the same input goes where it went."),
        field("code_changed", Kind::Texts, "The scripts whose code was swapped since the snapshot was taken (script.reload, a saved file): they go on as they are now."),
        field("changes", Kind::Records, "{step, what, hand, who, name}: each command that made the changes of edits_after, once, in order: the step it was made at, the command (null for a change no command is known to have made), the hand that sent it and its name (as session.hands gives them; 0 and null for a connection that said nothing) and what it changed, by the name the client gave (an entity, a scene, a slot). None writes a file, so none has a line: the line a client wrote is the client's."),
        field("again", Kind::Integer, "How many of changes were made again: 0 without again."),
    ],
    run: search::game_restore,
};

pub(super) const FORGET: Command = Command {
    name: "game.forget",
    summary: "Use to release one or all kept snapshots when trials no longer need them.",
    about: "Lets go of a snapshot, or of all of them, and says what is still kept.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("id", Kind::Integer, "The snapshot to let go of. Left out: every snapshot.")],
    result: &[
        field("kept", Kind::Integer, "How many snapshots are kept now."),
        field("bytes", Kind::Integer, "About how many bytes they take together."),
    ],
    run: search::game_forget,
};

pub(super) const TRY: Command = Command {
    name: "game.try",
    summary: "Use to test an input sequence from a snapshot and inspect the outcome in one call. Leaves the game at the end of the trial.",
    about: "Plays a stretch of input from a snapshot and answers what came of it, in one call: the game is put back to the snapshot, stepped through the inputs (to the goal, when one is given), read, and kept as a new snapshot when asked. The game is left where the try ended, with the last step's input held. For a search: one call a branch.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("from", Kind::Integer, "The snapshot to start from, as game.snapshot or an earlier try gave it. Left out: the game as it stands."),
        field(
            "inputs",
            Kind::Records,
            "The input to play, as a project's recording is written: one {steps, ACTION: value, ..., player} per stretch, each action from -1 to 1 and at rest when not named; player left out is player 0. A player's stretches follow one another, and two players' run side by side. At most 36000 steps. An empty list plays nothing.",
        ),
        optional(
            "read",
            Kind::Records,
            "What to read where the try ends: one {command, params} per read, each a read-only command of this protocol with its parameters. Left out: nothing.",
        ),
        optional("until", Kind::Record, UNTIL),
        optional("keep", Kind::Scalar, "true to keep the game where the try ends as a snapshot. Left out: false."),
    ],
    result: &[
        STEP,
        CHECKSUM,
        REACHED,
        field("reads", Kind::Records, "One {command, result} per read, in the order asked."),
        field("id", Kind::Integer, "The snapshot kept of the end, for keep. Not there when none was asked for."),
        field("at_end", Kind::Scalar, "Of an until not reached: where its field or key stood when the try ended (each entity's value, at most three, for a field asked of any entity), or null for a scene or an event. Not there when it was reached."),
        crate::next::NEXT,
    ],
    run: search::game_try,
};

pub(super) const TUNING_SET: Command = Command {
    name: "tuning.set",
    summary: "Use to try a gameplay tuning value without editing the project file. The value survives reset and seek until changed or restored.",
    about: "Sets one number of the project's [tuning] table without touching a file: what a script reads as tuning.NAME from now on. It stays set through game.reset and game.seek, which load the game with it in place, so a script that reads it as it loads reads the new value; a local that copied the old one keeps it until then. A snapshot holds the values, and game.restore puts them back.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("name", Kind::Text, "The value's name under [tuning], as game.info lists them."),
        field("value", Kind::Number, "What it is to be, inside the entry's min and max when it has them."),
    ],
    result: &[
        field("name", Kind::Text, "The name."),
        field("value", Kind::Number, "The value now."),
        STEP,
        field("applies", Kind::Text, "When the game sees it, in words: at once where a script reads tuning.NAME as it uses it, and at the next load (game.reset, game.seek) where a script copied it into a variable of its own."),
    ],
    run: run::tuning_set,
};

pub(super) const WORLD_CHECKSUM: Command = Command {
    name: "world.checksum",
    summary: "Use to compare worlds or selected parts during replay, regression checks or input search.",
    about: "Answers the checksum of the world, or of the parts of it named: two moments that differ only in what was left out have the same, which is how a search tells a place it has been from a new one. A part is \"Component\", \"Component.field\", \"state\" (what every script keeps), \"state:SCRIPT\", \"state:SCRIPT:KEY\" (one key of one script's state), \"entities\" (which are alive), \"names\", \"random\" (the random source), \"captures\" (which players' pointers the game asked to capture), \"meshes\" (the meshes scripts built), or one thing's component or field by the thing's name, \"ball.Transform\" and \"ball.Transform.x\", or a whole thing, \"ball\" (that it is there, its name and every part): left out, the same field of every other thing is still covered (a component's name is read first).",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("only", Kind::Texts, "The parts to cover. Left out: every part."),
        optional("without", Kind::Texts, "The parts to leave out, of those only covers. Left out: none."),
        optional("paired", Kind::Scalar, "true: things told apart by name, not by slot: the named in the order of their names, then the others in the order of their slots, what scripts keep as it is written, so two worlds that differ only in which slot each thing is in, and keep no thing's number, have the same checksum (a thing added to a scene moves every thing made after it). A test of a change compares two games so; a number a script keeps is compared as a number, so a game that keeps a thing's number in state differs where the thing moved slot. A whole thing named as a part (\"ball\") is always paired. Left out: false, by slot, the checksum every other command answers.").compact("true: compare named things by name rather than slot; unnamed things stay in slot order and state handles remain numbers. A whole named thing is always paired; default false."),
    ],
    result: &[
        STEP,
        field("checksum", Kind::Text, "The checksum of the parts covered, 16 hex digits. With neither only nor without it is the checksum every other command answers."),
    ],
    run: crate::sum::world_checksum,
};

pub(super) const EVENTS_SINCE: Command = Command {
    name: "events.since",
    summary: "Use after a multi-step run or trial to inspect events across the recorded step history.",
    about: "Reads the events of every step after a given one, each with its step: what was sent during a game.step of many steps or a game.try. The log is of one line of time: game.reset starts it again at step 0 and game.restore at the snapshot's step, and it keeps the latest 65536 events.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("step", Kind::Integer, "Events of steps after this one are returned: pass the step of the last answer you had. Left out: every event the log keeps."),
        optional("after", Kind::Integer, "Only events whose `n` is greater: pass the `made` of the last answer you had to get each event once, whatever the step. When `made` comes back smaller than the one you hold, the log was started again (game.reset, game.seek that loaded, game.restore): start from 0."),
        optional("name", Kind::Text, "Only events with this name. Left out: every event."),
        optional("to", Kind::Integer, "Only events of steps up to this one. Left out: up to the step the game is at."),
        optional("against", Kind::Text, "\"accepted\": the events of the game as it was last accepted (`frost test --write` keeps it in .frost/accepted beside the project file), played aside from its own files on the recording from step 0 to `to` (left out: the step the game is at): what a timeline draws as the accepted run's events beside the ones now. The game being served is not touched. Left out: the game's own log."),
        optional("run", Kind::Text, "Another of the game's recorded runs, read in place of the game's own: a project file with a `replay` in the game's folder, named from it with `/` as `frost test` lists them (tests/jump.toml), played aside from step 0 on its own recording. With against, that run as accepted. The game being served, and the run it plays, are not touched. Left out: the game's own."),
    ],
    result: &[
        STEP,
        field("from", Kind::Integer, "The step the answer starts after: the one asked for (0 when none was), or a later one when the log does not go back that far."),
        field("made", Kind::Integer, "How many events were sent since the log was started: the `n` of the newest."),
        field(
            "events",
            Kind::Records,
            "One {n, step, name, entity, other, value} per event, in the order sent. n counts the events from 1. step is how many steps had run when the step that sent it ended, as events.read would have said it.",
        ),
        field("against", Kind::Text, "\"accepted\" when the events are of the accepted game, else null."),
        field("run", Kind::Text, "The run asked, as it was named; null for the game's own log."),
    ],
    run: crate::events::events_since,
};

impl Command {
    /// Runs a command that only reads, for a command that carries reads inside it
    /// (`game.try`). The parameters must have passed [`Command::check`].
    pub(crate) fn read(
        &self,
        session: &mut Session,
        params: &Map<String, Value>,
    ) -> Result<Value, RemoteError> {
        debug_assert!(self.read_only);
        (self.run)(session, &Args(params))
    }

    /// Runs a command that changed the game once more, for `game.restore {again}`.
    pub(crate) fn again(
        &self,
        session: &mut Session,
        params: &Map<String, Value>,
    ) -> Result<Value, RemoteError> {
        self.check(params)?;
        (self.run)(session, &Args(params))
    }
}
