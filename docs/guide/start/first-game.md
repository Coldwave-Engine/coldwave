# Your first game

In ten minutes you will make a game, play it, change it while it runs, and watch the
engine tell you exactly what your change did. You start from a finished small game, so
there is something to play from the first minute.

::: assumes
You need `frost` on your `PATH` ([Install](install.md)) and a terminal. You need no engine
knowledge.
:::

Two words first. A **step** is one sixtieth of a second of game time: a game moves one
step at a time. A **recorded run** is what was pressed, step by step, while someone
played: the game keeps it as its test. The pong template keeps one, a recorded match.

![The pong template mid-rally: two paddles, the ball and the score](../../../fixtures/pong/shots/rally.png)

::: ways
::: way Ask your agent
> Make me a pong game from the template, make the ball faster, and show me what the
> change did to the recorded match before you accept it.

The agent runs `frost new`, edits the script and runs `frost test`, and shows you the
step where the match first went another way before it accepts anything.
:::
::: way By hand
```sh
frost new mygame
frost dev mygame/game.toml
frost test mygame
```

The first line makes a finished game to start from. The second plays it, and a change you
save shows at once. The third replays its recorded match. The steps below go through it.
:::
:::

## 1. Make a game

```sh
frost new mygame
```

```text
kept the first git commit: new from template pong
made mygame from the template `pong`: ... files
  AGENTS.md, .claude/ and .mcp.json are for your coding agent: what it reads to work on the game
  .git is a repository with the game as made, so each change can be compared with it
```

Run every command on this page from the folder you ran `frost new` in. Your game is the
`mygame/` folder inside it, as `frost new`'s own hints write it.

A template is a finished small game, copied into a new folder. `pong` is the smallest:
two paddles, a ball and one script. Everything in the folder is text you can read:

| File | Is |
| --- | --- |
| `game.toml` | The project: its scene, its scripts, its keys and its recorded match |
| `court.toml` | The scene: every thing the game starts with, by name |
| `pong.luau` | The script: a `step(dt)` the engine calls sixty times a second |

The folder also holds a few hidden files. `.git` is the game's own repository, with a
first commit, so the test can name what changed since. `AGENTS.md`, `.claude` and
`.mcp.json` tell a coding agent how to work on the game and how to connect to it.

`frost new --list` names the other templates, from a platformer to a third-person game
and a first-person one in 3D.

## 2. Play it

```sh
frost dev mygame/game.toml
```

A window opens. W and S move the left paddle, Up and Down the right one; first to five
wins. Leave it open.

## 3. Change it while it runs

Open `mygame/pong.luau`. Near the top is a table of numbers:

```lua
local TUNING = {
    ball_speed = 420, -- units a second at the serve
```

Change `420` to `700` and save. The game does not restart: the score stays, and the ball
is faster from the next serve. If you save a mistake, the game waits and says where it
is, and goes on when you save the fix.

## 4. See what your change did

`frost dev` keeps the first terminal busy while the game plays. Open a second terminal in
the same folder for the commands from here on.

Every run of a Coldwave game replays exactly: the same input gives the same game, step
for step, on every platform Coldwave tests ([see Status](../status.md)). The template keeps a recorded match in `game.toml`, and
`frost test` plays it again:

```sh
frost test mygame
```

```text
mygame/game.toml: FAILED: at step 46 ball.Transform.x is 469.35532 and was 473.6132
(5 more values differ there); last written by script pong.luau:112 in move_ball ...
```

The test names the first step where the match went another way, the value that changed
and the line of your script that wrote it.

## 5. Look, then keep it

The faster ball is what you meant, so write the new match into `game.toml`:

```sh
frost test --write mygame
```

That keeps the new match. The game is also judged by a few kept pictures, its shots, and
those are not replaced until you have looked at them. Beside each kept picture in
`mygame/shots/` the test writes the frame as it is now (`rally.new.png`) and what changed,
in magenta (`rally.diff.png`): here, the score.

![What changed in the rally shot, in magenta over the frame in grey: the score](../../media/start/rally-diff.png)

When the pictures are right, keep them and test again:

```sh
frost test --write --accept-shots mygame
frost test mygame
```

```text
mygame/game.toml: ok: 2124 steps to run checksum ..., 2 shots the same
```

From now on `frost test` holds the game to this match, and any later change that moves
it is named the same way. That is how you, and an agent working with you, know what a
change did before you keep it.

## 6. Put it on the web

Export the game as a folder of web files, then play that folder in your browser:

```sh
frost export web mygame/game.toml --out site
frost play site
```

`frost play` prints an address, such as `http://127.0.0.1:63858/`. Open it in Chrome to
play the exported game. Any web host can serve the `site` folder as it is; Ctrl+C stops
`frost play`.

## How you know it worked

`frost test mygame` says `ok`, your game plays with the faster ball in `frost dev`, and
the exported page plays it in the browser.

## Where next

- [Get started with the editor](editor.md): the same game, with a timeline to scrub,
  things to pick and values to change by hand.
- [A 2D game, from blank to a web page](../walk/2d.md): about thirty minutes, ending with
  your game in a browser.
- [Steps and recorded runs](../concepts/runs.md): why every run replays, and what that
  gives you.
- Coming from another engine? [Unity](../from/unity.md), [Godot](../from/godot.md),
  [Defold](../from/defold.md) or [Unreal](../from/unreal.md).
