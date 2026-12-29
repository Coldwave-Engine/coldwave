# A first-person game, from its template

@@play:flint@@

In about fifteen minutes you will make Flint, the engine's first-person template, play it,
and make the three changes most people want first: how the pistol fires, a wave of your
own, and new cover in the yard. Each change shows when you save it.

::: assumes
You have done [Your first game](../start/first-game.md): `frost` is on your `PATH`. A mouse,
or a gamepad, to play with.
:::

![Flint: the first shot of the round, the muzzle's flash, a bullseye and the crosshair turned orange](../../../fixtures/flint/shots/first-shot.png)

Flint is a target range in a walled yard. Three waves of targets rise from the floor and
the walkway; you hit them all with one pistol before the clock runs out.

## 1. Make the game

```sh
frost new flint --template flint
cd flint
```

`main.luau` is the rules (the round, the waves, the pistol's magazine, what is shown),
`fp.luau` the first-person kit it uses (looking, walking, the shot), `yard.toml` the
yard and everything in it, and `game.toml` the rest, with the numbers the game is tuned
by under `[tuning]`.

**How you know it worked.** `frost new` says it made `flint` from the template `flint`,
and the folder holds `game.toml`, `main.luau`, `fp.luau` and `yard.toml`.

## 2. Play it

```sh
frost dev game.toml
```

Click **START**, or press Enter. The game takes the mouse: it hides the pointer and turns
the view as you move it. WASD walks, Space jumps, the left button fires and R reloads.
Escape pauses and gives the pointer back; click **RESUME** to go on. A gamepad works too:
the left stick walks, the right one looks, the right trigger fires.

**How you know it worked.** The view turns with the mouse, the rounds count down from
`10 / 10` as you fire, and a target you hit tips back and sinks. After Escape the
**PAUSED** panel is up and the pointer moves freely again.

> **Note.** In a browser the pointer is held only after a press, so an exported Flint
> takes it on the click on **START**. Escape there lets it go and pauses the game.

Leave the window open: from here on each change shows when you save it.

## 3. The numbers the game is tuned by

The feel of the game is the `[tuning]` table in `game.toml`. A script reads `tuning.speed`
and the rest; change one in the file, or while the game runs with `frost run --set
speed=7` or the protocol's `tuning.set`, and nothing else needs to change.

| Setting | Default | What it changes |
| --- | --- | --- |
| `speed` | 5.5 | Walking speed, metres a second |
| `accel` | 60 | How fast you reach it on the ground |
| `air` | 12 | How much you can steer in the air |
| `jump` | 5.2 | The speed a jump leaves the ground at |
| `gravity` | 16 | Metres a second squared down |
| `sensitivity` | 0.11 | Degrees the view turns for each pixel the mouse moves |
| `stick` | 170 | Degrees a second the view turns with the right stick held over |
| `fov` | 70 | The eye's field of view, degrees from bottom to top |
| `rate` | 6 | The most shots a second |
| `magazine` | 10 | Rounds in the pistol |
| `reload` | 1.1 | Seconds a reload takes |
| `spread` | 0.6 | Degrees a shot may stray, standing still |
| `moving_spread` | 1.6 | More degrees at full walking speed or in the air |
| `recoil` | 2.2 | Degrees a shot kicks the view up |
| `recover` | 9 | How quickly the kick settles back |
| `range` | 80 | Metres a shot reaches |
| `round` | 90 | Seconds to clear the waves |

## 4. A heavier pistol

Make the pistol slower and harder to hold: in `game.toml`, change the `rate` and `recoil`
lines to these.

```toml
rate = { value = 3, min = 1, max = 20, step = 1, about = "the most shots a second" }
recoil = { value = 4.5, min = 0, max = 10, step = 0.2, about = "degrees a shot kicks the view up" }
```

Save. The game starts again from its title with the new numbers.

**How you know it worked.** However fast you click, the rounds go down three a second at
most, and each shot throws the view up about twice as far, the crosshair opening with it
before it settles.

`frost test game.toml`, in a second terminal in the same folder, now says the recorded round
went another way. The template has a bot that plays the three waves and records a new round.
It needs Python 3.11 or later, which is newer than the one macOS has:

```sh
python3 tools/bot.py
frost test --write game.toml
```

Look at the new pictures in `shots/`, then keep them with
`frost test --write --accept-shots game.toml`.

## 5. A wave of your own

The waves are the `wave` of each target in `yard.toml`, and `main.luau` says how many
there are. In `main.luau`, change the line `local WAVES = 3` to:

```lua
local WAVES = 4
```

and add two targets of the fourth wave at the end of `yard.toml`, one standing in the
middle of the yard and one sliding along the walkway, each with its plate (the part a shot
hits):

```toml
[target_16]
Transform = { x = 0, y = -0.02, z = 0 }
Mesh = { file = "art/target.gltf" }
Target = { wave = 4 }

[target_16_plate]
Parent = { of = "target_16" }
Transform = { y = 1.45 }
Collider = { w = 0.9, h = 0.9, d = 0.04 }

[target_17]
Transform = { x = -4, y = 2.58, z = -10.6 }
Mesh = { file = "art/target.gltf" }
Target = { wave = 4, rail = 9, speed = 5 }

[target_17_plate]
Parent = { of = "target_17" }
Transform = { y = 1.45 }
Collider = { w = 0.9, h = 0.9, d = 0.04 }
```

Save both. A target's `y` is where its foot stands: `-0.02` on the floor, `2.58` on the
walkway, a little into what it stands on. `rail` is how far it slides either side, at
`speed` metres a second.

**How you know it worked.** The top of the screen says `WAVE 1/4`, and after the third
wave two more targets rise: one in the middle of the yard, one racing along the walkway.

## 6. New cover

Add a low wall in front of where you start, at the end of `yard.toml`:

```toml
[cover_d]
Transform = { x = 2, y = 0.54, z = 6, sx = 3, sy = 1.1, sz = 0.5 }
Mesh = { file = "box", tint = 0x7d8c84, material = "yard", p0 = 2 }
Collider = { w = 1, h = 1, d = 1, layer = 2 }
```

Every solid of the yard is the engine's one-metre box scaled by its `Transform`; the
`Collider` is scaled with it, so the wall you see is the wall that stops you. `p0 = 2` is
the plain rendered stone of `yard.wgsl`.

**How you know it worked.** The yard starts again with a sage-grey wall in front of you.
Walk into it and it stops you, chest-high, so you can shoot over it; a shot at it raises
dust.

> **Note.** The wave and the wall move the game again, and the recorded round was aimed at the
> old yard: played now, it no longer clears it. The bot has a route for three waves and stops
> at a fourth, so record a round of your own [in the editor](../../editor/play.md).

## What next

- `fp.luau` holds how the mouse and the stick turn the view, how you speed up and steer in
  the air, and how a shot strays.
- The pistol is drawn at half size and half as far from the eye, which looks the same and
  keeps it from ever reaching into a wall. The engine also has a pass for a held thing,
  `ViewModel = { fov = 55 }` (`frost reference 3d`); the template was written before it
  and keeps its own way.
- [Input](../guides/input.md) has mouse look on its own, and [3D rendering](../guides/3d-rendering.md)
  the sky, the shadows and the light the yard is drawn with.
