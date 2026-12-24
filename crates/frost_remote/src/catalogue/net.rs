//! Net: a game played with other peers by rollback on recorded inputs.

use super::*;

const STATUS: &[Field] = &[
    field("player", Kind::Integer, "The player this peer owns: its peer number. The host is 0."),
    field("players", Kind::Integer, "How many players the game has: [input] players."),
    field("host", Kind::Scalar, "Whether this peer opened the session."),
    field("address", Kind::Text, "Where this peer's socket is, 127.0.0.1:PORT."),
    field("started", Kind::Scalar, "Whether the game has begun: every player is in and a net.run has played."),
    field("played", Kind::Integer, "The steps played: the step the game stands at, some of it predicted."),
    field("confirmed", Kind::Integer, "The newest step every player's real input is in for: never played again, its checksum final."),
    field("delay", Kind::Integer, "Steps between a local input and the step it is for: [net] delay, and in a relay's room up to four more while this machine could not play all it is ahead again in time."),
    field("window", Kind::Integer, "The most steps played ahead of the confirmed one."),
    field("sync_every", Kind::Integer, "Steps between two exchanges of the world's checksum."),
    field("counters", Kind::Record, "{steps, rollbacks, replayed, deepest, wrong, stalls, late_sounds, stray_sounds, slowest_us}: steps played for the first time; times the game was put back; steps played again; the most one rollback played again; real inputs that differed from what was predicted; times the next step waited for the window; sounds a correction asked for, played late; sounds only a wrong prediction asked for, let finish; the slowest frame of rollback in microseconds."),
    field("link", Kind::Record, "{sent, dropped, received, latency_ms, jitter_ms, loss}: datagrams sent, dropped on purpose by net.condition, received, and the condition."),
    field("peers", Kind::Records, "One {player, address, acked, heard_ms, left} per other peer: the newest step of this peer's player it holds every input up to, and how long since it was heard."),
    field("desync", Kind::Record, "null while every checksum exchanged agreed. Else {code, step, player, here, there, part, thing, value_here, value_there, written_here, written_there}: code is E0542; the first confirmed step whose checksum differed from the peer's, both checksums, the first part of the world that differs (as world.checksum names parts: \"Transform.x\", \"state:main.luau:score\", \"entities\", \"random\"), and for a field the first thing whose value differs with both values, and who last wrote it on each side as blame.value's writer says it ({kind: \"script\", file, line, function} for a script's line, a system, or a client), found by playing the game again from the last moment both agreed on with blame on."),
    field("token", Kind::Integer, "This peer's seat's token, given by the host: what it shows (net.join's token) to come back to its seat after it was dropped or left. It is sent in clear: it keeps a seat from a stranger who asks by mistake, not from one who reads the datagrams."),
    field("open", Kind::Records, "One {player, from} per seat the game began without (net.run's begin_with): from is the step a late joiner's own input counts from, null while the seat is open. The host plays an open seat at rest."),
    field("join", Kind::Record, "null, or what a late join measured on this end: {player, step, bytes, chunks, resent, asked, from, ms, gave_up}: the seat, the moment's step and size in bytes and in chunks of 1,183 bytes, the chunks the host sent again and the joiner asked for again, the step the joiner's own input counts from, the milliseconds from its asking to being given that step (the joiner's), and whether the host gave up on a joiner gone silent."),
    field("words", Kind::Text, "What a window says about the session now, the line its title shows: players to wait for, a peer silent and for how long, one that left, worlds that differ. null when there is nothing to say."),
    field("sums", Kind::Texts, "With sums: true, the checksum after every confirmed step since the game began, 16 hex digits each; else empty."),
];

pub(super) const NET_HOST: Command = Command {
    name: "net.host",
    summary: "Use to host a multiplayer session over UDP for a game with two to eight players.",
    about: "Opens a session to play the game with other peers, as its host (peer 0, player 0), on a UDP socket: a game with 2 to 8 players ([input] players), each peer one player. Refused for a game of one player or with no actions (E0545), in C# (E0543, not yet), or whose moment put back does not go on the same on its recording (E0540), and while a session is open (E0544). The game begins at the first net.run once every player has joined. delay, window and sync_every are the project's [net] table's when left out.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("address", Kind::Text, "Where to listen, IP:PORT. Left out: 127.0.0.1:0, a free port on this machine only."),
        optional("delay", Kind::Integer, "Steps of input delay, 0 to 8."),
        optional("window", Kind::Integer, "Steps of rollback, 1 to 16."),
        optional("sync_every", Kind::Integer, "Steps between checksums, 1 to 600."),
    ],
    result: STATUS,
    run: crate::net::net_host,
};

pub(super) const NET_JOIN: Command = Command {
    name: "net.join",
    summary: "Use to join a multiplayer host with identical game files or reconnect to an open seat.",
    about: "Joins the session a host opened, and waits until it has every player (the host takes peers in its net.run): answers this peer's player. The game's files must be the host's, file for file (E0541). A game under way takes a late joiner into an open seat (net.run's begin_with): the next net.run fetches the game's confirmed moment and catches up; refused with no seat open or while another joins (E0546), or for a moment over 1,000,000 bytes (E0568). A host that does not answer in timeout_ms is E0549.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("address", Kind::Text, "The host's address, as net.host answered it: IP:PORT."),
        optional("token", Kind::Integer, "The token of the seat this player had (net.status's token), to come back to it in the game under way: a seat whose player left is refused to anyone without it (E0569)."),
        optional("timeout_ms", Kind::Integer, "How long to wait. Left out: 10000."),
    ],
    result: STATUS,
    run: crate::net::net_join,
};

pub(super) const NET_RUN: Command = Command {
    name: "net.run",
    summary: "Use to advance multiplayer play with held or recorded input, predicting missing input and rolling back when it arrives.",
    about: "Plays the game with its peers for a number of steps, as fast as their inputs come: this peer's player's input is its held input (input.set) or, with input \"recorded\", the project's recording for that player. Missing inputs are predicted and rolled back when they come. It returns once the steps are played and confirmed and every peer holds this peer's inputs of them, or once two worlds were found to differ (desync). A peer silent for timeout_ms is E0549.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("steps", Kind::Integer, "How many steps to play, from 1 to 36000."),
        optional("input", Kind::Text, "\"held\" (the default) or \"recorded\"."),
        optional("timeout_ms", Kind::Integer, "How long a peer may be silent, and a late joiner the host serves. Left out: 10000."),
        optional("begin_with", Kind::Integer, "The host's, before the game begins: begin once this many players are in, the others' seats open to a late joiner (net.join to a game under way). Left out: every player."),
        optional("until", Kind::Integer, "Play to this step, in place of steps more than the steps played: a late joiner's run, which begins at the moment it was sent."),
    ],
    result: STATUS,
    run: crate::net::net_run,
};

pub(super) const NET_CONDITION: Command = Command {
    name: "net.condition",
    summary: "Use in multiplayer tests to simulate seeded latency, jitter and packet loss on this peer's outgoing traffic.",
    about: "For tests: makes what this peer sends from now on worse, by a seeded choice so a test is the same every run: each datagram held back latency_ms, give or take jitter_ms, or dropped with the chance loss.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        optional("latency_ms", Kind::Integer, "Milliseconds each datagram is held back. Left out: 0."),
        optional("jitter_ms", Kind::Integer, "Milliseconds more or less, at random. Left out: 0."),
        optional("loss", Kind::Number, "The chance a datagram is dropped, 0 to 1. Left out: 0."),
        optional("seed", Kind::Integer, "The seed of the choices. Left out: 1."),
        optional("cut_after_ms", Kind::Integer, "With cut_for_ms: nothing at all is sent for cut_for_ms from this many milliseconds after now, as a cut cable; what comes in still comes."),
        optional("cut_for_ms", Kind::Integer, "How long the cut lasts."),
    ],
    result: STATUS,
    run: crate::net::net_condition,
};

pub(super) const NET_STATUS: Command = Command {
    name: "net.status",
    summary: "Use to inspect peers, confirmed steps, rollback counters and any world mismatch during multiplayer play.",
    about: "Reads the session: the peers, the steps played and confirmed, the rollback's counters, the link's, and the first difference found between two worlds. E0544 with no session.",
    trust: Trust::Read,
    read_only: true,
    params: &[optional("sums", Kind::Scalar, "true: the checksum of every confirmed step too.")],
    result: STATUS,
    run: crate::net::net_status,
};

pub(super) const NET_DESYNC: Command = Command {
    name: "net.desync",
    summary: "Use in multiplayer tests to inject a deterministic world difference and verify desync detection.",
    about: "For tests: changes this peer's world after a step, every time that step is played, as a game that is not deterministic would (the field named grows by one; left out, the first thing with a Transform moves one unit along x, and the random source is drawn from where there is none), written as a client's write, so the peers find the worlds differ and name it.",
    trust: Trust::Write,
    read_only: false,
    params: &[
        field("step", Kind::Integer, "The step after which it is changed."),
        optional("entity", Kind::Text, "The thing whose field is changed by one, with component and field. Left out: the first thing with a Transform, along x."),
        optional("component", Kind::Text, "Its component."),
        optional("field", Kind::Text, "Its field: a number."),
    ],
    result: STATUS,
    run: crate::net::net_desync,
};

pub(super) const NET_LEAVE: Command = Command {
    name: "net.leave",
    summary: "Use to disconnect from multiplayer and close its socket while keeping the current game and confirmed input recording.",
    about: "Says goodbye to every peer and closes the session and its socket. The game stays where it stands; input.history is the confirmed inputs of every player, a recording frost test holds.",
    trust: Trust::Write,
    read_only: false,
    params: &[],
    result: &[STEP, CHECKSUM],
    run: crate::net::net_leave,
};
