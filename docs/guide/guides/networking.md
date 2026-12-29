# Multiplayer

Let 2 to 8 players on different machines play one game, or up to 16 through
[a relay](relay.md). You write the game as you would
for players sharing a keyboard: read each player's input by number, and the engine keeps
every machine's game the same.

::: assumes
You know [steps and recorded runs](../concepts/runs.md) and how a game reads [input](input.md).
:::

It works by rollback. A Coldwave game [plays the same on every platform we
test](../concepts/runs.md) for the same input, so:

1. Players send each other their inputs and nothing else, and every machine plays the
   whole game.
2. A player's input reaches the others a few steps late. Until it arrives, each machine
   predicts it.
3. When the real input was not what was predicted, that machine puts its world back a few
   steps and plays them again.

You write no network code for any of it.

Players on one network connect directly to the host's address over UDP. Over the internet,
and in a browser, they meet in a room of a relay you run ([below](#play-by-a-link)).

> **Note.** A game in C# is refused. See [not yet](#not-yet).

## Make a game for two or more

A project file for two players, with the `[net]` table at its defaults:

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

The `[net]` table, every key:

| Key | Values | Default | Does |
| --- | --- | --- | --- |
| `delay` | 0 to 8 | 2 | Steps a player's input waits before its step |
| `window` | 1 to 16 | 8 | Steps that may be played on predicted input |
| `sync_every` | 1 to 600 | 30 | Steps between checksum comparisons |
| `wait_ms` | 1000 to 60000 | 10000 | How long the game waits for a silent player before dropping it |
| `late_ms` | 20 to 10000 | 100 | With a relay: how long after the others' a player's input may come before it counts as what they held last ([below](#play-by-a-link)) |
| `start` | a scene | none | The scene every player starts in, from your own menu ([below](#host-and-join-from-your-own-menu)) |
| `address` | `IP:PORT` | none | Where `net.host()` and `net.join()` go when given no address |
| `relay` | `wss://HOST` | none | The relay whose rooms the game is played in ([below](#play-by-a-link)) |
| `relay_key` | 64 hex digits | none | That relay's public key |
| `begin_with` | a number of players | none | A game your menu hosts begins with that many, the other seats open ([below](#join-a-game-already-under-way)) |

A script reads each player's input by number, as it does for a recording or a test:
`input.get("move", 1)`. Your script is never told which player is the local one,
because that would make the players' worlds differ.

**The one rule:** everything your game is must live in components or in `state`, never
in a script's `local`. A rollback puts the world back, and a `local` does not come back
with it. The engine checks this before a network game starts (`E0540`), and
`frost test --restore` tells you where the problem is. A cache in a `local`
(`cache[id]`) is the usual way to break it: filled while the engine guessed another
player's input wrong, it is still there when the step is played again. Empty it in
`on_restore()`. `frost test` plays a wrong guess of this kind in every game with a `[net]`
table and names the first value that differs.

**Each player's own view.** Give every player a camera and a HUD of their own with
[`For`](#give-each-player-a-camera-and-a-hud).

The engine's own example, Duel, has two paddles, a ball and a crate it knocks about, all
of it 2D physics, with a version of the same court for four players.

## Play it

Two windows on one machine, to try it:

```text
frost dev game.toml --host               hosting at 127.0.0.1:52371: ...
frost dev game.toml --join 127.0.0.1:52371
```

With no address a host opens 127.0.0.1, which other machines cannot reach. On a home
network, host at your machine's own address: `--host 192.168.1.7:7170`, and the others
`--join 192.168.1.7:7170`. Everybody on that network can then reach the game.

Bind keys, pointer and touch for player 0 alone and every player online has them at their
own machine. A player the project binds something to (`player = 1`, for two at one
keyboard) has what is bound to them and no more.

**How you know it worked:** each window plays at 60 steps a second with its own player's
keys. The title bar says which player the window is and, when the game waits, why:

- `waiting for 1 more player to join at ...`
- `waiting for player 2: silent 1.4 s`
- `player 2 is not answering`
- `player 2 left`
- `the worlds differ from step 120`

- **A player who closes the window** says goodbye: that player's input is at rest from
  then on, on every machine, and the others play on.
- **A player who goes silent** for `wait_ms` (10 seconds when left out) is dropped, and
  the others play on.

With no window, `frost run --headless --host` or `--join ADDRESS`, with `--seconds S`,
does the same with each player's recording as its input.

## Give each player a camera and a HUD

Every machine plays the whole world and holds every player's camera. `For` says whose eyes
a thing is for, and each program shows what is for its own player:

```toml
# Player 1's camera, behind their hero. Player 0 has the same with 0.
[eye-1]
Transform = {}
Camera = { fov = 60 }
Follow = { of = "hero-1", back = 4, up = 2.4 }
For = { player = 1 }

# Player 1's HUD: everything under it is for player 1 too.
[hud-1]
Transform = {}
Screen = {}
Node = { w = 100, h = 22 }
Anchor = { x = 0, y = 1, dx = 10, dy = -10 }
Rect = { color = 0x2f68ab, layer = 10 }
For = { player = 1 }

[hits-1]
Transform = {}
Screen = {}
Node = { parent = "hud-1" }
Anchor = {}
Text = { text = "Hits: 0", layer = 11 }

# What everyone sees but player 1: a mark over their own head, or in a first-person game
# the body their camera is in.
[head-1]
Parent = { of = "hero-1" }
Transform = { y = 2.1 }
For = { except = 1 }
```

A game that makes its players in a script does the same in `spawn`:

```lua
spawn({ Transform = {}, Camera = { fov = 60 }, Follow = { of = "hero-" .. p }, For = { player = p } })
```

- **What `For` is for.** Anything drawn: a camera, a mesh, a sprite, a text, a light, a
  `Sky`, a `Fog`, a held gun (`ViewModel`), a node of the interface. What is under it, by
  `Parent` or by a node's `parent`, is for the same player unless it has a `For` of its own.
- **What a player looks through.** The camera `For` them, else the first camera that is for
  everyone. A game with one camera and no `For` is as it was: everybody looks through it.
- **A name over a head** is a node with `Anchor = { to = "hero-0" }`, and it is where one
  camera sees that head. So make one for each player who reads it, `For` that player. One
  node that several are shown stands where player 0 sees the head.
- **Whose buttons.** A player's keys and pointer use the nodes `For` them, each with a
  focus of their own, and a menu one player opens keeps nobody else's interface. Every
  machine runs every player's press, so read the event as any other. A button inside a
  HUD follows the HUD's `For`; give it the same one itself, and a script reads whose it is:

  ```lua
  for _, event in ipairs(events("buy")) do
      local buyer = get(event.entity, "For", "player")
  end
  ```

  A node that several players are shown answers player 0 alone: for a vote or a ready
  button, give each player their own.
- **What a player hears and feels.** `sound.play("hit.wav", { player = p })` is heard by player `p`
  alone, as the click of a hit is by the one who fired; `sound.loop` takes the same when it
  starts, and so does `haptic.play("medium", { player = p })`, without which every phone in
  the game buzzes. In 3D a sound played `at` a thing is heard from the camera of the player at that
  machine, so a shot is loud for the one beside it and faint across the yard, with nothing
  written for it.
- **Whose mouse is held.** `input.capture(p, true)` holds the mouse at player `p`'s machine and
  no other, and `input.captured(p)` says on every machine, at the same step, whether it is: it
  travels with that player's keys. A player who pressed Escape is one whose `captured` turned
  false; one on a phone never has it, so turn a camera without asking it.
- **Said once, when it is sure.** A step played on guessed input may be played again, and a
  thing that seemed to happen (a hat shot off) may not have. A score puts itself right; a
  camera's shout must not come and be taken back. After `net.window()` steps nothing is, so
  keep the step it happened at and shout that many steps later (8 steps are 0.13 s). It
  comes once, on every machine and in a replay, and `For` shows it to one player:

  ```lua
  function step()
      state.now = (state.now or 0) + 1
      if state.lost and state.now - state.lost == net.window() then
          spawn({ Text = { text = "HAT LOST", size = 4 }, For = { player = state.whose } })
      end
  end
  ```
- **The rules never ask.** `For` changes what is drawn and nothing else: write every player's
  HUD on every machine, as you write every player's score. The checksums agree while the
  pictures differ.

**How you know it worked:** look through each player's eyes without a second machine.

```text
frost dev game.toml --player 1
frost run --headless --steps 80 --player 1 --shot p1.png game.toml
```

Both runs of the second line, for player 0 and player 1, print the same checksum. The
engine's example is `fixtures/eyes`: two players in one yard, each behind a camera of
their own. An agent or a tool asks a served game the same: `frame.capture`, `frame.at`,
`frame.in` and `frame.view` take `player`.

## Host and join from your own menu

Your game can host and join from its own menu: a button's script calls `net.host()` or
`net.join(address)`.

1. Until every player is in, the game is local and each machine runs its menu alone.
2. Once they are in, every machine loads the game again from its files, at the scene
   `[net] start` names, at step 0. So every player starts from the same world whatever
   each menu did.

The two keys a menu needs:

```toml
[net]
start = "court.toml"        # the scene every player starts in
address = "192.168.1.7:7170"  # the host's own; 127.0.0.1 is this machine alone
```

| Call | Does |
| --- | --- |
| `net.host(address?)` | Asks to host, on `address`, else `[net] address`, else 127.0.0.1, which other machines cannot reach |
| `net.join(address?)` | Asks to join the host at `address` or `[net] address`; it asks again every 100 ms for up to 60 s |
| `net.cancel()` | Stops hosting or joining |
| `net.state()` | `{phase, player, players, joined, address, words, refused}` ([below](#what-netstate-answers)) |
| `net.player()` | The player this machine plays, from 0, once it is known |
| `net.window()` | `[net] window`: after this many steps nothing is taken back ([said once](#give-each-player-a-camera-and-a-hud)). It answers while the game plays too |

### What `net.state()` answers

| Field | Is |
| --- | --- |
| `phase` | `off` (no `[net]` table, or a program with no network), `alone`, `hosting`, `joining` or `playing` |
| `words` | The sentence the window's title shows (`waiting for the host`) |
| `refused` | The last request that could not be done, `{code, words}` |

- A request that cannot be done is not an error in the step: `net.state().refused` tells
  you, with its code.
- A test or a replay keeps the requests and does nothing with them, so a menu that hosts
  still replays.

> **Warning.** Once the game is playing with the others, the first five calls stop the step
> with `E0544`, because each machine would get a different answer. So ask `net.player()`
> in the menu ("you will be player 2"), not in the game: what a player alone should see is
> [`For` them](#give-each-player-a-camera-and-a-hud).

The Duel example has such a menu, with HOST, JOIN and PLAY ALONE (`lobby.toml`,
`menu.toml` and `menu.luau`).

## Join a game already under way

A game can begin before every seat is taken, and a player can join later:

- Set `[net] begin_with = 1` and a game your menu hosts begins with the host alone, the
  other seats open. An open seat's input is at rest until someone takes it.
- A player who joins late is sent the game as it stands, catches up, and then plays
  like the others. The others play on all the while. One player joins at a time
  (`E0546` for a second).
- **Coming back.** A player who was dropped or left can take the same seat back. An
  exported game remembers its seat in `net-seat.toml`, beside the game's saves, so a
  player who starts the game again after a crash takes the seat back by pressing JOIN.
  Nobody else can take that seat (`E0569`). The seat of a host who left cannot be taken
  back yet.
- A game whose state is over 1,000,000 bytes cannot be joined late (`E0568` says its
  size). For scale, Duel for four is 16,042 bytes at step 300, and the Embers template in 3D
  46,562.

> **Warning.** A seat's token is sent unencrypted, like everything else, so anyone who
> can read your network traffic could take a seat. That is fine for friends on a home
> network; it is not protection for the open internet.

## Ship it

`frost export desktop` builds network play into your game's player when the game has a
`[net]` table, and only then: a game without one ships no network code. The exported
player takes the same flags:

```text
duel --host                       hosting at 127.0.0.1:52371
duel --join 127.0.0.1:52371       joined as player 2
```

Network play adds 100,752 bytes to an exported player (measured on Duel's, on macOS on
Apple silicon). Android exports of a game with `[net]` ask for the Internet permission.

## When something is refused

| Code | When |
| --- | --- |
| `E0540` | The game, put back at the middle of its recording, does not go on the same: a rollback would change the game ([the one rule](#make-a-game-for-two-or-more)) |
| `E0541` | A player's game files are not the host's, file for file |
| `E0542` | Two players' worlds differ. The report names the step, the value on each side and the script line that last wrote it |
| `E0543` | The game is in C#: not supported yet |
| `E0544` | A setting out of its range, a second session, or none |
| `E0545` | One player, or no actions |
| `E0546` | A join with no seat ([details](#e0546-and-e0547)) |
| `E0547` | An input that cannot be taken ([details](#e0546-and-e0547)) |
| `E0548` | An address that is none, or a socket that cannot be opened |
| `E0549` | A host or player that says nothing for the time allowed |
| `E0565` | A game's menu asked to host or join, and the game has no `[net]` table |
| `E0566` | A late join where the game sent does not fit this game: its components, players, scenes, tuning or physics are different |
| `E0567` | A late join where the game sent cannot be read: from another version of the engine, or cut or changed on the way |
| `E0568` | A late join to a game whose state is over 1,000,000 bytes: the refusal says its size |
| `E0569` | A join to a seat whose player left, without that seat's token: only its player can take it back |
| `E0570` | The two programs are two versions of the engine whose multiplayer does not go together: every player needs the same one. Update the older |

### E0546 and E0547

- `E0546`, a join with no seat: the game has every player, or has begun with every seat
  taken, or another player is joining right now.
- `E0547`, an input that cannot be taken: a player the game does not have, values of
  another length, a value that is not a finite number, a step too far ahead, or one older
  than the window.

For `E0540`: keep what the game is in the world or in `state`, not in a script's `local`;
`frost test --restore` finds where.

### When two worlds differ

When two worlds differ (`E0542`), you do not have to guess why: each machine reports the
step, the field, its value on both sides and who last wrote it, for example
`Match.travel` of `match`, last written by `duel.luau` line 54.

## How well it holds up

Two players on one machine for 60 seconds, with 30 ms of latency (give or take 10) and
10% of packets lost each way, while the machine was doing other work:

- All 3,600 steps were confirmed with the same checksum on both sides, the same as the
  recording played alone.
- The host rolled back 8 times and the joiner 6.

Putting the world back and playing 8 steps again, the most the default settings ever ask
for in one frame (Apple M4 Max, while it was doing other work):

| Game | Median | Of a frame of |
| --- | ---: | ---: |
| A small 2D game | 0.15 ms | 16.7 ms |
| A 3D game with 160 physics bodies | 4.0 ms | 16.7 ms |

Sound is never rolled back. A sound a corrected step asks for that the prediction did
not is played then, a little late; one only a wrong prediction asked for is left to
finish, because a sound cut short clicks.

## Driving it from a program

Everything above is also a [protocol](../concepts/protocol.md) command, for a test or
an AI agent:

| Command | For |
| --- | --- |
| `net.host`, `net.join`, `net.run`, `net.status`, `net.leave` | Playing |
| `net.condition` | Tests: make the link late and lossy |
| `net.desync` | Tests: make the worlds differ |

[The protocol's net commands](../../reference/protocol/net.md) have the details.

## Play by a link

[Run a relay](relay.md) and name it in the project file, with the game's `id`:

```toml
id = "com.example.duel"

[net]
relay = "wss://relay.example.com"
relay_key = "…"        # what `frost relay --public-key` prints
```

`net.host()` now makes a room, `net.state().room` is its code, and `net.join("K7MX2Q")` takes a
seat; `net.join()` finds a room of this game with a free seat, or makes one. Export the game
for the web, and its page's address is the room's: `https://example.com/duel/#K7MX2Q`. Whoever
opens it finds the code in `net.state().invited`:

```lua
local now = net.state()
if now.invited then
    net.join(now.invited)
end
```

The room begins when `begin_with` players are in it (`[input] players` when left out), at the
scene `[net] start` names. Browsers and desktops play in one room; a phone's program can join
it too, but no real phone has yet.
`fixtures/duel/link.toml` is a whole game that does this.

**Open it and play.** With `begin_with = 1` the game begins at once, and its own bots play the
seats nobody has. Whoever opens the page takes one over within a second, however long the
game has run, and whoever closes it gives it back to the bot:

```lua
function on_scene()
    local now = net.state()
    if now.phase == "alone" then
        net.join(now.invited)      -- the link's room, else any with a seat, else a new one
    end
end

function step()
    for _, hero in each("Hero") do
        local player = get(hero, "Hero", "player")
        if input.person(player) then
            walk(hero, input.get("x", player), input.get("y", player))
        else
            bot(hero)
        end
    end
end
```

`fixtures/duel/bots.toml` is that game. A newcomer to a match older than eight seconds is
sent the game by another player's machine, at most 1,000,000 bytes (`E0568`). A desktop or
phone program takes that only in a room it has the code of; its `net.join()` with no code
finds a room at most four seconds old, else makes one.

**Nobody waits for a slow player.** When one player's input comes later than `late_ms` after
the others', the game goes on as if they held what they held last, on every machine alike,
and theirs puts its own picture right. The mouse's motion is not held: it counts as none, and
what was lost comes with their next input, and so does a click that was over before it counted.
After two seconds of that, `input.person` is false
for them and the bot plays, until their inputs come in time again. Keep `late_ms` well inside
`window` (a step is 17 ms): a machine stops only when it would be further than `window` past
the last step it knows every input of.

**The head turns at once.** With a `delay`, or on a slow machine far from the relay, an input
waits a few steps. Put a `MouseLook` on a 3D game's camera and the picture turns with the
player's hand all the same; `fixtures/mouselook` shows how. An `AtOnce` on a gun's flash does
the same for the own shot: seen and heard with the press, while the hit waits for its step
(`fixtures/atonce`).

**The page around it** may say things to the game and hear from it, such as a shop's what a
player owns: [talk with the game](../../web-page.md#talk-with-the-game).

A game has at most 32 `[input] actions` with a relay, which `frost check` says (`E0588`).

## Not yet

- A list of open rooms to choose from: `net.join()` takes the first with a free seat.
- Games in C# (`E0543`).
- Taking back the seat of a host who left.
- A network view in the editor.
