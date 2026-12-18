# Multiplayer: rollback on recorded inputs

A Coldwave game is a function of its inputs: the same steps with the same input give the
same world, checksum for checksum, on every machine measured (arm64 and x86_64, a desktop
and a browser). So peers send each other inputs and nothing else, and each plays the
whole game. What a player does reaches the others a few steps late; until it does, each
peer predicts it, and when it comes and was not what was predicted, the peer puts its
world back to the step before and plays on again with the real input. That is rollback;
the scheme is public (GGPO and its kin), the code is ours.

## A game for two or more

```toml
[input]
actions = ["move"]
players = 2            # 2 to 8 over a network

[net]                  # optional; these are the defaults
delay = 2              # steps a player's input waits before its step, 0 to 8
window = 8             # steps that may be played on predicted input, 1 to 16
sync_every = 30        # steps between checksum comparisons, 1 to 600
wait_ms = 10000        # how long the game waits for a silent player before dropping it, 1000 to 60000
```

A script reads each player's input by number, as it does for a recording or a test:
`input.get("move", 1)`. It is never told which player is the local one, because that
would make the worlds differ; what the window shows the local player is the window's
choice, outside the world. `fixtures/duel` is the example: two paddles, a ball and a
crate it knocks about, all of it 2D physics; `four.toml` beside it is the same court for
four.

## What is refused, and why

| Code | When |
| --- | --- |
| `E0540` | The game put back at the middle of its recording (at most 600 steps) does not go on the same: a rollback would differ from the game it rolls back. Keep what the game is in the world or in `state`, not in a script's `local`; `frost test --restore` finds where |
| `E0541` | A peer's files are not the host's, file for file |
| `E0542` | Two worlds differ: not a refusal, but the `code` of `net.status`'s `desync`, which `net.run` returns with as soon as it is named |
| `E0543` | A game in C#: not yet. It is lifted when the engine's C# generator refuses the clock and unseeded random at compile time (done: `CW105`), and a second kind of CPU has played Vigil in C# to the bit (not yet) |
| `E0544` | A setting out of its range, a second session, or none |
| `E0545` | One player, or no actions |
| `E0546` | A join with no seat: the game has every player, or has begun with every seat taken, or another player is joining it now (see "Joining a game under way") |
| `E0547` | An input that cannot be taken: a player the game has not, values of another length, a value that is not a finite number (NaN, an infinity), a step too far ahead, or one older than the window |
| `E0548` | An address that is none, or a socket that cannot be had |
| `E0549` | A host or peer that says nothing for the time allowed |
| `E0565` | A game's menu asked to host or join, and the game has no `[net]` table |
| `E0566` | A moment of a game as bytes does not fit this game: its components, players, scenes, tuning or physics are not these (see "A moment as bytes") |
| `E0567` | Bytes that are not a moment this engine reads: not `VMOM`, another version or engine, another pointer width, or cut or changed on the way |
| `E0568` | A late join to a game whose moment is over 1,000,000 bytes: the refusal says its size |
| `E0569` | A join to a seat whose player left, without that seat's token: only its player can take it back |

## Playing it live

```text
frost dev fixtures/duel/game.toml --host               hosting at 127.0.0.1:52371: ...
frost dev fixtures/duel/game.toml --join 127.0.0.1:52371
```

Each window plays at 60 steps a second by its clock, its own player's keys as input,
`delay` steps ahead. A step that would be more than `window` steps past the confirmed
one waits; the time waited is not made up later, so a peer ahead of the others falls
back to them, and a peer more than a step ahead of the furthest behind (measured from
both sides' acknowledgements, so the latency cancels, as GGPO describes) lets one owed
step in ten go by (it lets it go while it is ahead at all: allowing one step of lead
left the host predicting the joiner's input 78 times in a minute where the joiner
predicted once; with none, 8 and 6). The title bar says which player the window is and, when the game
waits, why: `waiting for 1 more player to join at ...`, `waiting for player 2: silent
1.4 s`, `player 2 is not answering`, `player 2 left`, `the worlds differ from step 120`
(the same line is `net.status`'s `words`). Closing a window says goodbye: that player's
input is at rest from the step after the last it gave, on every machine, and the others
play on. With no window, `frost run --headless --host|--join ... --seconds S` does the
same with each player's recording as its input, and measures what a window would have
shown of a world a correction later took back.

Measured (two processes on 127.0.0.1, 60 s, 30 ms +-10 latency and 10% loss each way,
load 23 to 35 on 14 cores): 3600 steps in 60.2 s and 60.1 s, every one of the 3600
confirmed checksums equal on both and to the recording played alone. Host and joiner:
8 and 6 rollbacks, 22 and 3 of about 3450 frames showed a world later taken back (16
and 1 visibly; 5,200 and 100 differing pixel-frames of 640 x 360), the longest run 7
and 2 frames, no frame's predicted part older than 8 steps. With `--keys` (each step's
input read from held keys, the recording held step by step by the clock): 15 and 19
rollbacks, 25 and 5 wrong frames, the same checksums.

A peer silent for `timeout_ms` (in a window, `[net] wait_ms`: 10 s) is dropped by the peer that decides,
the lowest-numbered of those still in and heard from: its input is at rest from one
step after the newest of its inputs any peer still in holds (the decider knows each
one's from their acknowledgements), so nobody has confirmed a step past it; the decision
rides with every round of inputs, and the peers pass the dropped player's inputs to any
peer that lacks some before that step. With two players the one left decides alone.

## A shipped game

`frost export desktop` builds the player with the `net` feature for a game with a `[net]`
table, and only then: a game without one ships no network code (a test holds that its
player has none of it). The player takes the same flags:

```text
duel --host                       hosting at 127.0.0.1:52371
duel --join 127.0.0.1:52371       joined as player 2
duel --host --for 60              no window: 60 s by the clock, each player's recording as input
```

Its window's title says which player it is and what the game waits for. Two exported Duel
players, `--for 60` under 30 ms +-10 and 10% loss each way, came to the recording's
checksum at every one of 3600 confirmed steps, in 60.1 s. The network costs a shipped
player 100,752 bytes (Duel's player, 4,059,424 without and 4,160,176 with, macOS arm64,
the `ship` profile).

The flags a test plays a player by (`--keys`, the recording held as keys; `--sums FILE`,
every confirmed step's checksum; `--condition LATENCY_MS,JITTER_MS,LOSS`, what it sends
made late and lossy; `--menu FILE`, below) are the player's `net-test` feature, which
`frost export` asks for only when `FROST_NET_TEST=1` is set, as the engine's export tests set
it: a shipped game has none of them (a test holds that its player refuses each with
`E0801` and holds none of their code), so nothing a player is given can make its link worse
on purpose. They cost 64 bytes (Duel's player 4,226,784 without them and 4,226,848 with,
macOS arm64, `ship`): what the linker already left out of a player that never calls them.

## A game's own menu

A game hosts and joins from its own menu: a button's script calls `net.host()` or
`net.join(address)`. These are requests, output like `sound.play`: the program that plays
the game does them after the step, and nothing of them is in the world. Until every player
is in, the game is local, its menu running on each machine alone; once they are, every peer
loads the game again from its files at the scene `[net] start` names (left out: `scene`),
at step 0 and from the saves the game declares, not the player's own, so the worlds are the
same by construction whatever each menu did. `fixtures/duel/lobby.toml` is Duel with a menu
of HOST, JOIN and PLAY ALONE (`menu.toml`, `menu.luau`).

```toml
[net]
start = "court.toml"        # the scene every peer starts in
address = "127.0.0.1:7170"  # where net.host() and net.join() go when given no address
```

| Call | Does |
| --- | --- |
| `net.host(address?)` | Asks to host, on `address`, `[net] address` or a free port of this machine |
| `net.join(address?)` | Asks to join the host at `address` or `[net] address`; it asks again every 100 ms for up to 60 s |
| `net.cancel()` | Stops hosting or joining |
| `net.state()` | `{phase, player, players, joined, address, words, refused}`: `phase` is `off` (no `[net]` table, or a program with no network), `alone`, `hosting`, `joining` or `playing`; `words` are the window title's (`waiting for 1 more player to join at 127.0.0.1:7170`, `waiting for the host`); `refused` is the last request that could not be done, `{code, words}` |
| `net.player()` | The player this machine plays, from 0, once it is known |

A request that cannot be done is not an error in the step: `net.state().refused` says it,
with its code. A game with no `[net]` table: `E0565`. A host or a join while a session is
open: `E0544`, "a session is open already, so this machine cannot join another: `net.cancel()`
it first". An address that is none: `E0548`. Refused by the host: `E0541`, `E0546`. A host
that does not answer in 60 s: `E0549`. Once the game plays with the others, each of these
five calls stops the step with `E0544`: every peer plays the same steps and would be told
something different. So `net.player()` answers in the menu ("you will be player 2") and
not in the game: a script has no drawing code that runs outside the world. A test or a
replay keeps the requests and does nothing with them, so a menu that hosts still replays.

With no window, a player with the test flags plays its menu on a recording: `--for
SECONDS --menu FILE.toml` steps the menu on that recording by the clock, does what it asks,
prints `hosting at ADDRESS` and `joined as player N`, then plays the game with the peers
for SECONDS. Two exported players of `lobby.toml` walked by `host.toml` and `join.toml`
into a 30 s game under 30 ms +-10 and 10% loss each way came to Duel's own recording's
checksum at every one of 1800 confirmed steps, in 30.12 s and 30.00 s
(`crates/frost_cli/tests/net_export.rs`, ignored: release, by hand; load 23 to 26 on 14
cores).

The web player has no network yet: a browser has no UDP. It would take WebRTC data
channels (unreliable, unordered: the same datagrams, the `Link` seam's second kind),
which need a signalling server to introduce the peers, or a WebSocket relay (reliable
and ordered, so a lost packet delays all behind it). Neither is built.

## Driving it: every capability a command

| Command | Does |
| --- | --- |
| `net.host {address?, delay?, window?, sync_every?}` | Opens a session as peer 0 on a UDP socket (127.0.0.1 and a free port when left out) and answers its address |
| `net.join {address, timeout_ms?}` | Joins it, and returns once the host has every player, with this peer's player |
| `net.run {steps, input?, timeout_ms?}` | Plays that many steps with the peers, as fast as their inputs come; the local player's input is the held one (`input.set`) or, with `input: "recorded"`, the project's recording for that player |
| `net.condition {latency_ms?, jitter_ms?, loss?, seed?}` | For tests: holds back, jitters or drops what this peer sends, by a seeded choice |
| `net.status {sums?}` | The peers, the steps played and confirmed, the counters, the link, and the first difference found |
| `net.desync {step}` | For tests: changes this peer's world after a step, as a game that is not deterministic would |
| `net.leave` | Says goodbye and closes the socket |

A session, end to end, as `crates/frost_cli/tests/net.rs` plays it:

```text
host  -> net.host {}                                 <- {address: "127.0.0.1:53817", ...}
host  -> net.condition {latency_ms: 30, jitter_ms: 12, loss: 0.1}
peer  -> net.join {address: "127.0.0.1:53817"}       (waits for the host's net.run)
host  -> net.run {steps: 1200, input: "recorded"}
peer  <- {player: 1, ...}
peer  -> net.run {steps: 1200, input: "recorded"}
both  <- {played: 1200, confirmed: 1200, desync: null, counters: {...}}
both  -> net.status {sums: true}                     the same 1200 checksums
both  -> input.history {}                            the recording frost test holds
```

The counters (`net.status`): `steps` played the first time, `rollbacks`, steps
`replayed`, the `deepest` rollback, real inputs that were predicted `wrong`, `stalls`
(the next step waited because it would have been more than the window ahead),
`late_sounds` and `stray_sounds` (below), and the slowest frame in microseconds.

## How it works

- **The core** (`frost_remote::Rollback`, `crates/frost_remote/src/net/rollback.rs`) keeps a
  moment after every step not yet confirmed (the same moment `game.snapshot` keeps: the
  world with every script's `state`, the physics' own memory, the clock, the input), at
  most the window's. A step is confirmed once every player's real input for it and for
  every step before it is in and it was played with them: its checksum is then final.
- **On the wire** (`net/wire.rs`, `net/link.rs`): one UDP datagram at a time, standard
  library sockets, no other crate. Each carries every input of the sender's player the
  receiver has not acknowledged, so a lost datagram costs only its turn. Peer n is player
  n; every peer sends to every other (a full mesh). The link is the seam a relay would
  plug into; none is built. A thread of the link's own reads the socket all the time, so
  the host refuses a joiner (`E0541`, `E0546`) whatever it is doing, and a peer between
  two `net.run`s answers the others' inputs with its last, acknowledgements in them: no
  answer waits on how soon a busy machine gets round to it. Every wait is the caller's
  setting, `timeout_ms` (10 s when left out): how long a joiner waits for the host, a
  host for its players, a peer for a silent peer, and both for a difference to be named.
- **Checksums** are compared every `sync_every` confirmed steps. When two differ, each
  peer sends the checksum of every part of its world at that step (each field of each
  component, each key of each script's `state`, which things live, names, the random
  source), then the values of the first part that differs, so both say: step 120,
  `Transform.x`, `ball`, 221.80983 here and 222.80983 there. Each then plays the game
  again, aside, from the last moment both agreed on, on the confirmed inputs, with the
  world keeping its writers, and says who last wrote that value on its side
  (`written_here`, `written_there`: a script's file, line, function and the line's text,
  a system such as physics, or a client), so the report reads: `Match.travel` of
  `match`, last written by `duel.luau` line 54, `set(m, "Match", "travel", ...)`.
- **Sound** is output and is never put back. A step played again asks again for its
  sounds; one it was heard to ask for already is not played again (a sound is known by
  its kind and name, not its pan or volume, which move with a place by a bit). One the
  corrected step asks for that the prediction did not is played then, late, from its
  start, once (`late_sounds`). One only the wrong prediction asked for is let finish
  (`stray_sounds`): a sound a game plays once is short, a window is at most 267 ms, the
  mixer has no voice to cut by name, and a sound cut short clicks where a late one does
  not.

## Measured

Apple M4 Max, release builds, a shared machine under a load of 36 to 140 on 14 cores (the
load is beside every number in the measurement notes):

- Putting a moment back and playing 8 steps again, every frame (the worst a window of 8
  asks): a median of 0.15 ms (2d), 0.38 (wheels), 0.54 (Vigil in C#), 0.72 (Vigil),
  1.9 (fixtures/physics, 200 crates) and 4.0 ms (space, 160 Jolt bodies) of a 16.7 ms
  frame.
- 10,000 random rewinds of 1 to 8 steps on six games, every checksum the uninterrupted
  run's; `frost test --restore` passes on every fixture.
- Every Luau fixture's checksum at every step is the same on arm64 and on x86_64 (under
  Rosetta). C# was not compared: no x86_64 .NET was on the machine.

## A moment as bytes

What a host will send a player who joins a game under way: the game between two steps,
as bytes (`VMOM`, `crates/frost_remote/src/snapshot/moment.rs`; `Session::moment` and
`Session::put_moment`). Little-endian; `"VMOM"`, a version (1), then sections, each a tag,
a length (u64) and its bytes:

| Section | Holds |
| --- | --- |
| `HEAD` | the engine's version, the hash of the game's files (as a joiner's are held to the host's), the step, the players, 2D or 3D, the pointer width, and the FNV-1a hash of each other section |
| `WRLD` | the world: each component's name and fields with their types, its rows and columns; the entities' slots, names, the events kept, every script's `state`, the random source |
| `TIME` | the clock, the input held and played, the input's history, the scene and the scene asked for, tuning, saves, the step that failed |
| `BOX2` | Box2D's image as Box2D saves it, and the records this engine keeps beside it (a 2D game with physics) |
| `JOLT` | Jolt's state as Jolt saves it, and the records beside it (a 3D game with physics) |

Read into a session of the same files and played on, a moment goes on as the game it was
taken of did, checksum for checksum: every fixture and stress game (62), at a third and two
thirds of its recording, for the next 120 steps (`net::tests::moment`, release). A moment
read and written again is the same bytes, but for a few bytes of Box2D's image that its
restore leaves otherwise than it found them; a moment put back in memory, as a rollback
does, leaves the same bytes, and the steps after are the same. Its size, and the datagrams
of 1,200 bytes it would go in (measured with `net::tests::moment::what_a_moment_weighs`
on engine 0.0.1 r260):

| Game | At step | Bytes | Datagrams | `WRLD`, `TIME`, physics |
| --- | --- | --- | --- | --- |
| Duel for four (`four.toml`) | 300 | 16,042 | 14 | 6,854, 1,865, 7,191 (Box2D) |
| Ballast | 700 | 39,880 | 34 | 17,780, 556, 21,412 (Box2D) |
| Embers (3D) | 300 | 46,562 | 39 | 38,315, 972, 7,143 (Jolt) |

The largest are the stress games (`stress/bodies`, 5,000 boxes: 13 MB). Not measured, an
estimate for the join to hold to: with 10% loss and every lost datagram asked again by
number after a round trip, all of Duel's 14 datagrams arrive on the first send about one join in
four (0.9^14), after one asking again about seven in eight (1 - 0.01 x 14), counting loss on the
datagrams only: two or three round trips, 60 to 90 ms at 30 ms each way.

**Reading it trusts nothing that can be checked.** Bytes that are not a whole moment of
this game are refused before the game is touched: `E0567` for bytes that are not `VMOM`,
another version, another engine version, another pointer width (a 32-bit browser and a
64-bit desktop are not mixed until it is measured), or a section whose length runs past
the bytes or whose hash is not the one `HEAD` holds (cut or changed on the way); `E0541`
for another game's files; `E0566` for a moment that does not fit this game: other
components or fields, another number of players or actions, a scene or a tuning value it
has not, or physics it has not. Every count is held to the bytes that are left before
anything of that size is made, nesting is bounded (64), and every slot, row, name and event
the world names is held to the lists it indexes. A test cuts a real moment at every
section's edge and at 200 places drawn at random, and changes each byte of `HEAD` and of
every section's tag and length: each is refused with a code, and nothing panics.

**What is trusted.** Box2D's image and Jolt's state are read by C and C++ that check their
own header and version, the layout of what they copy (Box2D) and their length, and the
bodies, joints and vehicles they name (Jolt), and copy the rest into memory as it is: an
image made on purpose to be wrong could make them read or write out of bounds. So a moment
is only ever taken from the host the player chose to join, as a game's files are, and
never from a peer that merely asks. What the Rust side checks before handing the bytes to
them: the whole moment's form above, `HEAD`'s hash of the section, that the game has that
simulation, and (Jolt) that each body's number is within the bodies Jolt has room for. The
hashes are FNV-1a: they find a datagram cut or changed by the way, not a host that lies,
which no hash in the bytes could find. A hash for each section, as built, costs 12 bytes a
section and says which section was hurt; one for the whole moment would do as well for the
join, which asks for all of it again either way.

**Across builds.** A moment is read only by the engine version that wrote it (`HEAD`), and
the form's own version is raised with any change to what it holds. Within one version it
depends on the order of each component's fields (held: by name and type), on Box2D's and
Jolt's own state layouts (Box2D checks a hash of its layout; Jolt checks its bodies), and
on the pointer width, which Box2D's image is laid out by. Not measured yet: two separate builds
of one engine version reading each other's moments (every test here writes and reads in
one program), and machines of two kinds (arm64 and x86_64) of one width, where only the
pointer width is held; a cross-build test of both is what to run next.

## Joining a game under way

A game may begin before every seat is taken: the host's `net.run {begin_with: 3}` begins
Duel for four with three. An open seat is the host's to play: it gives that seat's input
at rest step by step with its own and sends it to the others as it sends its own, so every
peer holds the same input for it and none ever waits for it (`net.status`'s `open`). A
player who then joins (`net.join`, or a menu's `net.join()`) takes the seat
(`crates/frost_remote/src/net/join.rs`):

1. The host answers with the seat and the confirmed moment's step, size and number of
   chunks (`Seat`), and sends the moment as bytes in chunks of 1,183 bytes, numbered, 32 a
   turn. The joiner names what it lacks once nothing new has come for 40 ms (`Missing`),
   and says it is there every 100 ms when nothing is missing.
2. The joiner puts the moment into its session and begins its rollback at the moment's
   step. The host keeps every confirmed input from that step while the player joins and
   passes each player's inputs on, from what the joiner acknowledges, the open seat's
   rest among them; the joiner plays them as fast as they come, up to 64 steps a turn.
3. Within the window of the host's step, the joiner says it is ready. The host stops
   giving the seat's rest after the last step it gave, and tells everyone (`Joined`) that
   the joiner's own input counts from the step after: before it, the seat's input is the
   rest everyone already holds, so no confirmed step changes. The host goes on passing
   inputs on until every other peer holds the joiner's own (they then keep what the joiner
   lacks) and the joiner holds what they may have let go of before.

The others play on all the while. A joiner silent for the session's `timeout_ms` (10 s in
a window) before it is given its step is given up on, and its seat is open again for the
next; once given its step it is a peer like the others, dropped for silence as they are.
One player joins at a time: another is refused while it does (`E0546`), as is one with no
seat open.

**Coming back.** Every seat is given a token when its player is let in (`Welcome`,
`Seat`; `net.status`'s `token`): 64 bits of the operating system's randomness (std's
`RandomState`, which keys its hash maps so), never the clock, which anyone who knows when
the game began could guess. It is session state: in no world, recording or checksum (a test
holds two hosts of one game to different tokens and the same checksums). A player who was dropped or said goodbye (other than the
host) leaves its seat to the host, which plays it at rest from the step every peer already
agreed its input rests from, as an open seat. The seat is that player's: a `net.join` that
shows its token (`net.join {address, token}`) takes it back by the late join above, and one
without it is refused (`E0569`), unless a seat no one ever had is open too. What the token
does: it keeps a seat from a stranger, or a second copy of the game, that asks by mistake.
What it does not: the token goes in clear in the datagrams like everything else, so anyone
who can read them can take the seat; it is a game among friends on one machine or a home
network, not the open internet, where a relay with real accounts would be wanted.
Measured (Duel for four, 30 ms each way, load about 30): player killed at step 300,
dropped after the others' 1 s, back after step 700 from a moment of 16,852 bytes in 15
datagrams, given its step 184 ms after asking; the three who stayed and the one who came
back at one checksum throughout, that of their inputs played alone.

**From a game's own menu.** `[net] begin_with = 1` begins a game its menu hosts with the
host alone, the other seats open; a menu's `net.join()` to a game under way joins late.
A shipped player keeps the seat it is let into (the host's address and the seat's token)
in `net-seat.toml` (the host's address, the seat and the token, nothing of the machine or its
user), beside the game's saves and not among them, and its menu's
`net.join()` to the same host shows that token: a player started again after a crash takes
its seat back by pressing JOIN. Measured with two exported players of
`fixtures/duel/lobby.toml` (`crates/frost_cli/tests/net_export.rs`, release, 30 ms +-10 and 10%
loss each way, load 29 to 44): the host began alone, the second joined late by its menu, was
killed after 5 s, was dropped by the host 10 s later (the host's game waits for a silent
player before dropping it: `[net] wait_ms`, 10,000 when left out, as here), and started again took its seat back by its
menu; it then held the host's checksum at every one of its 1,879 steps to 2,400. The host
played its 2,400 steps in 49.8 s (40 by the clock and the 10 it waited).

**A join's bound** is a moment of 1,000,000 bytes (846 chunks): a join past it is refused
with `E0568`, the refusal saying the moment's size. The moment has to come while the game
goes on, and the joiner has that much more to catch up the longer it takes: a megabyte is
a second at a megabyte a second, about what a home connection sends, with a tenth lost and
asked for again. Every fixture's moment is under it (the largest, `fixtures/physics`, 453 KB;
Duel for four 15 KB); of the stress games, `scripted` (1.2 MB), `animation` (1.4 MB),
`sprites` (2.5 MB) and `bodies` (13 MB) could not be joined late.

Measured: three `frost serve` peers playing Duel for four on 127.0.0.1, a fourth joining
after step 300, every link under 30 ms +-10 and 10% loss each way (`crates/frost_cli/tests/net.rs`,
three runs, load 28 to 31 on 14 cores): the moment was of steps 360, 361 and 377, 15,584 to
15,712 bytes in 14 datagrams; the host sent 2, 15 and 7 chunks again for the 6, 41 and 15
the joiner named lacking (a `Missing` can be lost too); the joiner was given its step 250,
433 and 452 ms after it first asked, at steps 447, 514 and 532; and all four then held one
checksum at every confirmed step to 900, the checksum of the game their inputs make played
alone. A joiner killed while the moment came was given up on after 1 s; the three never
waited and held one checksum, and a second joiner took the seat.

## Not yet

A seat the host left (the others rest it themselves, as before, and it cannot be taken
back), a relay, a lobby that finds games, the web
player, C# games, and the editor's network view. A drawing hook in scripts, where
`net.player()` could answer during the game.
