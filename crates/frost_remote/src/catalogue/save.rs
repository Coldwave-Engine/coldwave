//! Saves: what the game keeps from one run to the next.

use super::*;

const SAVES: &[Field] = &[
    STEP,
    field("place", Kind::Text, "Where the saves are kept: a folder. null when they are kept nowhere and end with the session, as under frost serve, frost mcp and frost run without --saves DIR."),
    field("slots", Kind::Record, "Each slot's name with what it holds, written as script.state writes a table."),
];

pub(super) const SAVE_LIST: Command = Command {
    name: "save.list",
    summary: "Use to inspect persistent save slots as the game's scripts see them now.",
    about:
        "Reads the game's saves: every slot that holds something, as the scripts' save.get would read it now.",
    trust: Trust::Read,
    read_only: true,
    params: &[],
    result: SAVES,
    run: crate::saves::protocol::save_list,
};

pub(super) const SAVE_SET: Command = Command {
    name: "save.set",
    summary: "Use to replace or empty a save slot. Writes to the session's save storage when configured and is not carried by an input recording.",
    about: "Makes a slot hold a table, as a script's save.set does, or empties it. The change is written where the saves are kept. It is not input: a recording does not carry it.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("slot", Kind::Text, "The slot's name: 1 to 32 of a to z, the digits, `-` and `_`."),
        optional("data", Kind::Record, "What the slot is to hold: an object of numbers, strings, true or false, lists and objects, at most 64 KB as TOML. Left out: the slot is emptied."),
    ],
    result: SAVES,
    run: crate::saves::protocol::save_set,
};
