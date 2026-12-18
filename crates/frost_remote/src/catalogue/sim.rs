//! Many worlds of the game at once, declared here and listed in [`super::CATALOGUE`]: a
//! batch started, stepped, read and let go (`crate::sim`, `frost sim`).

use super::{field, optional, Command, Kind, Trust};
use crate::sim;

pub(super) const SIM_START: Command = Command {
    name: "sim.start",
    summary: "Use to play many worlds of the game at once, each from its own seed, with no window, sound or picture. Lets go of the batch before.",
    about: "Starts a batch: N worlds of the game as its files are on disk, world i from seed seed_from + i, each a whole game of its own (world, scripts, physics) played on the project's recording, spread over threads by world. World 0 with no seed_from is the game frost run plays; world i is the game game.reset {seed} makes with its seed, step for step. The served game is not touched. A batch started before is let go first. A game in C# is refused (E0485); a count out of range or a world that does not load is E0484.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("worlds", Kind::Integer, "How many worlds, from 1 to 65536."),
        optional("seed_from", Kind::Integer, "World 0's seed; world i's is this plus i. Left out: the project's seed."),
        optional("threads", Kind::Integer, "How many threads step the worlds, each its own share of them, at most 256. Left out or 0: one for each core of the machine. The worlds' checksums are the same on any number."),
        optional("checksum", Kind::Text, "What each world sums of itself: \"step\", the world after every step folded into the run checksum frost run prints (the proof a run is the same); \"every N\", the world every N steps folded so; \"end\", only the world as each sim.step ends; \"off\", nothing (a learner loses only the proof). The worlds play the same whichever. Left out: \"end\"."),
    ],
    result: &[
        field("worlds", Kind::Integer, "How many worlds the batch holds."),
        field("threads", Kind::Integer, "How many threads step them: never more than the worlds."),
        field("seed_from", Kind::Integer, "World 0's seed."),
        field("start_ms", Kind::Number, "How long loading every world took, in milliseconds."),
    ],
    run: sim::sim_start,
};

pub(super) const SIM_STEP: Command = Command {
    name: "sim.step",
    summary: "Use to step every world of the batch by some steps on its recording.",
    about: "Steps every world of the batch the same number of steps on the project's recording, the threads at once. A world whose step fails keeps its error (sim.read says it) and steps no more; the others go on. E0487 when no batch is started.",
    trust: Trust::Write,
    read_only: false,
    params: &[optional("steps", Kind::Integer, "How many steps each world runs. Left out: 1.")],
    result: &[
        field("steps", Kind::Integer, "How many steps each world was asked to run."),
        field("ms", Kind::Number, "How long they took, in milliseconds."),
        field("steps_per_second", Kind::Number, "Steps of all the worlds together in a second of that time."),
        field("failed", Kind::Integer, "How many worlds have stopped on an error."),
    ],
    run: sim::sim_step,
};

pub(super) const SIM_READ: Command = Command {
    name: "sim.read",
    summary: "Use to read each world's step and checksums.",
    about: "Answers where each world of the batch stands: its seed, its step, its world checksum and its run checksum (what frost run prints, for the same seed), and the error it stopped on. E0487 when no batch is started.",
    trust: Trust::Read,
    read_only: true,
    params: &[
        optional("from", Kind::Integer, "The first world to answer. Left out: 0."),
        optional("count", Kind::Integer, "How many worlds to answer. Left out: every one from from."),
    ],
    result: &[
        field("worlds", Kind::Records, "{world, seed, step, checksum, run_checksum, error} for each world asked, in order: checksum is the world's now (null with checksum \"off\") and run_checksum the sum of the world at every step so far (null unless the batch was started with checksum \"step\" or \"every N\"), each 16 hex digits; error is null, or the message with its code of the step it stopped on."),
        field("count", Kind::Integer, "How many worlds the batch holds."),
        field("digest", Kind::Text, "Every world's run checksum (or its checksum, where there is none) folded in order, 16 hex digits: two batches with the same digest ran the same worlds. null with checksum \"off\"."),
    ],
    run: sim::sim_read,
};

pub(super) const SIM_DROP: Command = Command {
    name: "sim.drop",
    summary: "Use to let go of the batch and its memory.",
    about: "Lets go of the batch of worlds, if one is started, and the threads and memory it holds.",
    trust: Trust::Write,
    read_only: false,
    params: &[],
    result: &[field("dropped", Kind::Integer, "How many worlds were let go: 0 when no batch was started.")],
    run: sim::sim_drop,
};
