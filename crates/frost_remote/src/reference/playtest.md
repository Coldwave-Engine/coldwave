A recording cannot say after a change whether the game can still be won: it presses what
was right in the game it was made in. A pilot looks before each step, so it plays on in the
game as it is now. `frost playtest` in the `shooter` template, and there again after an edit
of its boss (`boss.intro -= 0.8` where it was 1, so it never reaches 0):

```sh
won at step 4072: Game.mode is win. pilot.luau played it.
stuck at step 4489: nothing of progress changed for 1800 steps. Game.score stood at 6850 since step 2588, Game.wave at 4 since step 1927, Game.boss_hp at 110 since step 2689. pilot.luau played it.
```

Over MCP the same is `game_playtest`, with the picture of the end. The game is loaded aside
from its files and played as fast as the machine can; the one served is not touched.

## The pilot

A script beside the project file. The engine calls its `step(dt)` before each step of the
game, and what it holds there is that step's input.

```lua
-- pilot.luau: past the title, then right, with a jump wherever something is in the way.
local was = 0

function step(dt)
    if scene.name() == "title.toml" then
        -- A press and not a hold: in every other step.
        input.hold("start", not input.held("start"))
        return
    end
    local x = get(find("hero"), "Transform", "x")
    input.hold("move_x", 1)
    if x == was then
        input.hold("jump")
    end
    was = x
end
```

| Only in a pilot | Does |
| --- | --- |
| `input.hold(action, value?, player?)` | Holds an action for the step to come: fully when `value` is left out, or from -1 to 1, or `true` and `false`. Every action is at rest again before each step |
| `script.state(name)` | A copy of what the game's script `name` keeps in `state`, or in its `[State]` struct in C#, as the last step left it |

It has the calls that read the game: `find`, `get`, `has`, `each`, `tagged`, `events`,
`input.held` (what it held itself in the step before), `physics.raycast` and its kin,
`nav.path` (the path stays the game's to read), `scene.name`, `data`, `library`, `tuning`. A
call that writes is refused, and so are saves, the network and the checksum: a pilot is a hand
on the controller and no part of the game. What it keeps, in a `local` or in `state`, is
nowhere in the world, its `math.random` draws from a source of its own, and what it prints is
in the answer. `frost new NAME --template shooter` has a whole one, which aims, dodges and
picks up what heals.

## The answer

- **won**: `win` held after that step.
- **lost**: `lose` held.
- **stuck**: nothing of `progress` changed for `stuck` steps. The answer says where each read
  of it stood, and since which step.
- **out_of_steps**: neither, in as many steps as the play was given.
- **failed**: a step of the game failed, at the file and line in `items`.

With it come the last five values that changed, the picture, and `next`: the commands that
draw the last two seconds and print what the scripts keep there, or say which line wrote a
value last. `items` is what else is wrong: sound over full scale, an action no key reaches.
The text is at most 4 KB. `frost playtest` exits with 0 for won, 1 for any other end or with
no `[playtest]` to say one, and 2 when nothing was learnt of the game: it does not load, or
the table (`E0613`) or the pilot (`E0614`) has a mistake.

What was held is kept as `.frost/playtest/NAME.toml`, NAME being the project file's, with the
picture beside it, until the next play of that file ends. It is a recording like any other and
plays again with no pilot, on every machine, to the checksum in the answer:
`frost run --headless --steps N --input .frost/playtest/game.toml game.toml`. Copy it
elsewhere to keep it; `frost test game.toml --recordings DIR` holds the game to it.

A project with no `[playtest]` gets a play of its recording, with its `items` and no verdict.

## After a change

1. `frost check`, then `frost playtest`.
2. Lost or stuck: read what stood still and since when, look at the picture, and ask what
   `next` names.
3. The fault may be the pilot's, which was written for the game as it was. Teach it what you
   changed on purpose, and nothing that a person at the controls could not do. The answer
   says when it held nothing.

Won is a proof: the recording kept is an input that wins. Lost and stuck are not one that
nobody can: a better pilot might.
