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
players = 2            # 2 to 8 over a network, to 16 through a relay

[net]                  # optional; these are the defaults
delay = 2              # steps a player's input waits before its step, 0 to 8
window = 8             # steps that may be played on predicted input, 1 to 16
sync_every = 30        # steps between checksum comparisons, 1 to 600
wait_ms = 10000        # how long the game waits for a silent player before dropping it, 1000 to 60000
late_ms = 100          # how long a relay waits for an input the others have given, 20 to 10000
```

A script reads each player's input by number, as it does for a recording or a test:
`input.get("move", 1)`. It is never told which player is the local one, because that
would make the worlds differ; what the window shows the local player is the window's
choice, outside the world: what is for everyone and what is `For` the player it plays, whose
camera it looks through (`fixtures/eyes`; `crates/frost_core/src/eyes.rs` is the rule,
`crates/frost_remote/src/session/eyes.rs` who is shown). `fixtures/duel` is the example: two paddles, a ball and a
crate it knocks about, all of it 2D physics; `four.toml` beside it is the same court for
four.

A seat nobody has, or whose person went, has its actions at rest, and
`input.person(player)` is false for it, on every machine from the same step. A game may
play such a seat with a bot of its own: `fixtures/duel/bots.toml` does, in 16 lines of Luau
that read the ball and move the paddle. The bot is part of the game, so every machine plays
it alike and nothing of it is sent; the step a person sits there, `input.person` is true and
the bot stops.

## What is refused, and why

| Code | When |
| --- | --- |
| `E0540` | The game put back at the middle of its recording (at most 600 steps) does not go on the same: a rollback would differ from the game it rolls back. Keep what the game is in the world or in `state`, not in a script's `local`; `frost test --restore` finds where |
| `E0541` | A peer's files are not the host's, file for file, or its engine's version is another. An exported game carries what it was made from, so a page, a phone and `frost dev` on the source are one game |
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
| `E0567` | Bytes that are not a moment this engine reads: not `VMOM`, another version or engine, 2D physics of another pointer width (a browser's is not a desktop's), or cut or changed on the way |
| `E0568` | A late join to a game whose moment is over 1,000,000 bytes: the refusal says its size |
| `E0569` | A join to a seat whose player left, without that seat's token: only its player can take it back |
| `E0570` | The other program speaks another version of the wire (below, "How far it goes": 2 since 19 Dec 2026, 5 since 23 Dec 2026). A host tells a joiner of another version so in that version's own bytes, since the first 11 bytes and a refusal are the same in every version; a joiner answered in another version stops with it. A program from before has no word for it and says `E0544` with this refusal's sentence; a newer joiner asking an older host is not answered (`E0549`) |

## Playing it live

```text
frost dev fixtures/duel/game.toml --host               hosting at 127.0.0.1:52371: ...
frost dev fixtures/duel/game.toml --join 127.0.0.1:52371
```

Each window plays at 60 steps a second by its clock, its own player's keys as input
(player 0's bindings for a player the project binds nothing to),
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

### Windows of other shapes

Players have other screens: a browser's window, a phone, a tablet. The frame is part of the
world (anchored interface stands on its edges, scripts ask `frame.size()`), so a game with a
`[net]` table is played in the project's own `[window] size` on every machine, its menu too,
and `frame.safe()` is 0. With `fit = "fill"` no screen shows bars: the same camera draws the
world on round the frame, under a phone's notch as well, and nothing of that is in the
world. So a wider screen sees more to the sides, a taller one more above and below.
`fit = "letterbox"` keeps its bars.

The interface is drawn at each screen's own edges, clear of its notch: a node anchored to
the right stands at the right of the window, one that stretches is as wide as the window,
and touch controls lie under the thumbs. That is the picture alone. In the world every node
is where the frame has it, for scripts too. A pointer or a finger is taken back before it
becomes input: a press on a node is told as the same share of that node's box in the frame,
so seven tenths along a slider is seven tenths on every machine, and a press where a node
stands in the frame but is not drawn on this screen misses it. A view (`Scroll`) keeps the
length it has in the frame. What a script puts on the screen by hand, from
`screen.project` or `frame.size()`, stays in the frame: use an `Anchor` (`to` for a name
over a head) for what belongs at an edge.

Held by four pages of 1161x720, 844x390, 1024x768 and 1280x720 in one room
(`crates/frost_cli/tests/web/shapes.rs`), by four sessions, one with a phone's notch
(`net/relay/shapes.rs`), and in `crates/frost_ui/tests/wide.rs`.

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
| `net.window()` | `[net] window`, the same everywhere, so it answers during the game too: after this many steps nothing is taken back, and a thing to be said once waits for it |

A request that cannot be done is not an error in the step: `net.state().refused` says it,
with its code. A game with no `[net]` table: `E0565`. A host or a join while a session is
open: `E0544`, "a session is open already, so this machine cannot join another: `net.cancel()`
it first". An address that is none: `E0548`. Refused by the host: `E0541`, `E0546`. A host
that does not answer in 60 s: `E0549`. Once the game plays with the others, each of the first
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

## Click a link, be in the game

A browser has no UDP, so it plays through a relay, which you run
([the guide](guide/guides/relay.md)). The project names it, and nothing else is needed:

```toml
id = "com.example.duel"

[net]
relay = "wss://relay.example.com"   # desktop and phone programs use the same two lines
relay_key = "…"                     # `frost relay --public-key`
begin_with = 2                      # left out: begins with every player of `[input] players`
```

| Call | With a relay |
| --- | --- |
| `net.host()` | Makes a room of its own, which only its code finds |
| `net.state().room` | The room's code, `"K7MX2Q"`, from the moment there is one |
| `net.join("K7MX2Q")` | Takes a seat in it |
| `net.join()` | A room of this game with a free seat; makes one when there is none |
| `net.state().invited` | The room whose link opened the game, until it hosts or joins |

On a page the address is the room's: `https://example.com/duel/#K7MX2Q`. Whoever is in a room
sends the address they see, and a menu that joins what it is invited to is all a link needs:

```lua
local now = net.state()
if now.invited then
    net.join(now.invited)
end
```

`fixtures/duel/link.toml` is that game. `frost export web` gives its page the network;
a web game that names no relay ships none of it. `frost dev GAME.toml --host` makes a room of
the project's relay and prints its code, `--join K7MX2Q` joins one; an exported desktop
game takes the same two, and `--room K7MX2Q`, which only tells its menu.

The room begins when `begin_with` players are there (`begin_with = 1`: at once, with the
game's own bots in the other seats). Each seat is one connection: a page whose connection
breaks opens another and is in its seat again. A page that is closed has left.

**Nobody waits for a slow player.** The relay holds every input, so it keeps the time. When
one player's input has not come `[net] late_ms` after the others', the relay rules that they
held what they held last, and that is the input on every machine, the late one's too. Their
own machine then gives its inputs further ahead and plays on, by as much as they came too late,
measured once they are that far ahead; what is too much of it goes two seconds later, all at
once (`relay/clicks.rs`, four who come in as a room begins: at most 7 steps ahead at first and
then the project's `delay`, where they were 28 to 42 for seconds). After two seconds with nothing
in time the seat is nobody's (`input.person` is false, the bot plays), and theirs again with
the first input that comes in time.

A pointer's motion (`MouseDeltaX`, `MouseDeltaY`, `MouseWheel`, `MouseWheelX`) is how far it went
in that step, not something held: an action bound to that alone is ruled 0 where it came too late,
and guessed 0 for the others, never the step before again. Its player's machine adds what did
not count to the next input it gives, so a player's way arrives whole and once, a little later
(`relay/under_way.rs`, `a_way_that_came_too_late_arrives_whole_with_the_next`). What is moved in
the two seconds before a seat becomes nobody's still counts so; what is moved while it is, does not.
An action with a key or a stick beside the motion is held as keys are. What the pointer moved
before a player's first step in a room, or while no step was taken for a quarter of a second (a
scene loads, the others are waited for), is let go: it was the way to a button. What it moved with
one of its buttons down is a drag, and waits for its step.

**A click is one click.** A key, a button or a finger that went down and came up while no step was
given its player's input (a machine that catches up plays steps and gives none) is pressed in the
next that is. One whose every step came too late is pressed again, for one step, with the next
input its machine gives, so a tap shorter than a hitch of the line still counts, a little later,
once. Two clicks in one such hitch count as one, and the click is where the pointer is when it
counts.

**A slow machine far from the relay.** What a player does is seen at once on their own
machine, which plays ahead of what is certain (at 80 ms there and back about eight steps) and
plays those steps again whenever another player did something else than was guessed: with a hand
on a mouse, nearly every frame. A session measures what that takes. While it is more than 6 ms
of a step's 16.7 it gives its own player's input one step further ahead, up to six, and plays
one step less again for each: their own keys and look are then felt 17 to 100 ms later, on that
machine alone. Once a step less would have cost nothing for a second (nobody else moves, or the
steps are cheap again) they go, one every sixth of a second. A machine that is fast enough, or
near its relay, never has any. Nothing is set for it and no script is told, since the machines
differ in it: `frost.timings().counters` has it for a page
(`net.delay`, the steps given ahead, and `net.lead`, the steps played past the certain one),
`net.status` has it as `delay`, and `frost run --headless` ends with it. A cheaper step is the
better cure: it takes nothing from the hand.

**The head turns at once.** An input that waits for its step is felt most in the look. A
`MouseLook` on the camera says how the script turns it, so the engine turns the picture by
what the player looked and no step has played yet:

```toml
[eye]
Transform = {}
Camera = {}
MouseLook = { right = "look_x", up = "look_y", right_degrees = 0.15, up_degrees = 0.15, lowest = -60, highest = 40, around = "hero", height = 1.6 }
```

```lua
yaw -= input.get("look_x", player) * 0.15
pitch = math.clamp(pitch + input.get("look_y", player) * 0.15, -60, 40)
```

The turned camera is lent to the drawing alone: the world, the checksums and every script stay
as they are, and when the step is played the script has turned the camera as far and nothing is
added any more. With `around` it goes round that thing, a point `height` above its place, and
stays in front of `walls`; without, it turns on the spot, on a body of its own too. The script
must turn the camera by that plain sum, with no easing; while it does not (a photo, another
player's eyes), it sets `on` to false. What still waits for its step: the body, the keys, the
shot, which goes where the eye pointed when the button went down, and what the script puts on
the screen by the camera (`screen.project`), such as a name over a head. It names
one action a way: a stick that turns the camera by an action of its own still waits. Measured
(`fixtures/mouselook`; `crates/frost_cli/tests/web/looked.rs`): in Chrome, an input eight steps
ahead, 40 ms from the relay, the picture turns in the frame after the mouse moved, not nine
frames later. It costs under a thousandth of a millisecond a frame, two rays for the walls
with it.

**The own shot is seen and heard at once.** The shot itself waits for its step, as every
machine must agree who was hit. Its flash and its sound need not. Put an `AtOnce` on the thing
that is the flash:

```toml
[flash]
Transform = { y = 1.1, z = -1.2 }
Mesh = { file = "sphere" }
Opacity = { alpha = 0 }
AtOnce = { player = 0, action = "fire", sound = "shot.wav", steps = 3 }
```

```lua
if input.just_pressed("fire", player) and rest == 0 then
    rest, lit = 15, 3
    sound.play("shot.wav")
end
set(flash, "Opacity", "alpha", if lit > 0 then 1 else 0)
set(flash, "AtOnce", "ready", rest == 0)
```

The script shows the flash and plays the sound in the shot's step, as in a game alone. The one
new line is the last: whether a press would fire now. When that player presses, their own
machine shows the thing in full for `steps` steps and plays the sound, and lets both go by when
the shot's step comes. The world, the checksums and every other player's picture stay as they
are.

- **A flash with no shot** is seen where the player went down, or was stopped, in the few steps
  between: the script did not know it yet. So `ready` is false while the gun rests, is empty or
  is loaded, and while the player is down.
- **Held fire**: the first shot of a press comes at once and the others in their steps, so the
  first pause is longer by what the input waits.
- One press at a time: until the first has had its step, another shows nothing early.
- A light, a trail or a hit mark is not shown early, nor is the camera's kick.

`fixtures/atonce` is two such shooters; try it at one machine with `--host` and `--join`.

**Coming in while it runs.** `net.join()` and a room's link take any seat nobody has, at any
time. For the first eight seconds of a game the relay still holds every input, and the
newcomer plays them through at once, silently. After that another player's machine sends the
game as it stands (at most 1,000,000 bytes), through the relay. The seat is the newcomer's
from the first of their inputs that comes in time. (`net.join()` with no code, in a desktop or
phone program, takes a seat only in a room at most four seconds old, else makes one: who sent
such a program the game would be a stranger. See "What is trusted".)

| Keep | How long |
| --- | --- |
| A slow player's input is waited for | `late_ms`, 100 ms |
| Their seat stays theirs with nothing in time | 2 s, then the bot plays until they are back |
| The seat itself, for a machine that says nothing | the relay's `FROST_RELAY_IDLE_S`, 60 s |

A browser and a desktop program hand each other a 3D game or one without physics; the 2D
physics' image is laid out by a machine's pointers, so in a 2D game a browser fetches from a
browser and a desktop program from its like, and a newcomer who is the first of their kind
in a room older than eight seconds is refused (`E0567`).

`crates/frost_cli/tests/web/relay.rs` plays it in headless Chrome through a real `frost
relay`: one page hosts, a second (the other web build) opens the first one's address,
`frost run --headless --join CODE` takes the third seat, and the second page's connection
is cut on the way. A third page opens the link at step 1,200 and takes the last seat, the
second page is closed at 1,500, and at 1,800 all have one checksum at every sixtieth step.
A second test has a page take a 3D game under way from a desktop program.
On an Apple M4 Max, one run, 22 Dec 2026: the room's address stood 3.7 s after the first
page was opened, the splash and the menu in it, and the 1,800 steps (30 s) were confirmed on
both pages 31.2 s after the third asked to join. Duel binds keys for player 0 alone, and
each page's keys drive the paddle of the player it plays, seen in one place on both.

**WebSocket is TCP**: a packet lost on the way holds back those behind it until it is sent
again, one round trip later, where UDP loses the one. Rollback covers a round trip within
its window; past it the game waits. WebTransport, which has datagrams, is not built.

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

- **The core** (`frost_remote::Rollback`, `crates/frost_remote/src/net/rollback.rs`) keeps the
  moments it may go back to (the same moment `game.snapshot` keeps: the world with every
  script's `state`, the physics' own memory, the clock, the input): after the confirmed step,
  after each step played for the first time and after each played again. Two wrong guesses no
  more than four steps apart, and of the steps played again it leaves out those that will be
  played over at the next one: the ones it keeps are the newest with no guess in it, the
  first that has one, the newest of all, and those somebody asks for. One that is confirmed
  after all is played once more. A step is confirmed once every player's real input for it and
  for every step before it is in and it was played with them: its checksum is then final. The
  window of a shipped game asks for the steps whose checksums are compared, and works out no
  other's; a tool, a headless run and `net.status {sums: true}` have every step's.
- **On the wire** (`net/wire.rs`, `net/link.rs`): one UDP datagram at a time, standard
  library sockets, no other crate. Each carries every input of the sender's player the
  receiver has not acknowledged, so a lost datagram costs only its turn. Peer n is player
  n; every peer sends to every other (a full mesh). The link is the seam a relay plugs
  into (below). A thread of the link's own reads the socket all the time, so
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
`Session::put_moment`). Little-endian; `"VMOM"`, a version (2), the FNV-1a sum of every byte
after it, then sections, each a tag, a length (u64) and its bytes:

| Section | Holds |
| --- | --- |
| `HEAD` | the engine's version, the hash of the game's files (as a joiner's are held to the host's), the step, the players, 2D or 3D, the pointer width |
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
another version, any byte cut or changed on the way (the sum is held before anything else is
read), another engine version, 2D physics of another pointer width (a browser's is 32 bits, a
desktop's 64), or a section whose length runs past the bytes; `E0541`
for another game's files; `E0566` for a moment that does not fit this game: other
components or fields, another number of players or actions, a scene or a tuning value it
has not, or physics it has not. Every count is held to the bytes that are left before
anything of that size is made, nesting is bounded (64), and every slot, row, name and event
the world names is held to the lists it indexes. A test cuts a real moment at every
section's edge and at 200 places drawn at random, and changes each byte before and of
`HEAD`, of every section's tag and length and at those 200 places: each is refused with a code, and nothing panics.

**What is trusted.** Box2D's image and Jolt's state are read by C and C++ that check their
own header and version, the layout of what they copy (Box2D) and their length, and the
bodies, joints and vehicles they name (Jolt), and copy the rest into memory as it is: an
image made on purpose to be wrong could make them read or write out of bounds. So a moment
is only ever taken from the host the player chose to join, as a game's files are, and
never from a peer that merely asks. In a relay's room it comes from another player: a
browser's page takes it, whose memory is the page's own, and a program outside one only in
a room it was given the code of (`--join CODE`, `net.join(CODE)`). Asking for any room, it is
put in one it can play from step 1, at most four seconds old, else in a new one, and is
never handed a moment (`relay/moment.rs`). Checking every count and body number of Jolt's
state before C++ reads it would lift that; it is not built. What the Rust side checks before handing the bytes to
them: the whole moment's sum and form above, that the game has that
simulation, and (Jolt) that each body's number is within the bodies Jolt has room for. The
sum finds a datagram cut or changed by the way, not a player who lies, which nothing in
the bytes could find.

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

## How far it goes

Measured 18 Dec 2026 on one Apple M4 Max (14 cores, 36 GB), release build, everything on
127.0.0.1: these are loopback numbers, and no network was measured. Other work ran on
the machine. The load average before each run is beside it; a run at a load above 8 is
marked ROUGH, and its times by the clock say more of that other work than of the engine.
Counts and CPU time are the numbers to keep.

**What is measured, and what is not.** Peers with no relay between them (one is measured
below). A session is a full mesh of 2 to 8 peers, so no one program ever holds more than
7 connections, and "how many connections" has no one place to be counted. What can be
counted is how many peers' links one machine carries at once, which is what a machine
hosting many games, or a relay built on the same link, would ask of it. So the counts
below are peers on one machine, in sessions of two.

**The link as it was measured** (facts, `crates/frost_remote/src/net/` at the commit of
18 Dec, whose lines these are; what changed since is below the tables):

- One transport: UDP, the standard library's socket (`link.rs:94`). No WebSocket, no
  WebRTC, no relay; the web player has no network.
- The wire (`wire.rs`): one message a datagram, little-endian, an 11-byte header (`VNET`,
  version, kind, the session as 4 bytes, the sending peer), at most 1,200 bytes
  (`wire.rs:13`). Inputs are whole `f32`s, 4 bytes an action a step, steps and
  acknowledgements whole 8-byte numbers; nothing is packed to bits (version 1, as
  measured here; "A smaller datagram" below is version 2). An `Input` carries
  every step the receiver has not acknowledged, at most 64, and one acknowledgement a
  player: a lost datagram is never sent again, the next one holds what it held.
- Sending (`peer.rs:612` to `646`): for each peer, a list of values, a copy of the
  acknowledgements and the datagram's bytes are allocated (`wire.rs:145`), the bytes are
  copied into the reading thread's memory under its lock (`peer.rs:644`), and one
  `send_to` is made (`link.rs:195`), whose failure is taken as a loss. Inputs went when a
  step was played or 4 ms had passed, 60 to 250 datagrams a second to each peer, until
  "Fewer datagrams" below.
- Reading (`link.rs:107` to `129`): every link has a thread of its own, blocked in
  `recv_from` with a 20 ms timeout (`link.rs:100`), on a second handle of the socket
  (`link.rs:101`): two file descriptors and one thread a link. Each datagram is one
  `recv_from`, one copy into a new allocation (`link.rs:125`) and one send on an unbounded
  channel; the session's thread takes it without waiting (`link.rs:217`), copies it again
  (`link.rs:219`) and reads it, allocating its values and acknowledgements (`wire.rs:298`,
  `300`) and each step's values once more (`peer.rs:772`).
- Peers are a list searched by number (`peer.rs:98`, `738`), 7 at most (`peer.rs:288`).
  One lock a link, held by the session only to set what the reading thread answers.
- Closing a link waits for its thread, up to the 20 ms of its read.

**The measurement** (`scripts/netscale`, which runs the ignored tests of
`crates/frost_remote/src/net/tests/scale.rs`; nothing of it runs in the test suite):

    scripts/netscale transport 1000       # peers; --players, --seconds, --threads, --each
    scripts/netscale sessions 50 --players 2

`transport` is the link and the wire alone. Every scripted peer is a real link (its
socket, its reading thread) and sends the other peer of its session an `Input` datagram
60 times a second, as a peer does: every input not yet acknowledged, read back and
acknowledged by the receiver. No game is played. Counted: inputs in and delivered, each
once; datagrams sent and read; the CPU time of the whole process (the threads that turn
the scripted peers included, so it is an upper bound on the links' own) and how much of
it is the system's; resident memory; and each datagram's time from `send` to the moment
the receiving session's thread reads it, which holds the test's own turn of 0.5 ms and
more. Times past 200 ms are counted as 200.

| Peers | Inputs a second in | delivered | CPU cores (the system's share) | CPU µs a datagram read | Memory MB | Transit ms p50 / p99 / longest | Datagrams not read | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 59,900 | 59,900 | 1.09 (92%) | 18.1 | 36 | 2.80 / 4.97 / 7 | 0 | 0 | 7 |
| 2,000 | 119,800 | 119,800 | 2.14 (92%) | 17.9 | 65 | 3.65 / 7.95 / 43 | 0 | 0 | 6 |
| 4,000 | 239,600 | 239,600 | 6.33 (94%) | 42.0 | 112 | 43 / 94 / 196 | 37% | 0 | 7 |
| 10,000 | 326,475 | 117,240 | 8.88 (92%) | 100 | 560 | over 200 / over 200 / 10,233 | 73% | 64% | 46 ROUGH |
| 10,000 | 400,700 | 120,182 | 14.83 (96%) | 204 | 387 | over 200 / over 200 / 6,687 | 82% | 70% | 29 ROUGH |

10 seconds each; 1,000 to 4,000 in one process, 10,000 in three. At 10,000 the threads
that turn the peers fell up to 6 seconds behind, so fewer inputs went in than the 600,000
a second asked. A run of 10,000 raises the load average past 300 by itself: its 10,000
reading threads are the load.

**Where it stops.** Up to 2,000 peers on this machine every datagram is read, 99 in 100
within 8 ms. At 4,000 every input still arrives, because each datagram repeats what was
not acknowledged, but a third of the datagrams are not read in the run and half take over
43 ms: more than two frames, on a machine with half its cores idle. At 10,000 it does not
hold: most inputs never arrive.

**Why, as far as it was proven.** The time is the system's, not the engine's: 92 to 96%
of the CPU is spent inside the system's calls. A datagram costs one `send_to`, one
`recv_from` and the waking of one blocked thread: 18 µs of CPU for a datagram sent and
read at 1,000 and at 2,000 peers. At 4,000 it is 26 µs a datagram sent and 42 a datagram
read (the column above), and at 10,000, 27 to 37 sent and 100 to 204 read: the work is
done and the datagram does not arrive. The links read what the system gave them: in a
run of 4,000 at a load of 98, the test made 2,285,000 sends, the system counted
2,135,000 datagrams out and 1,799,000 in for the whole machine, and the test read
1,797,976; it counted none dropped for a full socket buffer. So the datagrams go missing
between `send_to` and the socket, inside the system, with threads by the thousand waking
for them. Which queue or lock it is was not seen: that takes tools that need root, which
this measurement does not use. The engine's own part is small: the reading thread spends
5 ns on a datagram of inputs (below), and all code outside the system, the test's
included, is 1.5 µs a datagram. Not the cause: file descriptors (2 a link, 138,240 a
process here) or memory (28 to 57 KB a peer).

**Limits of the test, not of the engine.** A link is a thread, and this system gives one
process 9,216 (`kern.num_taskthreads`): one process bound 9,202 links and the next was
refused (`E0548`), so larger counts run as several processes. The system has 46,080
threads for everyone (`kern.num_threads`) and 16,384 ports to give (49152 to 65535; the
test names lower ones past 12,000 peers). 100,000 peers was not run: it needs 100,000
threads, twice what the machine has, and taking them all would stop the other work on
it. In play each peer is a machine of its own with at most 7 others: 420 to 1,750
datagrams a second each way, which at 18 µs is 0.8 to 3% of one core by this
measurement's count. No system setting was changed.

**Whole clients** (`sessions`): every client a session of Duel that simulates the world,
keeps moments and rolls back, turned by 4 threads.

| Clients | Sessions | CPU ms a client a second | Memory MB a client | Datagrams sent a client a second | Sessions at one checksum | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 50 of 2 | 8.1 | 2.5 | 255 | 50 of 50 | 135 ROUGH |
| 96 | 12 of 8 | 27.2 | 3.6 | 1,789 | 12 of 12 | 7 |

No client fell a step behind in either. A client turned as often as these (every 0.5 ms)
sends each peer 255 datagrams a second, not 60: the 4 ms rule above. 1,000 clients (500
sessions of 2) at a load of 115 did not finish within 5 minutes and were stopped: no
number.

**What was made cheaper.** The reading thread read every datagram whole (two
allocations) to see whether it was one it answers, and the session then read it again.
It now looks at the kind first (`wire::kind`), and reads whole only a hello, or inputs
while the session is not playing. Measured by
`cargo test --release -p frost_remote --lib -- --ignored --nocapture the_reading_thread`
(a datagram of 124 bytes, the best of five million-datagram runs):

| | Before | After |
| --- | ---: | ---: |
| The reading thread's own time on a datagram of inputs | 88.5 ns | 4.8 ns |
| CPU outside the system, 1,000 peers for 10 s (load 105, then 64 and 7) | 1.36 s | 0.75 s, 0.88 s |
| CPU µs a datagram, system included, 1,000 peers | 18.9 | 16.5, 18.1 |

The first row is the change. The other two were taken at different loads and are within
what the load moves: the whole cost of a datagram did not change, because it is the
system's.

**Fewer datagrams** (`crates/frost_remote/src/net/pace.rs`). The 4 ms did three things:
a lost datagram cost 4 ms and not a step, a peer that waits (at its window, or with all
its steps played) was acknowledged within 4 ms, and a peer that plays nothing stayed
heard. They are kept where they are needed and nowhere else. Inputs go once for each new
input, which in steady play is once a step, the moment it is given. They go early,
every 4 ms as before, while the link is not known to be clean (a peer said it missed a
datagram in the last 3 s, has not said yet, or the game began under 3 s ago), or while
this peer gives no new input and something is owed (an input not acknowledged, an
acknowledgement, a player dropped, a seat open); with nothing owed, every 50 ms. So that
a peer knows its link loses, each datagram of inputs is numbered and its receiver says
how many numbers it never saw (numbering datagrams and telling the sender which came is
Glenn Fiedler's idea, from "Reliability and Congestion Avoidance over UDP"; the code is
ours). A program from before this says nothing of it and is sent to as it always was.

Whole clients as above (100 of Duel in 50 sessions, turned every 0.5 ms by 4 threads),
before and after in turn at loads of 11 to 21 (ROUGH), 20 s each, the first 3 s of which
a new link is sent to early:

| | Datagrams sent a client a second | CPU ms a client a second | Rollbacks | Stalls | Sessions at one checksum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Every 4 ms, always | 106, 109, 112 | 10.3, 9.0, 8.9 | 3,887, 3,876, 3,945 | 0 | 50 of 50 |
| Once an input, early when needed | 70, 69, 70 | 7.7, 8.2, 8.0 | 551, 537, 491 | 0 | 50 of 50 |

Over 30 s it is 73 a second and over 10 s 94, so 62 once the 3 s are over; on a link
that loses nothing a peer sends 1.03 datagrams a step (`tests/loss.rs`). "Every 4 ms,
always" was 255 a second on a quiet machine and 194 at a load of 27; at these loads a
turn takes longer than its 0.5 ms. The rollbacks fall because an input now leaves in
the turn it is given, not at the next 4 ms.

Over links that lose 5, 20 and 50 in 100 datagrams, alone, out of order (20 ms give or
take 15) and with one in five sent twice (`tests/loss.rs`: Duel, 300 steps, both worlds
at one checksum every step; an input's lateness is the steps from its being given to
the other peer holding it), 99 in 100 inputs and the latest of all come within the same
steps as before, which the test holds: 0 and 0 steps at 5 in 100 (1 and 2 out of
order), 0 and 1 at 20 (1 and 2), 1 and 2 at 50 (2 and 4). Half of them come within 1 ms
where it was 4, for the reason the rollbacks fall. `scripts/netscale transport` sends
60 datagrams a second by its own script, so this change does not move its table.

**A smaller datagram** (wire version 2, `wire.rs`, `pace.rs`). In an `Input` the steps
the sender played travel in as many bytes as they need, 7 bits a byte, and every other
step as its distance from that one, a byte in play; the count of actions and of values
likewise. What one peer tells another of its datagrams is Glenn Fiedler's
acknowledgement, from "Reliability and Congestion Avoidance over UDP" and his `reliable`
library's packet header (BSD 3-Clause; read, none of it copied): the number of this
datagram, the newest number of the receiver's that came, and one bit for each of the 32
before it. Each datagram's fate is so told 33 times, and an acknowledgement lost on its
way back takes nothing with it. The bits are of datagrams, not of steps: a step is in
every datagram until it is acknowledged, so which steps came says nothing of what the
link lost; the steps a peer holds stay one number a player.

A datagram of inputs in play, two players and one action ten minutes in, two steps in
it (`wire.rs`'s test holds the last number):

| | Bytes |
| --- | ---: |
| Version 1: 11 of head, 8 steps played, 1 player, 8 first step, 2 actions, 2 values' count, 8 of values, 1 + 9 an acknowledgement | 50 |
| Version 1 with the datagram's number and the count missed, 9 each ("Fewer datagrams") | 68 |
| Version 2: 11 of head, 3 steps played, 1 player, 1 first step, 1 actions, 1 count, 8 of values, 1 + 2 an acknowledgement, 4 + 4 + 2 the datagram's number, the newest heard and the bits | 39 |

With four players and two actions it is 76 bytes in version 1 and 51 in version 2.

**Whose pointer is held** (wire version 3, `rollback.rs`'s `row`). Only a player's own machine
knows whether it holds their pointer (`input.captured`), so that is input like a key: the last
value of each step, a byte, 1 or 0. The datagram of the table is 41 bytes with it, and what
predicts, passes on or rests a step's values does so to this one. The device labels
(`input.keys`) are still the keyboard's on every machine.

**Which actions are motion** (wire version 5, `relay/wire.rs`'s `Asked`). A relay knows no
game, so whoever asks it for a room says which actions are bound to the pointer's motion alone:
four bytes, once.

**No allocation a datagram** (`pace.rs`, `wire.rs`, `link.rs`). A peer gathered a
datagram's values, copied its acknowledgements and wrote its bytes into three new
allocations, and the reading thread and the reader made four more. Now the values, the
acknowledgements and the bytes are written into memory the session keeps
(`wire::write_input`) and read into memory it keeps (`wire::read_with`); the reading
thread reads into the memory of a datagram the session has taken (of 64 at most: a
session that fell behind gives the rest back), and the two share one queue under one
lock where a channel was. A player's input of a step is still one
allocation when it is given and one when it comes, a step, not a datagram; an input
passed on for a dropped player is kept only while a third peer lacks it (it was kept,
and let go, for every datagram). A test holds that the bytes, the values and the
acknowledgements of a hundred datagrams stay in the same memory; allocations are not
counted, since a counting allocator would be new `unsafe`.

Measured by `cargo test --release -p frost_remote --lib -- --ignored --nocapture
a_datagram_of_inputs_written` (a datagram of 55 bytes written and read, the best of five
million-datagram runs, at a load of 19): 108.9 ns with new memory each time, 54.8 ns
with memory kept. Beside the system's 18,000 ns a datagram it is not seen in the tables
above, as the list below said it would not be; it is for a phone, and for the one thread
of a relay.

**The table again, after the three changes** (`scripts/netscale transport`, 18 and 19
Dec, other work on the machine throughout; every run ROUGH). The scripted peer sends 60
datagrams a second by itself, so only the datagram's size and the link's own code could
move these numbers.

| Peers | CPU µs a datagram read | CPU µs an input delivered | Datagrams a second a peer | Transit ms p50 / p99 | Datagrams not read | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 21.1 | 21.1 | 59.9 | 2.55 / 6.61 | 0 | 0 | 16 ROUGH |
| 2,000 | 21.0 | 21.0 | 59.9 | 3.58 / 7.27 | 0 | 0 | 14 ROUGH |
| 4,000 | 31.8 | 21.0 | 59.9 | 50 / over 200 | 34% | 317 of 2,396,000 | 13 ROUGH |

That is the one set in which the machine let the test's own threads keep their 60 a
second, taken after "Fewer datagrams" (which does not touch this path). For the two
changes after it no such set was had: from 22:00 on the same test, the unchanged
program of the table above included, sent 22 to 32 datagrams a second a peer where it
asks 60 and spent 52 to 64 µs a datagram at 1,000 peers, at loads of 7 to 12, whichever
program ran. Run in turn in that state, three rounds at 1,000 peers, the three programs
are not told apart: 53.9, 63.7, 59.0 and 55.2 µs before the smaller datagram; 62.7,
55.6, 54.2 and 51.8 with it; 55.4, 66.1 and 54.7 with nothing allocated. So what is
shown for those two changes is their own measure (39 bytes for 50; 54.8 ns for 108.9)
and that they move nothing here, not a gain in this table; the table wants a quiet
machine and is to be taken again on one. 10,000 peers was not run again.

**What would move it, in order** (each is a decision for the maintainers):

1. One socket and one thread for many peers: a relay, and a host of many games, behind
   the `Link`'s seam, its clients in a flat array found by address, reading until the
   socket is empty on each wake. Built as steps 2 and 3 of `docs/design/net-relay.md`
   (which also holds what a relay a person hosts needs: settings, keys, rooms,
   recordings), with its security, and measured below, "Through one relay".
   Motive: from 2,000 to 4,000 reading threads the CPU for a datagram read goes from 18
   to 42 µs and a third stop arriving, and 9,216 threads is the most a process has.
2. Calls that carry many datagrams. The standard library has none; they are
   `sendmmsg` and `recvmmsg` on Linux and nothing public on macOS. The relay reads
   through `quinn-udp` since 19 Dec 2026 (below): `recvmmsg` on Linux, one at a time on
   macOS. Its sends stay one call a datagram: every datagram goes to another client.
3. Inputs packed to bits (an action is a whole `f32`, 4 bytes a step, and is mostly
   -1, 0 or 1), and a ring in place of the map of a player's unacknowledged inputs.
4. Other transports, by the same test and counts, one table each: a reliable layer of
   our own over UDP for what must arrive (the moment a joiner is sent, now its own
   chunks and `Missing`), and QUIC, which a browser has as WebTransport and which would
   be a new dependency. Neither exists, so neither was measured.

Done since the tables above: fewer datagrams, a smaller datagram, no allocation a
datagram.

### Through one relay

Measured 19 Dec 2026 on one Apple M4 Max (14 cores, 36 GB), macOS, loopback only, while
other builders worked. Each run waited for a 1-minute load of 10 or less; the load at
its start is in its row, and rows above 8 are ROUGH: their times by the clock say as
much of the machine as of the relay. Counts and CPU seconds are the numbers to keep.
Builds compared in one table ran back to back at each size, under one load.

**Method.** `scripts/netscale relay CLIENTS --players P --seconds 10` starts two
processes of `frost_remote`'s release test program built with the `relay` feature:
`net::relay::tests::serve`, one relay (`net/relay/`, the code `frost relay` runs: one
socket, one thread), and `net::relay::tests::drive`, CLIENTS scripted clients in rooms
of P on 8 threads, a room's clients on one thread, every client a socket and no thread
of its own. Each client's frame begins at a moment of its own within the step (their
datagrams spread over it, as on many machines); in a frame it reads what came, then
sends the relay one `Input` datagram carrying every input of its own the relay has not
acknowledged and what it holds of each other player. Each input is counted once where it
arrives, with the time from its first sending to the frame that read it (steps of
10 µs up to 200 ms; "200" is "200 or more"). The relay's CPU is its process's (`ps`:
all, and the user's share) over its life (about 12 s: the 10 s, the setup and 2 s for
the last inputs). The address limits are lifted (every client is 127.0.0.1); a
client's own limit is not. Since step 3 every client makes its connection (key
exchange, connect token) before the 10 s, and every datagram is sealed.
`NETSCALE_PROGRAM` names a build made before, so that two builds run under one load.

**The socket: the standard library's against `quinn-udp`** (no security, the relay
answering each client's datagram):

| Clients | Room | Relay cores, std → quinn-udp | CPU µs a datagram | Transit p50 / p99 ms | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 2 | 0.54 → 0.53 | 4.5 → 4.4 | 31.5 / 34.2 → 31.5 / 34.3 | 0 → 0 | 8 |
| 1,000 | 8 | 0.54 → 0.50 | 4.5 → 4.2 | 30.7 / 34.0 → 26.6 / 34.1 | 0 → 0 | 7 |
| 2,000 | 2 | 0.98 → 0.89 | 4.1 → 3.8 | 33.0 / 83.6 → 33.0 / 84.4 | 0 → 0 | 9 ROUGH |
| 4,000 | 2 | 1.00 → 0.95 | 5.5 → 5.7 | 200 → 200 | 0 → 0 | 9 ROUGH |
| 4,000 | 8 | 0.86 → 0.84 | 6.9 → 6.3 | 200 → 200 | 158,176 → 41,609 of 16.8 M | 9 → 16 ROUGH |
| 10,000 | 2 | 0.90 → 0.91 | 16.2 → 14.7 | 200 → 200 | 4.94 M → 4.57 M of 6 M | 8 → 10 ROUGH |
| 10,000 | 8 | 0.97 → 0.93 | 14.6 → 14.0 | 200 → 200 | 36.7 M → 36.6 M of 42 M | 8 ROUGH |

**New inputs sent on as they come** (no security, `quinn-udp`): to every other player
of the room, against answering the sender.

| Clients | Room | Datagrams out for one in | Relay cores | Transit p50 / p99 ms | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 2 | 1 → 1 | 0.53 → 0.52 | 31.5 / 34.3 → 16.5 / 17.7 | 0 → 0 | 8 |
| 1,000 | 8 | 1 → 5.6 | 0.50 → 0.87 | 26.6 / 34.1 → 150 / 200 | 0 → 0 | 7 → 9 ROUGH |
| 2,000 | 2 | 1 → 1 | 0.89 → 0.97 | 33.0 / 84.4 → 50.1 / 83.8 | 0 → 0 | 10 ROUGH |
| 2,000 | 8 | 1 → 4.0 | 0.83 → 0.75 | 67 / 200 → 200 / 200 | 0 → 1.50 M of 8.4 M | 19 ROUGH |

**As built, with security** (every packet sealed, tokens required; inputs sent on in a
room of two, the sender answered in larger rooms):

| Clients | Room | Relay cores (the system's share) | CPU µs a datagram | Bytes a datagram in / out | Relay memory MB | Transit p50 / p99 ms | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 2 | 0.56 (84%) | 4.7 | 58 / 52 | 13 | 16.6 / 110.6 | 0 of 600,000 | 9 ROUGH |
| 1,000 | 8 | 0.56 (85%) | 4.7 | 66 / 112 | 12 | 30.7 / 34.1 | 0 of 4,200,000 | 9 ROUGH |
| 2,000 | 2 | 0.99 (86%) | 4.5 | 57 / 51 | 15 | 50.0 / 84.5 | 0 of 1,200,000 | 5 |
| 2,000 | 8 | 0.55 (81%) | 6.2 | 113 / 407 | 14 | 149.8 / 200 | 0 of 8,400,000 | 10 ROUGH |
| 4,000 | 2 | 1.00 (86%) | 6.4 | 151 / 142 | 21 | 200 / 200 | 438 of 2,400,000 | 8 |
| 4,000 | 8 | 0.99 (81%) | 7.0 | 158 / 697 | 17 | 200 / 200 | 256,298 of 16,800,000 | 8 |
| 10,000 | 2 | 0.90 (89%) | 15.1 | 565 / 329 | 34 | 200 / 200 | 4,703,034 of 6,000,000 | 10 ROUGH |
| 10,000 | 8 | 0.95 (86%) | 14.7 | 565 / 1,011 | 29 | 200 / 200 | 36,906,624 of 42,000,000 | 10 ROUGH |
| 100,000 | | not run | | | | | | |

**After the security review's fixes** (a fresh relay value in each connection's keys,
nothing counted before the cookie, a seat's width fixed, checked numbers, a forged
datagram opened before it is counted), against the build before them, back to back:

| Clients | Room | Relay cores, before → after | CPU µs a datagram | Transit p50 ms | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 2 | 0.54 → 0.54 | 4.5 → 4.5 | 16.5 → 16.4 | 0 → 0 | 10 → 9 ROUGH |
| 1,000 | 8 | 0.55 → 0.55 | 4.6 → 4.6 | 31.1 → 31.1 | 0 → 0 | 8 → 7 |
| 2,000 | 2 | 0.99 → 0.96 | 4.5 → 4.2 | 49.8 → 18.0 | 0 → 0 | 7 |
| 2,000 | 8 | 0.98 → 1.00 | 4.3 → 4.7 | 33.0 → 66.2 | 0 → 0 | 7 |
| 4,000 | 2 | 0.99 → 0.99 | 6.7 → 6.7 | 200 → 200 | 187 → 970 of 2.4 M | 7 |
| 4,000 | 8 | 0.99 → 0.99 | 6.5 → 6.5 | 200 → 200 | 362,269 → 130,200 of 16.8 M | 8 → 7 |
| 10,000 | 2 | 0.96 → 0.96 | 15.1 → 14.9 | 200 → 200 | 4.45 M → 4.47 M of 6 M | 7 → 8 |
| 10,000 | 8 | 0.90 → 0.90 | 15.9 → 16.8 | 200 → 200 | 37.6 M → 38.5 M of 42 M | 9 → 10 ROUGH |

The same within the spread: at 2,000 clients the thread is full and its queue, not the
build, decides the wait.

**On Linux** (Ubuntu 24.04 arm64 in a virtual machine of 6 cores on the same Mac, its
open-file limit raised to 65,536 for the run; the load column is the machine's own):
the standard library's socket, `quinn-udp`, as built with security, and after the
review's fixes, back to back at each size.

| Clients | Room | Relay cores: std / quinn-udp / secure / fixed | CPU µs a datagram | Transit p50 ms: std / secure | Inputs lost, every build | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 2 | 0.11 / 0.10 / 0.16 / 0.16 | 0.9 / 0.9 / 1.4 / 1.4 | 32.0 / 16.7 | 0 | 1 to 2 |
| 1,000 | 8 | 0.11 / 0.11 / 0.16 / 0.16 | 0.9 / 0.9 / 1.3 / 1.3 | 31.5 / 31.4 | 0 | 1 |
| 2,000 | 2 | 0.21 / 0.20 / 0.29 / 0.30 | 0.9 / 0.8 / 1.3 / 1.3 | 32.2 / 16.6 | 0 | 1 |
| 2,000 | 8 | 0.21 / 0.21 / 0.30 / 0.30 | 0.9 / 0.9 / 1.3 / 1.3 | 32.0 / 31.9 | 0 | 1 to 2 |
| 4,000 | 2 | 0.39 / 0.36 / 0.57 / 0.58 | 0.8 / 0.8 / 1.2 / 1.3 | 32.4 / 16.6 | 0 | 1 to 2 |
| 4,000 | 8 | 0.40 / 0.40 / 0.59 / 0.58 | 0.9 / 0.9 / 1.3 / 1.3 | 32.4 / 32.3 | 0 | 2 |
| 10,000 | 2 | 0.77 / 0.69 / 0.94 / 0.92 | 0.9 / 0.9 / 1.3 / 1.3 | 33.2 / 17.1 | 0 | 2 to 3 |
| 10,000 | 8 | 0.83 / 0.66 / 0.95 / 0.96 | 1.4 / 1.6 / 1.4 / 1.4 | 36.4 / 33.6 | 0 | 3 to 4 |

The last row's secure and fixed builds are the second of two runs each; the first,
under a load of 5 to 6, was late for both (p50 71 and 95 ms) and lost 0 and 1,134
inputs.

What security costs, measured apart (`cargo test --release -p frost_remote --lib
--features relay secure::tests::costs -- --ignored --nocapture`, load 5): a connection's
handshake is 20.7 µs of the relay's CPU (one X25519 exchange, the keys derived, the
question opened) and 2,400 bytes in (the padded question, sent twice: before and after
the cookie) for 93 out (a 19-byte challenge, a 74-byte sealed answer, which carries the
relay's 32 fresh bytes since the review). A datagram of
64 bytes is sealed in 0.38 µs, sealed and opened in 0.77 µs; one of 160 bytes in 0.50 and
1.09 µs. Each datagram grows by 24 bytes (its 8-byte number and 16-byte tag).

What to conclude:

- **One relay thread is full at about 2,000 clients** sending 60 times a second (rooms of
  2): 240,000 datagrams a second in and out, 4 to 4.5 µs of CPU each. At 4,000 it is
  late for every input and the first are lost. 81 to 96% of its CPU is the kernel's (two
  calls a datagram); the relay's own code, cryptography included, is the rest.
- **`quinn-udp` changes little on macOS**, where it reads one datagram a call (without
  Apple's private calls, which we do not ask for): the cost a datagram moved by 0.1 to
  0.3 µs, within the spread between runs. What it is for is Linux, where it reads 32 a
  call (`recvmmsg`).
- **Security costs about 0.3 µs a datagram** of the relay's own CPU (its user share went
  from 6% to 13 to 19%), under a tenth of the whole, and 24 bytes. The handshake is paid
  once a connection.
- **Sending on as inputs come halves the wait in a room of two** at no cost in
  datagrams (one out for one in either way): 16.5 ms at the middle against 31.5, until
  the thread is full, where the queue decides (2,000 clients: 50 against 33). In a room of
  8 it is n - 1 datagrams out for one in: the thread was full at 1,000 clients and lost
  inputs at 2,000. So the relay sends on with one other player seated and answers the
  sender with more; no setting chooses.
- **On Linux one thread carries 10,000 clients** (600,000 datagrams a second in, in
  rooms of 2), with security, at 0.9 of a core and no input lost: 1.3 µs a datagram,
  where macOS spends 4.5. The kernel's loopback and its calls are the difference.
  `quinn-udp`'s batched reads save up to a fifth of a core at 10,000 (0.83 → 0.66 in
  rooms of 8); security costs about 0.4 µs a datagram there. The review's fixes cost
  nothing measurable on either system.
- **Past a full thread, the machine stops, not the relay's tables.** At 10,000 the clients
  sent about 4.7 million datagrams and the relay read 0.4 million: the rest were dropped
  by macOS's loopback before any socket. A loopback test of one machine cannot say what a
  network card would carry.
- **100,000 was not run.** Every client here is a socket on 127.0.0.1, the only IPv4
  loopback address macOS has without `ifconfig ... alias` (which needs root, not done):
  64,511 ports at most, about 55,000 from 10000 up. And a relay thread is full at about
  2,000 to 4,000 clients: 100,000 would be 25 to 50 relay processes on as many ports
  (design, section 2), which this machine, shared, could not drive from one test process.
- **Memory is small:** 34 MB resident at 10,000 clients (each room holds 128 steps of
  each player's inputs; each client its connection's two ciphers).

### A game through a relay

A session plays through `frost relay` as it plays peer to peer: the same rollback,
pacing, acknowledgements and checksums, over a seat in a room in place of a socket a
peer (`net/relay/seated.rs`, a second `Transport`). Every `frost` and every exported
game that names a relay can; the relay itself is `frost relay`, in every download.

```sh
frost dev game.toml --relay HOST:PORT --relay-key KEY --token HEX --host          # prints "room K7MX2Q"
frost dev game.toml --relay HOST:PORT --relay-key KEY --token HEX --join K7MX2Q
```

`frost run --headless` takes the same flags. Where the project names a relay the three may
be left out. `KEY` is the relay's public key (`frost
relay --public-key`), the token one the game's server minted for the game (its `id`,
else its folder's name, `@` its `[export] version`, else 0) and the room.

**Proved** by `crates/frost_cli/tests/relay.rs`: `frost relay` with a key of its own and
tokens required, two `frost run --headless` peers playing Duel through it for 300 steps,
each confirming every step with the same checksum (1 rollback each, no stall), then
`frost relay --check` against the same relay. In one program,
`net::relay::played` plays Duel through a relay on links that lose and requires one
checksum at every step.

**How soon inputs come**, Duel between two sessions of one program on loopback, 300
steps, a step every 16 turns of the test's clock (a turn is about a millisecond; the
harness of `tests/loss.rs`), the same links peer to peer and through a relay, back to
back:

| Link | Inputs in their own step, of 1,000 | 99 in 100 within, steps | All within | Datagrams a step, last 60 |
| --- | ---: | ---: | ---: | ---: |
| clean, peer to peer | 1,000 | 0 | 0 | 1.11 |
| clean, through a relay | 1,000 | 0 | 0 | 1.05 |
| 5% lost, peer to peer | 1,000 | 0 | 0 | 7.00 |
| 5% lost, through a relay | 935 | 1 | 2 | 1.07 |
| 20% lost, peer to peer | 1,000 | 0 | 0 | 6.75 |
| 20% lost, through a relay | 768 | 3 | 4 | 1.07 |

(23 Dec 2026, one Apple M4 Max with other builders at work.) A lost input comes with the
next step's datagram, which repeats what is not acknowledged: a step late, inside the two
steps of `[net] delay`. Peer to peer sends again every 4 ms after a loss (`pace.rs`), which
seven times the datagrams buy.

**A session in a relay's room** (`net/relay/seat.rs`) is not a mesh of one. The relay rules
every input, the session's own too: `RUNS` brings every seat's inputs since the last,
what a session gave itself stands as a guess until it comes back, and where the relay ruled
otherwise the steps since are played again. Each `RUNS` says how many steps early the
session's newest input came. Too late, or ruled before it was given, and the session gives its
inputs past what is ruled at once; then its clock runs a tenth faster and plays each of those
steps further past the confirmed one instead. Steps ruled since are played at once. The
clock's rules are `relay/clock.rs`, the moment for a late one `relay/moment.rs`.

**Nobody waits**, measured (`net::relay::under_way`, one program, 23 Dec 2026): sixteen
players for 12 seconds at 60 steps a second, each changing all of its 32 actions at every step,
the widest a room may be; one with 400 ms (±40) on its way to the relay and 5% lost. The other
fifteen: 720 or 721 steps confirmed each, no wait, one or two rollbacks. The slow one: 721
steps, its guesses put right 562 times. One checksum at every step on all sixteen.

**Whoever plays keeps their keys when another comes**, measured (`what_another_coming_costs`,
23 Dec 2026, one Apple M4 Max with other builders at work): a second player comes into a room
where one plays; dead inputs are steps the relay ruled because that player's came late, the
longest run of them in the worst join. "Before" is the engine up to r682, where whoever fell
behind the newcomer said nothing the relay could count until a clock a tenth faster had
caught up.

| The line (on the way to the relay) | Before, 24 joins | Now, 24 joins | Before, 160, 40 rooms at once | Now, 160, 40 rooms at once |
| --- | --- | --- | --- | --- |
| both near | 87 | 1 | 93 | 1 |
| 100 ms (±20) and 1% lost to who comes | 77 | 3 | 88 | 3 |
| the same to who is there | 9 | 11 | 9 | 14 |
| the same to both | 11 | 10 | 17 | 12 |

The middle join costs one step or none now (before: 83 with both near). What is left is of
those far away, who learn a tenth of a second later that the room's time moved, and once or
twice; their worst join was no better before. The room's own time held to 60 steps a second
within 5 in 100 (before: up to 112 a second for a while, each hurrying the other).

**Coming in late**, measured: Duel on loopback, a seat taken over from its bot 0.10 s after
the link by the inputs alone (step 60), 0.17 s by the moment (step 607, 16 KB). A 3D field of 24
characters, 100 crates of physics and 124 things a script keeps a table about, ten seconds
in: its moment is 122 KB, made in 0.3 ms and put in place in 0.6 ms; over a line of 25 ms
(±5) each way that loses 1 in 100, a person was in the seat 0.65 and 0.78 s after asking.

### More than eight

A room has up to 16 players, as many as a game has. Peers who meet without a relay stay at 8:
each sends to every other, and a home's line would carry 15 copies of every input.

**In a page**, measured 23 Dec 2026 on one Apple M4 Max with other builders at work, two runs
of sixteen and one of eight (`crates/frost_cli/tests/web/sixteen.rs`): `fixtures/sixteen` (3D,
24 runners with bots in the empty seats, 100 crates of physics) in headless Chrome, its line to
the relay 40 ms each way, and 15 `frost run --headless --join` of 40 ms (±5) and 1% lost, every
one looking round at every step as a hand on a mouse does.

| People in the room | All seated after | Work a frame, median / p99 / worst ms | Of it steps (rolled back and played again), ms | Frames a second | The page's line in / out, MB an hour |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 8 (and 8 seats of bots) | 1.6 s | 5.5 / 6.6 / 7.0 | 3.4 (8 steps) | 60 | 57 / 19 |
| 16 | 1.6 s | 5.2 / 7.0 / 7.5 | 3.1 (8 steps) | 60 | 60 / 18 |
| 16 again | 1.6 s | 4.6 / 5.2 / 5.5 | 2.8 (7 steps) | 60 | 60 / 19 |

Every checksum compared was one (225 of sixteen, 105 of eight). A person costs what a bot
does, but for their inputs: eleven bytes a step more for eight more people. What costs is how
far away the relay is: a page 80 ms from it and back plays seven or eight steps in each frame,
one of them new. So a game for sixteen has a step of 1 ms or less in a page, or its players a
relay near them.

**The relay's thread** (as "Through one relay" has it: scripted clients of two actions, which
change at every step; rows of a load above 8 ROUGH):

| Clients | Room | Relay cores | CPU µs a datagram | Bytes a datagram in / out | A room is sent, MB an hour at 60 a second | Transit p50 / p99 ms | Inputs lost | Load |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 8 | 0.60 | 5.1 | 67 / 105 | 181 | 27.2 / 37.5 | 0 of 4.2 M | 6 |
| 1,008 | 16 | 0.60 | 5.0 | 83 / 169 | 584 | 31.0 / 49.1 | 0 of 9.1 M | 9 ROUGH |
| 1,008 | 24 | 0.61 | 5.1 | 99 / 234 | 1,213 | 30.1 / 80.5 | 0 of 13.9 M | 17 ROUGH |
| 2,000 | 16 | 0.87 | 4.4 | 85 / 191 | 660 | 46.1 / 200 | 0 of 18.0 M | 17 ROUGH |
| 1,992 | 24 | 0.66 | 6.1 | 111 / 374 | 1,939 | 101.8 / 200 | 0 of 27.5 M | 16 ROUGH |

What to conclude:

- **A larger room costs the relay's thread no more a player**, and its line more: twice the
  players are about three times the bytes. `fixtures/sixteen`, whose hands turn at every step,
  is 60 MB an hour to each page and 19 from it: 1.3 GB an hour for a full room, its headers
  not counted. That is what a game for sixteen pays for.
- **A datagram has room.** Sixteen players' new steps are 278 bytes of 1,200 there. The widest
  a room may be, 32 actions that all change, is two datagrams a step, and the relay repeats
  older steps only where they fit beside the new. (Up to r682 it repeated them first: at that
  width sixteen got few new steps and ran at half their time, and eight lost the one far away.)
- **24 is not built.** The relay would carry it; a game's players are 16 in every recording,
  every script's call and a checksum's bytes, and a page's line would pass 80 MB an hour. A
  field of 24 is 16 people and bots, as here.

**Credits.** Rollback as GGPO describes it (the top of this page). Numbering every
datagram and acknowledging it with the newest number heard and a field of bits for
those before it, connect tokens, a challenge before any state and a relay's flat array
of clients are Glenn Fiedler's, from his articles ("Reliability and Congestion
Avoidance over UDP", "Deterministic Lockstep") and the written netcode standard; his
`netcode` and `reliable` libraries are BSD 3-Clause. The ideas are his, said where they
are used (`pace.rs`, `docs/design/net-relay.md`); every line of the code is ours.

## Not yet

Peer to peer, a seat the host left (the others rest it themselves, and it cannot be taken
back). Through a relay, naming the part and value of a world that differs (the relay names
the step and the player). A relay in the download, a list of open rooms, C# games, and the editor's network view. A drawing hook in scripts, where
`net.player()` could answer during the game.
